//! Background annulus and the fork's censored-normal correction for clipped sky.
use std::f64::consts::{SQRT_2, TAU};

#[derive(Default)]
pub(super) struct Sky {
    pub mean: f64,
    pub variance: f64,
    pub count: usize,
}

pub(super) fn fit(samples: &[f64], centroid: bool) -> Option<Sky> {
    if samples.len() < 10 {
        return None;
    }
    let mut sky = Sky::default();
    for pass in 0..9 {
        let width = 2. * sky.variance.sqrt();
        let (mut n, mut sum, mut mean, mut q) = (0, 0., 0., 0.);
        for &v in samples {
            if pass > 0 && (v - sky.mean).abs() > width {
                continue;
            }
            n += 1;
            sum += v;
            let delta = v - mean;
            mean += delta / n as f64;
            q += delta * (v - mean);
        }
        sky.count = n;
        if n < 10 {
            // Later passes retain the preceding valid moments.
            break;
        }
        let previous = sky.mean;
        sky.mean = sum / n as f64;
        sky.variance = q / (n - 1) as f64;
        if pass > 0 && (sky.mean - previous).abs() < 0.5 {
            break;
        }
    }
    let zeros = samples.iter().filter(|&&v| v == 0.).count();
    if centroid && zeros * 50 > samples.len() {
        clipped(samples, zeros as f64, &mut sky);
    }
    (sky.count > 0).then_some(sky)
}

fn clipped(samples: &[f64], zeros: f64, sky: &mut Sky) {
    let mut mu = samples.iter().sum::<f64>() / samples.len() as f64;
    let second = samples.iter().map(|v| v * v).sum::<f64>() / samples.len() as f64;
    let mut sigma = (second - mu * mu).max(0.).sqrt().max(0.5);
    let mut used = 0.;
    let mut top = 65535.;
    for _ in 0..12 {
        let (mut n, mut sum, mut squares) = (0., 0., 0.);
        for &v in samples.iter().filter(|&&v| v <= top) {
            n += 1.;
            sum += v;
            squares += v * v;
        }
        if n == used {
            break;
        }
        // Keep the original estimate for an entirely censored set or
        // an initial annulus with at most 10% visible samples.
        if zeros >= n || zeros * 10. >= samples.len() as f64 * 9. {
            return;
        }
        used = n;
        // Infer the hidden first and second moments below the rounding edge.
        for _ in 0..200 {
            let a = (0.5 - mu) / sigma;
            let below = (0.5 * libm::erfc(-a / SQRT_2)).max(1e-12);
            let ratio = (-0.5 * a * a).exp() / TAU.sqrt() / below;
            let m = mu - sigma * ratio;
            let v = sigma * sigma * (1. - a * ratio - ratio * ratio).max(0.);
            let next = (sum + zeros * m) / n;
            let variance = (squares + zeros * (v + m * m)) / n - next * next;
            let noise = variance.max(0.).sqrt().max(0.5);
            let done = (next - mu).abs() + (noise - sigma).abs() < 0.001 * sigma;
            (mu, sigma) = (next, noise);
            if done {
                break;
            }
        }
        top = (mu + 3. * sigma).max(1.);
    }
    sky.mean = mu;
    sky.variance = sigma * sigma;
}
