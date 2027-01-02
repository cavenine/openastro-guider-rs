use guider_algorithms::AxisController;
use guider_algorithms::{Hysteresis, filters::*};

#[test]
fn pinned_outputs() {
    let mut a = Lowpass::new(5., 0.25);
    let mut b = Lowpass2::new(80., 0.25);
    let mut z = ZFilter::new(1., 0.1);
    let mut current = 1.;
    let trace = include_str!("../../../verification/fixtures/filters/observed.csv");
    assert_eq!(trace.lines().count(), 453);
    for (i, row) in trace.lines().enumerate() {
        let mut fields = row.split(',');
        let name = fields.next().unwrap();
        let [setting, min, x, want, count]: [f64; 5] = fields
            .map(|s| s.parse().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let got = match name {
            "id" => {
                assert_eq!(x.to_bits(), want.to_bits());
                Identity.correct(x)
            }
            "lp" => {
                a.set_settings(setting, min);
                a.correct(x)
            }
            "lp2" => {
                b.set_settings(setting, min);
                let y = b.correct(x);
                assert_eq!(b.retained(), count as usize, "row {}", i + 1);
                y
            }
            "z" => {
                if current != setting {
                    z.set_factor(setting);
                    current = setting;
                }
                z.set_min_move(min);
                z.correct(x)
            }
            _ => panic!(),
        };
        if name == "z" && want != 0. {
            assert!(
                (got - want).abs() < 1e-12,
                "row {} expected {want} got {got}",
                i + 1
            );
        } else {
            assert_eq!(got, want, "row {}", i + 1);
        }
    }
}
#[test]
fn identity_preserves_bits() {
    let mut id = Identity;
    for _ in 0..2 {
        for x in [
            0.,
            -0.,
            f64::from_bits(1),
            -f64::from_bits(1),
            f64::MAX,
            -f64::MAX,
        ] {
            assert_eq!(id.correct(x).to_bits(), x.to_bits());
        }
        id.reset();
    }
}
#[test]
fn median_then_clamp() {
    let mut a = Lowpass::new(0., 0.2);
    assert_eq!([1.; 6].map(|x| a.correct(x)), [0., 0., 0., 0., 0., 1.]);
    assert_eq!(a.correct(-1.), 1.);
    assert_eq!(a.correct(-0.5), -0.5);
    a.set_settings(5., 0.2);
    a.reset();
    assert_eq!(a.correct(-1.), -3. / 11.);
}
#[test]
fn fourth_consecutive_clamp_and_outlier_reset() {
    let mut b = Lowpass2::new(80., 0.25);
    let seq = [-1., -1., -1., 0.25, 0.25, 0.25, 0.25, 0.5];
    assert_eq!(
        seq.map(|x| (b.correct(x), b.retained())),
        [
            (-0.8, 1),
            (-0.8, 2),
            (-0.8, 3),
            (0.2, 4),
            (0.2, 5),
            (0.2, 6),
            (0.2, 0),
            (0.4, 1)
        ]
    );
    b.reset();
    assert_eq!(
        [1., 1., 1., 1., 1.25, 0.25].map(|x| b.correct(x)),
        [0.8, 0.8, 0.8, 0., 1., 0.2]
    );
}
#[test]
fn factor_assignment_always_resets() {
    let mut z = ZFilter::new(2., 0.);
    for _ in 0..2 {
        assert!((z.correct(1.) - 0.027483670999553).abs() < 1e-12);
        z.set_min_move(0.1);
        assert!((z.correct(0.) - 0.111119066113493).abs() < 1e-12);
        z.set_factor(2.);
        assert_eq!(z.correct(1.), 0.);
        z.reset();
        z.set_min_move(0.);
    }
}
#[test]
fn only_aggression_clears_hysteresis() {
    let mut h = Hysteresis::new(1., 0., 0.);
    h.correct(1.);
    h.set_history_weight(0.5);
    h.set_min_move(0.25);
    assert_eq!(h.correct(-0.25), 0.375);
    h.set_aggression(0.5);
    assert_eq!(h.correct(0.25), 0.0625);
    assert_eq!(h.correct(0.125), 0.);
}

#[test]
fn constant_signal_and_linear_drift() {
    let mut a = Lowpass::new(5., 0.5);
    let mut b = Lowpass2::new(80., 0.5);
    for _ in 0..12 {
        a.correct(1.);
        b.correct(1.);
    }
    assert_eq!(a.correct(1.), 1.);
    assert_eq!(b.correct(1.), 0.);
    b.reset();
    for i in 1..8 {
        b.correct(i as f64 * 0.1);
    }
    assert!((b.correct(0.8) - 0.64).abs() < 1e-12);
}
