use crate::{camera, mount, support::*};
use guider_alpaca::*;
use guider_equipment::*;
use guider_session::{
    CaptureArea, Config, Event, Fault, Input, Request, Session, Vec2,
    equipment::{Recovery, Worker},
};
use serde_json::json;

const TRACK: Region = Region {
    x: 14,
    y: 14,
    width: 5,
    height: 5,
};

const WEST_PULSE: [&str; 6] = [
    "GET canpulseguide",
    "GET slewing",
    "GET ispulseguiding",
    "PUT pulseguide",
    "pulse 3 250",
    "GET ispulseguiding",
];

struct Bench {
    camera_server: Fake,
    scope: Fake,
    camera: AlpacaCamera,
    mount: AlpacaMount,
    worker: Worker,
    clock: Time,
}
impl Bench {
    fn new() -> Self {
        let (w, h) = Config::REFERENCE_SIZE;
        let (camera_server, camera, clock) = camera(w, h);
        let (scope, mount, _) = mount();
        scope.lock().calls.clear();
        camera_server.lock().calls.clear();
        Self {
            camera_server,
            scope,
            camera,
            mount,
            worker: Worker::new(Some(TRACK)),
            clock,
        }
    }

    fn send(&mut self, request: Request) -> (Input, Recovery) {
        self.worker
            .execute(&mut self.clock, &mut self.camera, &mut self.mount, request)
            .unwrap()
    }

    fn capture(&mut self, id: u64, area: CaptureArea) -> (Input, Recovery) {
        self.send(Request::Capture(id, 1000, area))
    }
}

#[test]
fn reacquire_outside_crop() {
    let mut b = Bench::new();
    let (w, h) = Config::REFERENCE_SIZE;
    b.camera_server.lock().scene[19][16] = 2500;
    for (id, area, region, value) in [
        (1, CaptureArea::Tracking, [14, 14, 5, 5], 0),
        (2, CaptureArea::Full, [0, 0, w, h], 2500),
    ] {
        let (Input::Image(returned, frame), Recovery::None) = b.capture(id, area) else {
            panic!("expected image {id}")
        };
        assert_eq!(returned, id);
        assert_eq!(frame.pixels()[16 * w + 19], value);
        let state = b.camera_server.lock();
        assert_eq!(
            ["startx", "starty", "numx", "numy"].map(|key| state.props[key].clone()),
            region.map(|n| json!(n))
        );
    }
}

#[test]
fn post_pulse_status_is_observed_only_on_idle() {
    for (status, expected) in [
        (json!({"Value":false}), Reply::Observed),
        (json!({"ErrorNumber":1280}), Reply::Unknown),
        (json!({"ErrorNumber":1024}), Reply::Unknown),
    ] {
        let mut b = Bench::new();
        b.scope
            .lock()
            .inject("GET ispulseguiding", json!({"Value":false}));
        b.scope.lock().inject("GET ispulseguiding", status);
        assert!(matches!(b.send(Request::Pulse(3, Direction::West, 250)),
            (Input::Move(3, result), Recovery::None) if result == expected));
        assert_eq!(b.scope.lock().calls, WEST_PULSE);
    }
}

fn pending_reconnect() -> Bench {
    let mut b = Bench::new();
    b.camera_server
        .lock()
        .inject("GET imageready", json!({"ErrorNumber":1031}));
    assert!(matches!(
        b.capture(1, CaptureArea::Full),
        (
            Input::FailedCapture(1, Fault::Reconnected),
            Recovery::Pending
        )
    ));
    b
}

#[test]
fn offline_reconnect_writes_connected() {
    let b = pending_reconnect();
    assert_eq!(
        b.camera_server
            .lock()
            .calls
            .iter()
            .filter(|k| *k == "PUT connected")
            .count(),
        2
    );
}

#[test]
fn reconnect_propagates_http_failure() {
    for (mut b, id) in [(Bench::new(), 1), (pending_reconnect(), 2)] {
        b.camera_server
            .lock()
            .inject("GET imageready", json!({"ErrorNumber":1031}));
        b.camera_server
            .lock()
            .inject("GET connected", json!({"status":503}));
        assert!(matches!(
            b.capture(id, CaptureArea::Full),
            (Input::FailedCapture(returned, Fault::Fatal), Recovery::Failed(Error::Http(503))) if returned == id
        ));
    }
}

