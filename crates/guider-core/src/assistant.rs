//! GA-001 pilot for long, single-star observations without encoders.
//! The gap policy and coefficients are scoped to the reviewed synthetic cases.

#[derive(Clone, Copy)]
pub struct Sample {
    pub seconds: u32,
    pub dec_px: f64,
}

#[derive(Debug)]
pub struct Recommendation {
    /// Inclusive indices into the original observation.
    pub windows: Vec<[usize; 2]>,
    pub estimate_px: f64,
    pub dec_px: f64,
    pub ra_px: f64,
    pub seeing_based: bool,
}

/// Return no recommendation for invalid inputs or insufficient contiguous data.
pub fn recommend(
    samples: &[Sample],
    arcsec_per_px: f64,
    fallback_px: f64,
) -> Option<Recommendation> {
    if !arcsec_per_px.is_finite()
        || arcsec_per_px <= 0.0
        || !fallback_px.is_finite()
        || fallback_px <= 0.0
        || samples.iter().any(|s| !s.dec_px.is_finite())
        || samples
            .windows(2)
            .any(|pair| pair[1].seconds <= pair[0].seconds)
    {
        return None;
    }
    let mut windows = Vec::new();
    let mut base = 0;
    for segment in samples.chunk_by(|a, b| b.seconds - a.seconds <= 60) {
        let mut start = 0;
        let last = segment.len() - 1;
        while segment[last].seconds - segment[start].seconds >= 96 {
            let first = segment[start].seconds;
            let end =
                (start + segment[start..].partition_point(|s| s.seconds - first < 120)).min(last);
            windows.push([base + start, base + end]);
            if end == last {
                break;
            }
            let target = segment[end].seconds - 60;
            let restart = segment[..end].partition_point(|s| s.seconds <= target) - 1;
            start = restart.max(start + 1);
        }
        base += segment.len();
    }
    let estimate_px = windows
        .iter()
        .map(|&[a, b]| scatter(&samples[a..=b]))
        .reduce(f64::min)?;
    let rounded = ((estimate_px * 1.65 / 0.05).floor() + 1.0) * 0.05;
    let seeing_based = rounded * arcsec_per_px <= 1.25;
    let dec_px = if seeing_based { rounded } else { fallback_px };
    Some(Recommendation {
        windows,
        estimate_px,
        dec_px,
        ra_px: (0.65 * dec_px).max(0.1),
        seeing_based,
    })
}

fn scatter(samples: &[Sample]) -> f64 {
    let n = samples.len() as f64;
    let mean_t = samples.iter().map(|s| f64::from(s.seconds)).sum::<f64>() / n;
    let mean_y = samples.iter().map(|s| s.dec_px).sum::<f64>() / n;
    let centered = samples
        .iter()
        .map(|s| (f64::from(s.seconds) - mean_t, s.dec_px - mean_y));
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for (x, y) in centered.clone() {
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    let slope = xy / xx;
    let mut residuals = centered.map(|(x, y)| y - slope * x);
    // Retain the historical fixed denominator for this pilot pending stats-6 review.
    let mut center = residuals.next().unwrap();
    let mut fit = 0.0;
    for residual in residuals {
        let delta = residual - center;
        fit += delta * delta;
        center += delta / n;
    }
    (yy.min(fit) / (n - 1.0)).sqrt()
}
