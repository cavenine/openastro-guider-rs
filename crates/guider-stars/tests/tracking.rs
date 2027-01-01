use guider_stars::{tracking::*, *};
fn star(x: f64, y: f64, mass: f64) -> Star {
    Star {
        x,
        y,
        peak: 100,
        mass,
        snr: 20.,
        hfd: 2.,
        status: Status::Ok,
    }
}
fn sample(t: u64, mass: f64) -> Observation {
    Observation {
        time_ms: t,
        star: star(10., 10., mass),
        exposure_ms: 2000,
        auto: false,
        jump: None,
    }
}
fn steady() -> Tracker {
    let mut tracker = Tracker::default();
    for i in 0..5 {
        assert_eq!(tracker.update(sample(i * 2000, 100.)), Decision::Accept);
    }
    tracker
}
#[test]
fn cloud_clears() {
    for (move_px, expected) in [(3., Decision::Accept), (3.01, Decision::MassChange)] {
        let mut t = steady();
        let mut high = sample(10000, 250.);
        high.star.x += move_px;
        assert_eq!(t.update(high), Decision::MassChange);
        high.time_ms += 2000;
        assert_eq!(t.update(high), expected);
    }
    let mut t = steady();
    for i in 5..11 {
        t.update(sample(2000 * i, 20.));
    }
    assert_eq!(t.update(sample(22000, 100.)), Decision::Accept);
}
#[test]
fn missed_star_clears_confirmation_and_manual_exposure_resets() {
    let mut t = steady();
    assert_eq!(t.update(sample(10000, 250.)), Decision::MassChange);
    let mut missing = sample(11000, 0.);
    missing.star.status = Status::LowMass;
    assert_eq!(t.update(missing), Decision::Lost);
    assert_eq!(t.update(sample(12000, 250.)), Decision::MassChange);
    assert_eq!(
        t.update(Observation {
            exposure_ms: 1000,
            ..sample(14000, 5.)
        }),
        Decision::Accept
    );
    for i in 8..=13 {
        assert_eq!(
            t.update(Observation {
                auto: true,
                ..sample(i * 2000, 100.)
            }),
            Decision::Accept
        );
    }
    assert_eq!(
        t.update(Observation {
            exposure_ms: 4000,
            auto: true,
            ..sample(28000, 200.)
        }),
        Decision::Accept
    );
    assert_eq!(
        t.update(Observation {
            auto: true,
            ..sample(30000, 500.)
        }),
        Decision::MassChange
    );
}
#[test]
fn recovery_tolerance_expires() {
    let mut t = Tracker::default();
    let step = |time, d| Observation {
        jump: Some(Jump {
            distance: d,
            average: 1.,
            tolerance: 4.,
        }),
        ..sample(time, 100.)
    };
    let mut lost = step(0, 0.);
    lost.star.status = Status::Error;
    assert_eq!(t.update(lost), Decision::Lost);
    lost.time_ms = 1000;
    t.update(lost);
    assert_eq!(t.update(step(4999, 3.)), Decision::Jump);
    assert_eq!(t.update(step(5000, 3.)), Decision::Accept);
    assert_eq!(t.update(step(5001, 2.)), Decision::Accept);
    assert_eq!(t.update(step(5002, 3.)), Decision::Accept);
    assert_eq!(t.update(step(5003, 5.)), Decision::Jump);
    assert_eq!(t.update(step(5004, 4.)), Decision::Accept);
}
#[test]
fn lost_at_edge_then_reacquired() {
    use guider_image::Frame;
    let mut t = Tracker::default();
    let mut x = 3;
    for (i, center) in [Some(3), Some(0), None, Some(2)].into_iter().enumerate() {
        let mut pixels = vec![100; 33 * 33];
        if let Some(cx) = center {
            for (j, v) in pixels.iter_mut().enumerate() {
                let r = (j % 33) as f64 - cx as f64;
                let dy = (j / 33) as f64 - 16.;
                *v += (5000. * (-0.5 * (r * r + dy * dy) / 2.25).exp()).round() as u16;
            }
        }
        let f = Frame::new(33, 33, pixels, 65535).unwrap();
        let m = Search {
            radius: 6,
            ..Search::default()
        }
        .measure(&f, None, x, 16);
        let decision = t.update(Observation {
            star: m,
            ..sample(2000 * i as u64, 0.)
        });
        if let Some(cx) = center {
            assert_eq!(decision, Decision::Accept);
            assert!((m.x - cx as f64).abs() < 1.);
            x = m.x.round() as i32;
        } else {
            assert_eq!(decision, Decision::Lost);
        }
    }
}
#[test]
fn stale_flux_expires_on_append_and_disabled_gate_tracks() {
    let mut t = steady();
    assert_eq!(t.update(sample(60000, 10.)), Decision::MassChange);
    assert_eq!(t.last().unwrap().mass, 100.);
    assert_eq!(t.update(sample(61000, 10.)), Decision::Accept);
    let mut t = steady();
    t.mass_tolerance = None;
    assert_eq!(t.update(sample(10000, 10.)), Decision::Accept);
    assert_eq!(t.last().unwrap().mass, 10.);
}
#[test]
fn disabled_gate_keeps_last_exposure_and_history() {
    let mut t = steady();
    t.mass_tolerance = None;
    t.update(Observation {
        exposure_ms: 1000,
        ..sample(10000, 100.)
    });
    t.mass_tolerance = Some(0.5);
    assert_eq!(t.update(sample(12000, 10.)), Decision::MassChange);
}
#[test]
fn inclusive_window_upper_median_and_jump_history() {
    let mut t = Tracker::default();
    for _ in 0..4 {
        t.update(sample(0, 100.));
    }
    assert_eq!(
        t.update(Observation {
            jump: Some(Jump {
                distance: 5.,
                average: 1.,
                tolerance: 4.
            }),
            ..sample(10, 100.)
        }),
        Decision::Jump
    );
    assert_eq!(t.update(sample(45000, 10.)), Decision::Accept);
    assert_eq!(t.update(sample(45001, 10.)), Decision::MassChange);
    let mut t = Tracker::default();
    for (i, v) in [50., 50., 50., 100., 100., 100.].into_iter().enumerate() {
        t.update(sample(i as u64, v));
    }
    assert_eq!(t.update(sample(6, 120.)), Decision::Accept);
}
#[test]
fn brighter_check_uses_raw_flux_after_rescaling() {
    let mut t = Tracker::default();
    for i in 0..=5 {
        assert_eq!(
            t.update(Observation {
                auto: true,
                ..sample(i, if i == 5 { 234. } else { 156. })
            }),
            Decision::Accept
        );
    }
}
#[test]
fn enabling_auto_after_disabled_start_clears_manual_flux() {
    let mut t = Tracker::default();
    t.mass_tolerance = None;
    for i in 0..5 {
        t.update(sample(i, 100.));
    }
    t.mass_tolerance = Some(0.5);
    assert_eq!(
        t.update(Observation {
            auto: true,
            ..sample(5, 100.)
        }),
        Decision::Accept
    );
}
