use super::{Endpoint, wait};
use guider_equipment::{Camera, Clock, Device, Error, Frame, Region, Result};
use serde_json::Value;
use std::net::SocketAddr;

pub struct AlpacaCamera {
    device: Endpoint,
    sensor: Option<Region>,
    required_size: Option<(usize, usize)>,
}
impl AlpacaCamera {
    pub fn new(addr: SocketAddr, index: u32, client: u32) -> Self {
        Self {
            device: Endpoint::new(addr, "camera", index, client),
            sensor: None,
            required_size: None,
        }
    }
    /// Validate a fixed equipment profile on initial connection and every reconnect.
    pub fn require_size(mut self, size: (usize, usize)) -> Self {
        self.required_size = Some(size);
        self
    }

    pub fn sensor(&self) -> Option<Region> {
        self.sensor
    }
    fn number(&mut self, name: &str) -> Result<usize> {
        self.device
            .get(name)?
            .as_u64()
            .and_then(|n| n.try_into().ok())
            .ok_or(Error::Invalid)
    }
    fn region(&mut self, full: Region, r: Region) -> Result<()> {
        if r.width == 0
            || r.height == 0
            || r.width > full.width.saturating_sub(r.x)
            || r.height > full.height.saturating_sub(r.y)
        {
            return Err(Error::Geometry);
        }
        if self.number("binx")? != 1 || self.number("biny")? != 1 {
            return Err(Error::Geometry);
        }
        let fields = [
            ("StartX", r.x),
            ("StartY", r.y),
            ("NumX", r.width),
            ("NumY", r.height),
        ];
        for (name, n) in fields {
            self.device
                .put(&name.to_lowercase(), &format!("&{name}={n}"))?;
        }
        for (name, n) in fields {
            if self.number(&name.to_lowercase())? != n {
                return Err(Error::Geometry);
            }
        }
        Ok(())
    }
    fn expose(&mut self, time: &mut dyn Clock, ms: u64) -> Result<Value> {
        self.device.put(
            "startexposure",
            &format!("&Duration={}.{:03}&Light=true", ms / 1000, ms % 1000),
        )?;
        let end = time.now() + ms;
        wait(time, ms.saturating_sub(100))?;
        loop {
            let interval = poll_interval(time.now().saturating_sub(end));
            wait(time, interval)?;
            let ready = self.device.flag("imageready")?;
            check_deadline(time, end)?;
            if ready {
                if self.number("camerastate")? != 0 {
                    return Err(Error::Stale);
                }
                let image = self.device.get("imagearray")?;
                check_deadline(time, end)?;
                return Ok(image);
            }
        }
    }
}
fn poll_interval(overdue: u64) -> u64 {
    (overdue / 4).clamp(20, 250)
}
fn check_deadline(time: &mut dyn Clock, end: u64) -> Result<()> {
    wait(time, 0)?;
    if time.now() > end + 10000 {
        Err(Error::Timeout)
    } else {
        Ok(())
    }
}
impl Device for AlpacaCamera {
    fn connect(&mut self, time: &mut dyn Clock, wanted: bool) -> Result<()> {
        self.sensor = None;
        self.device.connect(time, wanted)?;
        if wanted {
            let width = self.number("cameraxsize")?;
            let height = self.number("cameraysize")?;
            if !(1..=16_777_216).contains(&width.saturating_mul(height))
                || self
                    .required_size
                    .is_some_and(|size| size != (width, height))
            {
                return Err(Error::Geometry);
            }
            self.sensor = Some(Region {
                x: 0,
                y: 0,
                width,
                height,
            });
        }
        Ok(())
    }
}
impl Camera for AlpacaCamera {
    fn capture(&mut self, time: &mut dyn Clock, ms: u32, crop: Option<Region>) -> Result<Frame> {
        let full = self
            .sensor
            .filter(|_| self.device.online)
            .ok_or(Error::Offline)?;
        let r = crop.unwrap_or(full);
        wait(time, 0)?;
        if self.number("camerastate")? != 0 {
            return Err(Error::Busy);
        }
        self.region(full, r)?;
        wait(time, 0)?;
        match self.expose(time, ms.into()) {
            Ok(image) => decode(image, r, full),
            Err(err) => {
                // An uncertain start may still leave an exposure running.
                if self.device.put("abortexposure", "").is_err() {
                    self.sensor = None;
                    // A confirmed disconnect already forces a reconnect. Other
                    // transient failures must not retry an unconfirmed abort.
                    if err != Error::Offline {
                        return Err(Error::AbortFailed);
                    }
                }
                Err(err)
            }
        }
    }
}
fn decode(image: Value, r: Region, full: Region) -> Result<Frame> {
    let columns = image.as_array().ok_or(Error::Invalid)?;
    let fits = |s: Region| {
        columns.len() == s.width
            && columns
                .iter()
                .all(|col| col.as_array().map(Vec::len) == Some(s.height))
    };
    let actual = if fits(full) {
        full
    } else if fits(r) {
        r
    } else {
        return Err(Error::Geometry);
    };
    let mut pixels = vec![0; full.width * full.height];
    for (x, column) in columns
        .iter()
        .skip(r.x - actual.x)
        .take(r.width)
        .enumerate()
    {
        for (y, v) in column
            .as_array()
            .unwrap()
            .iter()
            .skip(r.y - actual.y)
            .take(r.height)
            .enumerate()
        {
            pixels[(r.y + y) * full.width + r.x + x] = v
                .as_u64()
                .and_then(|n| n.try_into().ok())
                .ok_or(Error::Invalid)?;
        }
    }
    Ok(Frame::new(full.width, full.height, pixels, 0).unwrap())
}
#[test]
fn polling() {
    assert_eq!(
        [0, 83, 84, 999, 1000].map(poll_interval),
        [20, 20, 21, 249, 250]
    );
}
