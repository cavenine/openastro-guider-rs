use guider_session::{Config, Direction::*, Event, Frame, Input, Reply, Request, Session};
use guider_simulator::Mount;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    time::Instant,
};

const SEEDS: [u32; 8] = [7, 11, 43, 97, 313, 1009, 2026, 65537];

struct Decision {
    measured: Option<[f64; 2]>,
    ms: [i32; 2],
    runtime_ns: u128,
}

struct Row {
    field: [f64; 2],
    result: Decision,
}

fn trajectory(seed: u32, mut decide: impl FnMut(u32, Vec<u16>) -> Decision) -> Vec<Row> {
    let mut mount = Mount::default();
    (0..120)
        .map(|k| {
            let field = mount.field(k);
            let result = decide(k, mount.render(k, seed, Config::REFERENCE_SIZE));
            if k != 35 {
                mount.apply(result.ms);
            }
            Row { field, result }
        })
        .collect()
}

fn rust(seed: u32) -> Vec<Row> {
    let mut session = Session::new(Config::reference());
    let mut outputs = session.step(0, Input::Guide);
    trajectory(seed, |k, pixels| {
        let Some(Request::Capture(id, 1000, _)) = outputs.request else {
            panic!("cycle {k}: missing capture {outputs:?}");
        };
        let ready = u64::from(k) * 2000 + 1100;
        let (width, height) = Config::REFERENCE_SIZE;
        let image = Input::Image(id, Frame::new(width, height, pixels, 65535).unwrap());
        let start = Instant::now();
        outputs = session.step(ready, image);
        let runtime_ns = start.elapsed().as_nanos();
        let star = session.measurement().unwrap();
        let measured = star.found().then_some([star.x - 16., star.y - 16.]);
        assert_eq!(
            outputs.events.contains(&Event::StarLost),
            matches!(k, 80 | 81),
            "loss at {k}"
        );
        assert_eq!(
            outputs.events.contains(&Event::Recovered),
            k == 82,
            "recovery at {k}"
        );
        assert_eq!(
            outputs
                .events
                .iter()
                .any(|o| matches!(o, Event::Planned(..))),
            k != 0 && measured.is_some(),
            "cycle {k}"
        );
        let mut ms = [0, 0];
        let mut elapsed = 0;
        while let Some(Request::Pulse(id, dir, duration)) = outputs.request {
            let (axis, sign) = match dir {
                West => (0, 1),
                East => (0, -1),
                South => (1, 1),
                North => (1, -1),
            };
            assert_eq!(ms[axis], 0);
            if axis == 0 {
                assert_eq!(ms[1], 0);
            }
            assert!(duration > 0 && duration <= [300, 250][axis]);
            ms[axis] = sign * duration as i32;
            elapsed += 20 + 30 + u64::from(duration);
            outputs = session.step(ready + elapsed, Input::Move(id, Reply::Observed));
        }
        Decision {
            measured,
            ms,
            runtime_ns,
        }
    })
}

fn reference(seed: u32) -> Vec<Row> {
    let mut child = Command::new(std::env::var_os("SIM_REFERENCE").unwrap())
        .arg("--simulation")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut input = std::io::BufWriter::new(child.stdin.take().unwrap());
    let rows = trajectory(seed, |k, pixels| {
        write!(input, "{k}").unwrap();
        for p in pixels {
            write!(input, " {p}").unwrap();
        }
        writeln!(input).unwrap();
        input.flush().unwrap();
        let mut reply = String::new();
        reader.read_line(&mut reply).unwrap();
        let values: Vec<_> = reply.split_whitespace().collect();
        assert_eq!(values.len(), 7, "C++ cycle {k} {reply}");
        assert_eq!(values[0], k.to_string());
        Decision {
            measured: (values[1] == "1")
                .then(|| [values[2].parse().unwrap(), values[3].parse().unwrap()]),
            ms: [values[4].parse().unwrap(), values[5].parse().unwrap()],
            runtime_ns: values[6].parse().unwrap(),
        }
    });
    assert!(child.wait().unwrap().success());
    rows
}

