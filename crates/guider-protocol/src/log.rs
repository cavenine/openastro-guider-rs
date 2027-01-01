//! PHD2 2.5 format for offline Identity replays only. The camera and mount
//! offsets coincide in the supplied calibration. No equipment is connected.
use super::ReplaySample;
use guider_session::{Output, StarStatus, Vec2};
use std::io::{self, Write};

pub fn begin(out: &mut dyn Write) -> io::Result<()> {
    writeln!(
        out,
        "PHD2 version {}-rs [Replay], Log version 2.5. Log enabled at 2000-01-01 00:00:00\n\nGuiding Begins at 2000-01-01 00:00:00\nMount = Replay, guiding enabled, Identity\nFrame,Time,mount,dx,dy,RARawDistance,DECRawDistance,RAGuideDistance,DECGuideDistance,RADuration,RADirection,DECDuration,DECDirection,XStep,YStep,StarMass,SNR,ErrorCode",
        env!("CARGO_PKG_VERSION")
    )
}
fn direction(ms: i32, positive: &'static str, negative: &'static str) -> &'static str {
    match ms.cmp(&0) {
        std::cmp::Ordering::Less => negative,
        std::cmp::Ordering::Greater => positive,
        _ => "",
    }
}

pub(crate) fn error_code(status: StarStatus, lost: bool) -> u8 {
    match status {
        // With jumps disabled, only the mass gate rejects a found star.
        StarStatus::Ok | StarStatus::Saturated if lost => 7,
        StarStatus::Ok => 0,
        StarStatus::Saturated => 1,
        StarStatus::LowSnr => 2,
        StarStatus::LowMass => 3,
        StarStatus::LowHfd => 4,
        StarStatus::HighHfd => 5,
        StarStatus::Error => 8,
    }
}
pub fn row(out: &mut dyn Write, sample: &ReplaySample, actions: &[Output]) -> io::Result<()> {
    let frame = sample.frame;
    let seconds = sample.elapsed_ms as f64 / 1000.;
    let mass = sample.star.mass;
    let snr = sample.star.snr;
    for action in actions {
        match *action {
            Output::Correction(Vec2(x, y), plan) => {
                let code = error_code(sample.star.status, false);
                let (ra, dec) = plan.limited;
                writeln!(
                    out,
                    "{frame},{seconds:.3},\"Mount\",{x:.3},{y:.3},{x:.3},{y:.3},{x:.3},{y:.3},{},{},{},{},,,{mass:.0},{snr:.2},{code}",
                    ra.unsigned_abs(),
                    direction(ra, "W", "E"),
                    dec.unsigned_abs(),
                    direction(dec, "S", "N")
                )?;
            }
            Output::StarLost => writeln!(
                out,
                "{frame},{seconds:.3},\"DROP\",,,,,,,,,,,,,{mass:.0},{snr:.2},{},\"Star lost\"",
                error_code(sample.star.status, true)
            )?,
            _ => {}
        }
    }
    Ok(())
}
