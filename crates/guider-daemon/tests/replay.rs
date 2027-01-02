pub mod harness;
use harness::{Daemon, command, connect, event, line};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
const FRAMES: &str = include_str!("../../../verification/fixtures/session/frames.txt");

fn expected_decisions() -> [Value; 6] {
    // SESSION-001 signed RA and Dec milliseconds, after limiting.
    [
        (1000, [0, 0], false),
        (2000, [100, 120], false),
        (4000, [-200, -120], false),
        (6000, [300, -250], false),
        (8000, [-300, 250], false),
        (9000, [0, 0], true),
    ]
    .map(|(t, pulse, lost)| json!({"elapsed_ms":t,"pulse_ms":pulse,"star_lost":lost}))
}

#[test]
fn unobserved_replay_follows_the_reference_schedule() {
    let (mut daemon, _) = Daemon::launch(command(&["--replay"]));
    let decisions = expected_decisions();
    assert_eq!(FRAMES.lines().count(), decisions.len());
    daemon.send(FRAMES.trim_end());
    for expected in decisions {
        assert_eq!(daemon.decision(), expected);
    }
    assert!(daemon.finish().success());
}

#[test]
fn listener_reconnect_does_not_change_scheduling() {
    let (mut daemon, addr) = Daemon::launch(command(&["--replay"]));
    let _slow = connect(addr);
    let mut reader = connect(addr);
    event(&mut reader, "Version");
    event(&mut reader, "AppState");

    let mut frames = FRAMES.lines().zip(expected_decisions());
    let mut advance = || {
        let (row, expected) = frames.next().unwrap();
        daemon.send(row);
        assert_eq!(daemon.decision(), expected);
    };
    advance();
    event(&mut reader, "StartGuiding");
    assert_eq!(event(&mut reader, "AppState")["State"], "Guiding");
    reader.get_mut().write_all(b"{\"method\":").unwrap();
    drop(reader);

    advance();
    let mut reader = connect(addr);
    event(&mut reader, "Version");
    assert_eq!(event(&mut reader, "LockPositionSet")["X"], 16.0);
    assert_eq!(event(&mut reader, "StarSelected")["Y"], 16.6);
    event(&mut reader, "CalibrationComplete");
    event(&mut reader, "StartGuiding");
    assert_eq!(event(&mut reader, "AppState")["State"], "Guiding");
    reader
        .get_mut()
        .write_all(b"{\"method\":\"get_app_state\",\"id\":1}\n")
        .unwrap();
    assert_eq!(line(&mut reader)["result"], "Guiding");
    for _ in 0..4 {
        advance();
    }
    // The new listener must receive each subsequent event exactly once.
    for name in [
        "SettleDone",
        "GuideStep",
        "GuideStep",
        "GuideStep",
        "StarLost",
        "AppState",
    ] {
        event(&mut reader, name);
    }
    assert!(daemon.finish().success());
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
        let (mut daemon, _) = Daemon::launch(command(&["--replay"]));
        daemon.send(input);
        harness::rejected(daemon.finish());
    }
}

fn replay_events() -> Vec<Value> {
    let (mut daemon, addr) = Daemon::launch(command(&["--replay"]));
    let mut peer = connect(addr);
    event(&mut peer, "Version");
    event(&mut peer, "AppState");
    daemon.send(FRAMES.trim_end());
    assert!(daemon.finish().success());
    peer.lines()
        .map(|s| serde_json::from_str::<Value>(&s.unwrap()).unwrap())
        .collect()
}

#[test]
fn settled_corrections_retain_signs_and_limits() {
    let events = replay_events();
    let settled = events
        .iter()
        .position(|e| e["Event"] == "SettleDone")
        .unwrap();
    assert_eq!(events[settled]["Status"], 0);
    let steps = &events[settled + 1..settled + 4];
    assert!(steps.iter().all(|step| step["Event"] == "GuideStep"));
    assert_eq!(steps[0]["RADirection"], "East");
    assert_eq!(steps[0]["RADuration"], 200);
    for step in &steps[1..] {
        assert_eq!(step["RALimited"], true);
        assert_eq!(step["DecLimited"], true);
        assert_eq!(step["StarMass"], 2500.);
    }
    assert_eq!(events[settled + 4]["Event"], "StarLost");
}

#[test]
fn eof_drains_final_frame() {
    let events = replay_events();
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

#[test]
fn guide_log_retains_signs_and_excludes_drops() {
    let path = std::env::temp_dir().join(format!(
        "guider-replay-{}-{}.txt",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let with_log = || {
        let mut cmd = command(&["--replay"]);
        cmd.arg("--guide-log").arg(&path);
        cmd
    };
    let (mut daemon, _) = Daemon::launch(with_log());
    daemon.send(FRAMES.trim_end());
    assert!(daemon.finish().success());
    let log = std::fs::read_to_string(&path).unwrap();
    harness::fails(&mut with_log());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), log);
    std::fs::remove_file(&path).unwrap();
    let rows: Vec<_> = log
        .lines()
        .filter(|l| l.starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    assert_eq!(rows.len(), 5);
    for (line, expected) in
        rows.iter()
            .zip(["100,W,120,S", "200,E,120,N", "300,W,250,N", "300,E,250,S"])
    {
        assert_eq!(
            line.split(',')
                .skip(9)
                .take(4)
                .collect::<Vec<_>>()
                .join(","),
            expected
        );
        assert!(line.contains(",,,2500,"));
    }
    assert!(rows[4].starts_with("6,9.000,\"DROP\","));
    assert!(rows[4].ends_with(",3,\"Star lost\""));
    assert!(log.ends_with("Guiding Ends at 2000-01-01 00:00:09\n"));
}
