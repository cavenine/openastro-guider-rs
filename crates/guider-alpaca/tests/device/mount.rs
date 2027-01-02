use crate::{mount, support::*};
use guider_equipment::*;
use serde_json::json;

#[test]
fn pulse_order() {
    for (d, code) in [
        (Direction::West, 3),
        (Direction::South, 1),
        (Direction::East, 2),
        (Direction::North, 0),
    ] {
        let (f, mut m, mut t) = mount();
        f.lock()
            .inject("GET ispulseguiding", json!({"Value":false}));
        f.lock().inject("GET ispulseguiding", json!({"Value":true}));
        let start = t.ms;
        assert_eq!(m.pulse(&mut t, d, 100), Reply::Observed);
        assert_eq!(t.ms - start, 130);
        assert!(f.lock().calls.contains(&format!("pulse {code} 100")));
    }
}

#[test]
fn disconnected_mount_refuses_pulses() {
    let (_f, mut m, mut t) = mount();
    m.connect(&mut t, false).unwrap();
    assert_eq!(m.pulse(&mut t, Direction::South, 120), Reply::Refused);
}

#[test]
fn refuse_before_moving() {
    for (key, value) in [
        ("GET canpulseguide", false),
        ("GET slewing", true),
        ("GET ispulseguiding", true),
    ] {
        let (f, mut m, mut t) = mount();
        f.lock().inject(key, json!({"Value":value}));
        assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Refused);
        assert!(!f.lock().calls.contains(&"PUT pulseguide".into()));
    }
}

#[test]
fn zero_duration_skips_device_queries() {
    let (f, mut m, mut t) = mount();
    f.lock().calls.clear();
    assert_eq!(m.pulse(&mut t, Direction::West, 0), Reply::Refused);
    assert!(f.lock().calls.is_empty());
}

#[test]
fn uncertain_delivery() {
    for fault in [
        json!({"ClientTransactionID":1}),
        json!({"status":503}),
        json!({"ErrorNumber":1280}),
    ] {
        let (f, mut m, mut t) = mount();
        f.lock().inject("PUT pulseguide", fault);
        assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Unknown);
        assert_eq!(
            f.lock()
                .calls
                .iter()
                .filter(|op| *op == "PUT pulseguide")
                .count(),
            1
        );
    }
}

#[test]
fn stop_after_pulse_write() {
    let (f, mut m, mut t) = mount();
    t.cancel = Some(100);
    assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Unknown);
    assert_eq!(f.lock().calls.last().unwrap(), "pulse 3 100");
}

#[test]
fn busy_status_times_out() {
    let (f, mut m, mut t) = mount();
    f.lock()
        .inject("GET ispulseguiding", json!({"Value":false}));
    f.lock().props.insert("ispulseguiding".into(), json!(true));
    let start = t.ms;
    assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Unknown);
    assert_eq!(t.ms - start, 2110);
}

#[test]
fn delayed_ack_and_stop_during_poll() {
    struct Delay {
        put: u64,
        read: u64,
        stop: bool,
        waited: u64,
        reads: std::cell::Cell<u8>,
    }
    impl Clock for Delay {
        fn now(&self) -> u64 {
            let i = self.reads.get();
            self.reads.set(i + 1);
            match i {
                0 => 0,
                1 => self.put,
                _ => self.read + self.put + self.waited,
            }
        }
        fn wait(&mut self, ms: u64) -> bool {
            self.waited += ms;
            !(self.stop && self.reads.get() >= 3)
        }
    }
    for (put, read, stop, reply, waited) in [
        (15000, 0, false, Reply::Unknown, 0),
        (300, 0, false, Reply::Observed, 0),
        (10, 1990, false, Reply::Observed, 100),
        (10, 1991, false, Reply::Unknown, 100),
        (10, 0, true, Reply::Unknown, 100),
    ] {
        let (_f, mut m, _) = mount();
        let mut clock = Delay {
            put,
            read,
            stop,
            waited: 0,
            reads: 0.into(),
        };
        assert_eq!(m.pulse(&mut clock, Direction::West, 100), reply);
        assert_eq!(clock.waited, waited);
    }
}

#[test]
fn interrupted_status_poll_is_unknown() {
    for fault in [
        json!({"ErrorNumber":1280}),
        json!({"ErrorNumber":1024}),
        json!({"Value":true}),
    ] {
        let (f, mut m, mut t) = mount();
        f.lock()
            .inject("GET ispulseguiding", json!({"Value":false}));
        f.lock().inject("GET ispulseguiding", fault);
        t.cancel = Some(t.ms + 120);
        assert_eq!(m.pulse(&mut t, Direction::West, 100), Reply::Unknown);
    }
}

#[test]
fn stop_between_mount_requests() {
    struct StopAfter<'a>(&'a Fake, usize);
    impl Clock for StopAfter<'_> {
        fn now(&self) -> u64 {
            0
        }
        fn wait(&mut self, _: u64) -> bool {
            self.0.lock().calls.len() < self.1
        }
    }
    let checks = ["GET canpulseguide", "GET slewing", "GET ispulseguiding"];
    for completed in 0..=checks.len() {
        let (scope, mut m, _) = mount();
        scope.lock().calls.clear();
        let mut clock = StopAfter(&scope, completed);
        assert_eq!(m.pulse(&mut clock, Direction::West, 250), Reply::Refused);
        assert_eq!(
            scope.lock().calls,
            checks[..completed],
            "stop after {completed} reads"
        );
    }
}
