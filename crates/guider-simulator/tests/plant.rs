use guider_session::Config;
use guider_simulator::*;

#[test]
fn independent_fields_follow_delivered_motion() {
    let idle = Mount::default();
    let mut active = idle;
    active.apply([100, -100]);
    assert_eq!(active.field(0), [-0.4, 0.5]);
    assert_eq!(idle.field(0), [0., 0.]);
    let [x, y] = idle.field(10);
    assert!((x - 0.45).abs() < 1e-12);
    assert_eq!(y, 0.08);
    assert!((idle.field(20)[0] - 0.65).abs() < 1e-12);
    assert!((idle.field(60)[1] + 0.02).abs() < 1e-12);
}

#[test]
fn slack_carries_over_and_stiction_applies_after_take_up() {
    let mut mount = Mount::default();
    mount.apply([3, 4]);
    mount.apply([0, -5]);
    mount.apply([-4, 0]);
    mount.apply([0, -10]);
    assert_eq!(mount.field(0), [0.016, -0.02]);
    mount.apply([0, -4]);
    assert_eq!(mount.field(0)[1], 0.);
    mount.apply([0, 16]);
    assert_eq!(mount.field(0)[1], -0.02);
}

fn blank() -> Vec<u16> {
    let (w, h) = Config::REFERENCE_SIZE;
    vec![0; w * h]
}

#[test]
fn seeded_sensor_has_true_blanks_and_bounded_counts() {
    let a = Mount::default();
    let pixels = a.render(1, 7, Config::REFERENCE_SIZE);
    assert_eq!(pixels, a.render(1, 7, Config::REFERENCE_SIZE));
    assert_ne!(pixels, a.render(1, 8, Config::REFERENCE_SIZE));
    assert_eq!(a.render(80, 7, Config::REFERENCE_SIZE), blank());
    assert_eq!(a.render(81, 7, Config::REFERENCE_SIZE), blank());
    let total: i32 = pixels.iter().map(|&n| i32::from(n)).sum();
    assert!((39990..=40010).contains(&total));
}

#[test]
fn excursions_do_not_wrap_across_sensor_edges() {
    for pulse in [[5000, 0], [0, -5000]] {
        let mut m = Mount::default();
        m.apply(pulse);
        assert_eq!(m.render(0, 1, Config::REFERENCE_SIZE), blank());
    }
}
