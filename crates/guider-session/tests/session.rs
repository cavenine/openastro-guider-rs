#[path = "session/calibration.rs"]
mod calibration;
#[path = "session/guiding.rs"]
mod guiding;
#[path = "session/interruption.rs"]
mod interruption;
#[path = "session/recovery.rs"]
mod recovery;

use guider_session::{CaptureArea::*, Event::*, Input::*, Request::*, *};
fn config() -> Config {
    Config {
        settle: Settle {
            radius: 1.5,
            hold_ms: 0,
            timeout_ms: 3000,
        },
        ..Config::reference()
    }
}

fn image(id: u64, x: usize, y: usize) -> Input {
    let (w, h) = Config::REFERENCE_SIZE;
    let mut v = vec![0; w * h];
    if x != 0 {
        v[y * w + x] = 2500;
    }
    Image(id, Frame::new(w, h, v, 65535).unwrap())
}

fn correction(offset: Vec2, issued: (i32, i32)) -> Event {
    Correction(
        config().axes.to_mount(offset),
        Plan {
            requested: issued,
            limited: issued,
        },
    )
}

fn calibrating(cfg: Config) -> Session {
    let mut session = Session::new(cfg);
    assert_eq!(
        session.step(0, Recalibrate(Calibration::default())),
        with_request([CalibrationStarted], Capture(1, cfg.exposure_ms, Full))
    );
    session
}

fn guiding() -> Session {
    guiding_with(config())
}

fn guiding_with(cfg: Config) -> Session {
    let mut s = Session::new(cfg);
    assert_eq!(
        s.step(0, Guide),
        with_request([], Capture(1, cfg.exposure_ms, Full))
    );
    assert_eq!(
        s.step(1000, image(1, 16, 16)),
        with_request(
            [GuidingStarted, SettleBegin],
            Capture(2, cfg.exposure_ms, Tracking)
        )
    );
    s
}

fn events(items: impl Into<Vec<Event>>) -> Step {
    Step {
        events: items.into(),
        ..Step::default()
    }
}

fn with_request(items: impl Into<Vec<Event>>, request: Request) -> Step {
    Step {
        request: Some(request),
        ..events(items)
    }
}

fn cancel(items: impl Into<Vec<Event>>, id: u64) -> Step {
    Step {
        cancel: Some(id),
        ..events(items)
    }
}
