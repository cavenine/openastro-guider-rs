//! Execute one session's ordered effects on a serialized equipment worker.
//! Deliver cancellation concurrently through Clock. Feed each terminal input
//! back to the same Session with the completion time, even after a stop.
use super::{Fault, Input, Output};
use guider_equipment::{Camera, Clock, Error, Mount, Region};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    None,
    Pending,
    Failed(Error),
    Verified,
}

pub struct Worker {
    last_id: u64,
    crop: Option<Region>,
    tracking: bool,
    awaiting_frame: bool,
    errors: u8,
}
impl Worker {
    pub fn new(crop: Option<Region>) -> Self {
        Self {
            last_id: 0,
            crop,
            tracking: false,
            awaiting_frame: false,
            errors: 0,
        }
    }
    pub fn execute(
        &mut self,
        time: &mut dyn Clock,
        camera: &mut dyn Camera,
        mount: &mut dyn Mount,
        effect: &Output,
    ) -> Option<(Input, Recovery)> {
        match *effect {
            Output::GuidingStarted => self.tracking = true,
            Output::StarLost | Output::LoopStopped => self.tracking = false,
            Output::Pulse(id, direction, ms) if id > self.last_id => {
                self.last_id = id;
                return Some((
                    Input::Move(id, mount.pulse(time, direction, ms)),
                    Recovery::None,
                ));
            }
            Output::Capture(id, ms) if id > self.last_id => {
                self.last_id = id;
                let region = if self.tracking { self.crop } else { None };
                return Some(match camera.capture(time, ms, region) {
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
                        self.tracking = false;
                        let (fault, report) = self.failure(time, camera, error);
                        (Input::FailedCapture(id, fault), report)
                    }
                });
            }
            _ => {}
        }
        None
    }
    fn failure(
        &mut self,
        time: &mut dyn Clock,
        camera: &mut dyn Camera,
        error: Error,
    ) -> (Fault, Recovery) {
        use Error::*;
        if error == Driver(1280) {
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
            Driver(1280) | Transport | Timeout => Fault::Transient,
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
