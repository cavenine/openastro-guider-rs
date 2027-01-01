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
