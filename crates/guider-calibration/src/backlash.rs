//! Guiding Assistant Dec reversal measurement. Positions are pixels with
//! North positive. Both legs and the trial use the same exposure cadence.
#[derive(Debug, PartialEq)]
pub enum Error {
    TooFewNorth,
    TooFewSouth,
    Erratic,
}
#[derive(Debug)]
pub struct Trial<'a> {
    pub ms: u32,
    pub px: f64,
    pub steady_at: usize,
    pub sigma_ms: f64,
    pub margin_px: f64,
    start: f64,
    south: &'a [f64],
    step: f64,
    drift: f64,
}
impl Trial<'_> {
    /// The measured end includes drift. Supply total drift since North began.
    pub fn confirm(&self, end: f64, total_drift: f64, arcsec_per_px: f64) -> bool {
        if ![end, total_drift, arcsec_per_px]
            .into_iter()
            .all(f64::is_finite)
            || arcsec_per_px <= 0.
        {
            return false;
        }
        let miss = (end - self.start - total_drift).abs();
        if miss <= 2. / arcsec_per_px {
            return true;
        }
        if miss > self.margin_px {
            return false;
        }
        let mut lag = 0.;
        for i in self.steady_at + 1..=self.south.len() {
            let (pos, expected) = if i == self.south.len() {
                (end, self.px)
            } else {
                (self.south[i], self.step)
            };
            let short = expected - (self.south[i - 1] - pos + self.drift);
            if lag + short > self.step {
                return false;
            }
            lag = short;
        }
        true
    }
}
pub fn leg_steps(pulse_ms: u32, cleared_ms: f64) -> u32 {
    let p = pulse_ms as f64;
    (8000. / p)
        .ceil()
        .max(1.5 * cleared_ms / p)
        .max((4000. / p).ceil() + 3.) as u32
}
fn scatter(north: &[f64], mean: f64) -> (f64, f64) {
    let n = (north.len() - 1) as f64;
    let (mut sum, mut lag, mut prev) = (0., 0., 0.);
    for pair in north.windows(2) {
        let dev = pair[1] - pair[0] - mean;
        sum += dev * dev;
        lag += dev * prev;
        prev = dev;
    }
    let total = sum / (n - 1.);
    let position = (-lag / (n - 1.) - total / n).max(0.).min(total / 2.);
    (position, (total - 2. * position).max((0.03 * mean).powi(2)))
}
fn steady(south: &[f64], step: f64, drift: f64) -> Option<usize> {
    let (mut good, mut prev) = (0, 0.);
    for (i, pair) in south.windows(2).enumerate() {
        let travel = pair[0] - pair[1] + drift;
        if travel > 0. && travel.max((travel + prev) / 2.) >= 0.9 * step {
            good += 1;
        } else {
            good = 0;
        }
        if good == 3 {
            return Some(i + 1);
        }
        prev = travel;
    }
    None
}
pub fn measure<'a>(
    north: &[f64],
    south: &'a [f64],
    pulse_ms: u32,
    north_drift: f64,
) -> Result<Trial<'a>, Error> {
    use Error::*;
    if north.len() < 4 || pulse_ms == 0 {
        return Err(TooFewNorth);
    }
    if !north
        .iter()
        .chain(south)
        .chain([&north_drift])
        .all(|x| x.is_finite())
    {
        return Err(Erratic);
    }
    let n = (north.len() - 1) as f64;
    let mean = (north[north.len() - 1] - north[0]) / n;
    let drift = north_drift / n;
    let step = mean - drift;
    if step <= 0. {
        return Err(Erratic);
    }
    let rate = step / pulse_ms as f64;
    let i = steady(south, step, drift).ok_or(TooFewSouth)?;
    let travel = south[0] - south[i] + i as f64 * drift;
    let from = i - 2;
    let (position, motion) = scatter(north, mean);
    // Stop the rate estimate before a second stall. The lower median is
    // deliberate for alternating short and long steps.
    let mut lengths: Vec<_> = south[from..].windows(2).map(|w| w[0] - w[1]).collect();
    lengths.sort_by(f64::total_cmp);
    let shortest =
        lengths[(lengths.len() - 1) / 2] - (3. * (motion + 2. * position).sqrt()).max(0.15 * step);
    let end = (i + 1..south.len())
        .find(|&j| south[j - 1] - south[j] < shortest)
        .unwrap_or(south.len())
        - 1;
    let count = (end - from) as f64;
    let speed = (south[from] - south[end]) / count + drift;
    if speed <= 0. {
        return Err(Erratic);
    }
    let moved = travel / speed;
    let px = (i as f64 - moved) * step;
    let share = moved / count;
    let read = if i == end {
        (1. - share).powi(2)
    } else {
        1. + share * share
    };
    let variance = position * (1. + share * share + read)
        + motion
            * ((moved - 2.).max(0.) + 2. * (1. - share).powi(2) + (count - 2.) * share * share);
    let sigma_ms = variance.sqrt() / rate;
    let k = (south.len() - 1) as f64;
    let margin_px = 0.05 * k * step + 3. * (variance + motion * (n + k) + 2. * position).sqrt();
    if (i as f64 * step - travel) / rate < -200_f64.max(3. * sigma_ms)
        || variance.sqrt() > 0.5 * step
    {
        return Err(Erratic);
    }
    if px >= 0.7 * n * step {
        return Err(TooFewNorth);
    }
    let px = px.max(0.);
    Ok(Trial {
        ms: (px / rate) as u32,
        px,
        steady_at: i,
        sigma_ms,
        margin_px,
        start: north[0],
        south,
        step,
        drift,
    })
}
