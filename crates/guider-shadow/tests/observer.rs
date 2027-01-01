use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

const CASE: &str = include_str!("../../../verification/fixtures/shadow/session.ndjson");
fn check(data: &[u8], status: &str) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_guider-shadow"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child.stdin.take().unwrap().write_all(data);
    let out = child.wait_with_output().unwrap();
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.success(), status == "match", "{result}");
    assert_eq!(result["status"], status, "{result}");
    assert!(!result.to_string().contains("pixels"));
    result
}
fn edit(status: &str, f: impl FnOnce(&mut Vec<Value>)) -> Value {
    let mut rows: Vec<Value> = CASE
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    f(&mut rows);
    let data = rows.iter().map(|v| format!("{v}\n")).collect::<String>();
    check(data.as_bytes(), status)
}
#[test]
fn recorded_session() {
    let r = check(CASE.as_bytes(), "match");
    assert_eq!(r["frames"], 6);
    assert_eq!(r["lost"], 1);
    assert_eq!(r["pulses"], 8);
    assert!(r["max_decision_ns"].is_u64());
}
#[test]
fn first_difference() {
    let r = edit("difference", |a| {
        a[2]["pulse_ms"][0] = json!(-100);
        a[3]["centroid"] = Value::Null;
    });
    assert_eq!(
        r,
        json!({"status":"difference","field":"ra_ms","frame":2,"ready_ms":2000,"expected":-100,"actual":100})
    );
    for (i, key, val, field) in [
        (1, "centroid", Value::Null, "centroid"),
        (6, "centroid", json!([1, 2]), "centroid"),
        (2, "centroid", json!([16.4, 16.61]), "centroid"),
        (4, "requested_ms", json!([300, -250]), "requested_ms"),
        (2, "pulse_ms", json!([100, -120]), "dec_ms"),
    ] {
        let r = edit("difference", |a| a[i][key] = val);
        assert_eq!(r["field"], field);
        assert_eq!(r["frame"], i);
    }
}
#[test]
fn incomplete_streams() {
    for data in [b"".as_slice(), b"x\n", b"\xff\n", &[b'0'; 8193]] {
        check(data, "incomplete");
    }
    for (i, key, val, reason) in [
        (0, "profile", json!("unsupported"), "unsupported settings"),
        (2, "other", json!(0), "frame schema"),
        (2, "frame", json!(1), "sequence or time"),
        (3, "ready_ms", json!(2220), "sequence or time"),
        (1, "centroid", json!([1]), "centroid"),
        (1, "pixels", json!([0]), "geometry"),
        (2, "complete_ms", json!([2099, 2220]), "completion time"),
        (2, "complete_ms", json!([2100, null]), "completion mismatch"),
        (1, "complete_ms", json!([2000, null]), "completion mismatch"),
        (7, "end", json!(5), "bad end"),
    ] {
        let r = edit("incomplete", |a| a[i][key] = val);
        assert_eq!(r["reason"], reason);
    }
    edit("incomplete", |a| {
        a.pop();
    });
    edit("incomplete", |a| {
        a.push(json!({}));
    });
    edit("incomplete", |a| {
        a.drain(1..7);
    });
    let r = edit("incomplete", |a| {
        for (i, t) in [(1, 1000), (2, 2000), (3, 4000)] {
            a[i] = a[6].clone();
            a[i]["frame"] = json!(i);
            a[i]["ready_ms"] = json!(t);
        }
    });
    assert_eq!(r["reason"], "missing capture");
}

#[test]
fn reject_ambiguous_and_short_captures() {
    check(
        CASE.replacen('{', r#"{"profile":"UNSUPPORTED","#, 1)
            .as_bytes(),
        "incomplete",
    );
    edit("incomplete", |a| {
        a.truncate(2);
        a.push(json!({"end":1}));
    });
    edit("incomplete", |a| a[1]["ready_ms"] = json!(1));
    edit("incomplete", |a| {
        let r = &a[1];
        a[1] = json!([
            r["frame"],
            r["ready_ms"],
            r["centroid"],
            r["requested_ms"],
            r["pulse_ms"],
            r["complete_ms"],
            r["pixels"]
        ]);
    });
    edit("incomplete", |a| a[7] = json!([6]));
    edit("incomplete", |a| a[2]["complete_ms"] = json!([2101, 2221]));
}

fn stream(rows: &mut [Value]) {
    rows[0]["profile"] = json!("Identity");
    rows[0]["frames"] = json!(6);
    rows[6]["ready_ms"] = json!(9800);
    rows[2]["complete_ms"] = json!([2101, 2222]);
}
#[test]
fn variable_cadence() {
    let result = edit("match", |a| stream(a));
    assert_eq!(result["frames"], 6);
    for (row, key, value) in [
        (0, "frames", json!(0)),
        (0, "frames", json!(7)),
        (0, "frames", json!(5)),
        (1, "ready_ms", json!(999)),
        (2, "complete_ms", json!([2099, 2222])),
        (6, "ready_ms", json!(9000)),
        (3, "ready_ms", json!(2210)),
    ] {
        edit("incomplete", |a| {
            stream(a);
            a[row][key] = value;
        });
    }
}
