//! Local star measurements on calibrated 16-bit frames. All positions and
//! diameters use camera pixels. SNR uses the historical nominal gain.
use guider_image::Frame;
mod sky;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Centroid,
    Peak,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Saturated,
    LowSnr,
    LowMass,
    LowHfd,
    HighHfd,
    Error,
}
#[derive(Clone, Copy, Debug)]
pub struct Star {
    pub x: f64,
    pub y: f64,
    pub peak: u16,
    pub mass: f64,
    pub snr: f64,
    pub hfd: f64,
    pub status: Status,
}
impl Star {
    pub fn found(&self) -> bool {
        matches!(self.status, Status::Ok | Status::Saturated)
    }
}

#[derive(Clone, Copy)]
pub struct Search {
    pub mode: Mode,
    pub radius: u32,
    pub min_hfd: f64,
    pub max_hfd: f64,
    /// Zero selects the fork's flat-top test.
    pub max_adu: u16,
    pub bits: u8,
    pub pedestal: u16,
}
impl Default for Search {
    fn default() -> Self {
        Self {
            mode: Mode::Centroid,
            radius: 15,
            min_hfd: 1.5,
            max_hfd: 20.,
            max_adu: 0,
            bits: 16,
            pedestal: 0,
        }
    }
}

#[derive(Default)]
struct Peak {
    x: usize,
    y: usize,
    score: u32,
    brightest: [(u16, usize); 3],
}
impl Peak {
    fn add(&mut self, mut sample: (u16, usize)) {
        for entry in &mut self.brightest {
            if sample.0 > entry.0 {
                std::mem::swap(entry, &mut sample);
            }
        }
    }
}

impl Search {
    fn locate(&self, frame: &Frame, x: i32, y: i32) -> Option<Peak> {
        let w = frame.width();
        let range = |center: i32, len: usize| {
            let r = i64::from(self.radius);
            let lo = (i64::from(center) - r).max(0);
            let hi = (i64::from(center) + r).min(len as i64 - 1);
            (lo, hi)
        };
        let (left, right) = range(x, w);
        let (top, bottom) = range(y, frame.height());
        if left >= right || top >= bottom {
            return None;
        }
        let pad = i64::from(self.mode == Mode::Centroid);
        let data = frame.pixels();
        let mut peak = Peak::default();
        for y in top + pad..=bottom - pad {
            for x in left + pad..=right - pad {
                let i = y as usize * w + x as usize;
                let score = if self.mode == Mode::Peak {
                    u32::from(data[i])
                } else {
                    peak.add((data[i], i));
                    let row = |j: usize| {
                        u32::from(data[j - 1]) + 2 * u32::from(data[j]) + u32::from(data[j + 1])
                    };
                    row(i - w) + 2 * row(i) + row(i + w)
                };
                if score > peak.score {
                    peak.score = score;
                    peak.x = x as usize;
                    peak.y = y as usize;
                }
            }
        }
        if self.mode == Mode::Peak {
            peak.brightest[0].0 = peak.score as u16;
        }
        Some(peak)
    }

    fn saturated(&self, peak: &Peak, raw: Option<&Frame>, frame: &Frame) -> bool {
        if self.mode == Mode::Peak {
            return false;
        }
        let mut values = peak.brightest.map(|p| p.0);
        let mx = if let Some(raw) = raw {
            for (v, (_, i)) in values.iter_mut().zip(peak.brightest) {
                if *v != 0 {
                    *v = raw.pixels()[i];
                }
            }
            values.sort_unstable();
            values.reverse();
            values[0]
        } else {
            values[0].saturating_sub(self.pedestal)
        };
        if self.max_adu > 0 {
            return mx >= self.max_adu
                || raw.is_none()
                    && peak
                        .brightest
                        .iter()
                        .any(|&(v, i)| v != 0 && frame.saturated()[i]);
        }
        let difference = u32::from(values[0] - values[2]);
        if self.bits < 12 {
            191 * difference < u32::from(mx)
        } else {
            65535 * difference < 32 * u32::from(mx)
        }
    }

