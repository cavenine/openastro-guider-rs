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
