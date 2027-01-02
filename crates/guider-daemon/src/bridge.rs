//! One owner of the test equipment, independent of all client lifetimes.
//! No device endpoints or profile overrides are accepted over RPC.
use crate::{Hub, utc_ms};
use guider_alpaca::{AlpacaCamera, AlpacaMount, verify_simulator};
use guider_equipment::{Clock, Device};
use guider_protocol::Snapshot;
use guider_protocol::{ReplaySample, bridge::Command};
use guider_session::{
    Config, Event, Input, Request, Session, Vec2,
    equipment::{Recovery, StaleRequest, Worker},
};
use serde_json::Value;
use std::{io, ops::ControlFlow, sync::Arc};
use std::{
    net::Ipv4Addr,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;
use tokio::sync::oneshot;

type WorkResult = (Rig, Result<(Input, Recovery), StaleRequest>);
type Call = (Vec<u8>, oneshot::Sender<Option<Value>>);

// A closed channel can still yield buffered RPCs. Once the server drops
// all handles, drain only the equipment reply, never a queued guide command.
async fn next_call(requests: &mut mpsc::Receiver<Call>) -> Option<Call> {
    requests.recv().await.filter(|_| !requests.is_closed())
}

#[derive(Clone)]
pub struct Handle(mpsc::Sender<Call>);
impl Handle {
    pub async fn call(&self, line: &[u8]) -> io::Result<Option<Value>> {
        let (tx, rx) = oneshot::channel();
        self.0
            .send((line.to_owned(), tx))
            .await
            .map_err(io::Error::other)?;
        rx.await.map_err(io::Error::other)
    }
}

struct Timer(Instant, Arc<AtomicBool>);
impl Clock for Timer {
    fn now(&self) -> u64 {
        self.0.elapsed().as_millis() as u64
    }
    fn wait(&mut self, ms: u64) -> bool {
        let end = Instant::now() + Duration::from_millis(ms);
        while !self.1.load(Ordering::Acquire) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return true;
            }
            std::thread::sleep(left.min(Duration::from_millis(10)));
        }
        false
    }
}

struct Rig {
    camera: AlpacaCamera,
    mount: AlpacaMount,
    worker: Worker,
}
impl Rig {
    fn connect(&mut self, on: bool) -> bool {
        let mut timer = Timer(Instant::now(), Arc::default());
        let camera = self.camera.connect(&mut timer, on);
        let mount = self.mount.connect(&mut timer, on);
        camera.and(mount).is_ok()
    }
    fn execute(mut self, request: Request, mut timer: Timer) -> WorkResult {
        let result = self
            .worker
            .execute(&mut timer, &mut self.camera, &mut self.mount, request);
        // A failed reconnect invalidates the camera. Release the mount too.
        if self.camera.sensor().is_none() {
            self.connect(false);
        }
        (self, result)
    }
}

pub fn start(hub: Arc<Hub>) -> io::Result<(Handle, tokio::task::JoinHandle<()>)> {
    let endpoint = |key, kind| {
        let port = std::env::var(key)
            .unwrap_or_default()
            .parse::<u16>()
            .map_err(io::Error::other)?;
        verify_simulator(port, kind)
            .map_err(|_| io::Error::other("expected isolated AlpacaBridge fake"))?;
        Ok::<_, io::Error>((Ipv4Addr::LOCALHOST, port).into())
    };
    let rig = Rig {
        camera: AlpacaCamera::new(endpoint("BRIDGE_CAMERA", "Camera")?, 0, 17)
            .require_size(Config::REFERENCE_SIZE),
        mount: AlpacaMount::new(endpoint("BRIDGE_TELESCOPE", "Telescope")?, 0, 17),
        worker: Worker::new(None),
    };
    let (tx, rx) = mpsc::channel(32);
    let state = Driver::new(hub);
    Ok((Handle(tx), tokio::spawn(state.run(rx, rig))))
}

