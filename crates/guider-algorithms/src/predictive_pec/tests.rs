use super::{Grid, Model, Point, PredictivePec, Settings, grid};
use std::f64::consts::TAU;

fn point(t: f64, error: f64) -> Point {
    Point {
        t,
        error,
        variance: 1.,
    }
}

#[test]
fn independent_affine_contrast() {
    let model = Model {
        scales: [20., 10., 5.],
        amplitudes: [2., 3., 1.],
        period: 60.,
    };
    for slope in [0., 0.125] {
        let points = [0., 30., 60.].map(|t| point(t, 1. + slope * t + f64::from(t == 30.)));
        let expected = 0.7779002861055679 + 30. * slope;
        let predict = |a, b| model.difference(points.into_iter(), 3, 15., a, b).unwrap();
        assert!((predict(0., 30.) - expected).abs() < 1e-12);
        assert!((predict(30., 0.) + expected).abs() < 1e-12);
    }
}

#[test]
fn long_sessions_follow_the_new_period() {
    let reference = include_str!("../../../../verification/fixtures/rollover/observed.csv");
    assert_eq!(reference.lines().count(), 3);
    for (i, line) in reference.lines().enumerate() {
        let [dt, count, old]: [f64; 3] = line
            .split(',')
            .map(|x| x.parse().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        assert_eq!(dt, (i + 1) as f64);
        assert_eq!(count, 8192.);
        assert!((old - 256.).abs() > 60.);
        let mut grid = Grid::default();
        for t in (0..=32400).step_by(dt as usize) {
            let period = if t < 11520 { 320. } else { 256. };
            let mut p = point(t as f64, (TAU * t as f64 / period).sin());
            p.variance = (2.1752_f64 / (100. - 3.3) + 0.5).powi(2);
            grid.push(p);
            assert_eq!(grid.cells.len(), (1 + t / 5).min(2048));
            assert_eq!(grid.cells.back().unwrap().t, (t / 5 * 5) as f64 - 2.5);
            if t == 9600 || t == 32400 {
                let estimate = grid.estimate().unwrap();
                eprintln!("cadence {dt} s at {t} s estimated {estimate} s");
                assert!((estimate - period).abs() < 1.);
            }
        }
        let model = Model {
            period: 256.,
            ..Model::default()
        };
        let change = model
            .difference(grid.cells.iter().copied(), 100, 32401., 32400., 32402.)
            .unwrap();
        let wave = |t: f64| (TAU * t / 256.).sin();
        assert!(
            (change - (wave(32402.) - wave(32400.))).abs() < 0.01,
            "{change}"
        );
    }
}

#[test]
fn interpolation_irregular_sampling_and_projection() {
    for (period, duration, n) in [(317., 2345., 527), (300., 20000., 8192), (300., 1500., 600)] {
        let mut grid = Grid::default();
        for i in 0..=n {
            let u = i as f64 / n as f64;
            let t = if n == 8192 {
                duration * (u.min(0.5) / 3. + (u - 0.5).max(0.) * 5. / 3.) + 0.5 * (i as f64).sin()
            } else {
                duration * u
            };
            let noise = if n == 600 {
                5. * (TAU * t / 26.).sin()
            } else {
                0.
            };
            grid.push(point(t, 50. * (TAU * t / period).sin() + noise));
        }
        let estimate = grid.estimate().unwrap();
        assert!((estimate - period).abs() < 1., "{estimate}");
        if n == 600 {
            let model = Model {
                period: estimate,
                scales: [500., 10., 5.],
                amplitudes: [10., 10., 1.],
            };
            let change = model
                .difference(grid.cells.iter().copied(), 100, 1501.5, 1500., 1503.)
                .unwrap();
            assert!(
                (change - 50. * (TAU * 3. / 300.).sin()).abs() < 0.3,
                "{change}"
            );
        }
    }
}
#[test]
fn drift_over_a_full_period() {
    let model = Model {
        period: 300.,
        scales: [500., 10., 5.],
        amplitudes: [1e-10, 10., 1e-10],
    };
    let mut grid = Grid::default();
    for t in (0..=900).step_by(3) {
        let t = t as f64;
        grid.push(point(t, 50. * (TAU * t / 300.).sin() + 0.25 * t));
    }
    let delta = model
        .difference(grid.cells.iter().copied(), 2000, 1050., 900., 1200.)
        .unwrap();
    assert!((delta - 75.).abs() < 0.2, "{delta}");
}
#[test]
fn grid_boundaries_and_interruptions() {
    let mut grid = Grid::default();
    assert!(grid.estimate().is_none());
    for t in [0., 2., 5.] {
        grid.push(point(t, t));
    }
    assert_eq!(grid.cells[1].error, 1.9);
    grid.push(point(1., 100.));
    assert_eq!(grid.cells.len(), 2);
    grid.push(point(50000., 0.));
    assert!(grid.cells.is_empty());
    for i in 1..=30 {
        grid.push(point(50000. + 5. * i as f64, 0.));
    }
    assert!(grid.estimate().is_none());
}
#[test]
fn dark_threshold_and_dither_phase() {
    let mut g = PredictivePec::new(Settings {
        learn: false,
        inference_periods: 0.095,
        ..Settings::default()
    });
    for i in 0..10 {
        g.correct(i as f64 * 2., 2., 0.5, 20.);
    }
    assert_eq!(g.dark(20., 2.), 0.);
    assert!(g.dark(22., 2.).abs() > 0.01);
    g.settled(true);
    assert_eq!(g.countdown, 0);
    g.dither(4., 2.);
    assert_eq!(g.gear_shift, 2.);
    g.dither(-4., 2.);
    assert_eq!(g.gear_shift, 0.);
    g.reset();
    assert_eq!(g.countdown, 0);
}

#[test]
fn backwards_after_crossing_does_not_revisit_partial_cell() {
    let mut grid = Grid::default();
    for (t, x) in [(0., 0.), (8., 0.), (6., 10.), (10., 0.)] {
        grid.push(point(t, x));
    }
    assert_eq!(grid.cells[2].error, 0.);
}

#[test]
fn flat_and_edge_peaks() {
    assert_eq!(grid::peak_offset(1., 1.), 0.);
    assert!((grid::peak_offset(0.25, 0.75) - 0.25).abs() < 1e-15);
    let mut grid = Grid::default();
    for i in 0..64 {
        grid.cells.push_back(point(5. * i as f64, (-1_f64).powi(i)));
    }
    assert_eq!(grid.estimate(), Some(10.));
    for (i, p) in grid.cells.iter_mut().enumerate() {
        p.error = (TAU * (i as f64 - 31.5) / 128.).cos();
    }
    assert_eq!(grid.estimate(), Some(320.));
}

#[test]
fn reset_after_gap_uses_gear_time_since_previous_midpoint() {
    for (now, shift, reset) in [
        (5477., 0., false),
        (5478., 0., true),
        (5476., 2., true),
        (5478., -1., false),
    ] {
        for measured in [false, true] {
            let mut g = PredictivePec::new(Settings {
                learn: false,
                inference_periods: 0.1,
                ..Settings::default()
            });
            for i in 0..40 {
                g.correct(2. * i as f64, 2., 0.5, 20.);
            }
            if shift != 0. {
                g.dither(shift, 1.);
            }
            let y = if measured {
                g.correct(now, 2., 0.5, 20.)
            } else {
                g.dark(now, 2.)
            };
            if reset {
                assert_eq!(y, if measured { 0.3 } else { 0. });
                assert_eq!(g.samples, 1);
            } else {
                assert_eq!(g.samples, 41);
            }
        }
    }
}
