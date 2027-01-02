use guider_calibration::{
    Vec2,
    run::{Action::*, Direction::*, *},
};
fn frame(n: u64, x: f64, y: f64) -> CalibrationFrame {
    CalibrationFrame {
        number: n,
        time_ms: n * 2000,
        pos: Vec2(x, y),
        reply: Reply::Observed,
    }
}
fn config() -> Settings {
    Settings {
        step_ms: 500,
        distance_px: 16.,
        ..Default::default()
    }
}
#[test]
fn fork_sequences() {
    for row in include_str!("../../../verification/fixtures/calibration/runs.txt").lines() {
        let mut items = row.split_whitespace();
        let case = items.next().unwrap();
        let mut run = Run::new(Settings {
            fast: case != "2",
            square: case == "3",
            ..config()
        })
        .unwrap();
        let (mut w, mut n) = (0., 0.);
        for i in 0..200 {
            let d = if case == "0" {
                0.
            } else {
                0.00005 * (2000 * i) as f64
            };
            let x = 100. - 0.004 * w + 0.0005 * n + d;
            let y = 80. + if case == "1" { -0.004 * n } else { 0.004 * n } - d;
            let f = if case == "5" {
                frame(i, 100., 80.)
            } else {
                frame(i, x, y)
            };
            let expected = items.next().unwrap();
            let a = run.advance(f, true);
            match a {
                Pulse(dir, ms) => {
                    let tag = match dir {
                        West => {
                            w += ms as f64;
                            "W"
                        }
                        East => {
                            w -= ms as f64;
                            "E"
                        }
                        North => {
                            if case != "4" {
                                n += ms as f64;
                            }
                            "N"
                        }
                        South => {
                            n -= ms as f64;
                            "S"
                        }
                    };
                    assert_eq!(format!("{tag}{ms}"), expected, "case {case} frame {i}");
                }
                Complete(axes) => {
                    assert_eq!(expected, "ok");
                    for v in [
                        axes.radians().0,
                        axes.radians().1,
                        axes.px_per_ms().0,
                        axes.px_per_ms().1,
                    ] {
                        let want = items.next().unwrap().parse::<f64>().unwrap();
                        assert!(
                            (v - want).abs() < 1e-12,
                            "case {case} got {v} expected {want}"
                        );
                    }
                    break;
                }
                Failed(e) => {
                    assert_eq!(expected, "fail");
                    assert_eq!(
                        e,
                        match items.next().unwrap() {
                            "1" => Failure::RaStalled,
                            "3" => Failure::DecStalled,
                            _ => panic!(),
                        }
                    );
                    break;
                }
                _ => panic!("{case} {i} {a:?}"),
            }
        }
        assert_eq!(items.next(), None);
    }
}
#[test]
fn rejected_and_unknown_replies() {
    let mut r = Run::new(config()).unwrap();
    assert_eq!(r.advance(frame(0, 0., 0.), true), Pulse(West, 500));
    for i in 1..=10 {
        let f = CalibrationFrame {
            reply: Reply::Refused,
            ..frame(i, 0., 0.)
        };
        assert_eq!(
            r.advance(f, true),
            if i == 10 {
                Failed(Failure::Refused)
            } else {
                Pulse(West, 500)
            }
        );
    }
    assert_eq!(r.advance(frame(11, 0., 0.), true), Stopped);
    let mut r = Run::new(config()).unwrap();
    r.advance(frame(0, 0., 0.), true);
    assert_eq!(
        r.advance(
            CalibrationFrame {
                reply: Reply::Unknown,
                ..frame(1, 16., 0.)
            },
            true
        ),
        Pulse(East, 500)
    );
    r.clear();
    assert_eq!(
        r.advance(
            CalibrationFrame {
                reply: Reply::Refused,
                ..frame(2, 0., 0.)
            },
            true
        ),
        Failed(Failure::Cleared)
    );
}
#[test]
fn ra_only_publish_once() {
    for switched in [true, false] {
        let mut r = Run::new(config()).unwrap();
        for i in 0..=12 {
            let x = if i <= 8 {
                2. * i as f64
            } else {
                4. * (12 - i) as f64
            };
            assert_eq!(
                r.advance(frame(i, x, 0.), false),
                if i < 8 {
                    Pulse(West, 500)
                } else if i < 12 {
                    Pulse(East, 1000)
                } else {
                    Wait
                }
            );
        }
        let a = r.advance(frame(13, 0., 0.), switched);
        if switched {
            assert_eq!(a, Failed(Failure::ModeChanged));
        } else {
            let RaOnly { angle, rate } = a else { panic!() };
            assert!(
                (angle.abs() - std::f64::consts::PI).abs() < 1e-12 && (rate - 0.004).abs() < 1e-12
            );
        }
        assert_eq!(r.advance(frame(14, 0., 0.), false), Stopped);
    }
}
#[test]
fn invalid_inputs() {
    for s in [
        Settings {
            step_ms: 0,
            ..config()
        },
        Settings {
            distance_px: 0.,
            ..config()
        },
        Settings {
            max_move_px: f64::NAN,
            ..config()
        },
    ] {
        assert!(Run::new(s).is_none());
    }
    for bad in [
        frame(2, f64::NAN, 0.),
        frame(1, 0., 0.),
        CalibrationFrame {
            time_ms: 10,
            ..frame(2, 0., 0.)
        },
    ] {
        let mut r = Run::new(config()).unwrap();
        r.advance(frame(1, 0., 0.), true);
        assert_eq!(r.advance(bad, true), Failed(Failure::InvalidFrame));
    }
}
#[test]
fn polar_steps_and_projected_rate() {
    let high = Settings {
        declination_rad: Some(80_f64.to_radians()),
        ..config()
    };
    assert_eq!(high.ra_step_ms(), 2000);
    assert!((high.clearing_px(0.004 * 80_f64.to_radians().cos()) - 1.2).abs() < 1e-12);
    assert_eq!(
        Settings {
            step_ms: 8000,
            ..high
        }
        .ra_step_ms(),
        25000
    );
    for square in [false, true] {
        let axes = measure_north(0., 0.004, Vec2(4., -16.5), Vec2(1., -0.5), 4000, square).unwrap();
        let expected = if square {
            -std::f64::consts::FRAC_PI_2
        } else {
            (-16_f64).atan2(3.)
        };
        assert!((axes.radians().1 - expected).abs() < 1e-12);
        assert!((axes.px_per_ms().1 - 0.004).abs() < 1e-12);
    }
}
#[test]
fn return_before_repeating_once() {
    let mut r = Run::new(config()).unwrap();
    r.advance(frame(0, 0., 0.), true);
    assert_eq!(r.advance(frame(11, -2., 0.), true), Pulse(West, 500));
    assert_eq!(r.advance(frame(13, -4., 0.), true), Wait);
    assert_eq!(r.advance(frame(14, -4., 0.), true), Pulse(East, 500));
    assert_eq!(r.advance(frame(15, -2., 0.), true), Pulse(East, 500));
    assert_eq!(r.advance(frame(16, 0., 0.), true), Wait);
    assert_eq!(r.advance(frame(17, 0., 0.), true), Pulse(West, 500));
    assert_eq!(r.advance(frame(29, -16., 0.), true), Pulse(East, 500));
    assert_eq!(r.advance(frame(30, 0., 0.), true), Pulse(North, 500));
    let mut r = Run::new(config()).unwrap();
    r.advance(frame(0, 0., 0.), true);
    r.advance(frame(1, -16., 0.), true);
    assert_eq!(r.advance(frame(13, 0., 0.), true), Wait);
}
fn clearing() -> Run {
    let mut r = Run::new(config()).unwrap();
    for i in 0..=12 {
        let x = if i <= 8 {
            -2. * i as f64
        } else {
            -4. * (12 - i) as f64
        };
        r.advance(frame(i, x, 0.), true);
    }
    r
}
#[test]
fn drift_or_ra_alone_cannot_measure_dec() {
    let mut r = clearing();
    for (i, x) in [2., 0., 2., 1.9, 4., 6., 8.].into_iter().enumerate() {
        assert_eq!(
            r.advance(frame(i as u64 + 13, x, 0.), true),
            Pulse(North, 500)
        );
    }
    assert_eq!(
        r.advance(frame(20, 24., 0.), true),
        Failed(Failure::DecStalled)
    );
    let mut r = clearing();
    for i in 13..132 {
        r.advance(frame(i, 0., 0.), true);
    }
    assert_eq!(
        r.advance(frame(132, 0., 0.), true),
        Failed(Failure::Backlash)
    );
    let mut r = clearing();
    assert_eq!(r.advance(frame(13, 0., 17.), true), Pulse(North, 500));
}
#[test]
fn north_repeats_after_return_and_clears_again() {
    let mut r = clearing();
    for i in 13..=15 {
        r.advance(frame(i, 0., 2. * (i - 12) as f64), true);
    }
    assert_eq!(r.advance(frame(27, 0., 8.), true), Wait);
    assert_eq!(r.advance(frame(28, 0., 8.), true), Pulse(South, 500));
    assert_eq!(r.advance(frame(29, 0., 6.), true), Pulse(South, 500));
    assert_eq!(r.advance(frame(30, 0., 4.), true), Wait);
    assert_eq!(r.advance(frame(31, 0., 4.), true), Pulse(North, 500));
    for i in 32..=34 {
        assert_eq!(
            r.advance(frame(i, 0., 4. + (i - 31) as f64 * 2.), true),
            Pulse(North, 500)
        );
    }
    // A second 11-frame gap must not trigger another round trip.
    assert_eq!(r.advance(frame(46, 0., 12.), true), Pulse(North, 500));
}
#[test]
fn nudge_requires_direction_distance_and_budget() {
    for end in [1., 21., 20., 4.] {
        let mut r = clearing();
        for i in 13..=22 {
            r.advance(frame(i, 0., 2. * (i - 12) as f64), true);
        }
        r.advance(frame(23, 0., 10.), true);
        for i in 24..=28 {
            let a = r.advance(frame(i, 0., end), true);
            if end == 4. && i < 28 {
                assert_eq!(a, Pulse(South, 500));
            } else {
                assert!(matches!(a, Complete(_)));
                break;
            }
        }
    }
}
#[test]
fn never_nudge_if_south_has_not_moved() {
    let mut r = clearing();
    for i in 13..=22 {
        r.advance(
            frame(
                i,
                if i == 22 { 1. } else { 0. },
                if i == 22 { 19.99 } else { 2. * (i - 12) as f64 },
            ),
            true,
        );
    }
    r.advance(frame(23, 0., 19.999), true);
    assert!(matches!(
        r.advance(frame(24, 0., 19.999), true),
        Complete(_)
    ));
}
#[test]
fn unavailable_declination_does_not_expand_step() {
    for d in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let s = Settings {
            declination_rad: Some(d),
            ..config()
        };
        assert_eq!(s.ra_step_ms(), 500);
        assert!((s.clearing_px(0.004) - 1.2).abs() < 1e-12);
    }
}

