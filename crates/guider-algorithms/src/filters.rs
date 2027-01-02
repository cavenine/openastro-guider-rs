//! Signed pixel corrections on one axis. Supply finite samples and validated
//! nonnegative settings. Exposure factors start at one.

use crate::AxisController;
use std::f64::consts::PI;

pub struct Identity;

impl AxisController for Identity {
    fn reset(&mut self) {}
    fn correct(&mut self, x: f64) -> f64 {
        x
    }
}

#[derive(Default)]
struct Window {
    samples: [f64; 10],
    next: usize,
    sum: f64,
    weighted: f64,
}
impl Window {
    fn push(&mut self, x: f64) {
        let i = self.next;
        let slot = &mut self.samples[i % 10];
        self.sum += x;
        self.weighted += i as f64 * x;
        if i >= 10 {
            self.sum -= *slot;
            self.weighted -= (i - 10) as f64 * *slot;
        }
        *slot = x;
        self.next += 1;
    }
    fn count(&self) -> usize {
        self.next.min(10)
    }
    fn slope(&self) -> f64 {
        // Consecutive integer sample times give a fixed centered sum of squares.
        let n = self.count() as f64;
        let center = self.next as f64 - (n + 1.) / 2.;
        (n * self.weighted - n * center * self.sum) / (n * n * (n * n - 1.) / 12.)
    }
}

pub struct Lowpass {
    history: Window,
    weight: f64,
    minimum: f64,
}
impl Lowpass {
    pub fn new(weight: f64, minimum: f64) -> Self {
        Self {
            history: Window {
                next: 10,
                ..Window::default()
            },
            weight,
            minimum,
        }
    }

    pub fn set_settings(&mut self, weight: f64, minimum: f64) {
        self.weight = weight;
        self.minimum = minimum;
    }
}
impl AxisController for Lowpass {
    fn reset(&mut self) {
        *self = Self::new(self.weight, self.minimum);
    }
    fn correct(&mut self, x: f64) -> f64 {
        let mut all = [x; 11];
        all[..10].copy_from_slice(&self.history.samples);
        all.sort_unstable_by(f64::total_cmp);
        self.history.push(x);
        let estimate = all[5] + self.weight * self.history.slope();
        if x.abs() < self.minimum {
            0.
        } else if estimate.abs() > x.abs() {
            x
        } else {
            estimate
        }
    }
}

pub struct Lowpass2 {
    history: Window,
    gain: f64,
    minimum: f64,
    rejects: u8,
}
impl Lowpass2 {
    pub fn new(percent: f64, minimum: f64) -> Self {
        Self {
            history: Window::default(),
            gain: percent / 100.,
            minimum,
            rejects: 0,
        }
    }

    pub fn retained(&self) -> usize {
        self.history.count()
    }
    pub fn set_settings(&mut self, percent: f64, minimum: f64) {
        self.gain = percent / 100.;
        self.minimum = minimum;
    }
}
impl AxisController for Lowpass2 {
    fn reset(&mut self) {
        self.history = Window::default();
        self.rejects = 0;
    }
    fn correct(&mut self, x: f64) -> f64 {
        self.history.push(x);
        let n = self.retained();
        let mut y = x * self.gain;
        if n >= 4 {
            if x.abs() > 4. * self.minimum {
                self.reset();
            } else {
                y = self.history.slope() * n as f64 * self.gain;
                if x * y < 0. {
                    y = 0.;
                }
            }
        }
        if y.abs() > x.abs() {
            y = x * self.gain;
            self.rejects += 1;
            if self.rejects > 3 {
                self.reset();
            }
        } else {
            self.rejects = 0;
        }
        if x.abs() < self.minimum { 0. } else { y }
    }
}

/// Fourth-order guide filter with feedback of previously emitted corrections.
pub struct ZFilter {
    denominator: [f64; 5],
    scale: f64,
    minimum: f64,
    input: [f64; 5],
    output: [f64; 4],
    total: f64,
}

impl ZFilter {
    pub fn new(factor: f64, minimum: f64) -> Self {
        let corner = 4. * factor;
        let poles = if corner < 6. {
            [5., 7.].map(|n| {
                let angle = n * PI / 8.;
                (angle.cos(), angle.sin())
            })
        } else {
            [
                (-1.37006783055, 0.410249717494),
                (-0.995208764350, 1.25710573945),
            ]
        };
        // Each analog conjugate pair gives one real quadratic after the
        // bilinear transform. Normalize each at DC before multiplying.
        let warp = (PI / corner).tan();
        let mut scale = 1.;
        let mut denominator = [1., 0., 0., 0., 0.];
        for (re, im) in poles {
            let a = re * warp;
            let norm = a * a + (im * warp).powi(2);
            let divisor = 1. - 2. * a + norm;
            let b = -2. * (1. - norm) / divisor;
            let c = (1. + 2. * a + norm) / divisor;
            scale *= norm / divisor;
            for i in (2..=4).rev() {
                denominator[i] += b * denominator[i - 1] + c * denominator[i - 2];
            }
            denominator[1] += b;
        }
        Self {
            denominator,
            scale,
            minimum,
            input: [0.; 5],
            output: [0.; 4],
            total: 0.,
        }
    }
    pub fn set_factor(&mut self, factor: f64) {
        *self = Self::new(factor, self.minimum);
    }
    pub fn set_min_move(&mut self, minimum: f64) {
        self.minimum = minimum;
    }
}
impl AxisController for ZFilter {
    fn reset(&mut self) {
        self.input.fill(0.);
        self.output.fill(0.);
        self.total = 0.;
    }
    fn correct(&mut self, x: f64) -> f64 {
        self.input.rotate_right(1);
        self.input[0] = (x + self.total) * self.scale;
        let mut y: f64 = self
            .input
            .iter()
            .zip([1., 4., 6., 4., 1.])
            .map(|(x, c)| x * c)
            .sum();
        for (v, c) in self.output.iter().zip(&self.denominator[1..]) {
            y -= v * c;
        }
        self.output.rotate_right(1);
        self.output[0] = y;
        let delta = y - self.total;
        if delta.abs() < self.minimum {
            return 0.;
        }
        self.total += delta;
        delta
    }
}
