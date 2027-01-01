use guider_calibration::{Vec2, fit::*};
fn legs(slack: f64, east: bool, drift: Vec2) -> Vec<Sample> {
    (0..=12)
        .map(|n| {
            let i = n as f64;
            let t = 1500. * i + 50. * i * i;
            let pulse = if n <= 8 {
                500. * i
            } else {
                4000. - 1000. * (i - 8.)
            };
            let axis = if n <= 8 {
                pulse
            } else {
                (pulse + slack).min(4000.)
            };
            let moved = if east { (axis - slack).max(0.) } else { axis };
            Sample {
                pulse_ms: pulse,
                time_ms: t,
                position: Vec2(100., 80.) + Vec2(0.004, -0.003) * moved + drift * t,
            }
        })
        .collect()
}
#[test]
fn separates_drift_and_slack() {
    let d = Vec2(0.0001, -0.00005);
    for east in [false, true] {
        for slack in [0., 800., 2000.] {
            let s = legs(slack, east, d);
            let fit = fit_ra(&s, east).unwrap();
            assert_eq!(fit.backlash_ms, slack);
            for (a, b) in [(fit.drift, d), (fit.motion, Vec2(0.004, -0.003))] {
                assert!((a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-12);
            }
        }
    }
}
#[test]
fn reject_unreliable_fits() {
    let mut s = legs(0., false, Vec2::default());
    assert!(fit_ra(&[], false).is_none());
    assert!(fit_ra(&s[..11], false).is_none());
    assert!(fit_ra(&legs(2400., false, Vec2::default()), false).is_none());
    assert!(fit_ra(&legs(2400., true, Vec2(0.0001, -0.00005)), true).is_none());
    assert!(fit_ra(&legs(0., false, Vec2(0.001, 0.)), false).is_none());
    for a in &mut s {
        a.time_ms = 1.;
    }
    assert!(fit_ra(&s, false).is_none());
}
#[test]
fn repeated_peak_and_flat_candidate() {
    let mut s = legs(0., true, Vec2::default());
    s.drain(1..5);
    s.remove(5);
    assert!(fit_ra(&s, true).is_some());
    s[5] = s[4];
    assert!(fit_ra(&s, true).is_some());
    s[3].position.1 = f64::NAN;
    assert!(fit_ra(&s, true).is_none());
}
