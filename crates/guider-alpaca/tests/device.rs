mod support;
use guider_alpaca::*;
use guider_equipment::*;
use serde_json::json;
use support::*;
const CROP: Region = Region {
    x: 2,
    y: 1,
    width: 3,
    height: 2,
};
fn camera(w: usize, h: usize) -> (Fake, AlpacaCamera, Time) {
    let f = Fake::new("camera", w, h);
    let mut c = AlpacaCamera::new(f.addr, 2, 17);
    let mut t = Time::default();
    c.connect(&mut t, true).unwrap();
    (f, c, t)
}
#[test]
fn sensor_coordinates() {
    let (f, mut c, mut t) = camera(6, 4);
    f.lock().scene[2..5].clone_from_slice(&[
        vec![0, 11, 21, 0],
        vec![0, 12, 22, 0],
        vec![0, 13, 23, 0],
    ]);
    let frame = c.capture(&mut t, 1000, Some(CROP)).unwrap();
    assert_eq!(t.ms, 920);
    let p = frame.pixels();
    let rows: Vec<u16> = serde_json::from_str(include_str!(
        "../../../verification/fixtures/alpaca/rows.json"
    ))
    .unwrap();
    assert_eq!(
        [&p[8..11], &p[14..17]].concat(),
        rows,
        "ALPACA-001 row mismatch"
    );
    f.lock().scene[5][3] = 4000;
    let full = c.capture(&mut t, 1000, None).unwrap();
    assert_eq!(full.pixels()[23], 4000);
    assert_eq!((full.width(), full.height()), (6, 4));
}
#[test]
fn partial_writes() {
    let keys = ["PUT startx", "PUT starty", "PUT numx", "PUT numy"];
    for (i, key) in keys.iter().enumerate() {
        let (f, mut c, mut t) = camera(6, 4);
        c.capture(&mut t, 1000, Some(CROP)).unwrap();
        f.lock().calls.clear();
        f.lock().inject(key, json!({"ErrorNumber":1280}));
        assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Driver(1280)));
        assert_eq!(&f.lock().calls[3..], &keys[..=i]);
        f.lock().calls.clear();
        c.capture(&mut t, 1000, Some(CROP)).unwrap();
        assert_eq!(&f.lock().calls[3..7], keys);
        f.lock().inject(key, json!({}));
        assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Geometry));
        c.capture(&mut t, 1000, None).unwrap();
    }
}
#[test]
fn retained_size() {
    let (f, mut c, mut t) = camera(1280, 960);
    f.lock().props.insert("numx".into(), json!(1240));
    f.lock().props.insert("numy".into(), json!(930));
    f.lock().scene[1279][959] = 700;
    c.connect(&mut t, true).unwrap();
    assert_eq!(
        c.capture(&mut t, 1000, None).unwrap().pixels().last(),
        Some(&700)
    );
}
#[test]
fn shape_and_origin() {
    let (f, mut c, mut t) = camera(6, 4);
    for bad in [
        json!([[1, 2], [3], [4, 5]]),
        json!([[1, 2], [3, 4], [5, 6]]),
        json!([[0, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0]]),
    ] {
        f.lock().inject("GET imagearray", json!({"Value":bad}));
        assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Geometry));
    }
    f.lock().inject(
        "GET imagearray",
        json!({"Value":[[900,0,0,0],[0,0,0,0],[0,11,21,0],[0,12,22,0],[0,13,23,0],[0,0,0,0]]}),
    );
    let crop = c.capture(&mut t, 1000, Some(CROP)).unwrap();
    assert_eq!((crop.pixels()[8], crop.pixels()[0]), (11, 0));
    for bad in [json!(3), json!([[1, 2], [3, 4], [5, 65536]])] {
        f.lock().inject("GET imagearray", json!({"Value":bad}));
        assert_eq!(c.capture(&mut t, 1000, Some(CROP)), Err(Error::Invalid));
    }
    for (w, h) in [(3, 3), (3, 5)] {
        let (f, mut c, mut t) = camera(w, h);
        f.lock().scene[1][2] = 65535;
        f.lock().scene[2][1] = 5;
        let frame = c.capture(&mut t, 1000, None).unwrap();
        assert_eq!(
            (frame.pixels()[2 * w + 1], frame.pixels()[w + 2]),
            (65535, 5)
        );
    }
    for invalid in [
        Region { width: 0, ..CROP },
        Region { height: 0, ..CROP },
        Region {
            x: usize::MAX,
            ..CROP
        },
        Region { y: 3, ..CROP },
    ] {
        assert_eq!(c.capture(&mut t, 1000, Some(invalid)), Err(Error::Geometry));
    }
    for key in ["GET binx", "GET biny"] {
        f.lock().inject(key, json!({"Value":2}));
        assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Geometry));
    }
}
#[test]
fn abort_disconnect_and_late_reply() {
    let (f, mut c, mut t) = camera(6, 4);
    t.cancel = Some(30);
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Cancelled));
    assert_eq!(f.lock().calls.last().unwrap(), "PUT abortexposure");
    t.cancel = None;
    f.lock().inject("GET camerastate", json!({"Value":2}));
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Busy));
    f.lock()
        .inject("GET imageready", json!({"ErrorNumber":1031}));
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Offline));
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Offline));
    c.connect(&mut t, false).unwrap();
    c.connect(&mut t, true).unwrap();
    f.lock()
        .inject("GET imagearray", json!({"ClientTransactionID":1}));
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Stale));
    f.lock().inject("GET imageready", json!({"Value":false}));
    let start = t.ms;
    c.capture(&mut t, 1000, None).unwrap();
    assert_eq!(t.ms - start, 940);
    f.lock().props.insert("imageready".into(), json!(false));
    f.lock()
        .inject("PUT abortexposure", json!({"ErrorNumber":1024}));
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Timeout));
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Offline));
}
#[test]
fn invalid_responses() {
    let (f, mut c, mut t) = camera(6, 4);
    for (op, fault, error) in [
        ("GET connected", json!({"status":503}), Error::Http(503)),
        ("GET connected", json!({"status":302}), Error::Invalid),
        ("GET connected", json!({"Value":1}), Error::Invalid),
        ("GET connected", json!({"raw":"broken"}), Error::Invalid),
        ("GET connected", json!({"ErrorNumber":null}), Error::Invalid),
        ("GET cameraxsize", json!({"Value":-1}), Error::Invalid),
        ("GET cameraysize", json!({"Value":0}), Error::Geometry),
    ] {
        f.lock().inject(op, fault);
        assert_eq!(c.connect(&mut t, true), Err(error));
    }
    drop(f);
    assert_eq!(c.connect(&mut t, true), Err(Error::Transport));
}
#[test]
fn observe_connection() {
    let f = Fake::new("camera", 6, 4);
    let mut c = AlpacaCamera::new(f.addr, 2, 17);
    let mut t = Time::default();
    f.lock().inject("PUT connected", json!({}));
    assert_eq!(c.connect(&mut t, true), Err(Error::Timeout));
    assert_eq!(t.ms, 10000);
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Offline));
}
#[test]
fn delayed_completion_while_exposing() {
    for reconnect in [false, true] {
        let (f, mut c, mut t) = camera(1, 1);
        f.lock().scene[0][0] = 99;
        t.cancel = Some(1);
        assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Cancelled));
        if reconnect {
            c.connect(&mut t, false).unwrap();
            c.connect(&mut t, true).unwrap();
        }
        t.cancel = None;
        f.lock().scene[0][0] = 42;
        f.lock().inject("GET imageready", json!({"Value":true}));
        f.lock().inject("GET imagearray", json!({"Value":[[99]]}));
        assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Stale));
        assert!(!f.lock().calls.contains(&"GET imagearray".into()));
        f.lock().faults.clear();
        assert_eq!(c.capture(&mut t, 1000, None).unwrap().pixels(), [42]);
    }
}
#[test]
fn truncated_body() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut c = AlpacaCamera::new(listener.local_addr().unwrap(), 2, 17);
    let writer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        for line in BufReader::new(&stream).lines() {
            if line.unwrap().is_empty() {
                break;
            }
        }
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\n{")
            .unwrap();
    });
    assert_eq!(c.connect(&mut Time::default(), true), Err(Error::Transport));
    writer.join().unwrap();
}
fn mount() -> (Fake, AlpacaMount, Time) {
    let f = Fake::new("telescope", 1, 1);
    let mut m = AlpacaMount::new(f.addr, 2, 17);
    let mut t = Time::default();
    m.connect(&mut t, true).unwrap();
    (f, m, t)
}
#[test]
fn pulse_order() {
    let (f, mut m, mut t) = mount();
    for (d, code) in [
        (Direction::West, 3),
        (Direction::South, 1),
        (Direction::East, 2),
        (Direction::North, 0),
    ] {
        f.lock()
            .inject("GET ispulseguiding", json!({"Value":false}));
        f.lock().inject("GET ispulseguiding", json!({"Value":true}));
        let start = t.ms;
        assert_eq!(m.pulse(&mut t, d, 100), Reply::Observed);
        assert_eq!(t.ms - start, 130);
        assert!(f.lock().calls.contains(&format!("pulse {code} 100")));
    }
    m.connect(&mut t, false).unwrap();
    assert_eq!(m.pulse(&mut t, Direction::South, 120), Reply::Refused);
}
#[test]
fn refuse_before_moving() {
    let (f, mut m, mut t) = mount();
    for (key, value) in [
        ("GET canpulseguide", false),
        ("GET slewing", true),
        ("GET ispulseguiding", true),
    ] {
        f.lock().inject(key, json!({"Value":value}));
        assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Refused);
    }
    assert_eq!(m.pulse(&mut t, Direction::West, 0), Reply::Refused);
    t.cancel = Some(0);
    assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Refused);
    assert!(!f.lock().calls.contains(&"PUT pulseguide".into()));
}
#[test]
fn uncertain_delivery() {
    for fault in [
        json!({"ClientTransactionID":1}),
        json!({"status":503}),
        json!({"ErrorNumber":1280}),
    ] {
        let (f, mut m, mut t) = mount();
        f.lock().inject("PUT pulseguide", fault);
        assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Unknown);
        assert_eq!(
            f.lock()
                .calls
                .iter()
                .filter(|op| *op == "PUT pulseguide")
                .count(),
            1
        );
    }
    let (f, mut m, mut t) = mount();
    t.cancel = Some(100);
    assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Unknown);
    assert_eq!(f.lock().calls.last().unwrap(), "pulse 3 100");
    t.cancel = None;
    f.lock()
        .inject("GET ispulseguiding", json!({"Value":false}));
    f.lock().props.insert("ispulseguiding".into(), json!(true));
    let start = t.ms;
    assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Unknown);
    assert_eq!(t.ms - start, 2110);
}
#[test]
fn mechanical_rotation() {
    let f = Fake::new("rotator", 1, 1);
    let mut r = AlpacaRotator::new(f.addr, 2, 17);
    let mut t = Time::default();
    assert_eq!(r.rotation(false), Rotation::Absent);
    assert!(f.lock().calls.is_empty());
    for _ in 0..2 {
        f.lock().inject("GET connected", json!({"Value":false}));
    }
    r.connect(&mut t, true).unwrap();
    assert_eq!(t.ms, 100);
    for angle in [359., 359., 1.] {
        f.lock()
            .props
            .insert("mechanicalposition".into(), json!(angle));
        assert_eq!(
            r.rotation(true),
            Rotation::Mechanical {
                deg: angle,
                driver_reverse: true,
                profile_reverse: true
            }
        );
        f.lock().props.insert("position".into(), json!(134.));
    }
    assert!(!f.lock().calls.contains(&"GET position".into()));
    for fault in [
        json!({"ErrorNumber":1024}),
        json!({"status":400}),
        json!({"status":404}),
    ] {
        f.lock().inject("GET mechanicalposition", fault);
        assert_eq!(r.rotation(false), Rotation::SkyOnly(134.));
    }
    for v in [1, 2, 3] {
        f.lock()
            .inject("GET mechanicalposition", json!({"ErrorNumber":-1}));
        f.lock().inject("GET interfaceversion", json!({"Value":v}));
        assert_eq!(
            r.rotation(false),
            if v == 3 {
                Rotation::ReadFailed
            } else {
                Rotation::SkyOnly(134.)
            }
        );
    }
    for fault in [json!({"ErrorNumber":1280}), json!({"Value":400.})] {
        f.lock().inject("GET mechanicalposition", fault);
        assert_eq!(r.rotation(false), Rotation::ReadFailed);
    }
    f.lock().inject("GET reverse", json!({"ErrorNumber":1024}));
    assert_eq!(
        r.rotation(false),
        Rotation::Mechanical {
            deg: 1.,
            driver_reverse: false,
            profile_reverse: false
        }
    );
    f.lock().inject("GET reverse", json!({"ErrorNumber":1280}));
    assert_eq!(r.rotation(false), Rotation::ReadFailed);
}
#[test]
fn delayed_ack_and_stop_during_poll() {
    struct Delay {
        put: u64,
        read: u64,
        stop: bool,
        waited: u64,
        reads: std::cell::Cell<u8>,
    }
    impl Clock for Delay {
        fn now(&self) -> u64 {
            let i = self.reads.get();
            self.reads.set(i + 1);
            match i {
                0 => 0,
                1 => self.put,
                _ => self.read + self.put + self.waited,
            }
        }
        fn wait(&mut self, ms: u64) -> bool {
            self.waited += ms;
            !(self.stop && self.reads.get() >= 3)
        }
    }
    for (put, read, stop, reply, waited) in [
        (15000, 0, false, Reply::Unknown, 0),
        (300, 0, false, Reply::Observed, 0),
        (10, 1990, false, Reply::Observed, 100),
        (10, 1991, false, Reply::Unknown, 100),
        (10, 0, true, Reply::Unknown, 100),
    ] {
        let (_f, mut m, _) = mount();
        let mut clock = Delay {
            put,
            read,
            stop,
            waited: 0,
            reads: 0.into(),
        };
        assert_eq!(m.pulse(&mut clock, Direction::West, 100), reply);
        assert_eq!(clock.waited, waited);
    }
    let (f, mut m, mut t) = mount();
    for fault in [
        json!({"ErrorNumber":1280}),
        json!({"ErrorNumber":1024}),
        json!({"Value":true}),
    ] {
        f.lock()
            .inject("GET ispulseguiding", json!({"Value":false}));
        f.lock().inject("GET ispulseguiding", fault);
        t.cancel = Some(t.ms + 120);
        assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Unknown);
    }
}