fn score(seed: u32, rows: &[Row], timed: bool) {
    assert_eq!(rows.len(), 120);
    let mut squares = [0.; 2];
    let mut mean = [0.; 2];
    let mut observed = 0.;
    let mut good = Vec::new();
    let mut peak = 0_f64;
    let mut worst = (0, 0);
    let mut pulses = [0; 2];
    let mut reversals = [0; 2];
    let mut direction = [0; 2];
    let mut last_dispatch = 0;
    let mut last_completion = 0;
    for (
        k,
        Row {
            field: [x, y],
            result,
        },
    ) in rows.iter().enumerate()
    {
        let radius = x.hypot(*y);
        assert!(
            radius <= 0.93,
            "seed {seed} cycle {k} peak expected <=0.93 got {radius}"
        );
        peak = peak.max(radius);
        squares[0] += x * x;
        squares[1] += y * y;
        mean[0] += x / 120.;
        mean[1] += y / 120.;
        good.push(result.measured.is_some() && radius <= 0.25);
        assert_eq!(
            result.measured.is_some(),
            !matches!(k, 80 | 81),
            "seed {seed} cycle {k}"
        );
        if let Some([a, b]) = result.measured {
            assert!(
                (a - x).abs() <= 0.08 && (b - y).abs() <= 0.08,
                "seed {seed} cycle {k} error {},{}",
                a - x,
                b - y
            );
            observed += a * a + b * b;
        } else {
            assert_eq!(result.ms, [0, 0]);
        }
        worst = worst.max((result.runtime_ns, k));
        let mut elapsed = 0;
        for (axis, ms) in result.ms.into_iter().enumerate() {
            if ms == 0 {
                continue;
            }
            let dispatch = elapsed + 20;
            assert!(dispatch <= if elapsed == 0 { 20 } else { 370 });
            elapsed = dispatch + 30 + ms.unsigned_abs();
            assert!(elapsed <= 650);
            last_dispatch = last_dispatch.max(dispatch);
            last_completion = last_completion.max(elapsed);
            pulses[axis] += 1;
            if direction[axis] == -ms.signum() {
                reversals[axis] += 1;
            }
            direction[axis] = ms.signum();
        }
    }
    if timed {
        assert!(
            worst.0 <= 20_000_000,
            "seed {seed} runtime ns/cycle {worst:?}"
        );
    }
    let recovery = [(23, 24), (35, 37), (60, 61), (80, 83)].map(|(event, limit)| {
        let first = (event..=limit)
            .find(|&i| good[i..i + 3] == [true; 3])
            .unwrap_or_else(|| panic!("seed {seed} event {event} missed recovery by {limit}"));
        (first, first + 2)
    });
    let [a, b] = squares.map(|v| (v / 120.).sqrt());
    let total = a.hypot(b);
    assert!(
        a <= 0.17 && b <= 0.19 && total <= 0.25,
        "seed {seed} RMS {a} {b} {total}"
    );
    let reported = (observed / 118.).sqrt();
    println!(
        "seed {seed} rms {a:.6} {b:.6} {total:.6} measured {reported:.6} mean {mean:.6?} peak {peak:.6} recovery {recovery:?} pulses {pulses:?} reversals {reversals:?} dispatch {last_dispatch} complete {last_completion} max_ns {worst:?}"
    );
}

#[test]
fn closed_loop() {
    let mut trace = include_str!("../../../verification/fixtures/simulation/pulses.csv").lines();
    for seed in SEEDS {
        let rows = rust(seed);
        for (k, row) in rows.iter().enumerate() {
            let [x, y] = row.result.ms;
            let expected = trace.next().unwrap();
            let actual = format!("{seed},{k},{x},{y}");
            assert_eq!(
                expected, actual,
                "SIM-002 seed {seed} cycle {k} expected {expected} got {actual}"
            );
        }
        score(seed, &rows, false);
    }
    assert_eq!(trace.next(), None);
}

#[test]
#[ignore = "use verification/fixtures/simulation/check.py with the pinned fork"]
fn compare() {
    for seed in SEEDS {
        let cpp = reference(seed);
        println!("C++ then Rust");
        let rs = rust(seed);
        score(seed, &cpp, true);
        score(seed, &rs, true);
        for (k, (a, b)) in cpp.iter().zip(&rs).enumerate() {
            assert_eq!(
                a.result.ms, b.result.ms,
                "seed {seed} cycle {k} C++ vs Rust ms"
            );
            assert_eq!(a.field, b.field, "seed {seed} cycle {k} true field");
        }
    }
}

#[test]
#[should_panic(expected = "peak expected <=0.93")]
fn no_actuation_fails_field_gate() {
    let rows = trajectory(7, |k, _| Decision {
        measured: (!matches!(k, 80 | 81)).then_some(Mount::default().field(k)),
        ms: [0, 0],
        runtime_ns: 0,
    });
    score(7, &rows, false);
}

#[test]
#[should_panic(expected = "runtime ns/cycle (20000001, 45)")]
fn late_dispatch_fails_timing_gate() {
    let mut rows = rust(7);
    for row in &mut rows {
        row.result.runtime_ns = 0;
    }
    rows[45].result.runtime_ns = 20_000_001;
    score(7, &rows, true);
}

#[test]
#[should_panic(expected = "event 60 missed recovery by 61")]
fn lingering_offset_fails_recovery_gate() {
    let mut rows = rust(7);
    rows[61].field = [0.26, 0.];
    rows[61].result.measured = Some(rows[61].field);
    score(7, &rows, false);
}
