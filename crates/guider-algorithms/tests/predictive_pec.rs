use guider_algorithms::predictive_pec::*;

#[test]
fn pinned_predictions() {
    let mut g = PredictivePec::new(Settings::default());
    let trace = include_str!("../../../verification/fixtures/predictive-pec/observed.csv");
    assert_eq!(trace.lines().count(), 141);
    for (i, row) in trace.lines().enumerate() {
        let [t, x, snr, dark, want, period]: [f64; 6] = row
            .split(',')
            .map(|s| s.parse().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        match i {
            92 => g.dither(4., 2.),
            94 => g.settled(true),
            108 => g.dither(-4., 2.),
            109 => g.settled(false),
            135 => g.reset(),
            _ => (),
        }
        let got = if dark == 1. {
            g.dark(t, 5.)
        } else {
            g.correct(t, 5., x, snr)
        };
        assert!(
            (got - want).abs() < 1e-8,
            "PEC step {} expected {want} got {got}",
            i + 1
        );
        assert!(
            (g.period() - period).abs() < 1e-7,
            "period step {} expected {period} got {}",
            i + 1,
            g.period()
        );
    }
}

#[test]
fn measured_startup_and_hybrid() {
    let mut g = PredictivePec::new(Settings {
        gain: 0.5,
        minimum: 0.25,
        prediction_gain: 0.,
        inference_periods: 0.19,
        ..Settings::default()
    });
    for _ in 0..2 {
        let values = [0., 0.125, -0.125, 0.25, -0.25, 1., -1., 0., 0.5, 0.];
        for (i, x) in values.into_iter().enumerate() {
            let expected = [0., 0., 0., 0.125, -0.125, 0.5, -0.5, 0., 0.25, 0.][i];
            assert_eq!(g.correct(2. * i as f64, 2., x, 20.), expected);
        }
        assert!((g.correct(20., 2., 1., 20.) - 0.48125).abs() < 1e-14);
        g.reset();
    }
}
#[test]
fn fallback_and_settle() {
    let mut g = PredictivePec::new(Settings {
        gain: 0.5,
        ..Settings::default()
    });
    g.correct(0., 1., 0., 10.);
    g.dither(-4., 2.);
    g.settled(false);
    for t in 1..=10 {
        assert_eq!(g.correct(t as f64, 1., 0.125, 20.), 0.0625);
    }
    assert_eq!(g.correct(11., 1., 0.125, 20.), 0.);
    g.dither(4., 2.);
    g.settled(true);
    assert_eq!(g.correct(12., 1., 0.125, 20.), 0.0625);
    g.reset();
    assert_eq!(g.correct(13., 1., 0.125, 20.), 0.);
}

#[test]
fn cold_grid_silence_and_learning_threshold() {
    let mut g = PredictivePec::new(Settings {
        estimation_periods: 0.0,
        ..Settings::default()
    });
    g.settled(true);
    for i in 0..40 {
        assert_eq!(g.correct(0.4 * i as f64, 0.4, 0., 20.), 0.);
    }
    assert_eq!(g.period(), 200.);
    for learn in [false, true] {
        let mut g = PredictivePec::new(Settings {
            learn,
            estimation_periods: 0.095,
            ..Settings::default()
        });
        for i in 0..=10 {
            g.correct(2. * i as f64, 2., 1., 12.);
        }
        assert_eq!(g.period(), 200.);
        g.correct(22., 2., 1., 12.);
        assert_eq!(g.period() != 200., learn);
    }
}

#[test]
fn changing_gains_preserves_history_after_a_long_dark_session() {
    let mut g = PredictivePec::new(Settings {
        inference_periods: 200.,
        learn: false,
        ..Settings::default()
    });
    for i in 0..=8200 {
        assert_eq!(g.dark(2. * i as f64, 2.), 0.);
    }
    // Changing the gain without resetting leaves the blend halfway through
    // its ramp. Starting fresh here would produce exactly 0.5 instead.
    g.set_settings(Settings {
        gain: 0.5,
        prediction_gain: 0.,
        inference_periods: 164.01,
        ..g.settings()
    });
    assert!((g.correct(16402., 2., 1., 12.) - 0.475).abs() < 1e-14);
}

#[test]
fn stale_history_cannot_command_the_first_sample_after_a_gap() {
    for now in [5478., 78. + 10240.] {
        for measured in [true, false] {
            let mut g = PredictivePec::new(Settings {
                learn: false,
                inference_periods: 0.1,
                ..Settings::default()
            });
            for t in 0..40 {
                g.correct(2. * t as f64, 2., 0.5, 20.);
            }

            let y = if measured {
                g.correct(now, 2., 0.5, 20.)
            } else {
                g.dark(now, 2.)
            };
            assert_eq!(y, if measured { 0.3 } else { 0. });
            assert_eq!(g.correct(now + 2., 2., 0.125, 20.), 0.);
        }
    }
}

#[test]
fn gain_change_keeps_the_fitted_signal() {
    let settings = Settings {
        learn: false,
        inference_periods: 0.1,
        ..Settings::default()
    };
    let mut changed = PredictivePec::new(settings);
    let mut reference = PredictivePec::new(settings);
    for i in 0..40 {
        for g in [&mut changed, &mut reference] {
            g.correct(2. * i as f64, 2., 0.5, 20.);
        }
    }
    changed.set_settings(Settings {
        prediction_gain: 0.25,
        ..changed.settings()
    });
    let full = reference.correct(80., 2., 0., 20.);
    assert!(full.abs() > 0.01);
    assert_eq!(changed.correct(80., 2., 0., 20.), full / 2.);
}
