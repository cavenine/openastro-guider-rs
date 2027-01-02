//! Execute one session's ordered effects on a serialized equipment worker.
//! Deliver cancellation concurrently through Clock. Feed each terminal input
//! back to the same Session with the completion time, even after a stop.
use super::{CaptureArea, Fault, Input, Request};
use guider_equipment::{Camera, Clock, Error, Mount, Region};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    None,
    Pending,
    Failed(Error),
    Verified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StaleRequest(pub u64);

pub struct Worker {
    last_id: u64,
    crop: Option<Region>,
    awaiting_frame: bool,
    errors: u8,
}
impl Worker {
    pub fn new(crop: Option<Region>) -> Self {
        Self {
            last_id: 0,
            crop,
            awaiting_frame: false,
            errors: 0,
        }
    }
    pub fn execute(
        &mut self,
        time: &mut dyn Clock,
        camera: &mut dyn Camera,
        mount: &mut dyn Mount,
        request: Request,
    ) -> Result<(Input, Recovery), StaleRequest> {
        let id = request.id();
        if id <= self.last_id {
            return Err(StaleRequest(id));
        }
        self.last_id = id;
        Ok(match request {
            Request::Pulse(_, direction, ms) => (
                Input::Move(id, mount.pulse(time, direction, ms)),
                Recovery::None,
            ),
            Request::Capture(_, ms, area) => {
                let region = match area {
                    CaptureArea::Full => None,
                    CaptureArea::Tracking => self.crop,
                };
                match camera.capture(time, ms, region) {
                    Ok(frame) => {
                        self.errors = 0;
                        let report = if std::mem::take(&mut self.awaiting_frame) {
                            Recovery::Verified
                        } else {
                            Recovery::None
                        };
                        (Input::Image(id, frame), report)
                    }
                    Err(error) => {
                        let (fault, report) = self.failure(time, camera, error);
                        (Input::FailedCapture(id, fault), report)
                    }
                }
            }
        })
    }
    fn failure(
        &mut self,
        time: &mut dyn Clock,
        camera: &mut dyn Camera,
        error: Error,
    ) -> (Fault, Recovery) {
        use Error::*;
        if error == TransientDriver {
            self.errors += 1
        }
        if error == Offline || self.errors >= 3 {
            self.errors = 0;
            self.awaiting_frame = false;
            if let Err(e) = camera
                .connect(time, false)
                .and_then(|()| camera.connect(time, true))
            {
                return (Fault::Fatal, Recovery::Failed(e));
            }
            // Reconnected refills the session retry budget. Only a frame verifies recovery.
            self.awaiting_frame = true;
            return (Fault::Reconnected, Recovery::Pending);
        }
        let fault = match error {
            TransientDriver | Transport | Timeout => Fault::Transient,
            _ => Fault::Fatal,
        };
        let event = if self.awaiting_frame {
            Recovery::Failed(error)
        } else {
            Recovery::None
        };
        (fault, event)
    }
}
