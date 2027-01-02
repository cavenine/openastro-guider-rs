use crate::{camera, mount, support::*};
use guider_alpaca::*;
use guider_equipment::*;
use guider_session::{
    CaptureArea, Config, Event, Fault, Input, Request, Session, Step,
    equipment::{Recovery, Worker},
};
use serde_json::json;
const TRACK: Region = Region {
    x: 14,
    y: 14,
    width: 5,
    height: 5,
};

struct Bench {
    camera_server: Fake,
    scope: Fake,
    camera: AlpacaCamera,
    mount: AlpacaMount,
    worker: Worker,
    session: Session,
    clock: Time,
    last: Step,
}
impl Bench {
    fn new(config: Config) -> Self {
        let (w, h) = Config::REFERENCE_SIZE;
        let (camera_server, camera, clock) = camera(w, h);
        let (scope, mount, _) = mount();
        scope.lock().calls.clear();
        camera_server.lock().scene[16][16] = 2500;
        let mut session = Session::new(config);
        let last = session.step(clock.ms, Input::Guide);
        Self {
            camera_server,
            scope,
            camera,
            mount,
            worker: Worker::new(Some(TRACK)),
            session,
            clock,
            last,
        }
    }

    fn execute(&mut self) -> Input {
        self.worker
            .execute(
                &mut self.clock,
                &mut self.camera,
                &mut self.mount,
                self.last.request.unwrap(),
            )
            .unwrap()
            .0
    }

    fn advance(&mut self) -> &Step {
        let input = self.execute();
        self.last = self.session.step(self.clock.ms, input);
        &self.last
    }