#[test]
fn refused_return_replays_the_same_chunk_and_keeps_the_remaining_distance() {
    let mut run = Run::new(config()).unwrap();
    for i in 0..8 {
        assert_eq!(
            run.advance(frame(i, -2. * i as f64, 0.), true),
            Pulse(West, 500)
        );
    }
    // 4000 ms west requires four accepted 1000 ms east requests.
    assert_eq!(run.advance(frame(8, -16., 0.), true), Pulse(East, 1000));
    let refused = CalibrationFrame {
        reply: Reply::Refused,
        ..frame(9, -16., 0.)
    };
    assert_eq!(run.advance(refused, true), Pulse(East, 1000));
    for i in 10..13 {
        assert_eq!(
            run.advance(frame(i, -4. * (13 - i) as f64, 0.), true),
            Pulse(East, 1000)
        );
    }
    assert_eq!(run.advance(frame(13, 0., 0.), true), Pulse(North, 500));
}

#[test]
fn north_stalls_after_clearing_and_exhausting_the_outward_budget() {
    let mut run = clearing();
    for n in 13..=15 {
        assert_eq!(
            run.advance(frame(n, 0., 2. * (n - 12) as f64), true),
            Pulse(North, 500)
        );
    }
    // The third clearing move already counts as the first North step.
    for n in 16..75 {
        assert_eq!(run.advance(frame(n, 0., 6.), true), Pulse(North, 500));
    }
    assert_eq!(
        run.advance(frame(75, 0., 6.), true),
        Failed(Failure::DecStalled)
    );
}
