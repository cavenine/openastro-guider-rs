//! Integration-only process guard. Even a failed handshake must reap its child.
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream},
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};

pub const BINARY: &str = env!("CARGO_BIN_EXE_guider-daemon");

pub fn command(args: &[&str]) -> Command {
    let mut cmd = Command::new(BINARY);
    cmd.args(args)
        .args(["--port", "0"])
        .env("HOSTNAME", "testbox");
    cmd
}

// Longer than the daemon's 3 s graceful drain and the 6 s socket timeout.
const DEADLINE: Duration = Duration::from_secs(10);

struct Process(Child);

impl Process {
    fn wait(&mut self, limit: Duration) -> ExitStatus {
        let start = Instant::now();
        while start.elapsed() < limit {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!(
            "process {} exceeded exit deadline of {limit:?}",
            self.0.id()
        );
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn fails(cmd: &mut Command) {
    fails_within(cmd, DEADLINE)
}

pub fn fails_within(cmd: &mut Command, limit: Duration) {
    // Leave stdin open. An unexpectedly running replay must time out instead
    // of quietly terminating on EOF.
    let mut child = Process(
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let status = child.wait(limit);
    assert!(
        status.code().is_some() && !status.success(),
        "{cmd:?} exited with {status}"
    );
    assert_eq!(
        child.0.stderr.take().unwrap().read(&mut [0]).unwrap(),
        1,
        "expected diagnostic from {cmd:?}"
    );
}

pub struct Daemon {
    process: Process,
    stdout: Receiver<io::Result<String>>,
}

impl Daemon {
    pub fn launch(mut cmd: Command) -> (Self, SocketAddr) {
        let mut process = Process(
            cmd.stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let reader = BufReader::new(process.0.stdout.take().unwrap());
        let (tx, stdout) = mpsc::sync_channel(32);
        thread::spawn(move || {
            for line in reader.lines() {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let daemon = Self { process, stdout };
        let ready = daemon.read("listening address");
        let addr = ready
            .strip_prefix("Listening on ")
            .expect("daemon must announce address")
            .parse()
            .unwrap();
        (daemon, addr)
    }

    fn read(&self, expected: &str) -> String {
        self.stdout
            .recv_timeout(DEADLINE)
            .unwrap_or_else(|error| panic!("daemon awaiting {expected}: {error}"))
            .unwrap()
    }

    pub fn send(&mut self, data: &str) {
        let mut stdin = self.process.0.stdin.take().unwrap();
        let data = data.to_owned();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let result = writeln!(stdin, "{data}");
            let _ = tx.send((stdin, result));
        });
        let (stdin, result) = rx.recv_timeout(DEADLINE).expect("daemon reading stdin");
        result.unwrap();
        self.process.0.stdin = Some(stdin);
    }

    pub fn decision(&self) -> Value {
        serde_json::from_str(&self.read("replay decision")).unwrap()
    }
    pub fn finish(mut self) -> bool {
        drop(self.process.0.stdin.take());
        self.process.wait(DEADLINE).success()
    }
    pub fn shutdown(mut self) {
        let mut signal = Process(
            Command::new("kill")
                .args(["-INT", &self.process.0.id().to_string()])
                .spawn()
                .unwrap(),
        );
        assert!(signal.wait(DEADLINE).success());
        assert!(self.process.wait(DEADLINE).success());
    }
}

pub fn connect(addr: SocketAddr) -> BufReader<TcpStream> {
    let socket = TcpStream::connect_timeout(&addr, DEADLINE).unwrap();
    socket.set_write_timeout(Some(DEADLINE)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(6)))
        .unwrap();
    BufReader::new(socket)
}

pub fn line(stream: &mut impl BufRead) -> Value {
    let mut line = String::new();
    stream.read_line(&mut line).unwrap();
    assert!(line.ends_with("\r\n"), "{line:?}");
    serde_json::from_str(&line).unwrap()
}

pub fn event(stream: &mut impl BufRead, name: &str) -> Value {
    let v = line(stream);
    assert_eq!(v["Event"], name);
    v
}
