use guider_calibration::backlash::{Error::*, *};
fn positions() -> Vec<f64> {
    (0..=16).map(|i| 2. * i as f64).collect()
}
#[test]
fn terminal_lag_can_invalidate_an_apparent_half_step() {
    for (end, trial, ok) in [
        (1., 0., true),
        (2., 2., true),
        (2.5, 2.5, false),
        (2.5, 1., true),
        (1., -4., false),
    ] {
        let mut south = vec![32.];
        south.extend((1..16).map(|i| 33. - 2. * i as f64));
        south.push(end);
        let north = positions();
        let m = measure(&north, &south, 1000, 0.).unwrap();
        assert_eq!((m.steady_at, m.ms, m.px), (4, 500, 1.));
        assert!(
            (m.margin_px
                - if end == 1. {
                    2.670_583_952_803_329
                } else {
                    2.670438443600781
                })
            .abs()
                < 1e-12
        );
        assert_eq!(m.confirm(trial, 0., 2.), ok);
    }
}
#[test]
fn invalid_legs_and_trial() {
    let n = positions();
    let s: Vec<_> = n.iter().copied().rev().collect();
    assert_eq!(leg_steps(1200, 0.), 7);
    assert_eq!(leg_steps(1000, 8000.), 12);
    assert_eq!(measure(&n[..3], &s, 500, 0.).unwrap_err(), TooFewNorth);
    assert_eq!(measure(&n, &s, 0, 0.).unwrap_err(), TooFewNorth);
    assert_eq!(measure(&s, &n, 500, 0.).unwrap_err(), Erratic);
    assert_eq!(measure(&n, &s[..3], 500, 0.).unwrap_err(), TooFewSouth);
    assert_eq!(
        measure(&n, &[32., 28., 24., 20.], 500, 0.).unwrap_err(),
        Erratic
    );
    let m = measure(&n, &s, 500, 0.).unwrap();
    assert_eq!(m.ms, 0);
    assert!(!m.confirm(5., 0., 2.));
    assert_eq!(
        measure(&n[..4], &[6., 6., 6., 6., 4., 2., 0.], 500, 0.).unwrap_err(),
        TooFewNorth
    );
}
#[test]
fn noisy_or_reversing_legs_and_invalid_trial_inputs() {
    let n = [0., 10., -4., 6.];
    for end in [20., -2.] {
        assert_eq!(
            measure(&n, &[6., 4., 2., 0., end], 1000, 0.).unwrap_err(),
            Erratic
        );
    }
    let n = positions();
    let s: Vec<_> = n.iter().copied().rev().collect();
    assert_eq!(measure(&n, &s, 500, f64::NAN).unwrap_err(), Erratic);
    let m = measure(&n, &s, 500, 0.).unwrap();
    assert!(!m.confirm(0., 0., 0.));
    assert!(!m.confirm(f64::NAN, 0., 1.));
}
