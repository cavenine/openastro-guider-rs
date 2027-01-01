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
        (usize::MAX, 2, vec![]),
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
