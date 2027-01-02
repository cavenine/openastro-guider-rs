mod support;
use guider_image::Frame;
use guider_stars::*;
use serde_json::Value;

#[test]
fn fork_measurements() {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../verification/fixtures/stars/observed.json"
    ))
    .unwrap();
    assert_eq!(cases.as_object().unwrap().len(), 18);
    for (name, case) in cases.as_object().unwrap() {
        let a = &case["args"];
        let arg = |i: usize| a[i].as_i64().unwrap();
        let data = |field: &str| {
            Frame::new(
                arg(0) as usize,
                arg(1) as usize,
                serde_json::from_value(case[field].clone()).unwrap(),
                arg(8) as u16,
            )
            .unwrap()
        };
        let raw = (arg(11) != 0).then(|| data("raw"));
        let search = Search {
            radius: arg(4) as u32,
            mode: if arg(5) == 0 {
                Mode::Centroid
            } else {
                Mode::Peak
            },
            min_hfd: a[6].as_f64().unwrap(),
            max_hfd: a[7].as_f64().unwrap(),
            max_adu: arg(8) as u16,
            bits: arg(9) as u8,
            pedestal: arg(10) as u16,
        };
        let out = search.measure(&data("data"), raw.as_ref(), arg(2) as i32, arg(3) as i32);
        let obs = &case["observed"];
        assert_eq!(support::status_label(out.status), obs[0], "{name}");
        assert_eq!(out.found(), obs[7] == 1.0);
        for (i, (label, got)) in [
            ("x", out.x),
            ("y", out.y),
            ("peak", f64::from(out.peak)),
            ("mass", out.mass),
            ("snr", out.snr),
            ("hfd", out.hfd),
        ]
        .into_iter()
        .enumerate()
        {
            let want = if name == "flat" && label == "snr" {
                assert!(obs[i + 1].as_str().unwrap().ends_with("nan"));
                0.
            } else {
                obs[i + 1].as_f64().unwrap()
            };
            let tolerance = if label == "peak" || want == 0. {
                0.
            } else if ["field", "palomar", "simimage"].contains(&name.as_str()) {
                1e-9
            } else {
                1e-12
            };
            assert!(
                (got - want).abs() <= tolerance,
                "STAR-001 {name} {label} expected {want} got {got}"
            );
        }
    }
}

#[test]
fn annulus_and_bounds() {
    let s = Search {
        min_hfd: 0.,
        ..Search::default()
    };
    let mut pixels = vec![10; 64];
    pixels[0] = 120;
    pixels[34] = 1000;
    let f = Frame::new(4, 16, pixels, 0).unwrap();
    assert!(s.measure(&f, None, 2, 8).found());
    let dark = Frame::new(2, 2, vec![0; 4], 0).unwrap();
    assert_eq!(s.measure(&f, Some(&dark), 2, 8).status, Status::Error);
    assert_eq!(s.measure(&f, None, 2, i32::MAX).status, Status::Error);
}
#[test]
fn scattered_pixels_are_not_a_star() {
    let mut p = vec![100; 1089];
    for (i, v) in p.iter_mut().enumerate() {
        if i % 2 == 0 {
            *v = 120;
        } else {
            *v = 80;
        }
    }
    for i in [544, 541, 547, 544 + 99, 544 - 99, 544 + 68, 544 - 68] {
        p[i] = 250;
    }
    let f = Frame::new(33, 33, p, 0).unwrap();
    let star = Search::default().measure(&f, None, 16, 16);
    assert_eq!(star.status, Status::LowSnr);
    assert_eq!(star.snr, 2.9);
}
#[test]
fn calibrated_frame_retains_known_saturation() {
    let mut p = vec![500; 1089];
    p[544] = 65535;
    p[545] = 40000;
    let f = Frame::new(33, 33, p, 65535).unwrap();
    let dark = Frame::new(33, 33, vec![500; 1089], 0).unwrap();
    let (calibrated, _) = f.subtract_dark(&dark).unwrap();
    let search = Search {
        max_adu: 65535,
        min_hfd: 0.,
        ..Search::default()
    };
    let out = search.measure(&calibrated, None, 16, 16);
    assert_eq!(out.status, Status::Saturated);
    assert_eq!(out.peak, 65035);
}

#[test]
fn sparse_sky_and_equal_radius_order() {
    let mut p = vec![0; 1089];
    for (i, v) in p.iter_mut().enumerate() {
        let r2 = (i % 33).abs_diff(16).pow(2) + (i / 33).abs_diff(16).pow(2);
        if r2 <= 16 {
            *v = 1;
        }
    }
    p[544] = 64;
    p[543] = 6;
    p[545] = 6;
    p[511] = 8;
    p[577] = 8;
    let s = Search {
        min_hfd: 1.1,
        ..Search::default()
    };
    let f = Frame::new(33, 33, p.clone(), 0).unwrap();
    let out = s.measure(&f, None, 16, 16);
    assert_eq!(out.hfd, 1.);
    assert_eq!(out.status, Status::LowHfd);
    p[544 - 10] = 1;
    let f = Frame::new(33, 33, p, 0).unwrap();
    assert_eq!(s.measure(&f, None, 16, 16).status, Status::LowHfd);
}

#[test]
fn empty_search_excludes_unrelated_flux_at_the_origin() {
    let mut p = vec![0; 1089];
    p[0] = 65535;
    let f = Frame::new(33, 33, p, 65535).unwrap();
    let s = Search {
        radius: 4,
        min_hfd: 0.,
        ..Search::default()
    };
    let out = s.measure(&f, None, 22, 22);
    assert_eq!(out.status, Status::LowMass);
    assert_eq!(out.mass, 0.);
}

#[test]
fn raw_plane_takes_priority_then_mask_then_pedestal() {
    let mut p = vec![0; 1089];
    p[544] = 65535;
    let f = Frame::new(33, 33, p.clone(), 65535).unwrap();
    let s = Search {
        pedestal: 1,
        max_adu: 65535,
        min_hfd: 0.,
        ..Search::default()
    };
    assert_eq!(s.measure(&f, None, 16, 16).status, Status::Saturated);
    let unflagged = Frame::new(33, 33, p.clone(), 0).unwrap();
    assert_eq!(s.measure(&unflagged, None, 16, 16).status, Status::Ok);
    p[544] = 65534;
    let raw = Frame::new(33, 33, p, 65535).unwrap();
    assert_eq!(s.measure(&f, Some(&raw), 16, 16).status, Status::Ok);
}

#[test]
fn positive_border_response_is_not_empty() {
    let mut p = vec![0; 1089];
    p[548] = 65535;
    let frame = Frame::new(33, 33, p, 65535).unwrap();
    let search = Search {
        radius: 4,
        min_hfd: 0.,
        max_adu: 65535,
        ..Search::default()
    };
    let m = search.measure(&frame, None, 16, 16);
    assert_eq!(m.status, Status::Ok);
    assert_eq!(
        (m.x, m.y, m.peak, m.mass, m.hfd),
        (20., 16., 0, 65535., 0.5)
    );
}
