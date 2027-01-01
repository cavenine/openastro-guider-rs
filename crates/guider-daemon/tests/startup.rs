use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
    time::Duration,
};
const DAEMON: &str = env!("CARGO_BIN_EXE_guider-daemon");

#[test]
fn startup_failures() {
    let busy = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = busy.local_addr().unwrap().port().to_string();
    for args in [
        vec!["--port", "bad"],
        vec!["--port", &port],
        vec!["--other"],
        vec!["--host", "123"],
        vec!["--guide-log", "invalid"],
    ] {
        let output = Command::new(DAEMON).args(args).output().unwrap();
        assert!(!output.status.success());
        assert!(!output.stderr.is_empty());
    }
}
fn line(client: &mut BufReader<TcpStream>) -> Value {
    let mut s = String::new();
    client.read_line(&mut s).unwrap();
    assert!(s.ends_with("\r\n"), "{s:?}");
    serde_json::from_str(&s).unwrap()
}
fn client(addr: &str) -> BufReader<TcpStream> {
    let stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut c = BufReader::new(stream);
    let version = line(&mut c);
    assert_eq!(version["Event"], "Version");
    assert!(version["Timestamp"].is_number());
    assert_eq!(version["Host"], "testbox");
    let state = line(&mut c);
    assert_eq!(state["Event"], "AppState");
    assert_eq!(state["State"], "Stopped");
    c
}
struct Daemon(std::process::Child);
impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn launch(args: &[&str]) -> (Daemon, String) {
    let child = Command::new(DAEMON)
        .args(args)
        .args(["--port", "0"])
        .env("HOSTNAME", "testbox")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut child = Daemon(child);
    let mut ready = String::new();
    BufReader::new(child.0.stdout.take().unwrap())
        .read_line(&mut ready)
        .unwrap();
    let addr = ready
        .trim()
        .strip_prefix("Listening on ")
        .expect("daemon must announce address");
    (child, addr.to_owned())
}
#[test]
fn capacity_does_not_evict_listener() {
    let (child, addr) = launch(&[]);
    let addr = addr.as_str();
    let mut listener = client(addr);
    let others: Vec<_> = (0..31).map(|_| client(addr)).collect();
    let mut excess = BufReader::new(TcpStream::connect(addr).unwrap());
    excess
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    assert_eq!(excess.read_line(&mut String::new()).unwrap(), 0);
    drop(others);
    listener
        .get_mut()
        .write_all(b"{\"method\":\"get_app_state\",\"id\":1}\n")
        .unwrap();
    assert_eq!(line(&mut listener)["result"], "Stopped");
    shutdown(child);
}
#[test]
fn separate_command_connections() {
    let (child, addr) = launch(&[]);
    let addr = addr.as_str();
    let mut listener = client(addr);
    let mut call = client(addr);
    call.get_mut().write_all(b"{\"method\":\"get_ver").unwrap();
    call.get_mut()
        .write_all(b"sion\",\"id\":\"ara\"}\n{\"method\":\"get_connected\",\"id\":2}\r\n")
        .unwrap();
    let reply = line(&mut call);
    assert_eq!(reply["id"], "ara");
    assert_eq!(reply["result"]["fork"], "openastro-guider");
    assert_eq!(line(&mut call)["result"], false);
    call.get_mut().write_all(b"{\"id\":").unwrap();
    drop(call);
    let mut next = client(addr);
    next.get_mut().write_all(&[b' '; 1024]).unwrap();
    assert_eq!(line(&mut next)["error"]["code"], -32603);
    next.get_mut()
        .write_all(b"junk\n{\"method\":\"get_version\"}\n{\"method\":\"get_app_state\",\"id\":3}\n")
        .unwrap();
    assert_eq!(line(&mut next)["id"], 3);
    let mut max = b"{\"method\":\"get_app_state\",\"id\":4}".to_vec();
    max.resize(1023, b' ');
    max.push(b'\n');
    listener.get_mut().write_all(&max).unwrap();
    assert_eq!(line(&mut listener)["id"], 4);
    shutdown(child);
}
fn shutdown(mut child: Daemon) {
    assert!(
        Command::new("kill")
            .args(["-INT", &child.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    assert!(child.0.wait().unwrap().success());
}

#[test]
fn simulator_persists_across_command_connections() {
    let (daemon, addr) = launch(&["--simulator"]);
    let mut a = client(&addr);
    a.get_mut()
        .write_all(b"{\"method\":\"set_connected\",\"params\":[true,\"all\"],\"id\":1}\n")
        .unwrap();
    assert_eq!(line(&mut a)["result"], 0);
    drop(a);
    let mut b = client(&addr);
    b.get_mut()
        .write_all(b"{\"method\":\"get_connected\",\"params\":[\"ALL\"],\"id\":2}\n")
        .unwrap();
    assert_eq!(line(&mut b)["result"], true);
    shutdown(daemon);
}
