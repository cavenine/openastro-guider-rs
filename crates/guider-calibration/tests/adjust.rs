use guider_calibration::{Axes, Vec2, adjust::*};
fn angle(deg: f64) -> Rotation {
    Rotation::Mechanical {
        deg,
        driver_reverse: false,
        profile_reverse: false,
    }
}
fn reversed(deg: f64) -> Rotation {
    Rotation::Mechanical {
        deg,
        driver_reverse: true,
        profile_reverse: false,
    }
}
fn east() -> Saved {
    Saved {
        axes: Axes::new(30_f64.to_radians(), -60_f64.to_radians(), 0.006, 0.003).unwrap(),
        side: Some(Side::East),
        parity: Some((true, true)),
        rotation: angle(0.),
        declination_deg: Some(0.),
        bin: 1,
    }
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-12, "{a} != {b}");
}
fn expect(s: Saved, x: f64, y: f64) {
    let Vec2(a, b) = s.axes.radians();
    close(a, x.to_radians());
    close(b, y.to_radians());
}
fn rotate(s: Saved, r: Rotation) -> Result<Adjusted, Invalid> {
    s.adjust(Pointing {
        rotation: r,
        ..Default::default()
    })
}
#[test]
fn sync_read_failure_and_turn() {
    let mut s = east();
    s.rotation = angle(100.);
    for sky in [130., 280.] {
        let current = Rotation::reading(Some(100.), sky, false, false);
        assert_eq!(rotate(s, current).unwrap().saved, s);
    }
    let failed = rotate(s, Rotation::ReadFailed).unwrap();
    assert!(failed.read_failed);
    assert_eq!(failed.saved, s);
    s.rotation = angle(359.);
    expect(rotate(s, angle(1.)).unwrap().saved, 28., -62.);
    s.axes = Axes::new(30_f64.to_radians(), 120_f64.to_radians(), 0.006, 0.003).unwrap();
    expect(rotate(s, angle(1.)).unwrap().saved, 32., 122.);
    s.parity = None;
    expect(rotate(s, angle(1.)).unwrap().saved, 28., 118.);
}
#[test]
fn uncertain_turn() {
    let s = east();
    assert_eq!(rotate(s, angle(0.05)).unwrap().saved, s);
    expect(rotate(s, angle(0.06)).unwrap().saved, 29.94, -60.06);
    let mut r = s;
    r.rotation = reversed(0.);
    assert_eq!(rotate(r, reversed(2.)).unwrap().saved, r);
    for (saved, current) in [
        (r, reversed(2.01)),
        (s, reversed(0.)),
        (s, Rotation::reading(Some(0.), 0., false, true)),
        (s, Rotation::reading(None, 130., false, false)),
        (s, angle(f64::NAN)),
    ] {
        assert_eq!(rotate(saved, current).unwrap_err(), Invalid::UnknownTurn);
    }
}
#[test]
fn flip_round_trip() {
    for flip_dec in [false, true] {
        let s = east();
        let flip = |a: Saved, side| {
            a.adjust(Pointing {
                side: Some(side),
                flip_dec,
                ..Default::default()
            })
            .unwrap()
            .saved
        };
        let west = flip(s, Side::West);
        expect(west, -150., if flip_dec { 120. } else { -60. });
        assert_eq!(west.parity, Some((true, flip_dec)));
        let back = flip(west, Side::East);
        expect(back, 30., -60.);
        assert_eq!(back.parity, s.parity);
        assert_eq!(flip(s, Side::East), s);
    }
}
#[test]
fn rates_never_compound() {
    let mut s = east();
    for (cal, now, enabled, rate, alert) in [
        (0., Some(60.), true, 0.003, false),
        (0., None, true, 0.006, false),
        (
            0.,
            Some(-90.),
            true,
            0.006 * 89_f64.to_radians().cos(),
            false,
        ),
        (80., Some(80.001), true, 0.006, false),
        (85., Some(0.), true, 0.006 / 85_f64.to_radians().cos(), true),
        (86., Some(0.), true, 0.006, true),
        (80., Some(-80.), true, 0.006, false),
        (0., Some(60.), false, 0.006, false),
    ] {
        s.declination_deg = Some(cal);
        let a = s
            .adjust(Pointing {
                declination_deg: now,
                compensate: enabled,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(a.high_dec_warning, alert);
        close(a.effective.px_per_ms().0, rate);
        assert_eq!(a.saved, s);
    }
}
#[test]
fn scale_invalidates_before_flip() {
    let mut s = east();
    s.bin = 2;
    assert_eq!(
        s.adjust(Pointing {
            bin: 3,
            side: Some(Side::West),
            ..Default::default()
        })
        .unwrap_err(),
        Invalid::Scale
    );
}
#[test]
fn restore_all_or_none() {
    use Activity::*;
    use Restore::*;
    let ready = Device::Saved;
    assert_eq!(restore(Idle, ready, None), Apply);
    assert_eq!(restore(Stale, ready, Some(ready)), AbortThenApply);
    assert_eq!(restore(Stale, ready, Some(Device::Empty)), Missing);
    assert_eq!(restore(Idle, Device::Empty, None), Missing);
    assert_eq!(restore(Busy, ready, None), Refuse);
    assert_eq!(restore(Idle, Device::Offline, None), Refuse);
    assert_eq!(restore(Idle, ready, Some(Device::Offline)), Refuse);
}
#[test]
fn speeds_and_scale() {
    close(sidereal_multiple(180. / 86164.0905), 0.5);
    assert!(!speeds_changed([1., 2.], [1.04, 1.92]));
    assert!(speeds_changed([1., 2.], [1., 1.88]));
    for (before, after, old, new, ok) in [
        (1, 1, 3., 3.5, true),
        (1, 1, 3., 4., false),
        (0, 1, 3., 3., false),
        (1, 0, 3., 3., false),
        (1, 1, 0., 3., false),
        (1, 1, 3., f64::INFINITY, false),
        (2, 3, 6., 4., true),
    ] {
        let s = Saved {
            bin: before,
            ..east()
        };
        let result = s.adjust(Pointing {
            bin: after,
            pitch_um: Some((old, new)),
            ..Default::default()
        });
        assert_eq!(result.is_ok(), ok);
        if ok {
            let a = result.unwrap();
            close(
                a.saved.axes.px_per_ms().0,
                0.006 * before as f64 / after as f64,
            );
        }
    }
}
#[test]
fn unknown_and_reversed() {
    let s = Saved {
        side: None,
        ..east()
    };
    let a = s
        .adjust(Pointing {
            side: Some(Side::West),
            declination_deg: Some(f64::NAN),
            ..Default::default()
        })
        .unwrap();
    assert!(a.missing_side);
    assert_eq!(a.effective, s.axes);
    let profile = |deg| Rotation::reading(Some(deg), 0., false, true);
    let rev = Saved {
        rotation: profile(0.),
        ..east()
    };
    expect(rotate(rev, profile(2.)).unwrap().saved, 32., -58.);
    let flipped = east()
        .adjust(Pointing {
            side: Some(Side::West),
            rotation: angle(2.),
            ..Default::default()
        })
        .unwrap();
    expect(flipped.saved, -152., -62.);
}
#[test]
fn guard_clear_and_missing_rotation_anchor() {
    assert!(!Activity::Calibrating.can_clear());
    assert!(Activity::Idle.can_clear());
    assert_eq!(
        restore(Activity::Calibrating, Device::Saved, None),
        Restore::Refuse
    );
    for (before, now) in [
        (Rotation::Absent, angle(2.)),
        (Rotation::SkyOnly(130.), Rotation::SkyOnly(280.)),
        (Rotation::ReadFailed, angle(2.)),
    ] {
        let s = Saved {
            rotation: before,
            ..east()
        };
        assert_eq!(rotate(s, now).unwrap_err(), Invalid::UnknownTurn);
    }
}
