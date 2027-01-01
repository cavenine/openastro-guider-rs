//! Blocking device contracts for a serialized worker outside the guiding core.
pub use guider_image::Frame;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Offline,
    Busy,
    Transport,
    Http(u16),
    Driver(i64),
    Invalid,
    Stale,
    Cancelled,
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
