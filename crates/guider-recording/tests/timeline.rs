use guider_recording::*;
use guider_session::{Direction::*, Event::*, Input::*, Request::*, *};

fn render(e: &Event) -> String {
    match *e {
        GuidingStarted => "start".into(),
        SettleBegin => "begin".into(),
        Settling(locked, ms) => format!("{}:{ms}", if locked { "tracking" } else { "dropped" }),
        SettleDone(true, n, lost) => format!("settled:{n}:{lost}"),
        Planned(Plan {
            requested: (a, b),
            limited: (x, y),
        }) => format!("plan:{a}:{b}:{x}:{y}"),
        Correction(..) => "done".into(),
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
    let (width, height) = Config::REFERENCE_SIZE;
    let mut frames: Vec<_> = include_str!("../../../verification/fixtures/session/frames.txt")
        .lines()
        .map(|line| {
            Frame::new(
                width,
                height,
                line.split_whitespace()
                    .skip(1)
                    .map(|s| s.parse().unwrap())
                    .collect(),
                65535,
            )
            .unwrap()
        })
        .collect();
    let mut p = vec![0; width * height];
    p[16 * width + 17] = 2500;
    frames.push(Frame::new(width, height, p, 65535).unwrap());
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
        let step = capture.step(t, input);
        let mut tokens = vec![];
        if let Some(n) = step.cancel {
            tokens.push(format!("cancel{n}"));
        }
        // The historical "done" token records completed pulses only.
        // An immediate zero correction has no equipment reply.
        tokens.extend(
            step.events
                .iter()
                .filter(|e| {
                    !matches!(
                        e,
                        Correction(
                            _,
                            Plan {
                                limited: (0, 0),
                                ..
                            }
                        )
                    )
                })
                .map(render),
        );
        if let Some(request) = step.request {
            tokens.push(match request {
                Capture(n, ms, _) => {
                    assert_eq!(ms, 400);
                    id = n;
                    format!("c{n}")
                }
                Pulse(n, dir, ms) => {
                    let label = match dir {
                        West => "W",
                        East => "E",
                        South => "S",
                        North => "N",
                    };
                    format!("{label}{ms}@{n}")
                }
            });
        }
        let actual = tokens.join(" ");
        let expected = words.next().unwrap();
        assert_eq!(
            actual, expected,
            "SESSION-003 at {t} expected {expected} got {actual}"
        );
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
    let row = tape.entries[2].step.clone();
    for (i, expected) in [
        (0, vec![]),
        (1, vec![row.events[0].clone(), Rejected]),
        (2, [row.events.clone(), vec![Rejected]].concat()),
    ] {
        tape.entries[2].step.events = expected;
        let bad = tape.verify().unwrap_err();
        assert_eq!(
            (bad.input_index, bad.event_index, bad.ms),
            (2, Some(i), 2000)
        );
        assert_eq!(bad.actual, row);
        assert_eq!(bad.expected, tape.entries[2].step);
    }
    tape.entries[2].step = row;
    tape.entries[2].step.request = None;
    assert_eq!(tape.verify().unwrap_err().event_index, None);
    let mut tape = recording();
    tape.entries[0].step.cancel = Some(1);
    assert_eq!(tape.verify().unwrap_err().input_index, 0);
}