use guider_session::{
    Config, Fault, Input, Output, Session,
    equipment::{Recovery, Worker},
};
fn run(
    s: &mut Session,
    w: &mut Worker,
    t: &mut Time,
    c: &mut AlpacaCamera,
    m: &mut AlpacaMount,
    events: &[Output],
) -> (Vec<Output>, Recovery) {
    let mut done = None;
    for e in events {
        if let Some(input) = w.execute(t, c, m, e) {
            assert!(done.is_none());
            done = Some(input);
        }
    }
    let (input, recovery) = done.unwrap();
    (s.step(t.ms, input), recovery)
}
const TRACK: Region = Region {
    x: 14,
    y: 14,
    width: 5,
    height: 5,
};
#[test]
fn reacquire_outside_crop() {
    let (f, mut c, mut t) = camera(33, 33);
    let (_scope, mut m, _) = mount();
    let mut s = Session::new(Config::reference());
    let mut w = Worker::new(Some(TRACK));
    f.lock().scene[16][16] = 2500;
    let start = s.step(0, Input::Guide);
    let (guide, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &start);
    assert!(guide.contains(&Output::GuidingStarted));
    assert_eq!(f.lock().props["numx"], 33);
    f.lock().scene[16][16] = 0;
    f.lock().scene[19][16] = 2500;
    let (lost, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &guide);
    assert!(lost.contains(&Output::StarLost));
    assert_eq!(f.lock().props["numx"], 5);
    let (recovered, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &lost);
    assert_eq!(f.lock().props["numx"], 33);
    assert!(recovered.contains(&Output::Recovered));
    assert_eq!(
        recovered.last(),
        Some(&Output::Pulse(4, Direction::West, 300))
    );
    let (again, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &recovered);
    let (tracked, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &again);
    assert!(!tracked.contains(&Output::StarLost));
    assert_eq!(f.lock().props["numx"], 33);
}
#[test]
fn suppress_second_axis() {
    for status in [
        json!({"Value":false}),
        json!({"ErrorNumber":1280}),
        json!({"ErrorNumber":1024}),
    ] {
        let (f, mut c, mut t) = camera(33, 33);
        let (scope, mut m, _) = mount();
        let mut s = Session::new(Config::reference());
        let mut w = Worker::new(None);
        f.lock().scene[16][16] = 2500;
        let start = s.step(0, Input::Guide);
        let (guide, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &start);
        f.lock().scene[16][16] = 0;
        f.lock().scene[17][17] = 2500;
        let (ra, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &guide);
        assert_eq!(ra.last(), Some(&Output::Pulse(3, Direction::West, 250)));
        scope
            .lock()
            .inject("GET ispulseguiding", json!({"Value":false}));
        scope.lock().inject("GET ispulseguiding", status.clone());
        let (next, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &ra);
        assert!(
            w.execute(&mut t, &mut c, &mut m, ra.last().unwrap())
                .is_none()
        );
        assert_eq!(
            scope
                .lock()
                .calls
                .iter()
                .filter(|k| *k == "PUT pulseguide")
                .count(),
            1
        );
        if status["Value"] == false {
            assert_eq!(next, [Output::Pulse(4, Direction::South, 200)]);
            let (done, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &next);
            assert!(done.contains(&Output::StepDone(Reply::Observed)));
        } else {
            assert_eq!(
                next,
                [Output::StepDone(Reply::Unknown), Output::Capture(4, 1000)]
            );
            assert!(s.step(t.ms, Input::Move(3, Reply::Observed)).is_empty());
        }
    }
}
#[test]
fn reconnect_requires_pixels() {
    let (f, mut c, mut t) = camera(6, 4);
    let (_scope, mut m, _) = mount();
    let mut w = Worker::new(None);
    let mut capture = |id| {
        w.execute(&mut t, &mut c, &mut m, &Output::Capture(id, 1000))
            .unwrap()
    };
    f.lock()
        .inject("GET imageready", json!({"ErrorNumber":1031}));
    f.lock().calls.clear();
    assert!(matches!(
        capture(1),
        (
            Input::FailedCapture(1, Fault::Reconnected),
            Recovery::Pending
        )
    ));
    assert_eq!(
        f.lock()
            .calls
            .iter()
            .filter(|k| *k == "PUT connected")
            .count(),
        2
    );
    f.lock()
        .inject("GET imageready", json!({"ErrorNumber":1280}));
    assert!(matches!(
        capture(2),
        (
            Input::FailedCapture(2, Fault::Transient),
            Recovery::Failed(Error::Driver(1280))
        )
    ));
    assert!(matches!(
        capture(3),
        (Input::Image(3, _), Recovery::Verified)
    ));
    assert!(matches!(capture(4), (Input::Image(4, _), Recovery::None)));
    for id in 5..=7 {
        f.lock()
            .inject("GET imageready", json!({"ErrorNumber":1280}));
        let (_, event) = capture(id);
        assert_eq!(
            event,
            if id == 7 {
                Recovery::Pending
            } else {
                Recovery::None
            }
        );
    }
    f.lock()
        .inject("GET imageready", json!({"ErrorNumber":1031}));
    f.lock().inject("GET connected", json!({"status":503}));
    assert!(matches!(
        capture(8),
        (
            Input::FailedCapture(8, Fault::Fatal),
            Recovery::Failed(Error::Http(503))
        )
    ));
}
#[test]
fn invalid_region_stops_without_retry() {
    let (f, mut c, mut t) = camera(6, 4);
    let (_scope, mut m, _) = mount();
    let mut w = Worker::new(None);
    f.lock().inject("GET numx", json!({"Value":1}));
    let request = Output::Capture(1, 1000);
    assert!(matches!(
        w.execute(&mut t, &mut c, &mut m, &request),
        Some((Input::FailedCapture(1, Fault::Fatal), Recovery::None))
    ));
    assert!(w.execute(&mut t, &mut c, &mut m, &request).is_none());
    assert!(!f.lock().calls.contains(&"PUT startexposure".to_string()));
}
#[test]
fn standalone_camera_after_mount_failure() {
    let (f, mut c, mut t) = camera(6, 4);
    let scope = Fake::new("telescope", 1, 1);
    let mut m = AlpacaMount::new(scope.addr, 2, 17);
    let mut s = Session::new(Config::reference());
    let mut w = Worker::new(None);
    for (fault, report, terminal) in [
        (Some(1031), Recovery::Pending, Output::CameraFailed),
        (
            Some(1280),
            Recovery::Failed(Error::Driver(1280)),
            Output::CameraFailed,
        ),
        (None, Recovery::Verified, Output::SingleFrameComplete),
        (None, Recovery::None, Output::SingleFrameComplete),
    ] {
        if let Some(code) = fault {
            f.lock()
                .inject("GET imageready", json!({"ErrorNumber":code}));
        }
        let request = s.step(t.ms, Input::Single);
        let (events, event) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &request);
        assert_eq!(event, report);
        assert_eq!(events, [terminal, Output::LoopStopped]);
        scope
            .lock()
            .inject("PUT connected", json!({"ErrorNumber":1031}));
        assert_eq!(m.connect(&mut t, true), Err(Error::Offline));
    }
}
#[test]
fn retry_budget_restarts_after_first_verified_frame() {
    let (f, mut c, mut t) = camera(33, 33);
    let (_scope, mut m, _) = mount();
    let mut s = Session::new(Config::reference());
    let mut w = Worker::new(None);
    f.lock().scene[16][16] = 2500;
    let mut requests = s.step(0, Input::Guide);
    for expected in [
        Recovery::None,
        Recovery::None,
        Recovery::None,
        Recovery::Pending,
        Recovery::Verified,
        Recovery::None,
    ] {
        let id = match requests.last() {
            Some(Output::Capture(id, 1000)) => *id,
            other => panic!("missing exposure {other:?}"),
        };
        if matches!(id, 2..=4 | 6) {
            f.lock()
                .inject("GET imageready", json!({"ErrorNumber":1280}));
        }
        let (events, event) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &requests);
        assert_eq!(event, expected, "capture {id}");
        assert!(
            events.contains(&Output::Capture(id + 1, 1000)),
            "capture {id} produced {events:?}"
        );
        requests = events;
    }
}
#[test]
fn missing_start_acknowledgement_aborts_once() {
    let (f, mut c, mut t) = camera(6, 4);
    f.lock()
        .inject("PUT startexposure", json!({"ClientTransactionID":1}));
    assert_eq!(c.capture(&mut t, 1000, None), Err(Error::Stale));
    let state = f.lock();
    assert!(
        state
            .calls
            .ends_with(&["PUT startexposure".into(), "PUT abortexposure".into()])
    );
    assert_eq!(
        state
            .calls
            .iter()
            .filter(|op| *op == "PUT startexposure")
            .count(),
        1
    );
    assert_eq!(t.ms, 0);
}

