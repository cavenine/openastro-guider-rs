use guider_core::assistant::{Sample, recommend};
use serde_json::{Value, json};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};

fn case() -> Value {
    serde_json::from_str(include_str!(
        "../../../verification/fixtures/assistant-gap/case.json"
    ))
    .unwrap()
}

fn expected() -> Vec<Value> {
    serde_json::from_str(include_str!(
        "../../../verification/fixtures/assistant-gap/expected.json"
    ))
    .unwrap()
}

fn calculate(row: &Value) -> Value {
    let cfg = case();
    let [first, last]: [u32; 2] = serde_json::from_value(cfg["omit_inclusive_s"].clone()).unwrap();
    let samples: Vec<_> = (0..=cfg["last_second"].as_u64().unwrap() as u32)
        .filter(|t| !row["gap"].as_bool().unwrap() || !(first..=last).contains(t))
        .map(|t| Sample {
            seconds: t,
            dec_px: row["amplitude"].as_f64().unwrap() * f64::from(t).sin(),
        })
        .collect();
    let result = recommend(
        &samples,
        cfg["arcsec_per_px"].as_f64().unwrap(),
        cfg["fallback_px"].as_f64().unwrap(),
    )
    .unwrap();
    json!({"windows":result.windows, "estimate_px":result.estimate_px, "dec_px":result.dec_px,
        "ra_px":result.ra_px, "seeing_based":result.seeing_based})
}

#[derive(Debug, PartialEq)]
enum Failure {
    Timeout,
    Crash,
    Wrong(String),
}

fn compare(actual: &Value, reference: &Value) -> Result<(), Failure> {
    for field in ["windows", "seeing_based", "estimate_px", "dec_px", "ra_px"] {
        let want = &reference[field];
        let got = &actual[field];
        let ok = if let Some(number) = want.as_f64() {
            got.as_f64().is_some_and(|v| (v - number).abs() <= 1e-12)
        } else {
            got == want
        };
        if !ok {
            return Err(Failure::Wrong(format!(
                "GA-001 {field}: expected {want}, actual {got}"
            )));
        }
    }
    Ok(())
}

// Run the calculation in a killable process even under plain cargo test.
fn bounded(mode: &str, reference: &Value) -> Result<(), Failure> {
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact", "assistant_worker", "--nocapture"])
        .env("GA_001_CHILD", mode)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let limit = Duration::from_secs(case()["watchdog_s"].as_u64().unwrap());
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() >= limit {
            child.kill().unwrap();
            child.wait().unwrap();
            return Err(Failure::Timeout);
        }
        thread::sleep(Duration::from_millis(5));
    }
    let output = child.wait_with_output().unwrap();
    if !output.status.success() {
        return Err(Failure::Crash);
    }
    let text = String::from_utf8(output.stdout).unwrap();
    let line = text
        .lines()
        .find_map(|s| s.strip_prefix("GA-001 "))
        .expect("missing child result");
    compare(&serde_json::from_str(line).unwrap(), reference)
}

#[test]
#[ignore = "invoked by bounded() in a separate process"]
fn assistant_worker() {
    let rows = expected();
    match env::var("GA_001_CHILD")
        .expect("missing worker mode")
        .as_str()
    {
        "hang" => thread::sleep(Duration::from_secs(10)),
        "crash" => std::process::exit(17),
        index => println!(
            "\nGA-001 {}",
            calculate(&rows[index.parse::<usize>().unwrap()])
        ),
    }
}

#[test]
fn reviewed_signals() {
    let rows = expected();
    assert_eq!(rows.len(), 4);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(bounded(&i.to_string(), row), Ok(()), "case {row}");
    }
}

#[test]
fn distinguishes_failures() {
    let mut changed = expected()[3].clone();
    changed["dec_px"] = json!(0.25);
    assert!(matches!(bounded("3",&changed),Err(Failure::Wrong(msg)) if msg.contains("dec_px")));
    assert_eq!(bounded("crash", &changed), Err(Failure::Crash));
    assert_eq!(bounded("hang", &changed), Err(Failure::Timeout));
}

#[test]
fn insufficient_or_unordered_samples() {
    let sample = Sample {
        seconds: 1,
        dec_px: 0.0,
    };
    for samples in [&[][..], &[sample], &[sample, sample]] {
        assert!(recommend(samples, 3.87, 0.2).is_none());
    }
}

#[test]
fn rejects_invalid_scales_fallbacks_and_measurements() {
    let valid = [0, 60, 120].map(|seconds| Sample {
        seconds,
        dec_px: 0.0,
    });
    assert!(recommend(&valid, 3.87, 0.2).is_some());
    for bad in [f64::INFINITY, f64::NAN, 0.0, -1.0] {
        assert!(recommend(&valid, bad, 0.2).is_none());
        assert!(recommend(&valid, 3.87, bad).is_none());
    }
    let mut invalid = valid;
    invalid[1].dec_px = f64::NAN;
    assert!(recommend(&invalid, 3.87, 0.2).is_none());
}

#[test]
fn final_window_must_span_at_least_96_seconds() {
    let sample = |seconds| Sample {
        seconds,
        dec_px: 0.001 * f64::from(seconds),
    };
    assert!(recommend(&[0, 60, 95].map(sample), 3.87, 0.2).is_none());
    let result = recommend(&[0, 60, 96].map(sample), 3.87, 0.2).unwrap();
    assert_eq!(result.windows, [[0, 2]]);
    assert!(result.estimate_px.abs() < 1e-12);
    assert_eq!(result.ra_px, 0.1);
}
