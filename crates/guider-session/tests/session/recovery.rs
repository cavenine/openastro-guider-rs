use crate::{cancel, config, events, guiding, guiding_with, image, with_request};
use guider_session::{CaptureArea::*, Direction::*, Event::*, Input::*, Request::*, *};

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

#[test]
fn ten_failed_moves_stop() {
    let mut s = guiding();
    let mut id = 2;
    for i in 1..=20 {
        let out = s.step(id * 1000, image(id, 15, 16));
        id += 1;
        assert_eq!(out.request, Some(Pulse(id, East, 250)));
        let out = s.step(
            id * 1000,
            Move(
                id,
                if i == 10 {
                    Reply::Observed
                } else {
                    Reply::Unknown
                },
            ),
        );
        id += 1;
        assert_eq!(out.events.contains(&MountFailed), i == 20);
    }
}

#[test]
fn reacquisition_keeps_full_frames_after_the_first_correction() {
    let mut s = guiding_with(Config::reference());
    assert_eq!(
        s.step(2000, image(2, 0, 0)),
        with_request([StarLost, Settling(false, 0)], Capture(3, 1000, Full))
    );
    let found = s.step(3000, image(3, 19, 16));
    assert!(found.events.contains(&Recovered));
    assert_eq!(found.request, Some(Pulse(4, West, 300)));
    assert_eq!(
        s.step(3300, Move(4, Reply::Observed)).request,
        Some(Capture(5, 1000, Full))
    );
    let next = s.step(4300, image(5, 19, 16));
    assert!(!next.events.contains(&StarLost));
    assert_eq!(next.request, Some(Pulse(6, West, 300)));
}

#[test]
fn dither_loss_resets_settle_hold() {
    let mut cfg = Config::reference();
    cfg.settle.hold_ms = 900;
    cfg.settle.timeout_ms = 6000;
    let mut s = guiding_with(cfg);
    assert_eq!(s.step(1920, image(2, 16, 16)).events[0], Settling(true, 0));
    assert_eq!(
        s.step(2840, image(3, 16, 16)).events[0],
        SettleDone(true, 2, 0)
    );
    let shift = Vec2(-1., 0.);
    assert_eq!(
        s.step(2840, Dither(shift, 1.)),
        events([Dithered(shift), SettleBegin])
    );
    let first = s.step(3760, image(4, 16, 16));
    assert_eq!(first.events[0], Settling(true, 0));
    assert_eq!(first.request, Some(Pulse(5, West, 250)));
    assert_eq!(
        s.step(4020, Move(5, Reply::Observed)),
        with_request(
            [crate::correction(Vec2(1., 0.), (250, 0))],
            Capture(6, 1000, Tracking)
        )
    );
    assert_eq!(
        s.step(4940, image(6, 0, 0)),
        with_request([StarLost, Settling(false, 0)], Capture(7, 1000, Full))
    );
    let found = s.step(5860, image(7, 15, 16));
    assert!(found.events.starts_with(&[Recovered, Settling(true, 0)]));
    assert_eq!(found.request, Some(Capture(8, 1000, Full)));
    let settled = s.step(6780, image(8, 15, 16));
    assert_eq!(settled.events.first(), Some(&SettleDone(true, 4, 1)));
    assert_eq!(settled.request, Some(Capture(9, 1000, Full)));
}

#[test]
fn standalone_exposures_restart_after_camera_faults() {
    let mut session = Session::new(config());
    for (id, result, terminal) in [
        (1, FailedCapture(1, Fault::Reconnected), CameraFailed),
        (2, FailedCapture(2, Fault::Transient), CameraFailed),
        (3, image(3, 16, 16), SingleFrameComplete),
    ] {
        let now = (id - 1) * 1000;
        assert_eq!(
            session.step(now, Single),
            with_request([], Capture(id, 1000, Full))
        );
        assert_eq!(
            session.step(now + 1000, result),
            events([terminal, LoopStopped])
        );
    }
}
