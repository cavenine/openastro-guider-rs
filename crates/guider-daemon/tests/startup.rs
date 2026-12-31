use std::process::Command;

#[test]
fn unfinished_daemon_reports_failure_to_supervisor() {
    let output = Command::new(env!("CARGO_BIN_EXE_guider-daemon"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("not implemented"));
}
