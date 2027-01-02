use crate::{cancel, config, correction, events, guiding, guiding_with, image, with_request};
use guider_session::{CaptureArea::*, Direction::*, Event::*, Input::*, Request::*, *};

#[test]
fn stop_in_flight() {
    let mut s = guiding();
    let out = s.step(2000, image(2, 17, 17));
    assert_eq!(out.request, Some(Pulse(3, West, 250)));
    assert_eq!(s.step(2050, Stop), cancel([LoopStopped], 3));
    assert_eq!(s.step(2051, Guide), events([Rejected]));
    assert_eq!(
        s.step(2100, Move(3, Reply::Observed)),
        events([
            correction(Vec2(1., 1.), (250, 0)),
            StepDone(Reply::Observed),
            GuidingStopped
        ])
    );
    assert_eq!(s.step(2200, Move(3, Reply::Observed)), Step::default());
    assert_eq!(
        s.step(2400, Guide),
        with_request([], Capture(4, 1000, Full))
    );
    assert_eq!(s.step(2500, image(2, 18, 18)), Step::default());
}

#[test]
fn pause_and_terminal_exposures() {
    let mut s = guiding();
    assert_eq!(
        s.step(1050, PauseAt(Pause::Corrections)),
        events([Paused(Pause::Corrections)])
    );
    assert_eq!(
        s.step(2000, image(2, 17, 17)),
        with_request([SettleDone(true, 1, 0)], Capture(3, 1000, Tracking))
    );
    s.step(2050, PauseAt(Pause::Full));
    assert_eq!(s.step(3000, image(3, 18, 18)), Step::default());
    assert_eq!(
        s.step(3200, PauseAt(Pause::Running)),
        with_request([Paused(Pause::Running)], Capture(4, 1000, Tracking))
    );
    assert_eq!(s.step(3199, Stop), events([Rejected]));
    s.step(3300, Stop);
    assert_eq!(
        s.step(3400, image(4, 16, 16)),
        events([LoopStopped, GuidingStopped])
    );
    for ok in [true, false] {
        let mut s = Session::new(config());
        assert_eq!(s.step(0, Single), with_request([], Capture(1, 1000, Full)));
        s.step(50, PauseAt(Pause::Full));
        let event = if ok {
            image(1, 16, 16)
        } else {
            FailedCapture(1, Fault::Transient)
        };
        assert_eq!(
            s.step(1000, event),
            events([
                if ok {
                    SingleFrameComplete
                } else {
                    CameraFailed
                },
                LoopStopped
            ])
        );
        assert_eq!(s.step(1000, Stop), Step::default());
        assert_eq!(s.step(1000, PauseAt(Pause::Full)), events([Rejected]));
    }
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
fn interruption_resets_correction_history() {
    let mut s = guiding_with(Config {
        profile: Profile::RedCat,
        ..config()
    });
    let mut t = 2000;
    let mut id = 2;
    for ms in [203, 221, 203, 203] {
        let out = s.step(t, image(id, 17, 16));
        assert_eq!(out.request, Some(Pulse(id + 1, West, ms)));
        s.step(t + ms as u64, Move(id + 1, Reply::Observed));
        id += 2;
        t += if id == 6 { 6000 } else { 1000 };
        if id == 8 {
            s.step(t, image(id, 0, 0));
            t += 1000;
            id += 1;
        }
    }
}

#[test]
fn paused_frames_can_settle() {
    let mut s = guiding();
    s.step(1100, PauseAt(Pause::Corrections));
    assert_eq!(
        s.step(2000, image(2, 16, 16)),
        with_request([SettleDone(true, 1, 0)], Capture(3, 1000, Tracking))
    );
    assert_eq!(s.step(2100, Guide), events([Rejected]));
}

#[test]
fn stop_racing_tenth_failure_and_pause_before_ra_result() {
    let mut s = guiding();
    for i in 1..=10 {
        s.step(2 * i * 1000, image(2 * i, 17, 16));
        if i == 1 {
            s.step(2200, PauseAt(Pause::Corrections));
        }
        if i == 10 {
            s.step(20100, Stop);
        }
        let a = s.step(2 * i * 1000 + 250, Move(2 * i + 1, Reply::Refused));
        if i == 1 {
            s.step(2300, PauseAt(Pause::Running));
        }
        if i == 10 {
            assert_eq!(a, events([StepDone(Reply::Refused), GuidingStopped]));
        }
    }
}

#[test]
fn cancellation_is_a_signal_not_a_new_request() {
    let mut session = Session::new(config());
    let started = session.step(0, Guide);
    assert_eq!(
        started.request,
        Some(Request::Capture(1, 1000, CaptureArea::Full))
    );
    assert!(started.events.is_empty());
    assert_eq!(started.cancel, None);
    let stopped = session.step(1, Stop);
    assert_eq!(stopped.cancel, Some(1));
    assert_eq!(stopped.request, None);
    assert_eq!(stopped.events, [SettleDone(false, 0, 0)]);
}

#[test]
fn report_only_dispatched_axes_after_stop_or_pause() {
    for (pos, ra, dec, sign) in [(17, West, South, 1), (15, East, North, -1)] {
        for after_ra in [false, true] {
            for command in [Stop, PauseAt(Pause::Corrections), PauseAt(Pause::Full)] {
                let mut s = guiding();
                assert_eq!(
                    s.step(2000, image(2, pos, pos)).request,
                    Some(Pulse(3, ra, 250))
                );
                let id = if after_ra {
                    assert_eq!(
                        s.step(2250, Move(3, Reply::Observed)).request,
                        Some(Pulse(4, dec, 200))
                    );
                    4
                } else {
                    3
                };
                let stopping = matches!(command, Stop);
                let interrupted = s.step(2260, command);
                assert_eq!(interrupted.cancel, stopping.then_some(id));
                let completed = s.step(2450, Move(id, Reply::Observed));
                let issued = (sign * 250, if after_ra { sign * 200 } else { 0 });
                let correction = completed.events.iter().find_map(|e| match e {
                    Correction(_, plan) => Some(*plan),
                    _ => None,
                });
                assert_eq!(
                    correction,
                    Some(Plan {
                        requested: issued,
                        limited: issued
                    })
                );
                assert_eq!(completed.events.contains(&GuidingStopped), stopping);
                assert!(!matches!(completed.request, Some(Pulse(..))));
            }
        }
    }
}

#[test]
fn paused_acquisition_waits_for_a_fresh_frame_after_resume() {
    let mut s = Session::new(config());
    s.step(0, Guide);
    assert_eq!(
        s.step(1, PauseAt(Pause::Corrections)),
        events([Paused(Pause::Corrections)])
    );
    assert_eq!(
        s.step(1000, image(1, 16, 16)),
        with_request([], Capture(2, 1000, Full))
    );
    assert_eq!(
        s.step(1001, PauseAt(Pause::Running)),
        events([Paused(Pause::Running)])
    );
    assert_eq!(
        s.step(2000, image(2, 16, 16)),
        with_request([GuidingStarted, SettleBegin], Capture(3, 1000, Tracking))
    );
}

#[test]
fn stopping_before_dec_dispatch_omits_its_limit_flag() {
    let mut s = guiding();
    let start = s.step(2000, image(2, 17, 18));
    let plan = Plan {
        requested: (250, 400),
        limited: (250, 250),
    };
    assert!(start.events.contains(&Planned(plan)));
    assert!(
        !start
            .events
            .iter()
            .any(|event| matches!(event, Correction(..)))
    );
    assert_eq!(start.request, Some(Pulse(3, West, 250)));
    s.step(2020, Stop);
    let end = s.step(2250, Move(3, Reply::Observed));
    assert!(end.events.contains(&correction(Vec2(1., 2.), (250, 0))));
    assert_eq!(end.request, None);
}
