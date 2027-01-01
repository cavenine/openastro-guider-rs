use guider_image::{Frame, ImageError};
use serde_json::Value;

fn cases() -> (Value, Value) {
    let cases: Value = serde_json::from_str(include_str!(
        "../../../verification/fixtures/image/cases.json"
    ))
    .unwrap();
    let expected: Value = serde_json::from_str(include_str!(
        "../../../verification/fixtures/image/observed.json"
    ))
    .unwrap();
    assert_eq!(cases.as_object().unwrap().len(), 10);
    assert_eq!(
        cases.as_object().unwrap().keys().collect::<Vec<_>>(),
        expected.as_object().unwrap().keys().collect::<Vec<_>>()
    );
    (cases, expected)
}
fn frame(rows: &Value, limit: u16) -> Frame {
    let rows: Vec<Vec<u16>> = serde_json::from_value(rows.clone()).unwrap();
    Frame::new(rows[0].len(), rows.len(), rows.concat(), limit).unwrap()
}
fn compare(name: &str, op: &str, out: &Frame, expected: &Value) {
    let want: Vec<u16> = serde_json::from_value(expected[name][op].clone()).unwrap();
    assert_eq!(out.pixels().len(), want.len(), "{name} {op} size");
    for (i, (&got, want)) in out.pixels().iter().zip(want).enumerate() {
        assert_eq!(
            got,
            want,
            "{name} {op} pixel ({},{}) expected {want} got {got}",
            i % out.width(),
            i / out.width()
        );
    }
}

#[test]
fn dark_correction() {
    let (inputs, expected) = cases();
    for name in ["pedestal", "clip", "saturation"] {
        let case = &inputs[name];
        let light = frame(&case["light"], case["limit"].as_u64().unwrap() as u16);
        let dark = frame(&case["dark"], 0);
        let (out, pedestal) = light.subtract_dark(&dark).unwrap();
        assert_eq!(
            pedestal,
            expected[name]["pedestal"][0].as_u64().unwrap() as u16
        );
        assert_eq!((out.width(), out.height()), (2, 2));
        compare(name, "corrected", &out, &expected);
        assert_eq!(out.saturated(), light.saturated());
        if name == "saturation" {
            assert_eq!(out.saturated(), [false, true, true, false]);
            assert!(out.pixels().iter().all(|&px| px < 60000));
        }
    }
}
#[test]
fn invalid_geometry_is_rejected_before_indexing() {
    for (w, h, pixels) in [
        (0, 1, vec![]),
        (1, 0, vec![]),
        (usize::MAX, 2, vec![1]),
        (2, 2, vec![1; 3]),
        (1, 1, vec![1; 2]),
    ] {
        assert_eq!(Frame::new(w, h, pixels, 0), Err(ImageError::Geometry));
    }
    let light = Frame::new(2, 1, vec![65535, 0], 0).unwrap();
    assert_eq!(light.saturated(), [false, false]);
    let dark = Frame::new(1, 2, vec![0, 0], 0).unwrap();
    assert_eq!(light.subtract_dark(&dark), Err(ImageError::DarkSize));
}
#[test]
fn crop_uses_local_medians_and_preserves_raw_mask() {
    let light = Frame::new(3, 2, vec![500, 10, 60000, 500, 20, 1], 60000).unwrap();
    let dark = Frame::new(3, 2, vec![0, 100, 0, 0, 40, 60], 0).unwrap();
    for (x, y, w, h) in [
        (0, 0, 0, 1),
        (0, 0, 1, 0),
        (usize::MAX, 0, 1, 1),
        (1, usize::MAX, 1, 2),
        (2, 1, 2, 1),
        (0, 1, 1, 2),
    ] {
        assert_eq!(light.crop(x, y, w, h), Err(ImageError::Region));
    }
    let region = light.crop(1, 0, 2, 2).unwrap();
    let (out, pedestal) = region
        .subtract_dark(&dark.crop(1, 0, 2, 2).unwrap())
        .unwrap();
    assert_eq!(pedestal, 40);
    assert_eq!(out.pixels(), [0, 60040, 20, 0]);
    assert_eq!(out.saturated(), [false, true, false, false]);
}

fn sample(case: &Value) -> Frame {
    let limit = case["limit"].as_u64().unwrap() as u16;
    let data = match case["sample"].as_str() {
        Some("palomar.json") => include_str!("../../../verification/fixtures/image/palomar.json"),
        Some("aspen.json") => include_str!("../../../verification/fixtures/image/aspen.json"),
        Some("field.json") => include_str!("../../../verification/fixtures/image/field.json"),
        None => return frame(&case["light"], limit),
        _ => panic!("unknown sample"),
    };
    frame(&serde_json::from_str(data).unwrap(), limit)
}

