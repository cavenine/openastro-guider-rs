use super::Endpoint;
use guider_equipment::{Clock, Device, Direction, Error, Mount, Reply, Result, Rotation, Rotator};
use std::net::SocketAddr;

pub struct AlpacaMount(Endpoint);
impl AlpacaMount {
    pub fn new(addr: SocketAddr, index: u32, client: u32) -> Self {
        Self(Endpoint::new(addr, "telescope", index, client))
    }
    fn ready(&mut self, time: &mut dyn Clock) -> Result<bool> {
        Ok(self.0.online
            && time.wait(0)
            && self.0.flag("canpulseguide")?
            && time.wait(0)
            && !self.0.flag("slewing")?
            && time.wait(0)
            && !self.0.flag("ispulseguiding")?)
    }
}
impl Device for AlpacaMount {
    fn connect(&mut self, time: &mut dyn Clock, wanted: bool) -> Result<()> {
        self.0.connect(time, wanted)
    }
}

fn request_timeout(ms: u64) -> u64 {
    (ms + 10000).max(15000)
}
fn before_poll(ms: u64, elapsed: u64) -> u64 {
    if elapsed < ms { ms - elapsed + 10 } else { 0 }
}

impl Mount for AlpacaMount {
    fn pulse(&mut self, time: &mut dyn Clock, direction: Direction, ms: u32) -> Reply {
        if ms == 0 || self.ready(time) != Ok(true) || !time.wait(0) {
            return Reply::Refused;
        }
        let code = match direction {
            Direction::North => 0,
            Direction::South => 1,
            Direction::East => 2,
            Direction::West => 3,
        };
        let ms = u64::from(ms);
        let start = time.now();
        let timeout = request_timeout(ms);
        let sent = self.0.request(
            "pulseguide",
            Some(&format!("&Direction={code}&Duration={ms}")),
            timeout,
        );
        let elapsed = time.now().saturating_sub(start);
        if sent.is_err() || elapsed >= timeout || !time.wait(before_poll(ms, elapsed)) {
            return Reply::Unknown;
        }
        let limit = ms.max(elapsed) + 2000;
        loop {
            let busy = self.0.flag("ispulseguiding");
            if time.now().wrapping_sub(start) > limit || !time.wait(0) {
                return Reply::Unknown;
            }
            match busy {
                Ok(false) => return Reply::Observed,
                Ok(true) if time.wait(20) => continue,
                _ => return Reply::Unknown,
            }
        }
    }
}

pub struct AlpacaRotator(Endpoint);
impl Device for AlpacaRotator {
    fn connect(&mut self, time: &mut dyn Clock, wanted: bool) -> Result<()> {
        self.0.connect(time, wanted)
    }
}
impl AlpacaRotator {
    pub fn new(addr: SocketAddr, index: u32, client: u32) -> Self {
        Self(Endpoint::new(addr, "rotator", index, client))
    }
    fn angle(&mut self, name: &str) -> Result<f64> {
        self.0
            .get(name)?
            .as_f64()
            .filter(|n| (0.0..360.0).contains(n))
            .ok_or(Error::Invalid)
    }
    fn sample(&mut self, profile_reverse: bool) -> Result<Rotation> {
        let deg = match self.angle("mechanicalposition") {
            Ok(n) => n,
            Err(Error::Unsupported | Error::Http(400 | 404)) => {
                return self.angle("position").map(Rotation::SkyOnly);
            }
            Err(Error::Driver(n))
                if n < 0 && matches!(self.0.get("interfaceversion")?.as_u64(), Some(1 | 2)) =>
            {
                return self.angle("position").map(Rotation::SkyOnly);
            }
            Err(e) => return Err(e),
        };
        let driver_reverse = match self.0.flag("reverse") {
            Err(Error::Unsupported | Error::Http(400 | 404)) => false,
            other => other?,
        };
        Ok(Rotation::Mechanical {
            deg,
            driver_reverse,
            profile_reverse,
        })
    }
}
impl Rotator for AlpacaRotator {
    fn rotation(&mut self, profile_reverse: bool) -> Rotation {
        if !self.0.online {
            return Rotation::Absent;
        }
        self.sample(profile_reverse).unwrap_or(Rotation::ReadFailed)
    }
}
#[test]
fn pulse_timing() {
    assert_eq!(request_timeout(6000), 16000);
    assert_eq!(request_timeout(100), 15000);
    assert_eq!(before_poll(100, 10), 100);
    assert_eq!(before_poll(100, 300), 0);
}
