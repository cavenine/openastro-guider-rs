//! Same 50 × 50 pixels and fixed seed for all three finders.
mod support;
use guider_image::Frame;
use guider_stars::Search;
use serde_json::{Value, json};

fn measure(bytes: &[u8], mask: bool) -> Vec<Value> {
    assert_eq!(bytes.len() % 5000, 0);
    let search = Search {
        radius: 10,
        min_hfd: 0.,
        max_hfd: 99.,
        max_adu: 65535,
        ..Default::default()
    };
    bytes
        .as_chunks::<5000>()
        .0
        .iter()
        .map(|pixels| {
            let counts = pixels
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            let frame = Frame::new(50, 50, counts, 65535).unwrap();
            let frame = if mask {
                frame.calibrate(None, Some(&[(35, 27)])).unwrap().0
            } else {
                frame
            };
            let star = search.measure(&frame, None, 25, 25);
            json!([
                support::status_label(star.status),
                star.x,
                star.y,
                star.peak,
                star.mass,
                star.snr,
                star.hfd,
                u8::from(star.found())
            ])
        })
        .collect()
}

#[test]
fn guide_star_sequence() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/fixtures/desi");
    let bytes = std::fs::read(root.join("sample.u16le")).expect("DESI-001 guide cutouts");
    let reference: Vec<Value> =
        serde_json::from_slice(&std::fs::read(root.join("fork.json")).unwrap()).unwrap();
    let rows = measure(&bytes, false);
    assert_eq!(rows.len(), 120);
    assert_eq!(reference.len(), rows.len());
    for (row, r) in rows.iter().zip(reference) {
        let key = &r[0];
        let expected = &r[1];
        assert_eq!(row[0], expected[0], "DESI-001 {key} status");
        for (i, field) in ["x", "y", "peak", "mass", "snr", "hfd", "found"]
            .iter()
            .enumerate()
        {
            let want = expected[i + 1].as_f64().unwrap();
            let actual = row[i + 1].as_f64().unwrap();
            let tol = if matches!(*field, "peak" | "found") || want == 0. {
                0.
            } else {
                1e-9
            };
            assert!(
                (actual - want).abs() <= tol,
                "DESI-001 {key} {field} expected {want} got {actual}"
            );
        }
    }
}

#[test]
#[ignore = "scripts/desi.py supplies all 1452 guide cutouts"]
fn full_sequence() {
    let dir = std::path::PathBuf::from(std::env::var_os("DESI_WORK").unwrap());
    let bytes = std::fs::read(dir.join("all.u16le")).unwrap();
    assert_eq!(bytes.len(), 1452 * 5000);
    let rows = measure(&bytes, false);
    // GUIDE2_0 is the third of the twelve regions in lexicographic order.
    let selected: Vec<u8> = bytes
        .as_chunks::<5000>()
        .0
        .iter()
        .skip(2)
        .step_by(12)
        .flatten()
        .copied()
        .collect();
    let masked = measure(&selected, true);
    assert_eq!(masked.len(), 121);
    std::fs::write(
        dir.join("masked.json"),
        serde_json::to_vec(&masked).unwrap(),
    )
    .unwrap();
    std::fs::write(dir.join("rust.json"), serde_json::to_vec(&rows).unwrap()).unwrap();
}

#[test]
fn single_pixel_control() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../verification/fixtures/desi");
    let bytes = std::fs::read(root.join("sample.u16le")).unwrap();
    let ids: Vec<Value> =
        serde_json::from_slice(&std::fs::read(root.join("fork.json")).unwrap()).unwrap();
    let cases: Vec<Value> =
        serde_json::from_slice(&std::fs::read(root.join("corrections.json")).unwrap()).unwrap();
    assert_eq!(cases.len(), 4);
    for case in cases {
        let i = ids.iter().position(|r| r[0] == case[0]).unwrap();
        let corrected = measure(&bytes[i * 5000..(i + 1) * 5000], true);
        let star = &corrected[0];
        assert_eq!(star[0], "Ok");
        for axis in [1, 2] {
            let expected = case[2][axis].as_f64().unwrap();
            let actual = star[axis].as_f64().unwrap();
            assert!(
                (actual - expected).abs() <= 1e-9,
                "DESI-002 {} axis {axis} expected {expected} got {actual}",
                case[0]
            );
        }
        let distance = |s: &Value| {
            (s[1].as_f64().unwrap() - case[1][0].as_f64().unwrap())
                .hypot(s[2].as_f64().unwrap() - case[1][1].as_f64().unwrap())
        };
        assert!(distance(star) < distance(&ids[i][1]));
        println!(
            "{} {:.4} to {:.4} px",
            case[0],
            distance(&ids[i][1]),
            distance(star)
        );
    }
}
