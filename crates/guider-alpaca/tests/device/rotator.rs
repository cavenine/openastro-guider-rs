use crate::support::*;
use guider_alpaca::*;
use guider_equipment::*;
use serde_json::json;
fn connected() -> (Fake, AlpacaRotator) {
    let f = Fake::new("rotator", 1, 1);
    let mut r = AlpacaRotator::new(f.addr, 2, 17);
    r.connect(&mut Time::default(), true).unwrap();
    (f, r)
}

#[test]
fn mechanical_rotation() {
    let f = Fake::new("rotator", 1, 1);
    let mut r = AlpacaRotator::new(f.addr, 2, 17);
    let mut t = Time::default();
    assert_eq!(r.rotation(false), Rotation::Absent);
    assert!(f.lock().calls.is_empty());
    for _ in 0..2 {
        f.lock().inject("GET connected", json!({"Value":false}));
    }
    r.connect(&mut t, true).unwrap();
    assert_eq!(t.ms, 100);
    for angle in [359., 359., 1.] {
        f.lock()
            .props
            .insert("mechanicalposition".into(), json!(angle));
        assert_eq!(
            r.rotation(true),
            Rotation::Mechanical {
                deg: angle,
                driver_reverse: true,
                profile_reverse: true
            }
        );
        f.lock().props.insert("position".into(), json!(134.));
    }
    assert!(!f.lock().calls.contains(&"GET position".into()));
}
#[test]
fn unsupported_mechanical_position_uses_sky() {
    let (f, mut r) = connected();
    f.lock().props.insert("position".into(), json!(134.));
    for fault in [
        json!({"ErrorNumber":1024}),
        json!({"status":400}),
        json!({"status":404}),
    ] {
        f.lock().inject("GET mechanicalposition", fault);
        assert_eq!(r.rotation(false), Rotation::SkyOnly(134.));
    }
    for v in [1, 2, 3] {
        f.lock()
            .inject("GET mechanicalposition", json!({"ErrorNumber":-1}));
        f.lock().inject("GET interfaceversion", json!({"Value":v}));
        assert_eq!(
            r.rotation(false),
            if v == 3 {
                Rotation::ReadFailed
            } else {
                Rotation::SkyOnly(134.)
            }
        );
    }
}
#[test]
fn invalid_mechanical_position_does_not_use_sky() {
    let (f, mut r) = connected();
    for fault in [
        json!({"ErrorNumber":1280}),
        json!({"ErrorNumber":1281}),
        json!({"Value":400.}),
    ] {
        f.lock().inject("GET mechanicalposition", fault);
        assert_eq!(r.rotation(false), Rotation::ReadFailed);
    }
}
#[test]
fn unsupported_reverse_is_distinct_from_failed_read() {
    let (f, mut r) = connected();
    f.lock()
        .props
        .insert("mechanicalposition".into(), json!(1.));
    f.lock().inject("GET reverse", json!({"ErrorNumber":1024}));
    assert_eq!(
        r.rotation(false),
        Rotation::Mechanical {
            deg: 1.,
            driver_reverse: false,
            profile_reverse: false
        }
    );
    f.lock().inject("GET reverse", json!({"ErrorNumber":1280}));
    assert_eq!(r.rotation(false), Rotation::ReadFailed);
}
