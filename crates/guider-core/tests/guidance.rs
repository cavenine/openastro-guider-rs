use guider_core::guidance::*;
#[test]
fn signed_demands() {
    let axes = Axes::new(0., std::f64::consts::FRAC_PI_2, 0.004, 0.005).unwrap();
    let mut p = Policy {
        ra_ms: 300,
        dec_ms: 250,
        mode: DecMode::Auto,
    };
    for (x, y, raw, limited) in [
        (0.4, 0.6, (100, 120), (100, 120)),
        (-0.8, -0.6, (-200, -120), (-200, -120)),
        (2., -2., (500, -400), (300, -250)),
        (-1.6, 1.8, (-400, 360), (-300, 250)),
    ] {
        let plan = p.plan(axes, Vec2(x, y)).unwrap();
        assert_eq!(
            plan,
            Plan {
                requested: raw,
                limited
            }
        );
    }
    p.ra_ms = 30000;
    for (mode, y, expected) in [
        (DecMode::North, 1., 0),
        (DecMode::North, -1., -200),
        (DecMode::South, -1., 0),
        (DecMode::South, 1., 200),
        (DecMode::Off, 1., 0),
    ] {
        p.mode = mode;
        assert_eq!(
            p.plan(axes, Vec2(200., y)).unwrap().limited,
            (25000, expected)
        );
    }
    assert!(p.plan(axes, Vec2(f64::NAN, 0.)).is_none());
}
#[test]
fn settle_drops_and_loss() {
    let spec = Settle {
        radius: 1.,
        hold_ms: 2000,
        timeout_ms: 4000,
    };
    let mut s = spec.begin(0);
    assert_eq!(s.observe(1000, Observation::Error(1.)), None);
    assert_eq!(s.observe(3000, Observation::Drop), None);
    assert_eq!(s.observe(4000, Observation::Error(0.)), Some(true));
    assert_eq!(s.counts(), (3, 1));
    let mut s = spec.begin(0);
    for (time, frame) in [
        (500, Observation::Error(0.)),
        (1000, Observation::Lost),
        (2000, Observation::Error(2.)),
        (3000, Observation::Error(0.)),
    ] {
        assert_eq!(s.observe(time, frame), None);
    }
    assert_eq!(s.observe(4000, Observation::Error(0.)), Some(false));
}
#[test]
fn controller_reset_and_mirrored_step() {
    let mut pair = Profile::RedCat.build();
    let d = Vec2(1., 1.);
    let first = pair.correct(d);
    assert_ne!(first, pair.correct(d));
    pair.reset();
    assert_eq!(pair.correct(d), first);
    let a = Axes::new(0., 1.57, 1., 1.).unwrap();
    let choose = |prior, step, max| dither(a, Vec2(9., 5.), (10, 10), prior, step, max);
    let o = Vec2::default();
    assert_eq!(choose(o, Vec2(2., 1.), 2.).unwrap().1, Vec2(-2., 1.));
    assert_eq!(choose(Vec2(0., 3.), d, 1.).unwrap().1, Vec2(-1., -1.));
    assert!(choose(o, Vec2(1., 8.), 8.).is_none());
    assert!(choose(o, d, 0.).is_none());
    assert!(choose(o, d, f64::NAN).is_none());
    assert!(choose(Vec2(0., 10.), Vec2(0., -1.), 1.).is_some());
}
#[test]
fn recorded_pulse_demands() {
    let axes = Axes::new(0., std::f64::consts::FRAC_PI_2, 0.004, 0.005).unwrap();
    let policy = Policy {
        ra_ms: 300,
        dec_ms: 250,
        mode: DecMode::Auto,
    };
    let lock = Vec2(16., 16.);
    let mut tracker = Primary::new(
        Search {
            radius: 4,
            min_hfd: 0.,
            max_hfd: 99.,
            max_adu: 65535,
            ..Default::default()
        },
        lock,
    );
    let mut controller = Profile::Identity.build();
    controller.reset();
    let mut observed = include_str!("../../../verification/fixtures/session/observed.txt").lines();
    let mut count = 0;
    for line in include_str!("../../../verification/fixtures/session/frames.txt").lines() {
        let mut words = line.split_whitespace();
        let now = words.next().unwrap().parse().unwrap();
        let frame = Frame::new(33, 33, words.map(|p| p.parse().unwrap()).collect(), 65535).unwrap();
        count += 1;
        let pos = tracker.measure(now, 1000, &frame);
        if now == 9000 {
            assert!(pos.is_none());
            continue;
        }
        let pos = pos.unwrap();
        let v = axes.to_mount(pos - lock);
        let a: Vec<f64> = observed
            .next()
            .unwrap()
            .split_whitespace()
            .map(|p| p.parse().unwrap())
            .collect();
        assert_eq!(a[0], now as f64);
        for (k, actual) in [pos.0, pos.1, v.0, v.1].into_iter().enumerate() {
            assert!(
                (a[k + 1] - actual).abs() < 1e-12,
                "SESSION-001 {now} column {k} expected {} got {actual}",
                a[k + 1]
            );
        }
        let plan = policy.plan(axes, controller.correct(v)).unwrap();
        assert_eq!(plan.requested, (a[5] as i32, a[6] as i32));
        assert_eq!(plan.limited, (a[7] as i32, a[8] as i32));
    }
    assert_eq!(count, 6);
    assert!(observed.next().is_none());
}
