mod support;
use std::path::Path;
fn compare(csv: &str, images: Option<&Path>) {
    let mut check = support::check();
    let mut count = 0;
    for line in csv.lines() {
        count += 1;
        let pixels = images.map(|dir| std::fs::read(dir.join(format!("{count}.u16"))).unwrap());
        check(line, pixels);
    }
    assert!(count >= 6);
}

#[test]
#[ignore = "set SHADOW_TRIAL_DIR to the disposable daemon's verified trial"]
fn fresh_daemon() {
    let path = std::path::PathBuf::from(std::env::var_os("SHADOW_TRIAL_DIR").unwrap());
    compare(
        &std::fs::read_to_string(path.join("moves.csv")).unwrap(),
        Some(&path),
    );
}

#[test]
fn daemon_decisions() {
    compare(
        include_str!("../../../verification/fixtures/shadow/daemon/moves.csv"),
        None,
    );
}
