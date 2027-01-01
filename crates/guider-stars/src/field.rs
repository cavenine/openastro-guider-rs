//! Displacement from an accepted primary and an ordered set of secondary seeds.
//! Positions are camera pixels. Supply finite positions and positive SNR.
use crate::Star;
use std::ops::{Add, Mul, Sub};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Point(pub f64, pub f64);
impl Point {
    pub fn squared(self) -> f64 {
        self.0 * self.0 + self.1 * self.1
    }
    fn length(self) -> f64 {
        self.0.hypot(self.1)
    }
}
impl Add for Point {
    type Output = Self;
    fn add(self, q: Self) -> Self {
        Self(self.0 + q.0, self.1 + q.1)
    }
}
impl Sub for Point {
    type Output = Self;
    fn sub(self, q: Self) -> Self {
        Self(self.0 - q.0, self.1 - q.1)
    }
}
impl Mul<f64> for Point {
    type Output = Self;
    fn mul(self, q: f64) -> Self {
        Self(self.0 * q, self.1 * q)
    }
}

pub struct Estimate {
    pub offset: Point,
    /// Includes the primary and every successful find, even a discarded hot pixel.
    pub found: usize,
    /// Number in the reported offset, one during fallback.
    pub contributors: usize,
    pub refined: bool,
}

#[derive(Default)]
struct Noise {
    last: Option<([Point; 3], bool)>,
    steps: u64,
    power: [f64; 3],
    kept: u64,
    variance: f64,
}
impl Noise {
    fn add(&mut self, now: [Point; 3], used: bool) {
        if let Some((prev, kept)) = self.last.replace((now, used)) {
            let delta: [Point; 3] = std::array::from_fn(|i| now[i] - prev[i]);
            self.steps += 1;
            for (mean, d) in self.power.iter_mut().zip(delta) {
                *mean += (d.squared() - *mean) / self.steps.min(30) as f64;
            }
            if used && kept {
                self.kept += 1;
                self.variance += ((delta[0] - delta[1]).squared() / 4. - self.variance)
                    / self.kept.min(30) as f64;
            }
        }
    }
    fn fixed(&self) -> bool {
        let motion = self.power[1].min(self.power[2]);
        self.steps >= 20 && motion > 0.02 * 0.02 && self.power[0] < 0.25 * motion
    }
    fn sigma(&self, spread: f64) -> f64 {
        if self.kept >= 5 {
            self.variance.sqrt()
        } else {
            spread
        }
    }
}
#[derive(Default)]
struct Track {
    noise: Noise,
    misses: u8,
}
struct Secondary {
    separation: Point,
    last: Option<Point>,
    reference: Point,
    offset: Point,
    frames: u8,
    zeros: u8,
    track: Track,
}
impl Secondary {
    fn reset(&mut self, at: Point, offset: Point, frames: u8) {
        self.reference = at;
        self.offset = offset;
        self.frames = frames;
    }
    fn reject(&mut self, d: Point, count: usize) -> bool {
        if d.0 == 0. || d.1 == 0. {
            self.zeros += 1;
        } else {
            self.zeros = self.zeros.saturating_sub(1);
        }
        d == Point::default() || self.zeros == 5 || (count > 2 && self.track.noise.fixed())
    }
}

#[derive(Default)]
struct Distances {
    n: u64,
    mean: f64,
    sum: f64,
}
impl Distances {
    fn add(&mut self, d: f64) -> f64 {
        self.n += 1;
        let diff = d - self.mean;
        self.mean += diff / self.n as f64;
        self.sum += diff * (d - self.mean);
        (self.sum / self.n.saturating_sub(1).max(1) as f64).sqrt()
    }
}
pub struct Field {
    pub max_stars: usize,
    pub stability_sigma: f64,
    primary: Track,
    stars: Vec<Option<Secondary>>,
    distances: Distances,
    stabilizing: bool,
    moved: bool,
}

