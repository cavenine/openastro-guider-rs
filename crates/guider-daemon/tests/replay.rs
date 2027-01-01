use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    process::{Command, Stdio},
    time::Duration,
};
const FRAMES: &str = include_str!("../../../verification/fixtures/session/frames.txt");

fn read(stream: &mut impl BufRead) -> String {
    let mut s = String::new();
    assert!(stream.read_line(&mut s).unwrap() > 0);
    s
}
fn connect(addr: &str) -> BufReader<TcpStream> {
    let stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    BufReader::new(stream)
}
fn event(stream: &mut impl BufRead, name: &str) -> Value {
    let v: Value = serde_json::from_str(&read(stream)).unwrap();
    assert_eq!(v["Event"], name);
    v
}
fn replay(client: bool) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_guider-daemon"))
        .args(["--replay", "--port", "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let ready = read(&mut out);
    let addr = ready.trim().strip_prefix("Listening on ").unwrap();
    let _slow = client.then(|| connect(addr));
    let mut reader = client.then(|| connect(addr));
    if let Some(s) = reader.as_mut() {
        event(s, "Version");
        event(s, "AppState");
    }
    let mut decisions = vec![];
    for (i, row) in FRAMES.lines().enumerate() {
        writeln!(child.stdin.as_mut().unwrap(), "{row}").unwrap();
        decisions.push(read(&mut out));
        if let Some(s) = reader.as_mut() {
            match i {
                0 => {
                    event(s, "StartGuiding");
                    assert_eq!(event(s, "AppState")["State"], "Guiding");
                    s.get_mut().write_all(b"{\"method\":").unwrap();
                    reader = None;
                }
                2 => {
                    assert_eq!(event(s, "SettleDone")["Status"], 0);
                    let step = event(s, "GuideStep");
                    assert_eq!(step["RADirection"], "East");
                    assert_eq!(step["RADuration"], 200);
                }
                3 | 4 => {
                    let step = event(s, "GuideStep");
                    assert_eq!(step["RALimited"], true);
                    assert_eq!(step["DecLimited"], true);
                    assert_eq!(step["StarMass"], 2500.);
                }
                5 => {
                    event(s, "StarLost");
                    assert_eq!(event(s, "AppState")["State"], "LostLock");
                }
                _ => unreachable!(),
            }
        } else if client && i == 1 {
            let mut s = connect(addr);
            event(&mut s, "Version");
            assert_eq!(event(&mut s, "LockPositionSet")["X"], 16.0);
            assert_eq!(event(&mut s, "StarSelected")["Y"], 16.6);
            event(&mut s, "CalibrationComplete");
            event(&mut s, "StartGuiding");
            assert_eq!(event(&mut s, "AppState")["State"], "Guiding");
            s.get_mut()
                .write_all(b"{\"method\":\"get_app_state\",\"id\":1}\n")
                .unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&read(&mut s)).unwrap()["result"],
                "Guiding"
            );
            reader = Some(s);
        }
    }
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    decisions
}

#[test]
fn clients_cannot_change_scheduling() {
    let baseline = replay(false);
    assert_eq!(baseline.len(), 6);
    assert!(baseline[1].contains("Pulse(3, West, 100)"));
    assert!(baseline[1].contains("Pulse(4, South, 120)"));
    assert!(baseline[5].contains("StarLost"));
    assert_eq!(replay(true), baseline);
}
#[test]
fn malformed_frames_fail() {
    let first = FRAMES.lines().next().unwrap();
    let blank = FRAMES.lines().last().unwrap();
    for input in [
        "x 0",
        "1000 x",
        "1000 1",
        "",
        &format!("{first}\n{first}"),
        &format!(
            "{blank}\n{}\n{}",
            blank.replacen("9000", "12001", 1),
            blank.replacen("9000", "14000", 1)
        ),
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_guider-daemon"))
            .args(["--replay", "--port", "0"])
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{input}").unwrap();
        assert!(!child.wait().unwrap().success());
    }
}

#[test]
fn eof_drains_final_frame() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_guider-daemon"))
        .args(["--replay", "--port", "0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let ready = read(&mut out);
    let mut peer = connect(ready.trim().strip_prefix("Listening on ").unwrap());
    event(&mut peer, "Version");
    event(&mut peer, "AppState");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(FRAMES.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    let events = peer
        .lines()
        .map(|s| serde_json::from_str::<Value>(&s.unwrap()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        events.iter().filter(|e| e["Event"] == "GuideStep").count(),
        4
    );
    let settling = events.iter().find(|e| e["Event"] == "Settling").unwrap();
    assert_eq!(settling["Distance"], 0.22);
    assert_eq!(settling["SettleTime"], 2.);
    assert_eq!(settling["StarLocked"], true);
    assert_eq!(events[events.len() - 2]["Event"], "StarLost");
    assert_eq!(events.last().unwrap()["State"], "LostLock");
}