/// Single-owner simulator session. The socket loop supplies commands and the
/// serialized worker delivers completions. The driver itself performs no I/O
/// against equipment without the private Rig.
struct Driver {
    hub: Arc<Hub>,
    epoch: Instant,
    active: Option<(u64, Arc<AtomicBool>)>,
    config: Config,
    session: Session,
    view: Snapshot,
    frame: u64,
    connected: bool,
    next: Option<Request>,
}

impl Driver {
    fn new(hub: Arc<Hub>) -> Self {
        let config = Config::reference();
        Self {
            hub,
            epoch: Instant::now(),
            active: None,
            config,
            session: Session::new(config),
            view: Snapshot::bridge(),
            frame: 0,
            connected: false,
            next: None,
        }
    }

    fn step(&mut self, input: Input) -> Vec<Event> {
        let step = self
            .session
            .step(self.epoch.elapsed().as_millis() as u64, input);
        self.next = step.request;
        if let (Some(id), Some((active, token))) = (step.cancel, &self.active) {
            assert_eq!(id, *active, "session cancelled an unrelated request");
            token.store(true, Ordering::Release);
        }
        step.events
    }
    fn apply(&mut self, command: Command, rig: Option<&mut Rig>) -> Result<(), &'static str> {
        match command {
            Command::Connect(on) => {
                let rig = rig.ok_or("stop capture before changing equipment")?;
                if !rig.connect(on) {
                    self.connected = false;
                    rig.connect(false);
                    return Err("equipment connection failed");
                }
                self.connected = on;
            }
            Command::Guide(settle) => {
                let rig = rig
                    .filter(|_| self.connected)
                    .ok_or("equipment unavailable or session active")?;
                self.config.settle = settle;
                self.frame = 0;
                self.session = Session::new(self.config);
                rig.worker = Worker::new(None);
                self.step(Input::Guide);
            }
            Command::Dither(amount, settle) => {
                let spec = self.config.settle;
                if (spec.radius, spec.hold_ms, spec.timeout_ms)
                    != (settle.radius, settle.hold_ms, settle.timeout_ms)
                {
                    return Err("use the guide settle settings");
                }
                let actions = self.step(Input::Dither(Vec2(-amount, 0.), amount));
                let Some(Event::Dithered(delta)) = actions.first() else {
                    return Err("not ready to dither");
                };
                let event = self.view.shifted(
                    &self.hub.host,
                    utc_ms(),
                    self.session.lock_position(),
                    *delta,
                );
                self.publish(&actions, vec![event]);
            }
            Command::Stop => {
                let events = self.step(Input::Stop);
                self.publish(&events, vec![]);
            }
        }
        Ok(())
    }
    fn publish(&mut self, outputs: &[Event], mut events: Vec<Value>) {
        let Some(star) = self.session.measurement() else {
            for output in outputs {
                if let Event::SettleDone(ok, total, drops) = *output {
                    events.push(
                        self.view
                            .settle_done(&self.hub.host, utc_ms(), ok, total, drops),
                    );
                }
            }
            self.hub.publish(self.view, events);
            return;
        };
        let sample = ReplaySample {
            frame: self.frame,
            elapsed_ms: self.epoch.elapsed().as_millis() as u64,
            lock: self.session.lock_position(),
            star,
            average: self.session.average_distance().unwrap_or_default(),
            hold_ms: self.config.settle.hold_ms,
        };
        events.extend(self.view.replay(&self.hub.host, utc_ms(), sample, outputs));
        self.hub.publish(self.view, events);
    }
    fn request(&mut self, (line, tx): Call, mut rig: Option<&mut Rig>) {
        let view = self.view;
        let reply = guider_protocol::Target::Bridge(guider_protocol::Bridge {
            connected: self.connected,
            apply: &mut |cmd| self.apply(cmd, rig.as_deref_mut()),
        })
        .dispatch(&view, &line);
        let _ = tx.send(reply);
    }
    fn take_request(&mut self) -> Option<(Request, Timer)> {
        let request = self.next.take()?;
        let token = Arc::new(AtomicBool::new(false));
        self.active = Some((request.id(), token.clone()));
        Some((request, Timer(self.epoch, token)))
    }

    /// A stale dispatch is a driver fault. Stop before issuing further equipment requests.
    fn complete(&mut self, result: Result<(Input, Recovery), StaleRequest>) -> ControlFlow<()> {
        self.active = None;
        let (input, recovery) = match result {
            Ok(done) => done,
            Err(StaleRequest(id)) => {
                eprintln!("stale equipment request {id}, stopping bridge");
                return ControlFlow::Break(());
            }
        };
        if recovery != Recovery::None {
            eprintln!("camera recovery {recovery:?}");
        }
        if let Input::Image(_, image) = &input {
            self.frame += 1;
            self.hub.images.replace(self.frame, image.clone());
        }
        let events = self.step(input);
        self.publish(&events, vec![]);
        ControlFlow::Continue(())
    }

    /// Even when the last client handle disappears, drain the outstanding
    /// request through the same completion path as a normal Stop.
    async fn finish_job(
        &mut self,
        requests: &mut mpsc::Receiver<Call>,
        mut job: tokio::task::JoinHandle<WorkResult>,
    ) -> (Rig, ControlFlow<()>) {
        let finished = loop {
            tokio::select! {
                biased;
                done = &mut job => break Some(done.unwrap()),
                request = next_call(requests) => {
                    let Some(request) = request else { break None };
                    self.request(request, None);
                }
            }
        };
        // Completion and shutdown may become ready in the same poll. Stop
        // before processing the reply so it cannot dispatch another axis.
        if requests.is_closed() {
            let events = self.step(Input::Stop);
            self.publish(&events, vec![]);
        }
        let (rig, result) = match finished {
            Some(result) => result,
            None => job.await.unwrap(),
        };
        self.connected = rig.camera.sensor().is_some();
        (rig, self.complete(result))
    }

    async fn run(mut self, mut requests: mpsc::Receiver<Call>, mut rig: Rig) {
        let mut flow = ControlFlow::Continue(());
        while flow.is_continue() {
            flow = if let Some((work, timer)) = self.take_request() {
                let job = tokio::task::spawn_blocking(move || rig.execute(work, timer));
                let (ready, result) = self.finish_job(&mut requests, job).await;
                rig = ready;
                result
            } else if let Some(request) = next_call(&mut requests).await {
                // Connection checks are blocking too. Keep sockets responsive.
                (self, rig) = tokio::task::spawn_blocking(move || {
                    self.request(request, Some(&mut rig));
                    (self, rig)
                })
                .await
                .unwrap();
                ControlFlow::Continue(())
            } else {
                ControlFlow::Break(())
            };
        }
        if self.connected {
            tokio::task::spawn_blocking(move || rig.connect(false))
                .await
                .unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Driver, Rig};
    use crate::Hub;
    use guider_alpaca::{AlpacaCamera, AlpacaMount};
    use guider_session::{
        CaptureArea, Config, Frame, Input, Request,
        equipment::{Recovery, StaleRequest, Worker},
    };
    use std::sync::Arc;
    use tokio::sync::mpsc;

    fn driver() -> Driver {
        let mut d = Driver::new(Arc::new(Hub::new("test".into())));
        d.step(Input::Guide);
        d
    }

    fn star(id: u64, pos: usize) -> Input {
        let (w, h) = Config::REFERENCE_SIZE;
        let mut pixels = vec![0; w * h];
        pixels[pos * w + pos] = 2500;
        Input::Image(id, Frame::new(w, h, pixels, 65535).unwrap())
    }

    fn offline() -> Rig {
        let unused = ([127, 0, 0, 1], 0).into();
        Rig {
            camera: AlpacaCamera::new(unused, 0, 17),
            mount: AlpacaMount::new(unused, 0, 17),
            worker: Worker::new(None),
        }
    }

    #[tokio::test]
    async fn shutdown_discards_queued_calls() {
        let d = Driver::new(Arc::new(Hub::new("test".into())));
        let (tx, rx) = mpsc::channel(1);
        let (reply, response) = tokio::sync::oneshot::channel();
        tx.send((br#"{"id":1,"method":"get_app_state"}"#.to_vec(), reply))
            .await
            .unwrap();
        drop(tx);
        d.run(rx, offline()).await;
        assert!(response.await.is_err(), "buffered call ran after shutdown");
    }

    #[test]
    fn stale_dispatch_stops_the_driver() {
        let mut d = driver();
        d.take_request().unwrap();
        assert!(d.complete(Err(StaleRequest(1))).is_break());
        assert!(d.take_request().is_none());
    }

    #[test]
    fn verified_recovery_publishes_frame_and_resumes_tracking() {
        let mut d = driver();
        d.take_request().unwrap();
        assert!(
            d.complete(Ok((star(1, 16), Recovery::Verified)))
                .is_continue()
        );
        let (view, _) = d.hub.subscribe();
        assert_eq!(
            guider_protocol::Target::ReadOnly
                .dispatch(&view, br#"{"method":"get_app_state","id":1}"#)
                .unwrap()["result"],
            "Guiding"
        );
        assert_eq!(
            d.take_request().unwrap().0,
            Request::Capture(2, 1000, CaptureArea::Tracking)
        );
    }

    #[tokio::test]
    async fn simultaneous_shutdown_and_ra_completion_cannot_dispatch_dec() {
        use guider_session::{Direction, Reply};
        let mut d = driver();
        for id in [1, 2] {
            d.take_request().unwrap();
            assert!(
                d.complete(Ok((star(id, 15 + id as usize), Recovery::None)))
                    .is_continue()
            );
        }
        assert_eq!(
            d.take_request().unwrap().0,
            Request::Pulse(3, Direction::West, 250)
        );
        let (_, mut updates) = d.hub.subscribe();
        let (tx, mut rx) = mpsc::channel(1);
        let job = tokio::spawn(async move {
            (
                offline(),
                Ok((Input::Move(3, Reply::Observed), Recovery::None)),
            )
        });
        while !job.is_finished() {
            tokio::task::yield_now().await;
        }
        drop(tx);
        let (_, flow) = d.finish_job(&mut rx, job).await;
        assert!(flow.is_continue());
        assert!(d.take_request().is_none());
        let mut events = Vec::new();
        while let Ok((_, messages)) = updates.try_recv() {
            events.extend(messages.iter().cloned());
        }
        assert!(events.iter().any(|e| e["Event"] == "GuidingStopped"));
        let step = events.iter().find(|e| e["Event"] == "GuideStep").unwrap();
        assert_eq!(step["RADuration"], 250);
        assert!(step.get("DECDuration").is_none());
        assert!(step.get("DecLimited").is_none());
    }

    #[tokio::test]
    async fn shutdown_drains_the_cancelled_capture_and_publishes_stop() {
        use guider_session::Fault;
        let mut d = driver();
        d.take_request().unwrap();
        assert!(d.complete(Ok((star(1, 16), Recovery::None))).is_continue());
        let (request, timer) = d.take_request().unwrap();
        assert_eq!(request, Request::Capture(2, 1000, CaptureArea::Tracking));
        let (_, mut updates) = d.hub.subscribe();
        let (tx, mut rx) = mpsc::channel(1);
        drop(tx);
        let job = tokio::spawn(async move {
            assert!(timer.1.load(std::sync::atomic::Ordering::Acquire));
            (
                offline(),
                Ok((Input::FailedCapture(2, Fault::Fatal), Recovery::None)),
            )
        });
        let (_, flow) = d.finish_job(&mut rx, job).await;
        assert!(flow.is_continue());
        assert!(d.take_request().is_none());
        let mut stopped = 0;
        while let Ok((_, messages)) = updates.try_recv() {
            stopped += messages
                .iter()
                .filter(|e| e["Event"] == "GuidingStopped")
                .count();
        }
        assert_eq!(stopped, 1);
    }
}
