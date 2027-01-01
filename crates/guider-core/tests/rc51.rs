//! Replay the public, pinned numeric guide log without redistributing it.
use guider_core::guidance::*;
use std::process::Command;
const FILE: &str = "c6a483dcfeceb6f2a3ebb637c4a261530a821b4e:tests/benchmark/fixtures/rc51_guidelog_2026-11-22.txt";

#[test]
#[ignore = "requires GUIDER_CPP with the pinned fork"]
fn historical_sessions() {
    let log = Command::new("git")
        .arg("-C")
        .arg(std::env::var_os("GUIDER_CPP").unwrap())
        .args(["show", FILE])
        .output()
        .unwrap();
    assert!(log.status.success());
    let mut control = Profile::RedCat.build();
    let mut history = vec![];
    let mut thresholds = vec![];
    let mut missing = vec![];
    let mut pending = vec![];
    let mut dither = None;
    let (mut sessions, mut rows, mut recoveries, mut ambiguous, mut unsent, mut switched) =
        (0, 0, 0, 0, 0, 0);
    let (mut enabled, mut changed) = (true, false);
    let axes = Axes::new(0., 1.57, 0.001196, 0.001067).unwrap();
    let mut previous = 0.;
    for (index, line) in std::str::from_utf8(&log.stdout)
        .unwrap()
        .lines()
        .enumerate()
    {
        let at = index + 1;
        if line.starts_with("Guiding Begins") {
            control.reset();
            history.clear();
            sessions += 1;
            enabled = true;
            changed = false;
            dither = None;
            previous = 0.;
        }
        if let Some(v) = line.strip_prefix("INFO: DITHER by ") {
            let mut values = v
                .split(',')
                .take(2)
                .map(|p| p.trim().parse::<f64>().unwrap());
            dither = Some((values.next().unwrap(), values.next().unwrap(), 0));
        }
        if line.contains("MountGuidingEnabled = ") {
            enabled = line.ends_with("true");
            changed = true;
            if enabled {
                control.reset();
                history.clear();
            }
        }
        if !line.contains(",\"Mount\",") {
            continue;
        }
        let fields: Vec<_> = line.split(',').collect();
        let parse = |i: usize| fields[i].parse::<f64>().unwrap();
        let time = parse(1);
        assert!(time >= previous, "time at {at}");
        previous = time;
        let raw = Vec2(parse(5), parse(6));
        let guide = Vec2(parse(7), parse(8));
        rows += 1;
        let mut recenter = false;
        if let Some((ra, dec, n)) = dither {
            recenter = raw == guide
                && (raw.0.abs() - ra.abs()).abs() <= 0.0015
                && (raw.1.abs() - dec.abs()).abs() <= 0.0015;
            if recenter || n == 1 {
                control.reset();
                history.clear();
                dither = None;
            } else {
                dither = Some((ra, dec, 1));
            }
        }
        if recenter {
            recoveries += 1;
        } else {
            let mut input = raw;
            let out = control.correct(raw);
            // The text log rounds both offsets to 0.001 px. Only accept a threshold
            // ambiguity if a value within that printed interval selects the logged branch.
            if (out.0 - guide.0).abs() > 0.002 || (out.1 - guide.1).abs() > 0.002 {
                let mut found = false;
                'search: for dx in [0., -0.0005, 0.0005] {
                    for dy in [0., -0.0005, 0.0005] {
                        control.reset();
                        for &v in &history {
                            control.correct(v);
                        }
                        input = raw + Vec2(dx, dy);
                        let trial = control.correct(input);
                        if (trial.0 - guide.0).abs() <= 0.0025
                            && (trial.1 - guide.1).abs() <= 0.0025
                        {
                            found = true;
                            break 'search;
                        }
                    }
                }
                assert!(
                    found,
                    "line {at} input {raw:?} expected {guide:?} got {out:?}"
                );
                ambiguous += 1;
                thresholds.push((
                    at,
                    (out.0 - guide.0).abs() > 0.002,
                    (out.1 - guide.1).abs() > 0.002,
                ));
            }
            history.push(input);
        }
        // Use logged guide distances to isolate duration planning from rounding
        // of the input to the controller.
        let limit = if recenter { 25000 } else { 2500 };
        let plan = Policy {
            ra_ms: limit,
            dec_ms: limit,
            mode: DecMode::Auto,
        }
        .plan(axes, guide)
        .unwrap();
        for (col, ms, rate, pos, neg) in [
            (9, plan.limited.0, 1.196, "W", "E"),
            (11, plan.limited.1, 1.067, "S", "N"),
        ] {
            let logged = parse(col) as i32;
            let matches = |on: bool| {
                if !on || ms == 0 {
                    return logged == 0;
                }
                let slack = 1 + (0.0005 / rate * ms.abs() as f64).ceil() as i32;
                fields[col + 1] == if ms > 0 { pos } else { neg }
                    && (ms.abs() - logged).abs() <= slack
            };
            if matches(enabled) {
                continue;
            }
            if changed && matches(!enabled) {
                switched += 1;
                pending.push((at, col, ms));
                continue;
            }
            if enabled && logged == 0 && ms != 0 {
                unsent += 1;
                missing.push((at, col, ms));
                continue;
            }
            panic!("line {at} column {col} expected {logged} got {ms}");
        }
        changed = false;
    }
    assert_eq!((sessions, rows), (5, 1357));
    assert!(ambiguous * 100 < rows);
    assert_eq!(recoveries, 16);
    assert_eq!(
        thresholds,
        [
            (512, false, true),
            (860, true, false),
            (924, false, true),
            (1366, false, true),
            (1514, false, true)
        ]
    );
    assert_eq!(
        missing,
        [
            (280, 9, 69),
            (503, 11, 140),
            (595, 11, 555),
            (740, 9, 2500),
            (740, 11, -2500),
            (804, 9, -88),
            (1110, 9, -81)
        ]
    );
    assert_eq!(pending, [(1494, 9, -120)]);
    println!(
        "{sessions} sessions {rows} rows {recoveries} recenter {ambiguous} ambiguous {unsent} unsent {switched} in flight"
    );
}