#[test]
fn stop_between_mount_requests() {
    struct StopAfter<'a>(&'a Fake, usize);
    impl Clock for StopAfter<'_> {
        fn now(&self) -> u64 {
            0
        }
        fn wait(&mut self, _: u64) -> bool {
            self.0.lock().calls.len() < self.1
        }
    }
    let checks = ["GET canpulseguide", "GET slewing", "GET ispulseguiding"];
    for completed in 0..=checks.len() {
        let (scope, mut m, _) = mount();
        scope.lock().calls.clear();
        let mut clock = StopAfter(&scope, completed);
        assert_eq!(m.pulse(&mut clock, Direction::West, 250), Reply::Refused);
        assert_eq!(
            scope.lock().calls,
            checks[..completed],
            "stop after {completed} reads"
        );
    }
}

#[test]
fn supervised_stop_and_restart() {
    for (sent, reply) in [(false, Reply::Refused), (true, Reply::Unknown)] {
        let (f, mut c, mut t) = camera(33, 33);
        let (scope, mut m, _) = mount();
        let mut s = Session::new(Config::reference());
        let mut w = Worker::new(Some(TRACK));
        f.lock().scene[16][16] = 2500;
        let start = s.step(t.ms, Input::Guide);
        let (guide, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &start);
        f.lock().scene[16][16] = 0;
        f.lock().scene[17][17] = 2500;
        let (ra, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &guide);
        let request = ra.last().unwrap();
        assert_eq!(*request, Output::Pulse(3, Direction::West, 250));
        scope.lock().calls.clear();
        // Stop either before the worker starts or during the post-PUT wait.
        // Hold its completion until the session processes the operator command.
        let stop = t.ms + if sent { 100 } else { 0 };
        t.cancel = Some(stop);
        let (done, _) = w.execute(&mut t, &mut c, &mut m, request).unwrap();
        assert!(matches!(done, Input::Move(3, result) if result == reply));
        let stopping = s.step(stop, Input::Stop);
        assert!(stopping.contains(&Output::Cancel(3)));
        assert!(stopping.contains(&Output::LoopStopped));
        for event in stopping {
            assert!(w.execute(&mut t, &mut c, &mut m, &event).is_none());
        }
        assert_eq!(s.step(stop, Input::Guide), [Output::Rejected]);
        assert_eq!(
            s.step(t.ms, done),
            [Output::StepDone(reply), Output::GuidingStopped]
        );
        assert!(s.step(t.ms, Input::Move(3, Reply::Observed)).is_empty());
        t.cancel = None;
        assert!(w.execute(&mut t, &mut c, &mut m, request).is_none());
        let restart = s.step(t.ms, Input::Guide);
        assert_eq!(restart, [Output::Capture(4, 1000)]);
        let (fresh, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &restart);
        assert_eq!(f.lock().props["numx"], 33);
        assert!(fresh.contains(&Output::GuidingStarted));
        let log = &scope.lock().calls;
        if sent {
            assert_eq!(
                log,
                &[
                    "GET canpulseguide",
                    "GET slewing",
                    "GET ispulseguiding",
                    "PUT pulseguide",
                    "pulse 3 250"
                ]
            );
        } else {
            assert!(log.is_empty());
        }
    }
}