#[test]
fn invalid_region_stops_without_retry() {
    let mut b = Bench::new();
    b.camera_server
        .lock()
        .inject("GET numx", json!({"Value":1}));
    assert!(matches!(
        b.capture(1, CaptureArea::Full),
        (Input::FailedCapture(1, Fault::Fatal), Recovery::None)
    ));
    assert!(
        !b.camera_server
            .lock()
            .calls
            .contains(&"PUT startexposure".to_string())
    );
}

#[test]
fn standalone_camera_after_mount_failure() {
    let mut b = Bench::new();
    b.mount.connect(&mut b.clock, false).unwrap();
    b.scope
        .lock()
        .inject("PUT connected", json!({"ErrorNumber":1031}));
    assert_eq!(b.mount.connect(&mut b.clock, true), Err(Error::Offline));
    b.scope.lock().calls.clear();
    b.camera_server
        .lock()
        .inject("GET imageready", json!({"ErrorNumber":1031}));
    assert!(matches!(
        b.capture(1, CaptureArea::Full),
        (
            Input::FailedCapture(1, Fault::Reconnected),
            Recovery::Pending
        )
    ));
    b.camera_server
        .lock()
        .inject("GET imageready", json!({"ErrorNumber":1280}));
    assert!(matches!(
        b.capture(2, CaptureArea::Full),
        (
            Input::FailedCapture(2, Fault::Transient),
            Recovery::Failed(Error::TransientDriver)
        )
    ));
    assert!(matches!(
        b.capture(3, CaptureArea::Full),
        (Input::Image(3, _), Recovery::Verified)
    ));
    assert!(b.scope.lock().calls.is_empty());
}

#[test]
fn stop_before_and_after_pulse_write() {
    for (stop, expected) in [(0, Reply::Refused), (100, Reply::Unknown)] {
        let mut b = Bench::new();
        b.clock.cancel = Some(stop);
        assert!(matches!(b.send(Request::Pulse(3, Direction::West, 250)),
            (Input::Move(3, result), Recovery::None) if result == expected));
        let calls = &b.scope.lock().calls;
        if stop == 0 {
            assert!(calls.is_empty());
        } else {
            assert_eq!(calls, &WEST_PULSE[..5]);
        }
    }
}

// TRIAL-002 is the closed-loop smoke test. The session suite checks each decision.
#[test]
fn supervised_dither_recovery() {
    let mut b = Bench::new();
    b.camera_server.lock().scene[16][16] = 2500;
    let mut cfg = Config::reference();
    cfg.settle.hold_ms = 900;
    cfg.settle.timeout_ms = 6000;
    let mut session = Session::new(cfg);
    let mut pending = session.step(0, Input::Guide).request;
    let mut advance = |b: &mut Bench, session: &mut Session| {
        let (input, recovery) = b.send(pending.take().unwrap());
        assert_eq!(recovery, Recovery::None);
        let step = session.step(b.clock.ms, input);
        pending = step.request;
        step.events
    };
    // Acquire and settle, then dither and execute one west pulse.
    for _ in 0..3 {
        advance(&mut b, &mut session);
    }
    let shift = Vec2(-1., 0.);
    assert!(
        session
            .step(b.clock.ms, Input::Dither(shift, 1.))
            .events
            .contains(&Event::Dithered(shift))
    );
    advance(&mut b, &mut session);
    advance(&mut b, &mut session);
    assert_eq!(b.scope.lock().calls, WEST_PULSE);

    b.camera_server.lock().scene[16][16] = 0;
    assert!(advance(&mut b, &mut session).contains(&Event::StarLost));
    assert_eq!(b.camera_server.lock().props["numx"], TRACK.width);
    b.camera_server.lock().scene[15][16] = 2500;
    assert!(advance(&mut b, &mut session).contains(&Event::Recovered));
    assert_eq!(
        b.camera_server.lock().props["numx"],
        Config::REFERENCE_SIZE.0
    );
    assert_eq!(
        advance(&mut b, &mut session).first(),
        Some(&Event::SettleDone(true, 4, 1))
    );

    assert_eq!(session.step(b.clock.ms, Input::Stop).cancel, Some(9));
    let camera_calls = b.camera_server.lock().calls.len();
    b.clock.cancel = Some(b.clock.ms);
    assert_eq!(
        advance(&mut b, &mut session),
        [Event::LoopStopped, Event::GuidingStopped]
    );
    assert_eq!(b.camera_server.lock().calls.len(), camera_calls);
    assert_eq!(b.scope.lock().calls, WEST_PULSE);
}
