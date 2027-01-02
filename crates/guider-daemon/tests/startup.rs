pub mod harness;
use harness::{BINARY, Daemon, command, connect, line};
use std::{
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    process::Command,
    time::Duration,
};

#[test]
fn busy_port_is_rejected() {
    let busy = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = busy.local_addr().unwrap().port().to_string();
    harness::fails(Command::new(BINARY).args(["--port", &port]));
}

#[test]
fn invalid_arguments_are_rejected() {
    for args in [
        vec!["--port", "bad"],
        vec!["--other"],
        vec!["--host", "123"],
        vec!["--guide-log", "invalid"],
    ] {
        harness::fails(Command::new(BINARY).args(args));
    }
}
#[test]
#[should_panic(expected = "exceeded exit deadline")]
fn unexpected_successful_launch_is_bounded() {
    harness::fails_within(&mut command(&[]), Duration::from_millis(100));
}

fn client(addr: SocketAddr) -> BufReader<TcpStream> {
    let mut c = connect(addr);
    let version = line(&mut c);
    assert_eq!(version["Event"], "Version");
    assert!(version["Timestamp"].is_number());
    assert_eq!(version["Host"], "testbox");
    let state = line(&mut c);
    assert_eq!(state["Event"], "AppState");
    assert_eq!(state["State"], "Stopped");
    c
}
#[test]
fn capacity_does_not_evict_listener() {
    let (child, addr) = Daemon::launch(command(&[]));
    let mut listener = client(addr);
    let others: Vec<_> = (0..31).map(|_| client(addr)).collect();
    let mut excess = connect(addr);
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
    child.shutdown();
}
#[test]
fn dropped_partial_command_does_not_disturb_listener() {
    let (child, addr) = Daemon::launch(command(&[]));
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
    listener
        .get_mut()
        .write_all(b"{\"method\":\"get_app_state\",\"id\":3}\n")
        .unwrap();
    assert_eq!(line(&mut listener)["id"], 3);
    child.shutdown();
}

#[test]
fn oversized_command_is_drained_until_newline() {
    let (child, addr) = Daemon::launch(command(&[]));
    let mut next = client(addr);
    next.get_mut().write_all(&[b' '; 1024]).unwrap();
    assert_eq!(line(&mut next)["error"]["code"], -32603);
    next.get_mut()
        .write_all(b"junk\n{\"method\":\"get_version\"}\n{\"method\":\"get_app_state\",\"id\":3}\n")
        .unwrap();
    assert_eq!(line(&mut next)["id"], 3);
    child.shutdown();
}

#[test]
fn maximum_command_fits() {
    let (child, addr) = Daemon::launch(command(&[]));
    let mut listener = client(addr);
    let mut max = b"{\"method\":\"get_app_state\",\"id\":4}".to_vec();
    max.resize(1023, b' ');
    max.push(b'\n');
    listener.get_mut().write_all(&max).unwrap();
    assert_eq!(line(&mut listener)["id"], 4);
    child.shutdown();
}
#[test]
fn simulator_persists_across_command_connections() {
    let (daemon, addr) = Daemon::launch(command(&["--simulator"]));
    let mut a = client(addr);
    a.get_mut()
        .write_all(b"{\"method\":\"set_connected\",\"params\":[true,\"all\"],\"id\":1}\n")
        .unwrap();
    assert_eq!(line(&mut a)["result"], 0);
    drop(a);
    let mut b = client(addr);
    b.get_mut()
        .write_all(b"{\"method\":\"get_connected\",\"params\":[\"ALL\"],\"id\":2}\n")
        .unwrap();
    assert_eq!(line(&mut b)["result"], true);
    daemon.shutdown();
}

#[cfg(unix)]
#[test]
#[should_panic(expected = "expected input rejection")]
fn panic_status_is_not_an_input_rejection() {
    // Simulate the status and diagnostic of a Rust panic.
    harness::fails(Command::new("sh").args(["-c", "echo panic >&2; exit 101"]));
}
