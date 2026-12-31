use rustfft::{FftPlanner, num_complex::Complex};
use std::{collections::VecDeque, f64::consts::TAU};

const WIDTH: f64 = 5.;
const LIMIT: usize = 2048;
pub(super) const SPAN: f64 = WIDTH * LIMIT as f64;
const FFT: usize = 4096;

#[derive(Clone, Copy, Debug)]
pub(super) struct Point {
    pub t: f64,
    pub error: f64,
    pub variance: f64,
}

pub(super) struct Grid {
    pub cells: VecDeque<Point>,
    boundary: f64,
    latest: f64,
    previous: Point,
    area: f64,
    noise: f64,
}
impl Default for Grid {
    fn default() -> Self {
        Self {
            cells: VecDeque::new(),
            boundary: 0.,
            latest: 0.,
            previous: Point {
                t: -WIDTH,
                error: 0.,
                variance: 0.,
            },
            area: 0.,
            noise: 0.,
        }
    }
}
impl Grid {
    fn integrate(&mut self, p: Point) {
        let half = (p.t - self.previous.t) * 0.5;
        self.area += half * (p.error + self.previous.error);
        self.noise += half * (p.variance + self.previous.variance);
    }

    /// Consume each observation once. Preserve the reference cell quadrature,
    /// including its held boundary value between crossings, but keep the tail.
    pub fn push(&mut self, p: Point) {
        if p.t < self.latest {
            // A backwards dither can revisit gear time. Do not integrate
            // negative durations or count already completed cells twice.
            return;
        }
        self.latest = p.t;
        if p.t < self.boundary {
            self.integrate(p);
            self.previous.t = p.t;
            return;
        }
        // A gap longer than the entire history breaks the series. Anchor a
        // fresh grid on the next multiple, without filling the gap with data.
        if p.t - self.boundary >= SPAN {
            *self = Self::default();
            self.boundary = (p.t / WIDTH).floor() * WIDTH + WIDTH;
            self.latest = p.t;
            self.previous = p;
            return;
        }
        let crossings = ((p.t - self.boundary) / WIDTH).floor() as usize + 1;
        for _ in 0..crossings {
            let q = (self.boundary - self.previous.t) / (p.t - self.previous.t);
            let edge = Point {
                t: self.boundary,
                error: q * p.error + (1. - q) * self.previous.error,
                variance: q * p.variance + (1. - q) * self.previous.variance,
            };
            self.integrate(edge);
            if self.cells.len() == LIMIT {
                self.cells.pop_front();
            }
            self.cells.push_back(Point {
                t: self.boundary - WIDTH / 2.,
                error: self.area / WIDTH,
                variance: self.noise / WIDTH,
            });
            self.previous = edge;
            self.boundary += WIDTH;
            self.area = 0.;
            self.noise = 0.;
        }
    }

    pub fn estimate(&self) -> Option<f64> {
        let n = self.cells.len();
        if n < 3 {
            return None;
        }
        // Ridge fit for offset and drift. The GP itself uses undetrended data.
        let (mut t, mut tt, mut y, mut ty) = (0., 0.001, 0., 0.);
        for p in &self.cells {
            t += p.t;
            tt += p.t * p.t;
            y += p.error;
            ty += p.t * p.error;
        }
        let a = n as f64 + 0.001;
        let det = a * tt - t * t;
        let offset = (tt * y - t * ty) / det;
        let slope = (a * ty - t * y) / det;
        let mut spectrum = vec![Complex::default(); FFT];
        for (i, p) in self.cells.iter().enumerate() {
            let w = 0.54 - 0.46 * (TAU * i as f64 / (n - 1) as f64).cos();
            spectrum[i].re = w * (p.error - (offset + slope * p.t));
        }
        FftPlanner::new()
            .plan_fft_forward(FFT)
            .process(&mut spectrum);
        let lower = FFT.div_ceil(n);
        let span = WIDTH * FFT as f64;
        let power = |i: usize| {
            if span / i as f64 > 1500. {
                0.
            } else {
                spectrum[i].norm_sqr()
            }
        };
        let mut peak = lower;
        for i in lower + 1..=FFT / 2 {
            if power(i) > power(peak) {
                peak = i;
            }
        }
        let center = power(peak);
        if center == 0. {
            return None;
        }
        let mut bin = peak as f64;
        if peak > lower && peak < FFT / 2 {
            let l = power(peak - 1) / center;
            let r = power(peak + 1) / center;
            bin += peak_offset(l, r);
        }
        Some(span / bin)
    }
}

// Neighbor powers normalized to a unit peak. A flat spectrum has no
// meaningful sub-bin maximum.
pub(super) fn peak_offset(left: f64, right: f64) -> f64 {
    if 1. - left.min(right) < 1e-10 {
        0.
    } else {
        0.5 * (right - left) / (2. - left - right)
    }
}