    /// Supply a co-registered raw frame for flat-top detection after calibration.
    /// Use the same known ADU threshold as the frame's raw saturation mask.
    pub fn measure(&self, frame: &Frame, raw: Option<&Frame>, x: i32, y: i32) -> Star {
        let mut out = Star {
            x: x.into(),
            y: y.into(),
            peak: 0,
            mass: 0.,
            snr: 0.,
            hfd: 0.,
            status: Status::Error,
        };
        let w = frame.width();
        let h = frame.height();
        if raw.is_some_and(|r| (r.width(), r.height()) != (w, h)) {
            return out;
        }
        let Some(peak) = self.locate(frame, x, y) else {
            return out;
        };
        out.peak = peak.brightest[0].0;
        // A blank search has no aperture center. Avoid gathering flux at
        // the default (0, 0) location outside the requested search.
        if peak.score == 0 {
            out.status = Status::LowMass;
            return out;
        }
        let mut annulus = Vec::with_capacity(292);
        let mut aperture = Vec::with_capacity(149);
        for py in peak.y.saturating_sub(12)..=(peak.y + 12).min(h - 1) {
            for px in peak.x.saturating_sub(12)..=(peak.x + 12).min(w - 1) {
                let dx = px as f64 - peak.x as f64;
                let dy = py as f64 - peak.y as f64;
                let r2 = dx * dx + dy * dy;
                let v = f64::from(frame.pixels()[py * w + px]);
                if r2 <= 49. {
                    aperture.push((dx, dy, v));
                } else if r2 <= 144. {
                    annulus.push(v);
                }
            }
        }
        out.status = Status::LowSnr;
        let Some(sky) = sky::fit(&annulus, self.mode == Mode::Centroid) else {
            return out;
        };
        let mut dx = 0.;
        let mut dy = 0.;
        let (n, threshold) = if self.mode == Mode::Peak {
            out.mass = f64::from(out.peak);
            (1, 0.)
        } else {
            let threshold = (sky.mean + 3. * sky.variance.sqrt() + 0.5).floor().max(1.);
            aperture.retain(|p| p.2 >= threshold);
            for (x, y, v) in &mut aperture {
                *v -= sky.mean;
                out.mass += *v;
                dx += *x * *v;
                dy += *y * *v;
            }
            (aperture.len(), threshold)
        };
        let variance = 2. * out.mass + sky.variance * n as f64 * (1. + 1. / sky.count as f64);
        if variance > 0. {
            out.snr = out.mass / variance.sqrt();
        }
        let score = if self.mode == Mode::Centroid {
            peak.score / 16
        } else {
            peak.score
        };
        if f64::from(score) <= threshold && out.snr >= 3. {
            out.snr = 2.9;
        }
        if out.mass < 10. {
            out.status = Status::LowMass;
            return out;
        }
        if out.snr < 3. {
            return out;
        }
        out.x = peak.x as f64 + dx / out.mass;
        out.y = peak.y as f64 + dy / out.mass;
        out.hfd = 0.5;
        if self.mode == Mode::Centroid {
            out.hfd = diameter(&aperture, &peak, &out);
            if out.hfd < self.min_hfd {
                out.status = Status::LowHfd;
                return out;
            }
            if out.hfd > self.max_hfd {
                out.status = Status::HighHfd;
                return out;
            }
        }
        out.status = if self.saturated(&peak, raw, frame) {
            Status::Saturated
        } else {
            Status::Ok
        };
        out
    }
}

fn diameter(aperture: &[(f64, f64, f64)], peak: &Peak, star: &Star) -> f64 {
    if aperture.len() == 1 {
        return 0.5;
    }
    let mut samples: Vec<_> = aperture
        .iter()
        .map(|&(x, y, v)| {
            let dx = peak.x as f64 + x - star.x;
            let dy = peak.y as f64 + y - star.y;
            (dx * dx + dy * dy, v)
        })
        .collect();
    // Stable row order breaks equal-radius ties reproducibly.
    samples.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut remaining = star.mass / 2.;
    let mut previous = 0.;
    for (r2, v) in samples {
        let radius = r2.sqrt();
        if v > remaining {
            previous += (radius - previous) / v * remaining;
            break;
        }
        remaining -= v;
        previous = radius;
    }
    2. * previous
}
pub mod field;
pub mod tracking;
