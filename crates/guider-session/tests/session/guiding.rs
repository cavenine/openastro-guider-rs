use crate::{config, correction, events, guiding, guiding_with, image, with_request};
use guider_session::{CaptureArea::*, Direction::*, Event::*, Input::*, Request::*, *};

#[test]
fn unconfirmed_ra_suppresses_dec_and_delivery() {
    for result in [Reply::Refused, Reply::Unknown] {
        let mut s = guiding();
        assert_eq!(
            s.step(2000, image(2, 17, 17)).request,
            Some(Pulse(3, West, 250))
        );
        assert_eq!(
            s.step(2250, Move(3, result)),
            with_request([], Capture(4, 1000, Tracking))
        );
        assert_eq!(s.step(2300, Move(3, Reply::Observed)), Step::default());
    }
}

#[test]
fn serial_axes_report_correction_only_after_both_are_observed() {
    for result in [Reply::Observed, Reply::Refused, Reply::Unknown] {
        let mut s = guiding();
        assert_eq!(
            s.step(2000, image(2, 17, 17)).request,
            Some(Pulse(3, West, 250))
        );
        assert_eq!(
            s.step(2250, Move(3, Reply::Observed)),
            with_request([], Pulse(4, South, 200))
        );
        let expected = if result == Reply::Observed {
            vec![correction(Vec2(1., 1.), (250, 200))]
        } else {
            vec![]
        };
        assert_eq!(
            s.step(2450, Move(4, result)),
            with_request(expected, Capture(5, 1000, Tracking))
        );
    }
}

#[test]
fn dither_respects_edges_and_temporarily_allows_both_axes() {
    let mut cfg = config();
    cfg.policy.mode = DecMode::North;
    let mut s = guiding_with(cfg);
    let shift = Dither(Vec2(0., -1.), 1.);
    assert_eq!(s.step(1100, shift.clone()), events([Rejected]));
    s.step(2000, image(2, 16, 16));
    assert_eq!(s.step(2010, Dither(Vec2(40., 0.), 40.)), events([Rejected]));
    assert_eq!(
        s.step(2020, shift),
        events([Dithered(Vec2(0., -1.)), SettleBegin])
    );
    let reply = s.step(3000, image(3, 16, 16));
    assert_eq!(reply.request, Some(Pulse(4, South, 200)));
    assert_eq!(s.step(3000, Dither(Vec2(0., 0.), 0.)), events([Rejected]));
    assert_eq!(
        s.step(3200, Move(4, Reply::Observed)),
        with_request(
            [correction(Vec2(0., 1.), (0, 200))],
            Capture(5, 1000, Tracking)
        )
    );
    assert_eq!(
        s.step(4200, image(5, 16, 16)).request,
        Some(Capture(6, 1000, Tracking))
    );
}

#[test]
fn rolling_error_and_ra_only_settle() {
    for mode in [DecMode::Off, DecMode::Auto] {
        let mut cfg = Config::reference();
        cfg.policy.mode = mode;
        let mut s = guiding_with(cfg);
        s.step(2000, image(2, 16, 16));
        let a = s.step(
            4000,
            image(
                3,
                if mode == DecMode::Auto { 18 } else { 16 },
                if mode == DecMode::Off { 19 } else { 16 },
            ),
        );
        assert_eq!(a.events[0], SettleDone(true, 2, 0));
        if mode == DecMode::Off {
            assert_eq!(
                s.step(4100, Dither(Vec2(1., 1.), 1.)).events[0],
                Dithered(Vec2(1., 0.))
            );
        }
    }
}

#[test]
fn one_way_start_then_restore() {
    let mut cfg = config();
    cfg.policy.mode = DecMode::North;
    let mut s = guiding_with(cfg);
    assert_eq!(
        s.step(2000, image(2, 16, 17)).request,
        Some(Pulse(3, South, 200))
    );
    s.step(2200, Move(3, Reply::Observed));
    assert_eq!(
        s.step(3200, image(4, 16, 17)).request,
        Some(Capture(5, 1000, Tracking))
    );
}

#[test]
fn dec_override_ends_at_first_normal_correction() {
    let mut cfg = Config::reference();
    cfg.settle.hold_ms = 8000;
    cfg.settle.timeout_ms = 12000;
    cfg.policy.mode = DecMode::North;
    let mut s = guiding_with(cfg);
    for (id, y, d) in [(2, 17, South), (4, 17, South), (6, 15, North)] {
        assert_eq!(
            s.step(1000 * id, image(id, 16, y)).request,
            Some(Pulse(id + 1, d, 200))
        );
        s.step(id * 1000 + 200, Move(id + 1, Reply::Observed));
    }
    assert_eq!(
        s.step(8000, image(8, 16, 17)).request,
        Some(Capture(9, 1000, Tracking))
    );
}

#[test]
fn settled_guiding_rejects_new_acquisitions_without_losing_capture() {
    let mut s = guiding();
    assert_eq!(
        s.step(2000, image(2, 16, 16)).request,
        Some(Capture(3, 1000, Tracking))
    );
    for command in [Single, Recalibrate(Calibration::default())] {
        assert_eq!(s.step(2001, command), events([Rejected]));
    }
    assert_eq!(
        s.step(3000, image(3, 17, 16)).request,
        Some(Pulse(4, West, 250))
    );
}
