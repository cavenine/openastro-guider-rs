#![forbid(unsafe_code)]
//! One way in (observations on stdin), one way out (a single JSON verdict).
use guider_session::{Config, Direction::*, Event, Frame, Input, Reply, Request, Session, Step};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, Read};
use std::time::Instant;

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Header {
    format: String,
    profile: String,
    frames: u32,
    size: [u32; 2],
    lock: [f64; 2],
    exposure_ms: u32,
    angle_rad: [f64; 2],
    px_per_ms: [f64; 2],
    limits_ms: [u32; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    frame: u64,
    ready_ms: u64,
    centroid: Value,
    requested_ms: [i32; 2],
    pulse_ms: [i32; 2],
    complete_ms: [Option<u64>; 2],
    pixels: Vec<u16>,
}

fn invalid(frame: u64, reason: &str) -> Value {
    json!({"status":"incomplete","frame":frame,"reason":reason})
}
fn difference(frame: u64, ready_ms: u64, field: &str, expected: Value, actual: Value) -> Value {
    json!({"status":"difference","frame":frame,"ready_ms":ready_ms,"field":field,"expected":expected,"actual":actual})
}
fn line(input: &mut impl BufRead, frame: u64) -> Result<String, Value> {
    let mut buf = String::new();
    input
        .take(8193)
        .read_line(&mut buf)
        .map_err(|_| invalid(frame, "read"))?;
    if buf.len() > 8192 || !buf.ends_with('\n') {
        return Err(invalid(frame, "record length or truncation"));
    }
    if !buf.trim_start().starts_with('{') {
        return Err(invalid(frame, "expected JSON object"));
    }
    Ok(buf)
}

enum Timing {
    Reference,
    Recorded(u64),
}

impl Timing {
    fn ready(&self, n: u64, last: u64, ready: u64) -> bool {
        match self {
            Self::Reference => {
                [1000, 2000, 4000, 6000, 8000, 9000].get(n as usize - 1) == Some(&ready)
            }
            Self::Recorded(ms) => ready.saturating_sub(last) >= *ms,
        }
    }
    fn completion(&self, elapsed: u64, duration: u64) -> bool {
        elapsed >= duration && (!matches!(self, Self::Reference) || elapsed == duration)
    }
}

fn settings(mut input: impl BufRead) -> Result<(Config, Timing, u32), Value> {
    let header: Header =
        serde_json::from_str(&line(&mut input, 0)?).map_err(|_| invalid(0, "header"))?;
    let fixture = header.profile == "SESSION-001";
    let frames = if fixture { 6 } else { header.frames };
    let settings = Config::reference();
    let angles = settings.axes.radians();
    let rates = settings.axes.px_per_ms();
    let expected = Header {
        format: "shadow-1".into(),
        profile: if fixture { "SESSION-001" } else { "Identity" }.into(),
        frames,
        size: [
            Config::REFERENCE_SIZE.0 as u32,
            Config::REFERENCE_SIZE.1 as u32,
        ],
        lock: [settings.seed.0, settings.seed.1],
        exposure_ms: settings.exposure_ms,
        angle_rad: [angles.0, angles.1],
        px_per_ms: [rates.0, rates.1],
        limits_ms: [settings.policy.ra_ms, settings.policy.dec_ms],
    };
    if frames == 0 || header != expected {
        return Err(invalid(0, "unsupported settings"));
    }
    let timing = if fixture {
        Timing::Reference
    } else {
        Timing::Recorded(settings.exposure_ms.into())
    };
    Ok((settings, timing, frames))
}

struct Comparison {
    session: Session,
    timing: Timing,
    last: u64,
    lost: u64,
    pulses: u64,
    max_ns: u128,
}

impl Comparison {
    fn frame(&mut self, id: u64, s: Sample) -> Result<Step, Value> {
        let n = s.frame;
        self.last = s.ready_ms;
        let (width, height) = Config::REFERENCE_SIZE;
        let image =
            Frame::new(width, height, s.pixels, 65535).map_err(|_| invalid(n, "geometry"))?;
        let start = Instant::now();
        let out = self.session.step(self.last, Input::Image(id, image));
        self.max_ns = self.max_ns.max(start.elapsed().as_nanos());
        let star = self
            .session
            .measurement()
            .expect("a completed guide capture records even a lost star");
        let measured = star.found().then_some([star.x, star.y]);
        let expected: Option<[f64; 2]> =
            serde_json::from_value(s.centroid).map_err(|_| invalid(n, "centroid"))?;
        if !match (expected, measured) {
            (None, None) => true,
            (Some(a), Some(b)) => a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-12),
            _ => false,
        } {
            return Err(difference(
                n,
                s.ready_ms,
                "centroid",
                json!(expected),
                json!(measured),
            ));
        }

        let request = out
            .events
            .iter()
            .find_map(|e| match e {
                Event::Planned(p) => Some([p.requested.0, p.requested.1]),
                _ => None,
            })
            .unwrap_or_default();
        if request != s.requested_ms {
            return Err(difference(
                n,
                s.ready_ms,
                "requested_ms",
                json!(s.requested_ms),
                json!(request),
            ));
        }
        self.lost += u64::from(measured.is_none());
        self.pulses(n, s.ready_ms, s.pulse_ms, s.complete_ms, out)
    }

    fn pulses(
        &mut self,
        n: u64,
        ready_ms: u64,
        expected: [i32; 2],
        completed: [Option<u64>; 2],
        mut out: Step,
    ) -> Result<Step, Value> {
        for (axis, (ms, done)) in expected.into_iter().zip(completed).enumerate() {
            let issued = match out.request {
                Some(Request::Pulse(id, dir, duration)) => {
                    let (index, sign) = match dir {
                        West => (0, 1),
                        East => (0, -1),
                        South => (1, 1),
                        North => (1, -1),
                    };
                    (axis == index).then_some((id, sign * duration as i32))
                }
                _ => None,
            };
            let actual = issued.map_or(0, |(_, v)| v);
            if ms != actual {
                return Err(difference(
                    n,
                    ready_ms,
                    ["ra_ms", "dec_ms"][axis],
                    json!(ms),
                    json!(actual),
                ));
            }
            match (issued, done) {
                (None, None) => continue,
                (None, Some(_)) | (Some(_), None) => return Err(invalid(n, "completion mismatch")),
                (Some((id, _)), Some(t)) => {
                    let elapsed = t.saturating_sub(self.last);
                    let duration = u64::from(ms.unsigned_abs());
                    if !self.timing.completion(elapsed, duration) {
                        return Err(invalid(n, "completion time"));
                    }
                    out = self.session.step(t, Input::Move(id, Reply::Observed));
                    self.last = t;
                    self.pulses += 1;
                }
            }
        }
        Ok(out)
    }
}

