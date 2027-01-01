use guider_equipment::Clock;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    thread,
};
use tiny_http::{Response, Server};

#[derive(Default)]
pub struct Time {
    pub ms: u64,
    pub cancel: Option<u64>,
}
impl Clock for Time {
    fn now(&self) -> u64 {
        self.ms
    }
    fn wait(&mut self, ms: u64) -> bool {
        self.ms += ms;
        self.cancel.is_none_or(|end| self.ms < end)
    }
}

pub struct State {
    pub props: HashMap<String, Value>,
    pub calls: Vec<String>,
    pub faults: Vec<(&'static str, Value)>,
    pending: Option<Vec<Vec<u16>>>,
    pub scene: Vec<Vec<u16>>,
}
impl State {
    pub fn inject(&mut self, key: &'static str, value: Value) {
        self.faults.push((key, value))
    }
    fn handle(&mut self, key: &str, params: Vec<(&str, &str)>) -> Value {
        self.calls.push(key.into());
        let id: u32 = params
            .iter()
            .find(|p| p.0 == "ClientTransactionID")
            .unwrap()
            .1
            .parse()
            .unwrap();
        assert_ne!(id, 0);
        assert!(params.contains(&("ClientID", "17")));
        let mut reply = json!({"ErrorNumber":0,"ErrorMessage":"","ClientTransactionID":id,"ServerTransactionID":self.calls.len()});
        if self.faults.first().is_some_and(|p| p.0 == key) {
            let change = self.faults.remove(0).1;
            for (k, v) in change.as_object().unwrap() {
                reply[k] = v.clone()
            }
            return reply;
        }
        let (method, op) = key.split_once(' ').unwrap();
        if op == "imageready" && self.props["imageready"] == true {
            self.props.insert("camerastate".into(), json!(0));
        }
        let prop = |n: &str| self.props[n].as_u64().unwrap() as usize;
        if method == "GET" {
            reply["Value"] = if op == "imagearray" {
                let (x, y, w, h) = (prop("startx"), prop("starty"), prop("numx"), prop("numy"));
                json!(
                    self.pending.take().unwrap()[x..x + w]
                        .iter()
                        .map(|col| &col[y..y + h])
                        .collect::<Vec<_>>()
                )
            } else {
                self.props[op].clone()
            };
        } else {
            let fields: HashMap<_, _> = params
                .into_iter()
                .filter(|p| !p.0.starts_with("Client"))
                .collect();
            match op {
                "startexposure" => {
                    self.pending = Some(self.scene.clone());
                    self.props.insert("camerastate".into(), json!(2));
                    assert_eq!(fields["Light"], "true");
                    assert_eq!(fields["Duration"], "1.000");
                }
                "abortexposure" => {
                    self.pending = None;
                    self.props.insert("camerastate".into(), json!(0));
                    assert!(fields.is_empty())
                }
                "pulseguide" => self.calls.push(format!(
                    "pulse {} {}",
                    fields["Direction"], fields["Duration"]
                )),
                _ => {
                    let (name, val) = fields.iter().next().unwrap();
                    assert_eq!(name.to_lowercase(), op);
                    self.props
                        .insert(op.into(), serde_json::from_str(val).unwrap());
                }
            }
        }
        reply
    }
}
pub struct Fake {
    pub addr: SocketAddr,
    state: Arc<Mutex<State>>,
    server: Arc<Server>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Fake {
    pub fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }
    pub fn new(device: &'static str, w: usize, h: usize) -> Self {
        Self::at(device, w, h, 2)
    }
    pub fn at(device: &'static str, w: usize, h: usize, index: u32) -> Self {
        let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
        let addr = server.server_addr().to_ip().unwrap();
        let props=serde_json::from_value(json!({"connected":false,"cameraxsize":w,"cameraysize":h,"binx":1,"biny":1,"startx":0,"starty":0,"numx":w,"numy":h,"camerastate":0,"imageready":true,"slewing":false,"canpulseguide":true,"ispulseguiding":false,"mechanicalposition":12.5,"reverse":true,"position":44.0,"interfaceversion":3})).unwrap();
        let state = Arc::new(Mutex::new(State {
            props,
            calls: vec![],
            faults: vec![],
            pending: None,
            scene: vec![vec![0; h]; w],
        }));
        let (s, data) = (server.clone(), state.clone());
        let worker = thread::spawn(move || {
            while let Ok(mut req) = s.recv() {
                let mut body = String::new();
                req.as_reader().read_to_string(&mut body).unwrap();
                if req.url() == "/management/v1/configureddevices" {
                    let kind = if device == "camera" {
                        "Camera"
                    } else {
                        "Telescope"
                    };
                    let response = json!({"ErrorNumber":0,"Value":[{"DeviceType":kind,"DeviceNumber":index,"Vendor":"remotealpaca-fake"}]});
                    req.respond(Response::from_string(response.to_string()))
                        .unwrap();
                    continue;
                }
                let url = req
                    .url()
                    .strip_prefix(&format!("/api/v1/{device}/{index}/"))
                    .unwrap();
                let (op, form) = if req.method().as_str() == "GET" {
                    url.split_once('?').unwrap()
                } else {
                    assert!(req.headers().iter().any(|h| h.field.equiv("Content-Type")
                        && h.value.as_str() == "application/x-www-form-urlencoded"));
                    (url, body.as_str())
                };
                let key = format!("{} {op}", req.method());
                let mut val = data.lock().unwrap().handle(
                    &key,
                    form.split('&')
                        .map(|p| p.split_once('=').unwrap())
                        .collect(),
                );
                let status = val["status"].as_u64().unwrap_or(200);
                let raw = val["raw"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| val.take().to_string());
                req.respond(Response::from_string(raw).with_status_code(status as u16))
                    .unwrap();
            }
        });
        Self {
            addr,
            state,
            server,
            worker: Some(worker),
        }
    }
}
impl Drop for Fake {
    fn drop(&mut self) {
        self.server.unblock();
        self.worker.take().unwrap().join().unwrap()
    }
}
