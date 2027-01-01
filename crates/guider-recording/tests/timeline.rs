use guider_recording::*;
use guider_session::{Direction::*, Input::*, Output::*, *};

fn render(e: &Output) -> String {
    match *e {
        Capture(n, 400) => format!("c{n}"),
        Cancel(n) => format!("cancel{n}"),
        GuidingStarted => "start".into(),
        SettleBegin => "begin".into(),
        Settling(locked, ms) => format!("{}:{ms}", if locked { "tracking" } else { "dropped" }),
        SettleDone(true, n, lost) => format!("settled:{n}:{lost}"),
        Pulse(n, dir, ms) => {
            let label = match dir {
                West => "W",
                East => "E",
                South => "S",
                North => "N",
            };
            format!("{label}{ms}@{n}")
        }
        Correction(
            _,
            Plan {
                requested: (a, b),
                limited: (x, y),
            },
        ) => format!("plan:{a}:{b}:{x}:{y}"),
        StepDone(Reply::Observed) => "done".into(),
        StarLost => "lost".into(),
        Recovered => "recovered".into(),
        Dithered(Vec2(x, y)) => format!("shift:{x}:{y}"),
        Paused(Pause::Full) => "paused".into(),
        Paused(Pause::Running) => "resumed".into(),
        LoopStopped => "loop_end".into(),
        GuidingStopped => "stopped".into(),
        _ => panic!("unexpected {e:?}"),
    }
}
fn recording() -> Recording {
    let mut frames: Vec<_> = include_str!("../../../verification/fixtures/session/frames.txt")
        .lines()
        .map(|line| {
            Frame::new(
                33,
                33,
                line.split_whitespace()
                    .skip(1)
                    .map(|s| s.parse().unwrap())
                    .collect(),
                65535,
            )
            .unwrap()
        })
        .collect();
    let mut p = vec![0; 1089];
    p[16 * 33 + 17] = 2500;
    frames.push(Frame::new(33, 33, p, 65535).unwrap());
    let mut capture = Recorder::new(Config {
        exposure_ms: 400,
        ..Config::reference()
    });
    let mut id = 0;
    for line in include_str!("../../../verification/fixtures/session/timeline.csv")
        .lines()
        .skip(1)
    {
        let mut words = line.split(',');
        let t = words.next().unwrap().parse().unwrap();
        let code = words.next().unwrap();
        let input = match code {
            "guide" => Guide,
            "pause" => PauseAt(Pause::Full),
            "resume" => PauseAt(Pause::Running),
            "stop" => Stop,
            "dither" => Dither(Vec2(1., 0.), 1.),
            v if v.starts_with("ok") => Move(v[2..].parse().unwrap(), Reply::Observed),
            v if v.starts_with("drop") => FailedCapture(v[4..].parse().unwrap(), Fault::Transient),
            v => Image(id, frames[v[1..].parse::<usize>().unwrap() - 1].clone()),
        };
        let outputs = capture.step(t, input);
        let actual = outputs.iter().map(render).collect::<Vec<_>>().join(" ");
        let expected = words.next().unwrap();
        assert_eq!(
            actual, expected,
            "SESSION-003 at {t} expected {expected} got {actual}"
        );
        if let Some(Capture(n, _)) = outputs.last() {
            id = *n;
        }
    }
    capture.finish()
}
#[test]
fn recorded_timeline() {
    let tape = recording();
    assert_eq!(tape.entries.len(), 27);
    for _ in 0..2 {
        tape.verify().unwrap();
    }
}
#[test]
fn first_difference_reports_missing_added_or_changed_outputs() {
    let mut tape = recording();
    let row = tape.entries[2].outputs.clone();
    for (i, expected) in [
        (0, vec![]),
        (1, vec![row[0].clone(), Rejected]),
        (3, [row.clone(), vec![Rejected]].concat()),
    ] {
        tape.entries[2].outputs = expected;
        let bad = tape.verify().unwrap_err();
        assert_eq!((bad.input_index, bad.output_index, bad.ms), (2, i, 2000));
        assert_eq!(bad.actual, row.get(i).cloned());
        assert_eq!(bad.expected, tape.entries[2].outputs.get(i).cloned());
    }
}
