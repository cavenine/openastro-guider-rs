#[path = "device/camera.rs"]
mod camera;
#[path = "device/mount.rs"]
mod mount;
#[path = "device/rotator.rs"]
mod rotator;
mod support;
#[path = "device/worker.rs"]
mod worker;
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
fn mount() -> (Fake, AlpacaMount, Time) {
    let f = Fake::new("telescope", 1, 1);
    let mut m = AlpacaMount::new(f.addr, 2, 17);
    let mut t = Time::default();
    m.connect(&mut t, true).unwrap();
    (f, m, t)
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

#[test]
fn failed_fake_request_keeps_the_original_call_log() {
    let (fake, mut mount, mut time) = mount();
    fake.lock().props.remove("canpulseguide");
    // The fake panics on the unknown property. The diagnostic log must still be readable.
    assert_eq!(mount.pulse(&mut time, Direction::West, 100), Reply::Refused);
    assert_eq!(fake.lock().calls.last().unwrap(), "GET canpulseguide");
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(fake))).is_err());
}
