//! Offline frame input. Never issue equipment calls. A pulse gets an immediate
//! simulated completion at the frame timestamp, independent of transport time.
use super::*;
use guider_protocol::ReplaySample;
use guider_protocol::log;
use guider_session::{Config, Frame, Input, Output, Reply, Session};
use std::io::{BufRead, BufWriter, Write};

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "expected increasing milliseconds and 33x33 u16 pixels while capturing",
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
    let image = Frame::new(33, 33, pixels, 65535).map_err(|_| invalid())?;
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
    let mut actions = session.step(0, Input::Guide);
    let mut last = 0;
    for (i, row) in io::stdin().lock().lines().enumerate() {
        let (ms, image) = parse(&row?)?;
        if ms <= last {
            return Err(invalid());
        }
        last = ms;
        let Some(Output::Capture(id, _)) = actions.last() else {
            return Err(invalid());
        };
        let pixels = image.pixels().to_vec();
        actions = session.step(ms, Input::Image(*id, image));
        while let Some(Output::Pulse(id, ..)) = actions.last() {
            actions.extend(session.step(ms, Input::Move(*id, Reply::Observed)));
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
        hub.images.replace(i as u64 + 1, pixels);
        hub.publish(view, events);
        println!("{ms} {actions:?}");
    }
    if let Some(out) = &mut log {
        let seconds = i64::try_from(last / 1000).unwrap() + 946684800;
        let end = chrono::DateTime::from_timestamp_secs(seconds).ok_or_else(invalid)?;
        writeln!(out, "Guiding Ends at {}", end.format("%Y-%m-%d %H:%M:%S"))?;
        out.flush()?;
    }
    Ok(())
}
