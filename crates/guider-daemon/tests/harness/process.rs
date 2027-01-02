//! Shared child guard for integration tests. Even failed handshakes reap the child.
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

// Longer than the daemon's 3 s graceful drain and the 6 s socket timeout.
pub const DEADLINE: Duration = Duration::from_secs(10);

pub struct Process(Child);

impl Process {
    pub fn spawn(cmd: &mut Command) -> Self {
        Self(cmd.spawn().unwrap())
    }

    pub fn id(&self) -> u32 {
        self.0.id()
    }

    fn wait_for(&mut self, limit: Duration) -> Option<ExitStatus> {
        let start = Instant::now();
        while start.elapsed() < limit {
            if let Some(status) = self.0.try_wait().unwrap() {
                return Some(status);
            }
            thread::sleep(Duration::from_millis(5));
        }
        None
    }

    pub fn wait(&mut self, limit: Duration) -> ExitStatus {
        self.wait_for(limit)
            .unwrap_or_else(|| panic!("process {} exceeded exit deadline of {limit:?}", self.id()))
    }

    pub fn diagnostic(&mut self) -> Receiver<Vec<u8>> {
        drain(self.0.stderr.take().unwrap())
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// Drain while the child runs, without trusting it to close the pipe on time.
fn drain(pipe: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.take(1 << 20).read_to_end(&mut bytes).unwrap();
        let _ = tx.send(bytes);
    });
    rx
}

/// A one-shot command. A malformed stream may be rejected before EOF.
pub fn output(cmd: &mut Command, input: &[u8], limit: Duration) -> Option<(ExitStatus, Vec<u8>)> {
    let mut child = Process::spawn(cmd.stdin(Stdio::piped()).stdout(Stdio::piped()));
    let stdout = drain(child.0.stdout.take().unwrap());
    let mut stdin = child.0.stdin.take().unwrap();
    let data = input.to_owned();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(stdin.write_all(&data));
    });
    let start = Instant::now();
    let status = child.wait_for(limit)?;
    let written = rx
        .recv_timeout(limit.saturating_sub(start.elapsed()))
        .ok()?;
    if let Err(error) = written {
        assert!(
            !status.success() && error.kind() == io::ErrorKind::BrokenPipe,
            "{error}"
        );
    }
    let bytes = stdout
        .recv_timeout(limit.saturating_sub(start.elapsed()))
        .ok()?;
    Some((status, bytes))
}

/// Interactive command with a deadline on each input and output line.
pub struct Lines {
    pub child: Process,
    stdout: Receiver<io::Result<String>>,
}

impl Lines {
    pub fn launch(cmd: &mut Command) -> Self {
        let mut child = Process::spawn(cmd.stdin(Stdio::piped()).stdout(Stdio::piped()));
        let reader = BufReader::new(child.0.stdout.take().unwrap());
        let (tx, stdout) = mpsc::sync_channel(32);
        thread::spawn(move || {
            for line in reader.lines() {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, stdout }
    }

    pub fn read(&self, expected: &str) -> String {
        self.stdout
            .recv_timeout(DEADLINE)
            .unwrap_or_else(|error| {
                panic!("process {} awaiting {expected}: {error}", self.child.id())
            })
            .unwrap()
    }

    pub fn send(&mut self, data: &str) {
        let mut stdin = self.child.0.stdin.take().unwrap();
        let data = data.to_owned();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = writeln!(stdin, "{data}");
            let _ = tx.send((stdin, result));
        });
        let (stdin, result) = rx.recv_timeout(DEADLINE).expect("child reading stdin");
        result.unwrap();
        self.child.0.stdin = Some(stdin);
    }

    pub fn finish(mut self) -> ExitStatus {
        drop(self.child.0.stdin.take());
        self.child.wait(DEADLINE)
    }
}
