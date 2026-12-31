//! Optional full-size replay. Run with cargo test --release --test long_pec -- --ignored --nocapture.
use guider_algorithms::predictive_pec::{PredictivePec, Settings};
use std::f64::consts::TAU;

#[test]
#[ignore = "nine simulated hours at each cadence, run optimized"]
fn changing_worm_period_with_feedback() {
    for dt in 1..=3 {
        let mut g = PredictivePec::new(Settings::default());
        let mut applied = 0.;
        let mut energy = 0.;
        let mut samples = 0;
        for now in (0..=32400).step_by(dt) {
            // Idealized instantaneous actuation. Sample the wave at the same
            // exposure midpoint as the estimator, with no added noise.
            let t = (now as f64 - dt as f64 / 2.).max(0.);
            let period = if t < 11520. { 320. } else { 256. };
            let error = (TAU * t / period).sin() - applied;
            let correction = g.correct(now as f64, dt as f64, error, 100.);
            assert!(correction.is_finite(), "dt {dt} at {now}");
            applied += correction;
            if now >= 28800 {
                energy += error * error;
                samples += 1;
            }
            if now == 9600 || now == 32400 {
                eprintln!("dt {dt} at {now} learned {}", g.period());
                assert!((g.period() - period).abs() < 1., "cadence {dt}, time {now}");
            }
        }
        let rms = (energy / samples as f64).sqrt();
        eprintln!("dt {dt} last-hour residual RMS {rms} px");
        assert!(rms < std::f64::consts::FRAC_1_SQRT_2);
    }
}