#[test]
fn supervised_dither_recovery() {
    use guider_session::Vec2;
    let (f, mut c, mut t) = camera(33, 33);
    let (scope, mut m, _) = mount();
    let mut cfg = Config::reference();
    cfg.settle.hold_ms = 900;
    cfg.settle.timeout_ms = 6000;
    let mut s = Session::new(cfg);
    let mut w = Worker::new(Some(TRACK));
    f.lock().scene[16][16] = 2500;
    scope.lock().calls.clear();
    let mut events = s.step(t.ms, Input::Guide);
    for expected in [
        Output::GuidingStarted,
        Output::Settling(true, 0),
        Output::SettleDone(true, 2, 0),
    ] {
        (events, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &events);
        assert!(events.contains(&expected), "{events:?}");
    }
    let shift = Vec2(-1., 0.);
    let dither = s.step(t.ms, Input::Dither(shift, 1.));
    assert_eq!(dither, [Output::Dithered(shift), Output::SettleBegin]);
    let pending = events.pop().unwrap();
    events.extend(dither);
    events.push(pending);
    let (correction, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &events);
    assert!(correction.contains(&Output::Settling(true, 0)));
    assert_eq!(
        correction.last(),
        Some(&Output::Pulse(5, Direction::West, 250))
    );
    let (next, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &correction);
    assert_eq!(
        next,
        [Output::StepDone(Reply::Observed), Output::Capture(6, 1000)]
    );
    f.lock().scene[16][16] = 0;
    let (lost, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &next);
    assert_eq!(f.lock().props["numx"], 5);
    assert_eq!(
        lost,
        [
            Output::StarLost,
            Output::Settling(false, 0),
            Output::Capture(7, 1000)
        ]
    );
    f.lock().scene[15][16] = 2500;
    let (found, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &lost);
    assert_eq!(f.lock().props["numx"], 33);
    assert!(found.starts_with(&[Output::Recovered, Output::Settling(true, 0)]));
    let (settled, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &found);
    assert_eq!(settled.first(), Some(&Output::SettleDone(true, 4, 1)));
    assert_eq!(settled.last(), Some(&Output::Capture(9, 1000)));
    assert_eq!(s.step(t.ms, Input::Stop), [Output::Cancel(9)]);
    let camera_calls = f.lock().calls.len();
    t.cancel = Some(t.ms);
    let (stopped, _) = run(&mut s, &mut w, &mut t, &mut c, &mut m, &settled);
    assert_eq!(stopped, [Output::LoopStopped, Output::GuidingStopped]);
    assert_eq!(f.lock().calls.len(), camera_calls);
    assert_eq!(
        scope.lock().calls,
        [
            "GET canpulseguide",
            "GET slewing",
            "GET ispulseguiding",
            "PUT pulseguide",
            "pulse 3 250",
            "GET ispulseguiding"
        ]
    );
}

#[test]
fn simulator_identity() {
    use tiny_http::{Response, Server};
    for invalid in [
        json!({}),
        json!({"ErrorNumber":1,"Value":[{}]}),
        json!({"ErrorNumber":0,"Value":[{"Vendor":"other"}]}),
    ] {
        let server = Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        let serve = std::thread::spawn(move || {
            let request = server.recv().unwrap();
            assert_eq!(request.url(), "/management/v1/configureddevices");
            request
                .respond(Response::from_string(invalid.to_string()))
                .unwrap();
        });
        assert_eq!(verify_simulator(port, "Camera"), Err(Error::Invalid));
        serve.join().unwrap();
    }
}
