//! Offline frame input. Never issue equipment calls. A pulse gets an immediate
//! simulated completion at the frame timestamp, independent of transport time.
use crate::{Hub, utc_ms};
use guider_protocol::ReplaySample;
use guider_protocol::Snapshot;
use guider_protocol::log;
use guider_session::{Config, Event, Frame, Input, Reply, Request, Session};
use std::io::{BufRead, BufWriter, Write};
use std::{io, sync::Arc};

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!(
            "expected increasing milliseconds and {}x{} u16 pixels while capturing",
            Config::REFERENCE_SIZE.0,
            Config::REFERENCE_SIZE.1
        ),
    )
}
fn parse(line: &str) -> io::Result<(u64, Frame)> {
    let mut fields = line.split_whitespace();
    let ms = fields
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(invalid)?;
    let pixels = fields
        .map(str::parse)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| invalid())?;
    let (width, height) = Config::REFERENCE_SIZE;
    let image = Frame::new(width, height, pixels, 65535).map_err(|_| invalid())?;
    Ok((ms, image))
}
pub fn run(hub: Arc<Hub>, file: Option<std::fs::File>) -> io::Result<()> {
    let mut log = file.map(BufWriter::new);
    if let Some(out) = &mut log {
        log::begin(out)?;
    }
    let mut view = Snapshot::default();
    let config = Config::reference();
    let mut session = Session::new(config);
    let mut request = session.step(0, Input::Guide).request;
    let mut last = 0;
    for (i, row) in io::stdin().lock().lines().enumerate() {
        let (ms, image) = parse(&row?)?;
        if ms <= last {
            return Err(invalid());
        }
        last = ms;
        let Some(Request::Capture(id, ..)) = request else {
            return Err(invalid());
        };
        let step = session.step(ms, Input::Image(id, image.clone()));
        let mut actions = step.events;
        request = step.request;
        while let Some(Request::Pulse(id, ..)) = request {
            let completed = session.step(ms, Input::Move(id, Reply::Observed));
            actions.extend(completed.events);
            request = completed.request;
        }
        let sample = ReplaySample {
            frame: i as u64 + 1,
            elapsed_ms: ms,
            lock: config.seed,
            star: session.measurement().ok_or_else(invalid)?,
            average: session.average_distance().unwrap_or_default(),
            hold_ms: config.settle.hold_ms,
        };
        if let Some(out) = &mut log {
            log::row(out, &sample, &actions)?;
        }
        let events = view.replay(&hub.host, utc_ms(), sample, &actions);
        hub.images.replace(i as u64 + 1, image);
        hub.publish(view, events);
        let pulse_ms = actions
            .iter()
            .find_map(|e| match e {
                Event::Correction(_, plan) => Some(plan.limited),
                _ => None,
            })
            .unwrap_or_default();
        println!(
            "{}",
            serde_json::json!({
                "elapsed_ms":ms,
                "pulse_ms":pulse_ms,
                "star_lost":actions.contains(&Event::StarLost)
            })
        );
    }
    if let Some(out) = &mut log {
        let seconds = i64::try_from(last / 1000).unwrap() + 946684800;
        let end = chrono::DateTime::from_timestamp_secs(seconds).ok_or_else(invalid)?;
        writeln!(out, "Guiding Ends at {}", end.format("%Y-%m-%d %H:%M:%S"))?;
        out.flush()?;
    }
    Ok(())
}
