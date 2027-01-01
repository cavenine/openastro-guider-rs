use guider_calibration::*;
#[test]
fn reviewed_axes() {
    let csv = include_str!("../../../verification/fixtures/calibration/axes.csv");
    for (i, line) in csv.lines().skip(1).enumerate() {
        let a: Vec<f64> = line.split(',').map(|s| s.parse().unwrap()).collect();
        let axes = Axes::new(a[0].to_radians(), a[1].to_radians(), 0.01, 0.02).unwrap();
        let mount = axes.to_mount(Vec2(a[2], a[3]));
        let camera = axes.to_camera(mount);
        let ms = axes.correction_ms(mount).unwrap();
        for (k, actual) in [
            mount.0,
            mount.1,
            ms.0 as f64,
            ms.1 as f64,
            camera.0,
            camera.1,
        ]
        .into_iter()
        .enumerate()
        {
            let expected = a[(k + 2) % 6 + 2];
            assert!(
                (actual - expected).abs() < 1e-12,
                "CAL-001 row {} expected {expected} got {actual}",
                i + 1
            );
        }
    }
}
#[test]
fn invalid_and_saturation() {
    for args in [[f64::NAN, 1., 1., 1.], [0., 1., 0., 1.], [0., 1., 1., -1.]] {
        let [a, b, c, d] = args;
        assert!(Axes::new(a, b, c, d).is_none());
    }
    let axes = Axes::new(0., 1., 1., 1.).unwrap();
    assert_eq!(axes.correction_ms(Vec2(f64::NAN, 0.)), None);
    assert_eq!(axes.correction_ms(Vec2(-0.5, 1e20)), Some((-1, i32::MAX)));
}
#[test]
fn camera_displacements_preserve_origin_and_scale() {
    let origin = Vec2(100., 50.);
    for deg in -180..=180 {
        let ra = (deg as f64).to_radians();
        for skew in [-95_f64, -85., 85., 95.] {
            let dec = ra + skew.to_radians();
            let a = Axes::new(ra, dec, 0.02, 0.01).unwrap();
            assert_eq!(a.radians(), Vec2(ra, dec));
            assert_eq!(a.px_per_ms(), Vec2(0.02, 0.01));
            let end = origin + Vec2(ra.cos(), ra.sin()) * 10.;
            let m = a.to_mount(end - origin);
            assert!((m.0 - 10.).abs() < 1e-12 && m.1.abs() < 1e-12);
            assert_eq!(a.mirrored(), skew < 0.);
        }
    }
}
#[test]
fn mirrored_only_beyond_tie() {
    for (angle, mirrored) in [
        (-1e-9, true),
        (1e-9, false),
        (std::f64::consts::PI + 1e-9, true),
        (std::f64::consts::PI - 1e-9, false),
    ] {
        assert_eq!(Axes::new(0., angle, 1., 1.).unwrap().mirrored(), mirrored);
    }
}
