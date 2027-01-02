//! Row-major unsigned 16-bit guide-camera samples in ADU.
//! Coordinates are local to the supplied frame and start at (0, 0).

mod defects;

#[derive(Debug, PartialEq, Eq)]
pub enum ImageError {
    Geometry,
    Region,
    DarkSize,
    Bin,
    Aggression,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    width: usize,
    height: usize,
    pixels: Vec<u16>,
    saturated: Vec<bool>,
}

impl Frame {
    /// Use the camera's inclusive saturation threshold, or zero if unknown.
    /// Raw flags follow each sensor location through subsequent corrections.
    pub fn new(
        width: usize,
        height: usize,
        pixels: Vec<u16>,
        limit: u16,
    ) -> Result<Self, ImageError> {
        if pixels.is_empty() || width.checked_mul(height) != Some(pixels.len()) {
            return Err(ImageError::Geometry);
        }
        let saturated = pixels.iter().map(|&v| limit != 0 && v >= limit).collect();
        Ok(Self {
            width,
            height,
            pixels,
            saturated,
        })
    }
    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
    pub fn pixels(&self) -> &[u16] {
        &self.pixels
    }
    pub fn saturated(&self) -> &[bool] {
        &self.saturated
    }

    /// Crop light and dark to matching sensor regions before calibration.
    pub fn crop(
        &self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    ) -> Result<Self, ImageError> {
        if width == 0
            || height == 0
            || width > self.width.saturating_sub(x)
            || height > self.height.saturating_sub(y)
        {
            return Err(ImageError::Region);
        }
        let mut pixels = Vec::with_capacity(width * height);
        let mut saturated = Vec::with_capacity(width * height);
        for row in y..y + height {
            let start = row * self.width + x;
            pixels.extend_from_slice(&self.pixels[start..start + width]);
            saturated.extend_from_slice(&self.saturated[start..start + width]);
        }
        Ok(Self {
            width,
            height,
            pixels,
            saturated,
        })
    }

    fn median(&self) -> u16 {
        let mut v = self.pixels.clone();
        *v.select_nth_unstable(self.pixels.len() / 2).1
    }

    /// Return the corrected image and the offset added before subtraction.
    pub fn subtract_dark(&self, dark: &Self) -> Result<(Self, u16), ImageError> {
        if (self.width, self.height) != (dark.width, dark.height) {
            return Err(ImageError::DarkSize);
        }
        let pedestal = dark.median().saturating_sub(self.median());
        let mut result = self.clone();
        for (v, d) in result.pixels.iter_mut().zip(&dark.pixels) {
            let diff = i32::from(*v) + i32::from(pedestal) - i32::from(*d);
            *v = diff.clamp(0, 65535) as u16;
        }
        Ok((result, pedestal))
    }
}

fn median(samples: &mut [u16]) -> u16 {
    samples.sort_unstable();
    let lo = u32::from(samples[(samples.len() - 1) / 2]);
    let hi = u32::from(samples[samples.len() / 2]);
    ((lo + hi) / 2) as u16
}

impl Frame {
    /// Non-overlapping complete squares. The right and bottom remainders are
    /// outside the output footprint. A single clipped contributor flags a bin.
    pub fn bin(&self, factor: usize) -> Result<Self, ImageError> {
        if !(1..=4).contains(&factor) || factor > self.width || factor > self.height {
            return Err(ImageError::Bin);
        }
        let (width, height) = (self.width / factor, self.height / factor);
        let mut pixels = Vec::with_capacity(width * height);
        let mut saturated = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let origin = factor * (y * self.width + x);
                let mut total = 0_u32;
                let mut clipped = false;
                for dy in 0..factor {
                    let start = origin + dy * self.width;
                    total += self.pixels[start..start + factor]
                        .iter()
                        .copied()
                        .map(u32::from)
                        .sum::<u32>();
                    clipped |= self.saturated[start..start + factor].contains(&true);
                }
                pixels.push((total / (factor * factor) as u32) as u16);
                saturated.push(clipped);
            }
        }
        Ok(Self {
            width,
            height,
            pixels,
            saturated,
        })
    }

    fn window(
        &self,
        x: usize,
        y: usize,
        before: usize,
        after: usize,
    ) -> impl Iterator<Item = usize> {
        let stride = self.width;
        let left = x.saturating_sub(before);
        let right = (x + after).min(stride - 1);
        let rows = y.saturating_sub(before)..=(y + after).min(self.height - 1);
        rows.flat_map(move |row| row * stride + left..=row * stride + right)
    }

    fn filter(&self, mut sample: impl FnMut(usize, usize) -> u16) -> Self {
        let mut output = self.clone();
        for (i, value) in output.pixels.iter_mut().enumerate() {
            *value = sample(i % self.width, i / self.width);
        }
        output
    }

    /// Forward 2×2 luminance reconstruction, with reduced windows at edges.
    pub fn mean2(&self) -> Self {
        self.filter(|x, y| {
            let mut sum = 0_u32;
            let mut count = 0;
            for i in self.window(x, y, 0, 1) {
                sum += u32::from(self.pixels[i]);
                count += 1;
            }
            (sum / count) as u16
        })
    }

    /// Centered 3×3 noise reduction. Raw saturation stays at its sensor location.
    pub fn median3(&self) -> Self {
        self.filter(|x, y| self.local_median(x, y, None))
    }

    fn local_median(&self, x: usize, y: usize, exclude: Option<usize>) -> u16 {
        let mut samples = [0; 9];
        let mut n = 0;
        for i in self.window(x, y, 1, 1).filter(|i| Some(*i) != exclude) {
            samples[n] = self.pixels[i];
            n += 1;
        }
        median(&mut samples[..n])
    }
}
