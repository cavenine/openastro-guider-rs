//! Separate pulse response and linear drift over the West and East legs.
use crate::Vec2;
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Cumulative accepted West minus East pulse duration.
    pub pulse_ms: f64,
    pub time_ms: f64,
    pub position: Vec2,
}
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    /// Camera pixels per West pulse ms and per elapsed ms, respectively.
    pub motion: Vec2,
    pub drift: Vec2,
    pub backlash_ms: f64,
}
#[derive(Clone, Copy)]
struct Solution {
    fit: Fit,
    residual: f64,
}

fn solve(samples: &[Sample], slack: f64, east: bool) -> Option<Solution> {
    let first = samples[0];
    let mut axis = first.pulse_ms + if east { slack } else { 0. };
    let mut pulse = 0.;
    let mut elapsed = 0.;
    let mut center = Vec2::default();
    let n = samples.len() as f64;
    let mut effective = Vec::with_capacity(samples.len());
    for s in samples {
        axis = axis.clamp(s.pulse_ms, s.pulse_ms + slack);
        effective.push(axis);
        pulse += axis / n;
        elapsed += (s.time_ms - first.time_ms) / n;
        center = center + Vec2(s.position.0 / n, s.position.1 / n);
    }
    elapsed += first.time_ms;
    let rows = effective
        .iter()
        .zip(samples)
        .map(|(p, s)| (p - pulse, s.time_ms - elapsed, s.position - center));
    let (mut pp, mut pt, mut tt) = (0., 0., 0.);
    let (mut px, mut tx) = (Vec2::default(), Vec2::default());
    for (p, t, x) in rows.clone() {
        pp += p * p;
        pt += p * t;
        tt += t * t;
        px = px + x * p;
        tx = tx + x * t;
    }
    let det = pp * tt - pt * pt;
    if det <= 1e-6 * pp * tt {
        return None;
    }
    let divide = |v: Vec2| Vec2(v.0 / det, v.1 / det);
    let motion = divide(px * tt - tx * pt);
    let drift = divide(tx * pp - px * pt);
    let residual = rows
        .map(|(p, t, x)| {
            let e = x - motion * p - drift * t;
            e.0 * e.0 + e.1 * e.1
        })
        .sum();
    Some(Solution {
        fit: Fit {
            motion,
            drift,
            backlash_ms: slack,
        },
        residual,
    })
}

/// Use the first West maximum. At least three return samples are needed
/// to distinguish drift from movement lost at reversal.
pub fn fit_ra(samples: &[Sample], starts_east: bool) -> Option<Fit> {
    let first = samples.first()?;
    if !samples.iter().all(|s| {
        [s.time_ms, s.pulse_ms, s.position.0, s.position.1]
            .into_iter()
            .all(f64::is_finite)
    }) {
        return None;
    }
    let peak = samples
        .iter()
        .enumerate()
        .max_by(|a, b| {
            a.1.pulse_ms
                .total_cmp(&b.1.pulse_ms)
                .then_with(|| b.0.cmp(&a.0))
        })
        .unwrap()
        .0;
    if samples.len() - peak <= 3 {
        return None;
    }
    let west = samples[peak];
    let returned = west.pulse_ms - samples[samples.len() - 1].pulse_ms;
    let base = solve(samples, 0., starts_east)?;
    let mut best = base;
    let (mut lo, mut hi) = (0., returned);
    for _ in 0..2 {
        let step = (hi - lo) / 50.;
        for i in 0..=50 {
            if let Some(candidate) = solve(samples, lo + i as f64 * step, starts_east)
                && candidate.residual < best.residual
            {
                best = candidate;
            }
        }
        lo = (best.fit.backlash_ms - step).max(0.);
        hi = (best.fit.backlash_ms + step).min(returned);
    }
    let gain = base.residual - best.residual;
    let clear = gain > 1e-9 && gain * (2. * samples.len() as f64 - 7.) > 6. * best.residual;
    if clear && best.fit.backlash_ms > 0.5 * returned {
        return None;
    }
    let fit = if clear { best.fit } else { base.fit };
    let drift = fit.drift.length() * (west.time_ms - first.time_ms);
    let movement = fit.motion.length() * (west.pulse_ms - first.pulse_ms);
    (drift <= 0.5 * movement).then_some(fit)
}
