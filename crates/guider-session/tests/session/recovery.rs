use crate::{cancel, config, events, guiding, guiding_with, image, with_request};
use guider_session::{CaptureArea::*, Event::*, Input::*, Request::*, *};

#[test]
fn settling_drop_preserves_time_but_loss_restarts() {
    for dropped in [true, false] {
        let mut s = guiding_with(Config::reference());
        assert_eq!(s.step(1001, Guide), events([Rejected]));
        assert_eq!(s.step(2000, image(2, 16, 16)).events[0], Settling(true, 0));
        let input = if dropped {
            FailedCapture(3, Fault::Transient)
        } else {
            image(3, 0, 0)
        };
        assert_eq!(
            s.step(3000, input),
            with_request(
                [StarLost, Settling(false, if dropped { 1000 } else { 0 })],
                Capture(4, 1000, Full)
            )
        );
        let recovered = s.step(4000, image(4, 16, 16));
        assert!(recovered.events.contains(&SettleDone(dropped, 3, 1)));
        assert_eq!(recovered.events.contains(&Recovered), !dropped);
        assert_eq!(s.step(4050, Guide), events([SettleBegin]));
        assert_eq!(s.step(4051, Stop), cancel([SettleDone(false, 0, 0)], 5));
        assert_eq!(s.step(4051, Stop), Step::default());
        assert_eq!(
            s.step(4150, FailedCapture(5, Fault::Transient)),
            events([LoopStopped, GuidingStopped])
        );
    }
}

#[test]
fn bounded_retries_and_reconnect() {
    for repeat in [false, true] {
        let mut s = guiding();
        let mut id = 2;
        for fault in [
            Fault::Transient,
            Fault::Transient,
            Fault::Reconnected,
            Fault::Transient,
        ] {
            assert_eq!(
                s.step(id * 1000, FailedCapture(id, fault)).request,
                Some(Capture(id + 1, 1000, Full))
            );
            id += 1;
        }
        if repeat {
            s.step(id * 1000, image(id, 16, 16));
            id += 1;
        }
        let out = s.step(id * 1000, FailedCapture(id, Fault::Reconnected));
        if repeat {
            assert!(out.events.contains(&StarLost));
        } else {
            assert_eq!(out, events([CameraFailed, LoopStopped, GuidingStopped]));
        }
    }
    for failure in [Fault::Transient, Fault::Fatal] {
        let mut s = Session::new(config());
        s.step(0, Guide);
        assert_eq!(
            s.step(1000, FailedCapture(1, failure)),
            events([CameraFailed, SettleDone(false, 0, 0), LoopStopped])
        );
    }
}

#[test]
fn stale_inputs_and_selection_deadline() {
    let mut cfg = config();
    cfg.policy.mode = DecMode::Off;
    let mut s = Session::new(cfg);
    assert_eq!(
        s.step(0, Recalibrate(Calibration::default())),
        events([Rejected])
    );
    assert_eq!(s.step(0, image(0, 16, 16)), Step::default());
    s.step(0, Guide);
    assert_eq!(
        s.step(1000, image(1, 0, 0)),
        with_request([StarLost], Capture(2, 1000, Full))
    );
    assert_eq!(s.step(1100, Move(1, Reply::Observed)), Step::default());
    assert_eq!(s.step(1200, Move(2, Reply::Observed)), Step::default());
    let a = s.step(4000, image(2, 0, 0));
    assert!(a.events.contains(&SettleDone(false, 0, 0)) && a.events.contains(&LoopStopped));
}