#[test]
fn spatial_kernels() {
    let (inputs, expected) = cases();
    let mut bins = 0;
    for (name, case) in inputs.as_object().unwrap() {
        let light = sample(case);
        for (op, out) in [("mean", light.mean2()), ("median", light.median3())] {
            compare(name, op, &out, &expected);
            assert_eq!(out.saturated(), light.saturated());
        }
        for factor in 2..=4 {
            let op = format!("bin{factor}");
            if !expected[name][&op].is_null() {
                let out = light.bin(factor).unwrap();
                assert_eq!(
                    (out.width(), out.height()),
                    (light.width() / factor, light.height() / factor)
                );
                compare(name, &op, &out, &expected);
                bins += 1;
            }
        }
    }
    assert_eq!(bins, 12);
}

#[test]
fn odd_sizes_drop_partial_blocks_without_row_shear() {
    for factor in 1..=4 {
        for width in factor..=14 {
            for height in factor..=13 {
                let values = (0..width * height).map(|i| i as u16).collect();
                let source = Frame::new(width, height, values, 1).unwrap();
                let out = source.bin(factor).unwrap();
                let (w, h) = (width / factor, height / factor);
                assert_eq!((out.width(), out.height()), (w, h));
                for (i, &got) in out.pixels().iter().enumerate() {
                    let origin = i / w * factor * width + i % w * factor;
                    let want = origin + (factor - 1) * (width + 1) / 2;
                    assert_eq!(got as usize, want, "{width} by {height} / {factor} at {i}");
                }
            }
        }
    }
    let frame = Frame::new(3, 3, (1..=9).collect(), 5).unwrap();
    let out = frame.bin(2).unwrap();
    assert_eq!(out.pixels(), [3]);
    assert_eq!(out.saturated(), [true]);
    assert_eq!(frame.bin(4), Err(ImageError::Bin));
    for factor in [0, 5, usize::MAX] {
        assert_eq!(frame.bin(factor), Err(ImageError::Bin));
    }
    assert_eq!(
        Frame::new(4, 1, vec![65535; 4], 0).unwrap().bin(2),
        Err(ImageError::Bin)
    );
    let bright = Frame::new(4, 4, vec![65535; 16], 0).unwrap();
    assert_eq!(bright.bin(4).unwrap().pixels(), [65535]);
    assert_eq!(bright.median3(), bright);
}

#[test]
fn narrow_filters_and_mask_footprints() {
    for (w, h) in [(1, 3), (3, 1)] {
        let input = Frame::new(w, h, vec![0, 65535, 2], 65535).unwrap();
        assert_eq!(input.mean2().pixels(), [32767, 32768, 2]);
        assert_eq!(input.median3().pixels(), [32767, 2, 32768]);
    }
    let f = Frame::new(5, 2, vec![0, 0, 0, 0, 999, 0, 999, 0, 0, 999], 999).unwrap();
    assert_eq!(f.bin(2).unwrap().saturated(), [true, false]);
}

#[test]
fn historical_baselines_and_ordered_repairs() {
    let (inputs, expected) = cases();
    for name in ["aspen", "palomar", "field", "tied"] {
        let source = sample(&inputs[name]);
        let baseline = source.defect_baseline();
        compare(name, "baseline", &baseline, &expected);
        // C++ compares by residual only. Reconstruct the missing coordinates
        // independently so changes to this historical failure remain visible.
        let mut first = std::collections::BTreeMap::new();
        for (i, (&raw, &local)) in source.pixels().iter().zip(baseline.pixels()).enumerate() {
            if raw > local {
                first.entry(raw - local).or_insert(i);
            }
        }
        let indexes: Vec<usize> =
            serde_json::from_value(expected[name]["positive_set"].clone()).unwrap();
        assert_eq!(first.into_values().collect::<Vec<_>>(), indexes);
    }
    for name in ["repair", "palomar"] {
        let source = sample(&inputs[name]);
        let defects: Vec<(usize, usize)> =
            serde_json::from_value(inputs[name]["defects"].clone()).unwrap();
        let (result, pedestal) = source.calibrate(Some(&source), Some(&defects)).unwrap();
        assert_eq!(pedestal, 0);
        compare(name, "repaired", &result, &expected);
        assert_eq!(result.saturated(), source.saturated());
    }
}

#[test]
fn tied_residuals_and_independent_aggression() {
    let (inputs, _) = cases();
    let dark = sample(&inputs["tied"]);
    assert_eq!(dark.defect_map(50, 50).unwrap(), [(0, 0), (15, 1)]);
    assert!(dark.defect_map(100, 0).unwrap().is_empty());
    assert_eq!(dark.defect_map(101, 50), Err(ImageError::Aggression));
    assert_eq!(dark.defect_map(50, 101), Err(ImageError::Aggression));

    let mut p = vec![100; 49];
    for (index, v) in [
        (5, 0),
        (6, 0),
        (7, 180),
        (8, 180),
        (9, 130),
        (10, 30),
        (11, 101),
    ] {
        p[index] = v;
    }
    let mixed = Frame::new(7, 7, p, 0).unwrap();
    let cold = [(3, 1), (5, 0), (6, 0)];
    let hot = [(2, 1), (0, 1), (1, 1)];
    assert_eq!(mixed.defect_map(100, 0).unwrap(), cold);
    assert_eq!(mixed.defect_map(0, 100).unwrap(), hot);
    assert_eq!(mixed.defect_map(100, 100).unwrap(), [cold, hot].concat());
    // Sample SD of [0,0,3] is sqrt(3). At 40%, floor(s*2^0.6)=2.
    let small = Frame::new(3, 1, vec![0, 0, 3], 0).unwrap();
    assert_eq!(small.defect_map(0, 40).unwrap(), [(2, 0)]);
    assert!(small.defect_map(0, 29).unwrap().is_empty());
}

