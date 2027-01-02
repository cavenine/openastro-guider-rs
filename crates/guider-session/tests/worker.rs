//! Worker contract independent of the Alpaca transport.
#![cfg(feature = "worker")]

use guider_equipment::{
    Camera, Clock, Device, Direction, Error, Frame, Mount, Region, Reply, Result,
};
use guider_session::{
    CaptureArea, Config, Fault, Input, Request, Session,
    equipment::{Recovery, StaleRequest, Worker},
};

struct Time;
impl Clock for Time {
    fn now(&self) -> u64 {
        0
    }
    fn wait(&mut self, _: u64) -> bool {
        true
    }
}

#[derive(Default)]
struct Sensor {
    regions: Vec<Option<Region>>,
    connections: Vec<bool>,
    error: Option<Error>,
    reject_connection: bool,
    star: bool,
}
impl Device for Sensor {
    fn connect(&mut self, _: &mut dyn Clock, connected: bool) -> Result<()> {
        self.connections.push(connected);
        if self.reject_connection && connected {
            Err(Error::Offline)
        } else {
            Ok(())
        }
    }
}
impl Camera for Sensor {
    fn capture(&mut self, _: &mut dyn Clock, ms: u32, region: Option<Region>) -> Result<Frame> {
        assert_eq!(ms, 500);
        self.regions.push(region);
        if let Some(err) = self.error {
            return Err(err);
        }
        if self.star {
            let (w, h) = Config::REFERENCE_SIZE;
            let mut pixels = vec![0; w * h];
            pixels[16 * w + 16] = 2500;
            return Frame::new(w, h, pixels, 65535).map_err(|_| Error::Invalid);
        }
        Ok(Frame::new(3, 2, vec![0, 1, 0, 0, 2, 0], 0).unwrap())
    }
}

#[derive(Default)]
struct Drive(Vec<(Direction, u32)>);
impl Device for Drive {
    fn connect(&mut self, _: &mut dyn Clock, _: bool) -> Result<()> {
        unreachable!()
    }
}
impl Mount for Drive {
    fn pulse(&mut self, _: &mut dyn Clock, direction: Direction, duration: u32) -> Reply {
        self.0.push((direction, duration));
        Reply::Unknown
    }
}

#[test]
fn explicit_capture_area_and_monotonic_ids_across_devices() {
    let roi = Region {
        x: 1,
        y: 0,
        width: 1,
        height: 2,
    };
    let mut worker = Worker::new(Some(roi));
    let mut sensor = Sensor::default();
    let mut drive = Drive::default();
    let mut send = |request| worker.execute(&mut Time, &mut sensor, &mut drive, request);
    let tracking = Request::Capture(1, 500, CaptureArea::Tracking);
    let pulse = Request::Pulse(2, Direction::South, 135);
    assert!(matches!(
        send(tracking),
        Ok((Input::Image(1, _), Recovery::None))
    ));
    assert!(matches!(
        send(pulse),
        Ok((Input::Move(2, Reply::Unknown), Recovery::None))
    ));
    assert!(matches!(send(pulse), Err(StaleRequest(2))));
    assert!(matches!(send(tracking), Err(StaleRequest(1))));
    assert!(matches!(
        send(Request::Capture(3, 500, CaptureArea::Full)),
        Ok((Input::Image(3, _), Recovery::None))
    ));
    assert_eq!(sensor.regions, [Some(roi), None]);
    assert_eq!(drive.0, [(Direction::South, 135)]);
}

#[test]
fn reconnect_needs_a_new_image() {
    let mut worker = Worker::new(None);
    let mut sensor = Sensor::default();
    let mut capture = |id, error| {
        sensor.error = error;
        worker
            .execute(
                &mut Time,
                &mut sensor,
                &mut Drive::default(),
                Request::Capture(id, 500, CaptureArea::Full),
            )
            .unwrap()
    };
    for id in 1..=2 {
        assert!(matches!(
            capture(id, Some(Error::TransientDriver)),
            (Input::FailedCapture(_, Fault::Transient), Recovery::None)
        ));
    }
    assert!(matches!(
        capture(3, Some(Error::TransientDriver)),
        (
            Input::FailedCapture(3, Fault::Reconnected),
            Recovery::Pending
        )
    ));
    assert!(matches!(
        capture(4, Some(Error::Timeout)),
        (
            Input::FailedCapture(4, Fault::Transient),
            Recovery::Failed(Error::Timeout)
        )
    ));
    assert!(matches!(
        capture(5, None),
        (Input::Image(5, _), Recovery::Verified)
    ));
    assert!(matches!(
        capture(6, None),
        (Input::Image(6, _), Recovery::None)
    ));
    assert_eq!(sensor.connections, [false, true]);
}

#[test]
fn failed_reconnect_and_invalid_geometry_are_fatal() {
    let mut sensor = Sensor {
        reject_connection: true,
        ..Sensor::default()
    };
    for (err, report) in [
        (Error::Geometry, Recovery::None),
        (Error::Offline, Recovery::Failed(Error::Offline)),
    ] {
        sensor.error = Some(err);
        let result = Worker::new(None).execute(
            &mut Time,
            &mut sensor,
            &mut Drive::default(),
            Request::Capture(1, 500, CaptureArea::Full),
        );
        assert!(
            matches!(result,Ok((Input::FailedCapture(1,Fault::Fatal),actual)) if actual==report)
        );
    }
    assert_eq!(sensor.connections, [false, true]);
}

#[test]
fn retry_budget_restarts_after_first_verified_frame() {
    let mut session = Session::new(Config {
        exposure_ms: 500,
        ..Config::reference()
    });
    let mut sensor = Sensor {
        star: true,
        ..Sensor::default()
    };
    let mut worker = Worker::new(None);
    let mut step = session.step(0, Input::Guide);
    for (index, expected) in [
        Recovery::None,
        Recovery::None,
        Recovery::None,
        Recovery::Pending,
        Recovery::Verified,
        Recovery::None,
    ]
    .into_iter()
    .enumerate()
    {
        let id = index as u64 + 1;
        sensor.error = matches!(id, 2..=4 | 6).then_some(Error::TransientDriver);
        let request = step.request.unwrap();
        assert!(matches!(request,Request::Capture(n,500,_) if n==id));
        let (input, report) = worker
            .execute(&mut Time, &mut sensor, &mut Drive::default(), request)
            .unwrap();
        assert_eq!(report, expected, "capture {id}");
        step = session.step(id * 500, input);
        assert!(matches!(step.request,Some(Request::Capture(n,500,_)) if n==id+1));
    }
    assert_eq!(sensor.connections, [false, true]);
}
