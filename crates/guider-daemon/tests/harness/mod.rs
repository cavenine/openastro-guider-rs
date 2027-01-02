//! Loopback daemon harness.
pub mod process;
pub use process::DEADLINE;
use process::{Lines, Process};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader},
    net::{SocketAddr, TcpStream},
    process::{Command, ExitStatus, Stdio},
    time::Duration,
};
pub const BINARY: &str = env!("CARGO_BIN_EXE_guider-daemon");

pub fn command(args: &[&str]) -> Command {
    let mut cmd = Command::new(BINARY);
    cmd.args(args)
        .args(["--port", "0"])
        .env("HOSTNAME", "testbox");
    cmd
}

pub fn rejected(status: ExitStatus) {
    // Returning Err from main exits with 1. A panic, signal or successful
    // launch must fail the test even if the process printed a diagnostic.
    assert_eq!(
        status.code(),
        Some(1),
        "expected input rejection, got {status}"
    );
}

pub fn fails(cmd: &mut Command) {
    fails_within(cmd, DEADLINE)
}

pub fn fails_within(cmd: &mut Command, limit: Duration) {
    // Leave stdin open. An unexpectedly running replay must time out instead
    // of quietly terminating on EOF.
    let mut child = Process::spawn(
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped()),
    );
    let diagnostic = child.diagnostic();
    rejected(child.wait(limit));
    assert!(
        !diagnostic.recv_timeout(limit).unwrap().is_empty(),
        "expected diagnostic from {cmd:?}"
    );
}

pub struct Daemon(Lines);

impl Daemon {
    pub fn launch(mut cmd: Command) -> (Self, SocketAddr) {
        let daemon = Self(Lines::launch(&mut cmd));
        let ready = daemon.0.read("listening address");
        let addr = ready
            .strip_prefix("Listening on ")
            .expect("daemon must announce address")
            .parse()
            .unwrap();
        (daemon, addr)
    }

    pub fn send(&mut self, data: &str) {
        self.0.send(data)
    }

    pub fn decision(&self) -> Value {
        serde_json::from_str(&self.0.read("replay decision")).unwrap()
    }

    pub fn finish(self) -> ExitStatus {
        self.0.finish()
    }

    pub fn shutdown(mut self) {
        let mut signal =
            Process::spawn(Command::new("kill").args(["-INT", &self.0.child.id().to_string()]));
        assert!(signal.wait(DEADLINE).success());
        assert!(self.0.child.wait(DEADLINE).success());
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
