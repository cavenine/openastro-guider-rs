use crate::{cancel, config, correction, events, guiding, image, with_request};
use guider_session::{CaptureArea::*, Direction::*, Event::*, Input::*, Request::*, *};

#[test]
fn walk_on_measured_frames() {
    let mut s = Session::new(config());
    let cfg = Calibration {
        fast: false,
        step_ms: 500,
        distance_px: 8.,
        ..Default::default()
    };
    assert_eq!(
        s.step(0, Recalibrate(Calibration { step_ms: 0, ..cfg })),
        events([Rejected])
    );
    assert_eq!(
        s.step(1, Recalibrate(cfg)),
        with_request([CalibrationStarted], Capture(1, 1000, Full))
    );
    let (mut x, mut y) = (16, 16);
    let mut id = 1;
    for i in 1..40 {
        let t = i * 2000;
        let out = s.step(t, image(id, x, y));
        id += 1;
        if let [Calibrated(a), GuidingStarted, SettleBegin] = out.events.as_slice() {
            assert!(matches!(out.request, Some(Capture(..))));
            assert!(
                (a.px_per_ms().0 - 0.004).abs() < 1e-12 && (a.px_per_ms().1 - 0.004).abs() < 1e-12
            );
            return;
        }
        assert!(out.events.is_empty());
        let Some(Pulse(token, dir, ms)) = out.request else {
            panic!("{i} {out:?}")
        };
        assert_eq!(token, id);
        let distance = ms as usize / 250;
        match dir {
            West => x -= distance,
            East => x += distance,
            North => y += distance,
            South => y -= distance,
        }
        assert_eq!(
            s.step(t + ms as u64, Move(id, Reply::Observed)),
            with_request([], Capture(id + 1, 1000, Full))
        );
        id += 1;
        if i == 1 {
            assert_eq!(
                s.step(t + 1500, FailedCapture(id, Fault::Transient)),
                with_request([], Capture(id + 1, 1000, Full))
            );
            id += 1;
        }
    }
    panic!("walk did not complete");
}

#[test]
fn failed_walk_never_guides() {
    let mut s = Session::new(config());
    s.step(0, Recalibrate(Calibration::default()));
    s.step(1000, image(1, 16, 16));
    for i in 1..=10 {
        s.step(2000 * i, Move(2 * i, Reply::Refused));
        let out = s.step(2000 * i + 1000, image(2 * i + 1, 16, 16));
        assert_eq!(out.events.contains(&CalibrationFailed), i == 10);
        assert!(!out.events.contains(&GuidingStarted));
    }
}

#[test]
fn pauses_cancel_deferred_axes_and_hold_calibration() {
    let mut s = guiding();
    s.step(2000, image(2, 17, 17));
    s.step(2010, PauseAt(Pause::Full));
    s.step(2020, PauseAt(Pause::Running));
    assert_eq!(
        s.step(2300, Move(3, Reply::Observed)),
        with_request(
            [
                correction(Vec2(1., 1.), (250, 0)),
                StepDone(Reply::Observed)
            ],
            Capture(4, 1000, Tracking)
        )
    );
    let mut s = Session::new(config());
    s.step(0, Recalibrate(Calibration::default()));
    s.step(1, PauseAt(Pause::Corrections));
    assert_eq!(
        s.step(1000, image(1, 16, 16)),
        with_request([], Capture(2, 1000, Full))
    );
    assert_eq!(
        s.step(1050, Stop),
        cancel([CalibrationFailed, SettleDone(false, 0, 0)], 2)
    );
    assert_eq!(
        s.step(1100, PauseAt(Pause::Full)),
        events([Paused(Pause::Full)])
    );
    assert_eq!(s.step(1150, image(2, 16, 16)), events([LoopStopped]));
}

#[test]
fn late_blank_during_walk_and_large_gap() {
    let mut cfg = config();
    cfg.settle.timeout_ms = 30000;
    let mut s = Session::new(cfg);
    s.step(0, Recalibrate(Calibration::default()));
    s.step(1000, image(1, 16, 16));
    s.step(2000, Move(2, Reply::Observed));
    for id in 3..=13 {
        assert_eq!(
            s.step(30000 + id * 1000, image(id, 0, 0)),
            with_request([StarLost], Capture(id + 1, 1000, Full))
        );
    }
    assert_eq!(
        s.step(44000, image(14, 14, 16)),
        with_request([Recovered], Capture(15, 1000, Full))
    );
    assert_eq!(
        s.step(45000, image(15, 14, 16)),
        with_request([], Pulse(16, East, 750))
    );
}

#[test]
fn cancelled_calibration_drains_pulse_before_restart() {
    let mut s = Session::new(config());
    s.step(0, Recalibrate(Calibration::default()));
    assert!(matches!(
        s.step(1000, image(1, 16, 16)).request,
        Some(Pulse(2, West, _))
    ));
    assert_eq!(
        s.step(1100, Stop),
        cancel([CalibrationFailed, SettleDone(false, 0, 0), LoopStopped], 2)
    );
    assert_eq!(s.step(1101, Single).events, [Rejected]);
    assert_eq!(s.step(1500, Move(2, Reply::Observed)), Step::default());
    assert_eq!(s.step(1501, Single).request, Some(Capture(3, 1000, Full)));
}