#[test]
fn calibration_precedence_and_boundaries() {
    let one = Frame::new(1, 1, vec![65535], 65535).unwrap();
    assert_eq!(one.defect_baseline(), one);
    assert!(one.defect_map(50, 50).unwrap().is_empty());
    assert_eq!(one.calibrate(None, Some(&[(0, 0)])).unwrap().0, one);
    let narrow = Frame::new(2, 1, vec![1, 20], 0).unwrap();
    assert_eq!(narrow.calibrate(None, None).unwrap().0, narrow);
    assert_eq!(
        narrow.calibrate(Some(&narrow), None).unwrap().0.pixels(),
        [0, 0]
    );
    assert_eq!(
        narrow.calibrate(Some(&narrow), Some(&[])).unwrap().0,
        narrow
    );
    assert_eq!(
        narrow
            .calibrate(None, Some(&[(2, 0), (0, 1), (0, 0)]))
            .unwrap()
            .0
            .pixels(),
        [20, 20]
    );
}

#[test]
fn selection_boundaries_and_extreme_counts() {
    // SD=sqrt(3), so a=35 gives floor(s*2^0.9)=3, inclusive.
    let dark = Frame::new(3, 1, vec![0, 0, 3], 0).unwrap();
    assert_eq!(dark.defect_map(0, 35).unwrap(), [(2, 0)]);
    // SD=approx 9.85. A residual of one equals the strict candidate floor.
    let limit = Frame::new(4, 1, vec![0, 0, 1, 20], 0).unwrap();
    assert_eq!(limit.defect_map(100, 100).unwrap(), [(3, 0)]);
    for v in [0, 255, 256, 65535] {
        let flat = Frame::new(33, 33, vec![v; 33 * 33], 0).unwrap();
        assert_eq!(flat.defect_baseline(), flat);
        assert!(flat.defect_map(100, 100).unwrap().is_empty());
    }
}

#[test]
fn dark_selection_matches_two_pass_calculation() {
    let (inputs, expected) = cases();
    for name in ["aspen", "field", "palomar"] {
        let source = sample(&inputs[name]);
        let n = source.pixels().len() as f64;
        let mean = source.pixels().iter().map(|&x| f64::from(x)).sum::<f64>() / n;
        let sd = (source
            .pixels()
            .iter()
            .map(|&x| (f64::from(x) - mean).powi(2))
            .sum::<f64>()
            / (n - 1.))
            .sqrt();
        let baseline: Vec<u16> =
            serde_json::from_value(expected[name]["baseline"].clone()).unwrap();
        for (cold, hot) in [(0, 100), (50, 50), (70, 30), (100, 0)] {
            let mut want = Vec::new();
            for (i, (&v, &local)) in source.pixels().iter().zip(&baseline).enumerate() {
                let d = i32::from(v) - i32::from(local);
                let a = if d < 0 { cold } else { hot };
                let sigma = 2.0_f64.powf(3. - 6. * f64::from(a) / 100.);
                if d.abs() > (sd / 8.) as i32 && d.abs() >= (sd * sigma) as i32 {
                    want.push((d > 0, d.abs(), i));
                }
            }
            want.sort();
            let coords: Vec<_> = want
                .iter()
                .map(|&(_, _, i)| (i % source.width(), i / source.width()))
                .collect();
            assert_eq!(
                source.defect_map(cold, hot).unwrap(),
                coords,
                "{name} at {cold}/{hot}"
            );
        }
    }
}

#[test]
fn integer_sigma_is_independent_of_pixel_order() {
    // Mean 9.5, sum of squared deviations 27, sample SD exactly 3.
    // Median 11 gives two qualifying cold deviations and a rejected +2.
    for offset in [0, 65522] {
        for (data, want) in [
            ([7, 7, 11, 13], [(0, 0), (1, 0)]),
            ([13, 11, 7, 7], [(0, 1), (1, 1)]),
            ([7, 13, 11, 7], [(0, 0), (1, 1)]),
        ] {
            let frame = Frame::new(2, 2, data.map(|x| x + offset).to_vec(), 0).unwrap();
            assert_eq!(frame.defect_map(50, 50).unwrap(), want);
        }
    }
}
