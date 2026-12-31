#![no_main]
use guider_core::assistant::{Sample, recommend};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    let mut seconds = 0;
    let samples: Vec<_> = bytes
        .chunks_exact(2)
        .take(512)
        .map(|pair| {
            seconds += 1 + u32::from(pair[0] % 90);
            Sample {
                seconds,
                dec_px: f64::from(pair[1] as i8) / 128.0,
            }
        })
        .collect();
    if let Some(result) = recommend(&samples, 3.87, 0.2) {
        assert!(result.estimate_px.is_finite());
        assert!(result.windows.len() <= samples.len());
        let mut previous = None;
        for [a, b] in result.windows {
            assert!(previous.is_none_or(|start| a > start));
            previous = Some(a);
            let range = &samples[a..=b];
            assert!(samples[b].seconds - samples[a].seconds >= 96);
            assert!(range.windows(2).all(|p| p[1].seconds - p[0].seconds <= 60));
        }
    }
});
