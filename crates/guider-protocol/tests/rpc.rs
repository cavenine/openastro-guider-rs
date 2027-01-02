use guider_protocol::*;
use guider_session::{Event::*, Plan, Star, StarStatus::*, Vec2};
use serde_json::{Value, json};

#[test]
fn idle_contract() {
    let cases: Vec<[Value; 2]> =
        serde_json::from_str(include_str!("../../../verification/fixtures/rpc/idle.json")).unwrap();
    for (i, [request, expected]) in cases.into_iter().enumerate() {
        let reply = Target::ReadOnly.dispatch(&Snapshot::default(), request.to_string().as_bytes());
        assert_eq!(
            reply.as_ref(),
            Some(&expected),
            "RPC-001 exchange {}",
            i + 1
        );
    }
}
#[test]
fn version_and_idle_state() {
    let view = Snapshot::default();
    let events = view.catch_up("local", 12345);
    assert_eq!(events.len(), 2);
    assert_eq!(
        events[0],
        json!({"Event":"Version","Timestamp":12.345,"Host":"local","Inst":1,"PHDVersion":"0.0.0","PHDSubver":"rs","OverlapSupport":true,"MsgVersion":1,"Fork":"openastro-guider"})
    );
    assert_eq!(
        events[1],
        json!({"Event":"AppState","Timestamp":12.345,"Host":"local","Inst":1,"State":"Stopped"})
    );
    assert_eq!(
        Target::ReadOnly
            .dispatch(&view, br#"{"method":"get_version","id":"x"}"#)
            .unwrap(),
        json!({"id":"x","jsonrpc":"2.0","result":{"version":"0.0.0-rs","phd_version":"0.0.0","phd_subver":"rs","msg_version":1,"fork":"openastro-guider","overlap_support":true}})
    );
}

#[test]
fn malformed_requests() {
    let view = Snapshot::default();
    for invalid in [b"[".as_slice(), b"1", b""] {
        assert_eq!(
            Target::ReadOnly.dispatch(&view, invalid).unwrap()["error"]["code"],
            -32700
        );
    }
}

#[test]
fn batch_limits_and_notifications() {
    let view = Snapshot::default();
    assert!(
        Target::ReadOnly
            .dispatch(&view, br#"[{"method":"get_version"}]"#)
            .is_none()
    );
    assert_eq!(
        Target::ReadOnly
            .dispatch(&view, format!("[{}]", vec!["1"; 101].join(",")).as_bytes())
            .unwrap()["error"]["code"],
        -32600
    );
    assert_eq!(
        Target::ReadOnly
            .dispatch(&view, format!("[{}]", vec!["1"; 100].join(",")).as_bytes())
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        100
    );
}

fn sample() -> ReplaySample {
    ReplaySample {
        frame: 1,
        elapsed_ms: 1000,
        lock: Vec2(16., 16.),
        hold_ms: 2000,
        average: 1.,
        star: Star {
            x: 17.,
            y: 16.,
            mass: 2500.,
            peak: 2500,
            snr: 21.,
            hfd: 2.5,
            status: Ok,
        },
    }
}

fn guiding() -> Snapshot {
    let mut view = Snapshot::default();
    let events = view.replay(
        "h",
        0,
        sample(),
        &[StarLost, Recovered, GuidingStarted, SettleBegin],
    );
    assert_eq!(events.last().unwrap()["Event"], "SettleBegin");
    view
}

#[test]
fn recovery_restores_settling_and_lock() {
    let view = guiding();
    assert_eq!(
        Target::ReadOnly
            .dispatch(&view, br#"{"method":"get_lock_position","id":1}"#)
            .unwrap()["result"],
        json!([16., 16.])
    );
    assert_eq!(
        Target::ReadOnly
            .dispatch(&view, br#"{"method":"get_settling","id":1}"#)
            .unwrap()["result"],
        true
    );
}

fn lost_lock() -> Snapshot {
    let mut view = guiding();
    view.replay("h", 0, sample(), &[StarLost]);
    view
}

#[test]
fn catch_up_after_loss() {
    let view = lost_lock();
    let events = view.catch_up("h", 0);
    assert_eq!(
        events
            .iter()
            .map(|e| e["Event"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "Version",
            "LockPositionSet",
            "CalibrationComplete",
            "AppState"
        ]
    );
    assert_eq!(events[3]["State"], "LostLock");
}

#[test]
fn recovery_then_failed_settle_and_stop() {
    let mut view = lost_lock();
    let correction = Correction(
        Vec2(1., 0.),
        Plan {
            requested: (250, 0),
            limited: (250, 0),
        },
    );
    let events = view.replay(
        "h",
        0,
        sample(),
        &[
            Recovered,
            SettleDone(false, 2, 1),
            correction,
            GuidingStopped,
        ],
    );
    assert_eq!(events[0]["State"], "Guiding");
    assert_eq!(events[1]["Status"], 1);
    assert!(events[1]["Error"].is_string());
    assert_eq!(events[2]["RADuration"], 250);
    assert!(events[2].get("DECDuration").is_none());
    assert_eq!(events[3]["Event"], "GuidingStopped");
    assert_eq!(events[4]["State"], "Stopped");
    assert_eq!(view.catch_up("h", 0).len(), 2);
}

#[test]
fn log_status_and_write_failures() {
    let mut sample = ReplaySample {
        frame: 5,
        elapsed_ms: 6000,
        average: 0.,
        ..sample()
    };
    sample.star.x = 16.;
    for (status, code) in [
        (Ok, 7),
        (Saturated, 7),
        (LowSnr, 2),
        (LowMass, 3),
        (LowHfd, 4),
        (HighHfd, 5),
        (Error, 8),
    ] {
        sample.star.status = status;
        let mut line = Vec::new();
        log::row(&mut line, &sample, &[StarLost]).unwrap();
        assert_eq!(
            String::from_utf8(line).unwrap().split(',').nth(17).unwrap(),
            code.to_string()
        );
        assert!(log::row(&mut [].as_mut_slice(), &sample, &[StarLost]).is_err());
    }
    sample.star.status = Saturated;
    let actions = [Correction(
        Vec2(0., 0.),
        Plan {
            requested: (0, 0),
            limited: (0, 0),
        },
    )];
    let mut line = Vec::new();
    log::row(&mut line, &sample, &actions).unwrap();
    assert!(
        String::from_utf8(line)
            .unwrap()
            .ends_with(",0,,0,,,,2500,21.00,1\n")
    );
    assert!(log::row(&mut [].as_mut_slice(), &sample, &actions).is_err());
}
