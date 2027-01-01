use guider_session::{Direction::*, Input::*, Output::*, *};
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
    let mut v = vec![0; 33 * 33];
    if x != 0 {
        v[y * 33 + x] = 2500;
    }
    Image(id, Frame::new(33, 33, v, 65535).unwrap())
}
fn guiding() -> Session {
    let mut s = Session::new(config());
    assert_eq!(s.step(0, Guide), [Capture(1, 1000)]);
    assert_eq!(
        s.step(1000, image(1, 16, 16)),
        [GuidingStarted, SettleBegin, Capture(2, 1000)]
    );
    s
}
#[test]
fn stop_in_flight() {
    let mut s = guiding();
    let out = s.step(2000, image(2, 17, 17));
    assert_eq!(out.last(), Some(&Pulse(3, West, 250)));
    assert_eq!(s.step(2050, Stop), [Cancel(3), LoopStopped]);
    assert_eq!(s.step(2051, Guide), [Rejected]);
    assert_eq!(
        s.step(2100, Move(3, Reply::Observed)),
        [StepDone(Reply::Observed), GuidingStopped]
    );
    assert!(s.step(2200, Move(3, Reply::Observed)).is_empty());
    assert_eq!(s.step(2400, Guide), [Capture(4, 1000)]);
    assert!(s.step(2500, image(2, 18, 18)).is_empty());
}
#[test]
fn serial_axes() {
    for result in [Reply::Observed, Reply::Refused, Reply::Unknown] {
        let mut s = guiding();
        s.step(2000, image(2, 17, 17));
        let a = s.step(2250, Move(3, result));
        if result == Reply::Observed {
            assert_eq!(a, [Pulse(4, South, 200)]);
            assert_eq!(
                s.step(2450, Move(4, Reply::Refused)),
                [StepDone(Reply::Refused), Capture(5, 1000)]
            );
        } else {
            assert_eq!(a, [StepDone(result), Capture(4, 1000)]);
        }
    }
}
#[test]
fn settling_drop_preserves_time_but_loss_restarts() {
    for dropped in [true, false] {
        let mut s = Session::new(Config::reference());
        s.step(0, Guide);
        s.step(1000, image(1, 16, 16));
        assert_eq!(s.step(1001, Guide), [Rejected]);
        assert_eq!(s.step(2000, image(2, 16, 16))[0], Settling(true, 0));
        let input = if dropped {
            FailedCapture(3, Fault::Transient)
        } else {
            image(3, 0, 0)
        };
        assert_eq!(
            s.step(3000, input),
            [
                StarLost,
                Settling(false, if dropped { 1000 } else { 0 }),
                Capture(4, 1000)
            ]
        );
        let events = s.step(4000, image(4, 16, 16));
        assert!(events.contains(&SettleDone(dropped, 3, 1)));
        assert_eq!(events.contains(&Recovered), !dropped);
        assert_eq!(s.step(4050, Guide), [SettleBegin]);
        assert_eq!(s.step(4051, Stop), [Cancel(5), SettleDone(false, 0, 0)]);
        assert_eq!(s.step(4051, Stop), []);
        assert_eq!(
            s.step(4150, FailedCapture(5, Fault::Transient)),
            [LoopStopped, GuidingStopped]
        );
    }
}
#[test]
fn pause_and_terminal_exposures() {
    let mut s = guiding();
    assert_eq!(
        s.step(1050, PauseAt(Pause::Corrections)),
        [Paused(Pause::Corrections)]
    );
    assert_eq!(
        s.step(2000, image(2, 17, 17)),
        [SettleDone(true, 1, 0), Capture(3, 1000)]
    );
    s.step(2050, PauseAt(Pause::Full));
    assert!(s.step(3000, image(3, 18, 18)).is_empty());
    assert_eq!(
        s.step(3200, PauseAt(Pause::Running)),
        [Paused(Pause::Running), Capture(4, 1000)]
    );
    assert_eq!(s.step(3199, Stop), [Rejected]);
    s.step(3300, Stop);
    assert_eq!(
        s.step(3400, image(4, 16, 16)),
        [LoopStopped, GuidingStopped]
    );
    for ok in [true, false] {
        let mut s = Session::new(config());
        assert_eq!(s.step(0, Single), [Capture(1, 1000)]);
        s.step(50, PauseAt(Pause::Full));
        let event = if ok {
            image(1, 16, 16)
        } else {
            FailedCapture(1, Fault::Transient)
        };
        assert_eq!(
            s.step(1000, event),
            [
                if ok {
                    SingleFrameComplete
                } else {
                    CameraFailed
                },
                LoopStopped
            ]
        );
        assert!(s.step(1000, Stop).is_empty());
        assert_eq!(s.step(1000, PauseAt(Pause::Full)), [Rejected]);
    }
}
#[test]
fn dither_respects_edges_and_temporarily_allows_both_axes() {
    let mut cfg = config();
    cfg.policy.mode = DecMode::North;
    let mut s = Session::new(cfg);
    s.step(0, Guide);
    s.step(1000, image(1, 16, 16));
    let shift = Dither(Vec2(0., -1.), 1.);
    assert_eq!(s.step(1100, shift.clone()), [Rejected]);
    s.step(2000, image(2, 16, 16));
    assert_eq!(s.step(2010, Dither(Vec2(40., 0.), 40.)), [Rejected]);
    assert_eq!(s.step(2020, shift), [Dithered(Vec2(0., -1.)), SettleBegin]);
    let reply = s.step(3000, image(3, 16, 16));
    assert_eq!(reply.last(), Some(&Pulse(4, South, 200)));
    assert_eq!(s.step(3000, Dither(Vec2(0., 0.), 0.)), [Rejected]);
    assert_eq!(
        s.step(3200, Move(4, Reply::Observed)),
        [StepDone(Reply::Observed), Capture(5, 1000)]
    );
    assert_eq!(
        s.step(4200, image(5, 16, 16)).last(),
        Some(&Capture(6, 1000))
    );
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
                s.step(id * 1000, FailedCapture(id, fault)).last(),
                Some(&Capture(id + 1, 1000))
            );
            id += 1;
        }
        if repeat {
            s.step(id * 1000, image(id, 16, 16));
            id += 1;
        }
        let out = s.step(id * 1000, FailedCapture(id, Fault::Reconnected));
        if repeat {
            assert!(out.contains(&StarLost));
        } else {
            assert_eq!(out, [CameraFailed, LoopStopped, GuidingStopped]);
        }
    }
    for failure in [Fault::Transient, Fault::Fatal] {
        let mut s = Session::new(config());
        s.step(0, Guide);
        assert_eq!(
            s.step(1000, FailedCapture(1, failure)),
            [CameraFailed, SettleDone(false, 0, 0), LoopStopped]
        );
    }
}
#[test]
fn ten_failed_moves_stop() {
    let mut s = guiding();
    let mut id = 2;
    for i in 1..=20 {
        let out = s.step(id * 1000, image(id, 15, 16));
        id += 1;
        assert_eq!(out.last(), Some(&Pulse(id, East, 250)));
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
        assert_eq!(out.contains(&MountFailed), i == 20);
    }
}
#[test]
fn interruption_resets_correction_history() {
    let mut s = Session::new(Config {
        profile: Profile::RedCat,
        ..config()
    });
    s.step(0, Guide);
    s.step(1000, image(1, 16, 16));
    let mut t = 2000;
    let mut id = 2;
    for ms in [203, 221, 203, 203] {
        let out = s.step(t, image(id, 17, 16));
        assert_eq!(out.last(), Some(&Pulse(id + 1, West, ms)));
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
        [Rejected]
    );
    assert_eq!(
        s.step(1, Recalibrate(cfg)),
        [CalibrationStarted, Capture(1, 1000)]
    );
    let (mut x, mut y) = (16, 16);
    let mut id = 1;
    for i in 1..40 {
        let t = i * 2000;
        let out = s.step(t, image(id, x, y));
        id += 1;
        if let [Calibrated(a), GuidingStarted, SettleBegin, Capture(..)] = out.as_slice() {
            assert!(
                (a.px_per_ms().0 - 0.004).abs() < 1e-12 && (a.px_per_ms().1 - 0.004).abs() < 1e-12
            );
            return;
        }
        let [Pulse(token, dir, ms)] = out.as_slice() else {
            panic!("{i} {out:?}")
        };
        assert_eq!(*token, id);
        let distance = *ms as usize / 250;
        match dir {
            West => x -= distance,
            East => x += distance,
            North => y += distance,
            South => y -= distance,
        }
        assert_eq!(
            s.step(t + *ms as u64, Move(id, Reply::Observed)),
            [Capture(id + 1, 1000)]
        );
        id += 1;
        if i == 1 {
            assert_eq!(
                s.step(t + 1500, FailedCapture(id, Fault::Transient)),
                [Capture(id + 1, 1000)]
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
        assert_eq!(out.contains(&CalibrationFailed), i == 10);
        assert!(!out.contains(&GuidingStarted));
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
        [StepDone(Reply::Observed), Capture(4, 1000)]
    );
    let mut s = Session::new(config());
    s.step(0, Recalibrate(Calibration::default()));
    s.step(1, PauseAt(Pause::Corrections));
    assert_eq!(s.step(1000, image(1, 16, 16)), [Capture(2, 1000)]);
    assert_eq!(
        s.step(1050, Stop),
        [Cancel(2), CalibrationFailed, SettleDone(false, 0, 0)]
    );
    assert_eq!(s.step(1100, PauseAt(Pause::Full)), [Paused(Pause::Full)]);
    assert_eq!(s.step(1150, image(2, 16, 16)), [LoopStopped]);
}
#[test]
fn rolling_error_and_ra_only_settle() {
    for mode in [DecMode::Off, DecMode::Auto] {
        let mut cfg = Config::reference();
        cfg.policy.mode = mode;
        let mut s = Session::new(cfg);
        s.step(0, Guide);
        s.step(1000, image(1, 16, 16));
        s.step(2000, image(2, 16, 16));
        let a = s.step(
            4000,
            image(
                3,
                if mode == DecMode::Auto { 18 } else { 16 },
                if mode == DecMode::Off { 19 } else { 16 },
            ),
        );
        assert_eq!(a[0], SettleDone(true, 2, 0));
        if mode == DecMode::Off {
            assert_eq!(
                s.step(4100, Dither(Vec2(1., 1.), 1.))[0],
                Dithered(Vec2(1., 0.))
            );
        }
    }
}
#[test]
fn one_way_start_then_restore() {
    let mut cfg = config();
    cfg.policy.mode = DecMode::North;
    let mut s = Session::new(cfg);
    s.step(0, Guide);
    s.step(1000, image(1, 16, 16));
    assert_eq!(
        s.step(2000, image(2, 16, 17)).last(),
        Some(&Pulse(3, South, 200))
    );
    s.step(2200, Move(3, Reply::Observed));
    assert_eq!(
        s.step(3200, image(4, 16, 17)).last(),
        Some(&Capture(5, 1000))
    );
}
#[test]
fn dec_override_ends_at_first_normal_correction() {
    let mut cfg = Config::reference();
    cfg.settle.hold_ms = 8000;
    cfg.settle.timeout_ms = 12000;
    cfg.policy.mode = DecMode::North;
    let mut s = Session::new(cfg);
    s.step(0, Guide);
    s.step(1000, image(1, 16, 16));
    for (id, y, d) in [(2, 17, South), (4, 17, South), (6, 15, North)] {
        assert_eq!(
            s.step(1000 * id, image(id, 16, y)).last(),
            Some(&Pulse(id + 1, d, 200))
        );
        s.step(id * 1000 + 200, Move(id + 1, Reply::Observed));
    }
    assert_eq!(
        s.step(8000, image(8, 16, 17)).last(),
        Some(&Capture(9, 1000))
    );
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
            [StarLost, Capture(id + 1, 1000)]
        );
    }
    assert_eq!(
        s.step(44000, image(14, 14, 16)),
        [Recovered, Capture(15, 1000)]
    );
    assert_eq!(s.step(45000, image(15, 14, 16)), [Pulse(16, East, 750)]);
}
#[test]
fn stale_inputs_and_selection_deadline() {
    let mut cfg = config();
    cfg.policy.mode = DecMode::Off;
    let mut s = Session::new(cfg);
    assert_eq!(s.step(0, Recalibrate(Calibration::default())), [Rejected]);
    assert!(s.step(0, image(0, 16, 16)).is_empty());
    s.step(0, Guide);
    assert_eq!(s.step(1000, image(1, 0, 0)), [StarLost, Capture(2, 1000)]);
    assert!(s.step(1100, Move(1, Reply::Observed)).is_empty());
    assert!(s.step(1200, Move(2, Reply::Observed)).is_empty());
    let a = s.step(4000, image(2, 0, 0));
    assert!(a.contains(&SettleDone(false, 0, 0)) && a.contains(&LoopStopped));
}
#[test]
fn paused_frames_can_settle() {
    let mut s = guiding();
    s.step(1100, PauseAt(Pause::Corrections));
    assert_eq!(
        s.step(2000, image(2, 16, 16)),
        [SettleDone(true, 1, 0), Capture(3, 1000)]
    );
    assert_eq!(s.step(2100, Guide), [Rejected]);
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
            assert_eq!(a, [StepDone(Reply::Refused), GuidingStopped]);
        }
    }
}
