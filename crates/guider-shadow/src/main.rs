#![forbid(unsafe_code)]
//! One way in (observations on stdin), one way out (a single JSON verdict).
use guider_session::{Config, Direction::*, Frame, Input, Output, Reply, Session};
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

fn compare(mut input: impl BufRead) -> Result<Value, Value> {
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
        size: [33, 33],
        lock: [settings.seed.0, settings.seed.1],
        exposure_ms: settings.exposure_ms,
        angle_rad: [angles.0, angles.1],
        px_per_ms: [rates.0, rates.1],
        limits_ms: [settings.policy.ra_ms, settings.policy.dec_ms],
    };
    if frames == 0 || header != expected {
        return Err(invalid(0, "unsupported settings"));
    }
    let schedule = [1000, 2000, 4000, 6000, 8000, 9000];
    let mut session = Session::new(settings);
    let mut out = session.step(0, Input::Guide);

    let mut max_ns = 0;
    let mut lost = 0;
    let mut pulses = 0;
    let mut n = 0;
    let mut last = 0;
    loop {
        n += 1;
        let Some(Output::Capture(id, _)) = out.last() else {
            return Err(invalid(n, "missing capture"));
        };
        let row = line(&mut input, n)?;
        if let Ok(end) = serde_json::from_str::<End>(&row) {
            if n != u64::from(frames) + 1 || end.end != n - 1 || !matches!(input.fill_buf(), Ok([]))
            {
                return Err(invalid(n, "bad end"));
            }
            return Ok(
                json!({"status":"match","frames":n-1,"lost":lost,"pulses":pulses,"max_decision_ns":max_ns}),
            );
        }
        let s: Sample = serde_json::from_str(&row).map_err(|_| invalid(n, "frame schema"))?;
        let on_time = if fixture {
            schedule.get(n as usize - 1) == Some(&s.ready_ms)
        } else {
            s.ready_ms.saturating_sub(last) >= u64::from(settings.exposure_ms)
        };
        if s.frame != n || n > u64::from(frames) || !on_time {
            return Err(invalid(n, "sequence or time"));
        }
        last = s.ready_ms;
        let image = Frame::new(33, 33, s.pixels, 65535).map_err(|_| invalid(n, "geometry"))?;
        let start = Instant::now();
        out = session.step(last, Input::Image(*id, image));
        max_ns = max_ns.max(start.elapsed().as_nanos());
        let star = session.measurement().unwrap();
        let measured = star.found().then_some([star.x, star.y]);
        let expected: Option<[f64; 2]> =
            serde_json::from_value(s.centroid).map_err(|_| invalid(n, "centroid"))?;
        let differs = |key: &str, a: Value, b: Value| json!({"status":"difference","frame":n,"ready_ms":s.ready_ms,"field":key,"expected":a,"actual":b});
        if !match (expected, measured) {
            (None, None) => true,
            (Some(a), Some(b)) => a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-12),
            _ => false,
        } {
            return Err(differs("centroid", json!(expected), json!(measured)));
        }
        lost += u64::from(measured.is_none());
        let request = out
            .iter()
            .find_map(|e| match e {
                Output::Correction(_, p) => Some([p.requested.0, p.requested.1]),
                _ => None,
            })
            .unwrap_or_default();
        if request != s.requested_ms {
            return Err(differs(
                "requested_ms",
                json!(s.requested_ms),
                json!(request),
            ));
        }
        for (axis, (ms, done)) in s.pulse_ms.into_iter().zip(s.complete_ms).enumerate() {
            let issued = match out.last() {
                Some(Output::Pulse(id, dir, duration)) => {
                    let (index, sign) = match dir {
                        West => (0, 1),
                        East => (0, -1),
                        South => (1, 1),
                        North => (1, -1),
                    };
                    (axis == index).then_some((*id, sign * *duration as i32))
                }
                _ => None,
            };
            let actual = issued.map_or(0, |(_, v)| v);
            if ms != actual {
                return Err(differs(["ra_ms", "dec_ms"][axis], json!(ms), json!(actual)));
            }
            match (issued, done) {
                (None, None) => continue,
                (None, Some(_)) | (Some(_), None) => return Err(invalid(n, "completion mismatch")),
                (Some((id, _)), Some(t)) => {
                    let elapsed = t.saturating_sub(last);
                    let duration = u64::from(ms.unsigned_abs());
                    if elapsed < duration || (fixture && elapsed != duration) {
                        return Err(invalid(n, "completion time"));
                    }
                    out = session.step(t, Input::Move(id, Reply::Observed));
                    last = t;
                    pulses += 1;
                }
            }
        }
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
