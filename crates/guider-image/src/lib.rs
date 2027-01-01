//! Row-major unsigned 16-bit guide-camera samples in ADU.
//! Coordinates are local to the supplied frame and start at (0, 0).

#[derive(Debug, PartialEq, Eq)]
pub enum ImageError {
    Geometry,
    Region,
    DarkSize,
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