struct Sample {
    id: Option<usize>,
    position: Point,
    motion: Point,
    offset: Point,
    weight: f64,
    used: bool,
}
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.
}
impl Field {
    pub fn new(primary: Point, seeds: &[Point]) -> Self {
        let stars = seeds
            .iter()
            .map(|&reference| {
                Some(Secondary {
                    separation: reference - primary,
                    last: Some(reference),
                    reference,
                    offset: Point::default(),
                    frames: 20,
                    zeros: 0,
                    track: Track::default(),
                })
            })
            .collect();
        Self {
            max_stars: 9,
            stability_sigma: 5.,
            primary: Track::default(),
            stars,
            distances: Distances::default(),
            stabilizing: true,
            moved: false,
        }
    }
    pub fn lock_moved(&mut self) {
        self.stabilizing = true;
        self.moved = true;
    }
    fn track(&mut self, id: Option<usize>) -> &mut Track {
        match id {
            None => &mut self.primary,
            Some(i) => &mut self.stars[i].as_mut().unwrap().track,
        }
    }
    /// Call once per accepted primary. The finder receives the original seed index
    /// and predicted position. Return None on loss. For a moved lock, search at
    /// the previous location if the prediction lies outside the usable frame.
    pub fn refine(
        &mut self,
        primary: Star,
        lock: Point,
        find: &mut dyn FnMut(usize, Point) -> Option<Star>,
    ) -> Estimate {
        let pos = Point(primary.x, primary.y);
        let p = pos - lock;
        let mut result = Estimate {
            offset: p,
            found: 1,
            contributors: 1,
            refined: false,
        };
        let distance = p.length();
        let sigma = self.distances.add(distance);
        if self.distances.n > 5 {
            if self.stabilizing {
                self.stabilizing = distance > 2. * sigma;
            } else {
                self.stabilizing = distance > self.stability_sigma * sigma;
            }
        }
        let reset = self.moved && !self.stabilizing;
        let mut count = 1 + self.stars.iter().flatten().count();
        if self.stabilizing || reset || count == 1 || p == Point::default() {
            self.primary.noise.last = None;
            for (i, slot) in self.stars.iter_mut().enumerate() {
                if let Some(s) = slot {
                    s.track.noise.last = None;
                    if reset {
                        s.last = detected(find(i, pos + s.separation)).map(|a| Point(a.x, a.y));
                        s.frames = 0;
                    }
                }
            }
            if reset {
                self.moved = false;
            }
            return result;
        }
        let mut samples = vec![Sample {
            id: None,
            position: pos,
            motion: p,
            offset: p,
            weight: 1.,
            used: false,
        }];
        for (i, slot) in self.stars.iter_mut().enumerate() {
            let Some(s) = slot else { continue };
            if result.found >= self.max_stars {
                s.track.noise.last = None;
                continue;
            }
            let star = detected(find(i, s.last.unwrap_or(pos + s.separation)));
            s.last = star.map(|a| Point(a.x, a.y));
            let Some(a) = star else {
                s.track.noise.last = None;
                continue;
            };
            result.found += 1;
            let position = Point(a.x, a.y);
            if s.frames == 0 {
                s.reset(position, p, 1);
                continue;
            }
            let motion = position - s.reference;
            if s.reject(motion, count) {
                *slot = None;
                count -= 1;
                continue;
            }
            samples.push(Sample {
                id: Some(i),
                position,
                motion,
                offset: motion + s.offset,
                weight: a.snr / primary.snr,
                used: false,
            });
        }
        self.combine(&mut samples, sigma, &mut result);
        result
    }
    fn combine(&mut self, samples: &mut [Sample], sigma: f64, result: &mut Estimate) {
        let p = result.offset;
        let center = Point(
            median(samples.iter().map(|a| a.offset.0).collect()),
            median(samples.iter().map(|a| a.offset.1).collect()),
        );
        let radii: Vec<_> = samples
            .iter()
            .map(|a| (a.offset - center).length())
            .collect();
        let pair = samples.len() == 2;
        let spread = if pair {
            sigma / 0.655
        } else {
            median(radii.clone()) / 1.1774
        };
        let mut weight = 0.;
        let mut sum = Point::default();
        let mut contributors = 0;
        for (a, r) in samples.iter_mut().zip(radii) {
            let tolerance = 4. * self.track(a.id).noise.sigma(spread).max(0.02);
            a.used = r <= tolerance || (pair && a.id.is_none());
            if a.used {
                weight += a.weight;
                sum = sum + a.offset * a.weight;
                contributors += 1;
            }
        }
        let mean = if weight > 0. {
            Point(sum.0 / weight, sum.1 / weight)
        } else {
            p
        };
        let primary_used = samples[0].used;
        let outvoted = !primary_used && self.primary.misses >= 10;
        for a in samples {
            let track = self.track(a.id);
            track.noise.add([a.motion, center, p], a.used);
            if a.used {
                track.misses = if a.id.is_none() {
                    0
                } else {
                    track.misses.saturating_sub(1)
                };
            } else {
                track.misses += 1;
            }
            let expired = track.misses > 10;
            if expired || outvoted {
                *track = Track::default();
            }
            if let Some(i) = a.id {
                let s = self.stars[i].as_mut().unwrap();
                if primary_used {
                    let frames = if a.used && s.frames < 20 {
                        s.frames += 1;
                        f64::from(s.frames)
                    } else {
                        200.
                    };
                    let drift = a.offset - p;
                    s.offset = s.offset - Point(drift.0 / frames, drift.1 / frames);
                }
                if outvoted {
                    s.reset(a.position, p, 1);
                } else if expired {
                    s.reset(a.position, mean, 20);
                }
            }
        }
        if !outvoted && self.primary.misses <= 3 && contributors > usize::from(primary_used) {
            result.offset = mean;
            result.refined = true;
            result.contributors = contributors;
        }
    }
}
fn detected(star: Option<Star>) -> Option<Star> {
    star.filter(Star::found)
}
