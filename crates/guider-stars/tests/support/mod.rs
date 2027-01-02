use guider_stars::Status;

/// Stable labels shared with the C++ star measurements and DESI output.
pub fn status_label(status: Status) -> &'static str {
    match status {
        Status::Ok => "Ok",
        Status::Saturated => "Saturated",
        Status::LowSnr => "LowSnr",
        Status::LowMass => "LowMass",
        Status::LowHfd => "LowHfd",
        Status::HighHfd => "HighHfd",
        Status::Error => "Error",
    }
}