fn compare(mut input: impl BufRead) -> Result<Value, Value> {
    let (settings, timing, frames) = settings(&mut input)?;
    let mut run = Comparison {
        session: Session::new(settings),
        timing,
        last: 0,
        lost: 0,
        pulses: 0,
        max_ns: 0,
    };
    let mut out = run.session.step(0, Input::Guide);
    let mut n = 0;
    loop {
        n += 1;
        let Some(Request::Capture(id, _, _)) = out.request else {
            return Err(invalid(n, "missing capture"));
        };
        let row = line(&mut input, n)?;
        if let Ok(end) = serde_json::from_str::<End>(&row) {
            if n != u64::from(frames) + 1 || end.end != n - 1 || !matches!(input.fill_buf(), Ok([]))
            {
                return Err(invalid(n, "bad end"));
            }
            return Ok(
                json!({"status":"match","frames":n-1,"lost":run.lost,"pulses":run.pulses,"max_decision_ns":run.max_ns}),
            );
        }
        let s: Sample = serde_json::from_str(&row).map_err(|_| invalid(n, "frame schema"))?;
        if s.frame != n || n > u64::from(frames) || !run.timing.ready(n, run.last, s.ready_ms) {
            return Err(invalid(n, "sequence or time"));
        }
        out = run.frame(id, s)?;
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct End {
    end: u64,
}

fn main() -> std::process::ExitCode {
    match compare(io::stdin().lock()) {
        Ok(result) => {
            println!("{result}");
            std::process::ExitCode::SUCCESS
        }
        Err(error) => {
            println!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
