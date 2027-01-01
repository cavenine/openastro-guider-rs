use super::{Frame, ImageError};

const RADIUS: usize = 15;

// At most 31² samples. Count the high byte separately so each selection
// inspects at most 512 bins. Allocate the fine counts once per master dark.
struct Histogram {
    coarse: [i32; 256],
    fine: Vec<i32>,
    count: i32,
}
impl Histogram {
    fn update(&mut self, v: u16, delta: i32) {
        let i = usize::from(v);
        self.coarse[i >> 8] += delta;
        self.fine[i] += delta;
        self.count += delta;
    }

    fn median(&self) -> u16 {
        let mut rank = self.count / 2;
        let mut select = |counts: &[i32]| {
            counts
                .iter()
                .position(|&n| {
                    if rank < n {
                        return true;
                    }
                    rank -= n;
                    false
                })
                .expect("nonempty neighborhood")
        };
        let base = select(&self.coarse) * 256;
        (base + select(&self.fine[base..base + 256])) as u16
    }
}

impl Frame {
    /// Local upper median over the clipped 31×31 master-dark neighborhood.
    pub fn defect_baseline(&self) -> Self {
        let mut hist = Histogram {
            coarse: [0; 256],
            fine: vec![0; 65536],
            count: 0,
        };
        let mut result = self.clone();
        for y in 0..self.height {
            let rows = y.saturating_sub(RADIUS)..=(y + RADIUS).min(self.height - 1);
            let column = |hist: &mut Histogram, x: usize, delta| {
                for row in rows.clone() {
                    hist.update(self.pixels[row * self.width + x], delta);
                }
            };
            for x in 0..RADIUS.min(self.width) {
                column(&mut hist, x, 1);
            }
            for x in 0..self.width {
                if x > RADIUS {
                    column(&mut hist, x - RADIUS - 1, -1);
                }
                if x + RADIUS < self.width {
                    column(&mut hist, x + RADIUS, 1);
                }
                result.pixels[y * self.width + x] = hist.median();
            }
            for x in self.width.saturating_sub(RADIUS + 1)..self.width {
                column(&mut hist, x, -1);
            }
        }
        result
    }

    fn sample_deviation(&self) -> f64 {
        // A running floating-point mean can round an exact integer sigma
        // down, changing the selection threshold when pixels are reordered.
        // Center the exact moments on the integer part of the mean first.
        let n = self.pixels.len() as u128;
        let mut sum = 0_u128;
        let mut squares = 0_u128;
        for &value in &self.pixels {
            let v = u128::from(value);
            sum += v;
            squares += v * v;
        }
        let (center, remainder) = (sum / n, sum % n);
        // sum((x-center)^2) = squares - center*(sum + remainder).
        let centered = squares - center * (sum + remainder);
        let correction = (remainder * remainder) as f64 / n as f64;
        ((centered as f64 - correction) / (n - 1) as f64).sqrt()
    }

    /// Ordered local coordinates for repair. Cold before hot, then increasing
    /// residual magnitude, breaking ties by row-major index.
    pub fn defect_map(&self, cold: u8, hot: u8) -> Result<Vec<(usize, usize)>, ImageError> {
        if cold > 100 || hot > 100 {
            return Err(ImageError::Aggression);
        }
        if self.pixels.len() == 1 {
            return Ok(Vec::new());
        }
        let sd = self.sample_deviation();
        let minimum = (sd / 8.) as u32;
        let thresholds =
            [cold, hot].map(|level| (sd * (3. - 0.06 * f64::from(level)).exp2()) as u32);
        let baseline = self.defect_baseline();
        let mut selected = Vec::new();
        for (i, (&v, local)) in self.pixels.iter().zip(baseline.pixels).enumerate() {
            let positive = v > local;
            let magnitude = u32::from(v.abs_diff(local));
            if magnitude > minimum && magnitude >= thresholds[usize::from(positive)] {
                selected.push((positive, magnitude, i));
            }
        }
        selected.sort_unstable();
        Ok(selected
            .into_iter()
            .map(|(_, _, i)| (i % self.width, i / self.width))
            .collect())
    }

    /// An installed map takes precedence over dark subtraction, even if empty.
    /// Supply coordinates relative to this frame, translating sensor offsets
    /// when cropping. Adjacent defects see earlier repairs in the given order.
    pub fn calibrate(
        &self,
        dark: Option<&Self>,
        defects: Option<&[(usize, usize)]>,
    ) -> Result<(Self, u16), ImageError> {
        let Some(map) = defects else {
            return match dark {
                Some(dark) => self.subtract_dark(dark),
                None => Ok((self.clone(), 0)),
            };
        };
        let mut out = self.clone();
        for &(x, y) in map {
            if x < self.width && y < self.height && self.pixels.len() > 1 {
                let i = y * self.width + x;
                out.pixels[i] = out.local_median(x, y, Some(i));
            }
        }
        Ok((out, 0))
    }
}
