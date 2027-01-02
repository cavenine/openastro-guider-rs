//! Blocking device contracts for a serialized worker outside the guiding core.
pub use guider_image::Frame;
pub use guider_types::{Direction, Reply, Rotation};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Offline,
    Busy,
    Transport,
    Http(u16),
    Unsupported,
    TransientDriver,
    Driver(i64),
    Invalid,
    Stale,
    Cancelled,
    /// The exposure state is unknown. No retry before an explicit reconnect.
    AbortFailed,
    Timeout,
    Geometry,
}
pub type Result<T> = std::result::Result<T, Error>;

/// Monotonic milliseconds. Return false on cancellation, including zero waits.
pub trait Clock {
    fn now(&self) -> u64;
    fn wait(&mut self, ms: u64) -> bool;
}
pub trait Device {
    fn connect(&mut self, time: &mut dyn Clock, wanted: bool) -> Result<()>;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

pub trait Camera: Device {
    /// Return sensor coordinates with unobserved pixels cleared. None means full.
    fn capture(&mut self, time: &mut dyn Clock, ms: u32, crop: Option<Region>) -> Result<Frame>;
}
pub trait Mount: Device {
    /// Observed means idle after the requested interval. Only frames show motion.
    fn pulse(&mut self, time: &mut dyn Clock, direction: Direction, ms: u32) -> Reply;
}
pub trait Rotator: Device {
    fn rotation(&mut self, profile_reverse: bool) -> Rotation;
}
