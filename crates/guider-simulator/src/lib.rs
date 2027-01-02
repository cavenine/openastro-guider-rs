//! SIM-001 discrete exposure model. Each cycle ends before the next exposure.
//! The field is the residual relative to the target, before measurement noise.
use std::f64::consts::TAU;

#[derive(Clone, Copy, Default)]
pub struct Mount {
    correction_px: [f64; 2],
    dec_direction: i32,
    slack_ms: u32,
}

impl Mount {
    /// Apply only pulses that reached the mount. Positive means West or South.
    pub fn apply(&mut self, [ra, dec]: [i32; 2]) {
        if dec != 0 {
            if self.dec_direction == -dec.signum() {
                self.slack_ms = 12;
            }
            self.dec_direction = dec.signum();
        }
        let consumed = self.slack_ms.min(dec.unsigned_abs());
        self.slack_ms -= consumed;
        let motion = |ms: i32| {
            if ms.unsigned_abs() < 4 {
                0.
            } else {
                f64::from(ms)
            }
        };
        self.correction_px[0] -= 0.004 * motion(ra);
        self.correction_px[1] -= 0.005 * motion(dec - dec.signum() * consumed as i32);
    }

    /// Deterministic drift, periodic error, gust and target step in pixels.
    pub fn field(&self, cycle: u32) -> [f64; 2] {
        let k = f64::from(cycle);
        let wind = f64::from((20..23).contains(&cycle));
        let dither = f64::from(cycle >= 60);
        [
            0.35 * (TAU * k / 40.).sin()
                + 0.01 * k
                + 0.45 * wind
                + 0.6 * dither
                + self.correction_px[0],
            0.008 * k - 0.35 * wind - 0.5 * dither + self.correction_px[1],
        ]
    }

    /// Frame-local random stream so missing samples never change subsequent noise.
    pub fn render(&self, cycle: u32, seed: u32, (width, height): (usize, usize)) -> Vec<u16> {
        let mut image = vec![0; width * height];
        if matches!(cycle, 80 | 81) {
            return image;
        }
        let mut state = seed.wrapping_add(cycle.wrapping_mul(0x9e3779b9));
        let mut draw = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            f64::from(state) / f64::from(u32::MAX) * 2. - 1.
        };
        let (x0, y0) = ((width / 2) as f64, (height / 2) as f64);
        let [dx, dy] = self.field(cycle);
        let (x, y) = (x0 + dx + 0.04 * draw(), y0 + dy + 0.04 * draw());
        for j in [y.floor() as i32, y.floor() as i32 + 1] {
            for i in [x.floor() as i32, x.floor() as i32 + 1] {
                let weight = (1. - (x - f64::from(i)).abs()) * (1. - (y - f64::from(j)).abs());
                let counts = (40000. * weight + 2. * draw()).round() as u16;
                if (0..width as i32).contains(&i) && (0..height as i32).contains(&j) {
                    image[width * j as usize + i as usize] = counts;
                }
            }
        }
        image
    }
}
