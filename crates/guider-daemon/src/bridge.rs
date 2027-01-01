//! One owner of the test equipment, independent of all client lifetimes.
//! No device endpoints or profile overrides are accepted over RPC.
use super::*;
use guider_alpaca::{AlpacaCamera, AlpacaMount, verify_simulator};
use guider_equipment::{Clock, Device};
use guider_protocol::{ReplaySample, bridge::Command};
use guider_session::{Config, Input, Output, Reply, Session, Vec2, equipment::Worker};
use std::{
    net::Ipv4Addr,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

type Request = (Vec<u8>, oneshot::Sender<Option<Value>>);

#[derive(Clone)]
pub struct Handle(mpsc::Sender<Request>);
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
    timer: Timer,
}
impl Rig {
    fn connect(&mut self, on: bool) -> bool {
        let camera = self.camera.connect(&mut self.timer, on);
        let mount = self.mount.connect(&mut self.timer, on);
        camera.and(mount).is_ok()
            && (!on || self.camera.sensor().map(|r| (r.width, r.height)) == Some((33, 33)))
    }
    fn execute(mut self, effect: Output) -> (Self, Input) {
        let (input, _) = self
            .worker
            .execute(&mut self.timer, &mut self.camera, &mut self.mount, &effect)
            .expect("one new equipment request");
        (self, input)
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
    let cancel = Arc::<AtomicBool>::default();
    let epoch = Instant::now();
    let rig = Rig {
        camera: AlpacaCamera::new(endpoint("BRIDGE_CAMERA", "Camera")?, 0, 17),
        mount: AlpacaMount::new(endpoint("BRIDGE_TELESCOPE", "Telescope")?, 0, 17),
        worker: Worker::new(None),
        timer: Timer(epoch, cancel.clone()),
    };
    let (tx, rx) = mpsc::channel(32);
    let config = Config::reference();
    let state = Driver {
        hub,
        epoch,
        cancel,
        config,
        session: Session::new(config),
        view: Snapshot::bridge(),
        frame: 0,
        connected: false,
        actions: vec![],
    };
    Ok((Handle(tx), tokio::spawn(state.run(rx, rig))))
}

struct Driver {
    hub: Arc<Hub>,
    epoch: Instant,
    cancel: Arc<AtomicBool>,
    config: Config,
    session: Session,
    view: Snapshot,
    frame: u64,
    connected: bool,
    actions: Vec<Output>,
}

impl Driver {
    fn step(&mut self, input: Input) -> Vec<Output> {
        self.session
            .step(self.epoch.elapsed().as_millis() as u64, input)
    }
    fn apply(&mut self, command: Command, rig: Option<&mut Rig>) -> Result<(), &'static str> {
        match command {
            Command::Connect(on) => {
                let rig = rig.ok_or("stop capture before changing equipment")?;
                self.cancel.store(false, Ordering::Release);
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
                self.cancel.store(false, Ordering::Release);
                self.session = Session::new(self.config);
                rig.worker = Worker::new(None);
                self.actions = self.step(Input::Guide);
            }
            Command::Dither(amount, settle) => {
                let spec = self.config.settle;
                if (spec.radius, spec.hold_ms, spec.timeout_ms)
                    != (settle.radius, settle.hold_ms, settle.timeout_ms)
                {
                    return Err("use the guide settle settings");
                }
                let actions = self.step(Input::Dither(Vec2(-amount, 0.), amount));
                let Some(Output::Dithered(delta)) = actions.first() else {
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
                self.cancel.store(true, Ordering::Release);
                let events = self.step(Input::Stop);
                self.publish(&events, vec![]);
            }
        }
        Ok(())
    }
    fn publish(&mut self, outputs: &[Output], mut events: Vec<Value>) {
        let Some(star) = self.session.measurement() else {
            for output in outputs {
                if let Output::SettleDone(ok, total, drops) = *output {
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
    fn request(&mut self, (line, tx): Request, mut rig: Option<&mut Rig>) {
        let view = self.view;
        let reply = view.bridge_call(&line, self.connected, &mut |cmd| {
            self.apply(cmd, rig.as_deref_mut())
        });
        let _ = tx.send(reply);
    }
    async fn run(mut self, mut requests: mpsc::Receiver<Request>, mut rig: Rig) {
        let mut pending = None;
        'session: loop {
            let Some(work @ (Output::Capture(..) | Output::Pulse(..))) = self.actions.pop() else {
                let Some(request) = requests.recv().await else {
                    break;
                };
                // Connection checks are blocking too. Keep sockets responsive.
                (self, rig) = tokio::task::spawn_blocking(move || {
                    self.request(request, Some(&mut rig));
                    (self, rig)
                })
                .await
                .unwrap();
                continue;
            };
            let mut job = tokio::task::spawn_blocking(move || rig.execute(work));
            let input;
            loop {
                tokio::select! {
                    done=&mut job=>{(rig,input)=done.unwrap();break;}
                    request=requests.recv()=>{
                        let Some(request)=request else{
                            self.cancel.store(true,Ordering::Release);
                            (rig,_)=job.await.unwrap();
                            break 'session
                        };
                        self.request(request,None);
                    }
                }
            }
            if let Input::Image(_, image) = &input {
                self.frame += 1;
                self.hub.images.replace(self.frame, image.pixels().to_vec());
            }
            let outputs = self.step(input);
            let mut events = vec![];
            for output in outputs {
                match output {
                    Output::Capture(..) | Output::Pulse(..) => self.actions.push(output),
                    Output::Correction(..) => pending = Some(output),
                    Output::StepDone(Reply::Observed) => events.extend(pending.take()),
                    Output::StepDone(_) => pending = None,
                    _ => events.push(output),
                }
            }
            // A zero correction has no pulse completion. Never publish a
            // nonzero planned move as a GuideStep before observing idle.
            if !matches!(self.actions.last(), Some(Output::Pulse(..))) {
                events.extend(pending.take());
            }
            self.publish(&events, vec![]);
        }
        if self.connected {
            self.cancel.store(false, Ordering::Release);
            tokio::task::spawn_blocking(move || rig.connect(false))
                .await
                .unwrap();
        }
    }
}
