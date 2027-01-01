//! Predictive periodic error correction for one axis. Times are caller-supplied
//! monotonic seconds, offsets are pixels. Supply finite validated settings,
//! positive periods and exposures, scales >= 1 s and at least two fit points.
mod grid;
mod model;
use grid::{Grid, Point};
pub use model::Model;

#[derive(Clone, Copy)]
pub struct Settings {
    pub gain: f64,
    pub minimum: f64,
    pub prediction_gain: f64,
    pub inference_periods: f64,
    pub estimation_periods: f64,
    pub learn: bool,
    pub points: usize,
    pub model: Model,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            gain: 0.6,
            minimum: 0.2,
            prediction_gain: 0.5,
            inference_periods: 2.,
            estimation_periods: 2.,
            learn: true,
            points: 100,
            model: Model::default(),
        }
    }
}

pub struct PredictivePec {
    settings: Settings,
    grid: Grid,
    origin: Option<f64>,
    previous: f64,
    last_midpoint: f64,
    endpoint: Option<f64>,
    gear_shift: f64,
    countdown: u8,
    samples: usize,
    total: f64,
    controls: [f64; 2],
}
impl PredictivePec {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            grid: Grid::default(),
            origin: None,
            previous: 0.,
            last_midpoint: 0.,
            endpoint: None,
            gear_shift: 0.,
            countdown: 0,
            samples: 0,
            total: 0.,
            controls: [0.; 2],
        }
    }
    /// Keep the learned period but discard motion history.
    pub fn reset(&mut self) {
        *self = Self::new(self.settings);
    }
    /// Snapshot including any period learned so far.
    pub fn settings(&self) -> Settings {
        self.settings
    }

    /// Replace validated parameters, preserving samples and dither state.
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    pub fn period(&self) -> f64 {
        self.settings.model.period
    }
    /// Signed lock displacement and nonzero calibrated rate in pixels/s.
    pub fn dither(&mut self, amount: f64, rate: f64) {
        self.gear_shift += amount / rate;
        self.countdown = 10;
    }
    pub fn settled(&mut self, success: bool) {
        if success && self.countdown > 0 {
            self.countdown = 1;
        }
    }

    // A full window without observations leaves no current evidence. Reset
    // before prediction, including before handling any pending dither.
    fn begin(&mut self, now: f64) -> f64 {
        let elapsed = now - *self.origin.get_or_insert(now);
        if elapsed - self.previous >= grid::SPAN
            || (self.samples > 0 && elapsed + self.gear_shift - self.last_midpoint > 5400.)
        {
            self.reset();
            self.origin = Some(now);
            return 0.;
        }
        elapsed
    }

    pub fn correct(&mut self, now: f64, exposure: f64, x: f64, snr: f64) -> f64 {
        let elapsed = self.begin(now);
        if self.countdown > 0 {
            self.countdown -= 1;
            self.step(elapsed, exposure, 0., 10000., false);
            return self.settings.gain * x;
        }
        let variance = (2.1752 / (snr.max(3.4) - 3.3) + 0.5).powi(2);
        self.step(elapsed, exposure, x, variance, true)
    }
    pub fn dark(&mut self, now: f64, exposure: f64) -> f64 {
        let elapsed = self.begin(now);
        self.step(elapsed, exposure, 0., 10000., false)
    }
    fn step(&mut self, elapsed: f64, exposure: f64, x: f64, variance: f64, measured: bool) -> f64 {
        let t = (elapsed + self.previous) / 2. + self.gear_shift;
        self.previous = elapsed;
        self.last_midpoint = t;
        let s = self.settings;
        let mut control = 0.;
        let mut hysteresis = 0.;
        if measured {
            self.endpoint = Some(t);
            if x.abs() >= s.minimum {
                control = s.gain * x;
                hysteresis = s.gain * (0.9 * x + 0.1 * self.controls[0]);
            }
        }
        if self.samples >= 10 && (measured || t > s.inference_periods * self.period()) {
            if s.learn
                && t > s.estimation_periods * self.period()
                && let Some(estimate) = self.grid.estimate()
            {
                self.settings.model.period = 0.99 * self.period() + 0.01 * estimate;
            }
            let end = elapsed + exposure + self.gear_shift;
            let delta = self
                .settings
                .model
                .difference(
                    self.grid.cells.iter().copied(),
                    s.points,
                    elapsed + 0.5 * exposure,
                    self.endpoint.unwrap_or(elapsed),
                    end,
                )
                .unwrap_or(0.);
            self.endpoint = Some(end);
            if measured {
                control += s.prediction_gain * delta;
                let threshold = s.inference_periods * self.period();
                if t < threshold {
                    let weight = (t / threshold).max(0.);
                    control = weight * control + (1. - weight) * hysteresis;
                }
            } else {
                control = delta;
            }
        }
        // Only earlier observations may influence this prediction. Incoming
        // control is already included in total, outgoing control belongs to
        // the next sample.
        self.grid.push(Point {
            t,
            error: self.total + x,
            variance,
        });
        self.total += control;
        self.controls = [self.controls[1], control];
        self.samples += 1;
        control
    }
}

#[cfg(test)]
mod tests;