    fn two_axis() -> Self {
        let mut bench = Self::new(Config::reference());
        assert!(bench.advance().events.contains(&Event::GuidingStarted));
        bench.camera_server.lock().scene[16][16] = 0;
        bench.camera_server.lock().scene[17][17] = 2500;
        assert_eq!(
            bench.advance().request,
            Some(Request::Pulse(3, Direction::West, 250))
        );
        bench
    }
}
#[test]
fn reacquire_outside_crop() {
    let mut b = Bench::new(Config::reference());
    assert!(b.advance().events.contains(&Event::GuidingStarted));
    assert_eq!(b.camera_server.lock().props["numx"], 33);
    b.camera_server.lock().scene[16][16] = 0;
    b.camera_server.lock().scene[19][16] = 2500;
    assert!(b.advance().events.contains(&Event::StarLost));
    assert_eq!(b.camera_server.lock().props["numx"], 5);
    let recovered = b.advance();
    assert!(recovered.events.contains(&Event::Recovered));
    assert_eq!(
        recovered.request,
        Some(Request::Pulse(4, Direction::West, 300))
    );
    assert_eq!(b.camera_server.lock().props["numx"], 33);
    b.advance();
    assert!(!b.advance().events.contains(&Event::StarLost));
    assert_eq!(b.camera_server.lock().props["numx"], 33);
}
#[test]
fn suppress_second_axis() {
    for status in [
        json!({"Value":false}),
        json!({"ErrorNumber":1280}),
        json!({"ErrorNumber":1024}),
    ] {
        let mut b = Bench::two_axis();
        b.scope
            .lock()
            .inject("GET ispulseguiding", json!({"Value":false}));
        b.scope.lock().inject("GET ispulseguiding", status.clone());
        b.advance();
        assert_eq!(
            b.scope
                .lock()
                .calls
                .iter()
                .filter(|k| *k == "PUT pulseguide")
                .count(),
            1
        );
        if status["Value"] == false {
            assert_eq!(
                b.last.request,
                Some(Request::Pulse(4, Direction::South, 200))
            );
            assert!(
                b.advance()
                    .events
                    .contains(&Event::StepDone(Reply::Observed))
            );
        } else {
            assert_eq!(b.last.events, [Event::StepDone(Reply::Unknown)]);
            assert_eq!(
                b.last.request,
                Some(Request::Capture(4, 1000, CaptureArea::Tracking))
            );
        }
    }
}
#[test]
fn offline_reconnect_writes_connected_and_propagates_http_failure() {
    let mut b = Bench::new(Config::reference());
    b.camera_server.lock().calls.clear();
    b.camera_server
        .lock()
        .inject("GET imageready", json!({"ErrorNumber":1031}));
    assert!(matches!(
        b.execute(),
        Input::FailedCapture(1, Fault::Reconnected)
    ));
    assert_eq!(
        b.camera_server
            .lock()
            .calls
            .iter()
            .filter(|k| *k == "PUT connected")
            .count(),
        2
    );
    b.camera_server
        .lock()
        .inject("GET imageready", json!({"ErrorNumber":1031}));
    b.camera_server
        .lock()
        .inject("GET connected", json!({"status":503}));
    let reply = b
        .worker
        .execute(
            &mut b.clock,
            &mut b.camera,
            &mut b.mount,
            Request::Capture(2, 1000, CaptureArea::Full),
        )
        .unwrap();
    assert!(matches!(
        reply,
        (
            Input::FailedCapture(2, Fault::Fatal),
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
    let request = Request::Capture(1, 1000, CaptureArea::Full);
    assert!(matches!(
        w.execute(&mut t, &mut c, &mut m, request),
        Ok((Input::FailedCapture(1, Fault::Fatal), Recovery::None))
    ));
    assert!(!f.lock().calls.contains(&"PUT startexposure".to_string()));
}
#[test]
fn standalone_camera_after_mount_failure() {
    let (f, mut c, mut t) = camera(6, 4);
    let scope = Fake::new("telescope", 1, 1);
    let mut m = AlpacaMount::new(scope.addr, 2, 17);
    let mut s = Session::new(Config::reference());
    let mut w = Worker::new(None);
    for code in [Some(1031), Some(1280), None] {
        if let Some(code) = code {
            f.lock()
                .inject("GET imageready", json!({"ErrorNumber":code}));
        }
        let request = s.step(t.ms, Input::Single).request.unwrap();
        let (input, _) = w.execute(&mut t, &mut c, &mut m, request).unwrap();
        let terminal = if code.is_some() {
            Event::CameraFailed
        } else {
            Event::SingleFrameComplete
        };
        assert_eq!(s.step(t.ms, input).events, [terminal, Event::LoopStopped]);
        scope
            .lock()
            .inject("PUT connected", json!({"ErrorNumber":1031}));
        assert_eq!(m.connect(&mut t, true), Err(Error::Offline));
    }
}
#[test]
fn supervised_stop_and_restart() {
    for (sent, reply) in [(false, Reply::Refused), (true, Reply::Unknown)] {
        let mut b = Bench::two_axis();
        // Stop either before the worker starts or during the post-PUT wait.
        // Hold its completion until the session processes the operator command.
        let stop = b.clock.ms + if sent { 100 } else { 0 };
        b.clock.cancel = Some(stop);
        let done = b.execute();
        assert!(matches!(done, Input::Move(3, result) if result == reply));
        let stopping = b.session.step(stop, Input::Stop);
        assert_eq!(stopping.cancel, Some(3));
        assert!(stopping.events.contains(&Event::LoopStopped));
        assert_eq!(stopping.request, None);
        assert_eq!(b.session.step(stop, Input::Guide).events, [Event::Rejected]);
        assert_eq!(
            b.session.step(b.clock.ms, done).events,
            [Event::StepDone(reply), Event::GuidingStopped]
        );
        assert_eq!(
            b.session.step(b.clock.ms, Input::Move(3, Reply::Observed)),
            Step::default()
        );
        b.clock.cancel = None;
        b.last = b.session.step(b.clock.ms, Input::Guide);
        assert_eq!(
            b.last,
            Step {
                request: Some(Request::Capture(4, 1000, CaptureArea::Full)),
                ..Step::default()
            }
        );
        assert!(b.advance().events.contains(&Event::GuidingStarted));
        assert_eq!(b.camera_server.lock().props["numx"], 33);
        let log = &b.scope.lock().calls;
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
    let mut cfg = Config::reference();
    cfg.settle.hold_ms = 900;
    cfg.settle.timeout_ms = 6000;
    let mut b = Bench::new(cfg);
    for expected in [
        Event::GuidingStarted,
        Event::Settling(true, 0),
        Event::SettleDone(true, 2, 0),
    ] {
        let events = b.advance();
        assert!(events.events.contains(&expected), "{events:?}");
    }
    let shift = Vec2(-1., 0.);
    let dither = b.session.step(b.clock.ms, Input::Dither(shift, 1.));
    assert_eq!(dither.events, [Event::Dithered(shift), Event::SettleBegin]);
    assert!(dither.request.is_none());
    let correction = b.advance();
    assert!(correction.events.contains(&Event::Settling(true, 0)));
    assert_eq!(
        correction.request,
        Some(Request::Pulse(5, Direction::West, 250))
    );
    let next = b.advance();
    assert_eq!(
        *next,
        Step {
            events: vec![
                Event::Correction(
                    Vec2(1., 0.),
                    guider_session::Plan {
                        requested: (250, 0),
                        limited: (250, 0)
                    }
                ),
                Event::StepDone(Reply::Observed)
            ],
            request: Some(Request::Capture(6, 1000, CaptureArea::Tracking)),
            ..Step::default()
        }
    );
    b.camera_server.lock().scene[16][16] = 0;
    let lost = b.advance();
    assert_eq!(
        *lost,
        Step {
            events: vec![Event::StarLost, Event::Settling(false, 0)],
            request: Some(Request::Capture(7, 1000, CaptureArea::Full)),
            ..Step::default()
        }
    );
    assert_eq!(b.camera_server.lock().props["numx"], 5);
    b.camera_server.lock().scene[15][16] = 2500;
    let found = b.advance();
    assert!(
        found
            .events
            .starts_with(&[Event::Recovered, Event::Settling(true, 0)])
    );
    assert_eq!(b.camera_server.lock().props["numx"], 33);
    let settled = b.advance();
    assert_eq!(settled.events.first(), Some(&Event::SettleDone(true, 4, 1)));
    assert_eq!(
        settled.request,
        Some(Request::Capture(9, 1000, CaptureArea::Full))
    );
    assert_eq!(
        b.session.step(b.clock.ms, Input::Stop),
        Step {
            cancel: Some(9),
            ..Step::default()
        }
    );
    let camera_calls = b.camera_server.lock().calls.len();
    b.clock.cancel = Some(b.clock.ms);
    let stopped = b.advance();
    assert_eq!(stopped.events, [Event::LoopStopped, Event::GuidingStopped]);
    assert_eq!(b.camera_server.lock().calls.len(), camera_calls);
    assert_eq!(
        b.scope.lock().calls,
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
