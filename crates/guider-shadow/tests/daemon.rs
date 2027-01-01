// Infer the fixed lock once from the initial observation and offset.
// Only this single-star, non-dithered trial uses that relationship.
use guider_algorithms::{Hysteresis, resist_switch::ResistSwitch};
use guider_session::{Axes, DecMode, Frame, Policy, Search, Vec2};
use std::path::Path;

fn compare(csv: &str, images: Option<&Path>) {
    let policy = Policy {
        ra_ms: 2500,
        dec_ms: 2500,
        mode: DecMode::Auto,
    };
    let mut ra = Hysteresis::new(0.7, 0.1, 0.2);
    let mut dec = ResistSwitch::new(0.2, 1., true);
    let mut seed = (320, 240);
    let mut count = 0;
    let mut lock = None;
    for line in csv.lines() {
        let fields: Vec<_> = line.split(',').collect();
        assert_eq!(fields.len(), 17);
        let n: usize = fields[0].parse().unwrap();
        assert_eq!(n, count + 1);
        let number = |i: usize| fields[i].parse::<f64>().unwrap();
        let pair = |i: usize| {
            (
                fields[i].parse::<i32>().unwrap(),
                fields[i + 1].parse::<i32>().unwrap(),
            )
        };
        let check = |label: &str, v: Vec2, i: usize| {
            for (j, value) in [v.0, v.1].into_iter().enumerate() {
                let expected = number(i + j);
                assert!(
                    (value - expected).abs() <= 1e-12,
                    "SHADOW-007 frame {n} {label}[{j}] expected {expected} got {value}"
                );
            }
        };
        let position = if let Some(path) = images {
            let data = std::fs::read(path.join(format!("{n}.u16"))).unwrap();
            assert_eq!(data.len(), 640 * 480 * 2);
            let pixels = data
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            let image = Frame::new(640, 480, pixels, 65535).unwrap();
            let star = Search::default().measure(&image, None, seed.0, seed.1);
            assert!(star.found());
            check("primary", Vec2(star.x, star.y), 11);
            seed = (star.x.round() as i32, star.y.round() as i32);
            Vec2(star.x, star.y)
        } else {
            Vec2(number(11), number(12))
        };
        let origin = *lock
            .get_or_insert_with(|| Vec2(number(11), number(12)) - Vec2(number(13), number(14)));
        let offset = position - origin;
        check("camera", offset, 13);
        let axes = Axes::new(number(3), number(4), number(5), number(6)).unwrap();
        let mount = axes.to_mount(offset);
        check("mount", mount, 15);
        let command = Vec2(ra.correct(mount.0), dec.correct(mount.1).correction_px);
        check("controller", command, 1);
        let plan = policy.plan(axes, command).unwrap();
        assert_eq!(plan.requested, pair(7), "SHADOW-007 frame {n} request");
        assert_eq!(plan.limited, pair(9), "SHADOW-007 frame {n} limited");
        count += 1;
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
