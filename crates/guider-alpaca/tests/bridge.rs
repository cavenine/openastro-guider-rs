//! Launched only by the isolated, loopback-only AlpacaBridge harness.
use guider_alpaca::{AlpacaCamera, AlpacaMount, AlpacaRotator};
use guider_equipment::*;
use std::{
    net::{Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};
struct Time(Instant);
impl Clock for Time {
    fn now(&self) -> u64 {
        self.0.elapsed().as_millis() as u64
    }
    fn wait(&mut self, ms: u64) -> bool {
        std::thread::sleep(Duration::from_millis(ms));
        true
    }
}
fn addr(name: &str) -> SocketAddr {
    let port = std::env::var(name).unwrap().parse::<u16>().unwrap();
    (Ipv4Addr::LOCALHOST, port).into()
}
#[test]
#[ignore = "requires three isolated Bridge simulators from verification/fixtures/bridge"]
fn bridge() {
    let mut t = Time(Instant::now());
    let mut camera = AlpacaCamera::new(addr("BRIDGE_CAMERA"), 0, 17);
    let mut mount = AlpacaMount::new(addr("BRIDGE_TELESCOPE"), 0, 18);
    let mut rotator = AlpacaRotator::new(addr("BRIDGE_ROTATOR"), 0, 19);
    camera.connect(&mut t, true).unwrap();
    mount.connect(&mut t, true).unwrap();
    rotator.connect(&mut t, true).unwrap();
    assert_eq!(
        rotator.rotation(false),
        Rotation::Mechanical {
            deg: 90.,
            driver_reverse: false,
            profile_reverse: false
        }
    );
    let image = camera.capture(&mut t, 1000, None).unwrap();
    assert_eq!((image.width(), image.height()), (8, 6));
    for y in 0..6 {
        for x in 0..8 {
            assert_eq!(
                image.pixels()[y * 8 + x],
                (100 * x + y + 1) as u16,
                "pixel ({x},{y})"
            );
        }
    }
    assert_eq!(mount.pulse(&mut t, Direction::West, 250), Reply::Observed);
    camera.connect(&mut t, false).unwrap();
    mount.connect(&mut t, false).unwrap();
    rotator.connect(&mut t, false).unwrap();
}
