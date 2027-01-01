use guider_image::Frame;
use guider_stars::{
    Search, Star, Status,
    field::{Estimate, Field, Point as P},
};
fn star(p: P, snr: f64) -> Star {
    Star {
        x: p.0,
        y: p.1,
        snr,
        status: Status::Ok,
        peak: 1000,
        hfd: 3.,
        mass: 10000.,
    }
}
const O: P = P(0., 0.);
fn step(f: &mut Field, p: P, s: &[Option<P>]) -> Estimate {
    f.refine(star(p, 20.), O, &mut |i, _| {
        s.get(i).copied().flatten().map(|q| star(q, 10.))
    })
}
fn warm(n: usize) -> Field {
    let mut f = Field::new(O, &vec![O; n]);
    for i in 0..6 {
        assert!(!step(&mut f, P((i % 2) as f64, 0.), &[]).refined);
    }
    f
}
#[test]
fn field_can_exceed_primary() {
    let mut f = warm(2);
    let p = P(0.25, -0.125);
    let a = step(&mut f, p, &[Some(P(0.5, p.1)), Some(P(0.75, p.1))]);
    assert_eq!(a.offset, P(0.4375, -0.125));
    assert_eq!((a.found, a.contributors), (3, 3));
}
#[test]
fn erased_entry_never_duplicates_its_neighbor() {
    let mut f = warm(5);
    let p = P(0.25, -0.125);
    for _ in 0..4 {
        step(&mut f, p, &[Some(P(0., 0.125))]);
    }
    let s = [
        Some(P(0., 0.125)),
        Some(P(8., 8.)),
        Some(P(0.5, p.1)),
        Some(P(0.75, p.1)),
        Some(O),
    ];
    let a = step(&mut f, p, &s);
    assert_eq!((a.found, a.contributors), (6, 3));
    assert_eq!(a.offset, P(0.4375, p.1));
    assert_eq!(step(&mut f, p, &s).found, 4);
}
#[test]
fn fallback_and_reset() {
    let mut f = warm(2);
    let p = P(0.5, 0.5);
    let q = P(0.25, 0.25);
    for n in 1..=11 {
        let a = step(&mut f, p, &[Some(q); 2]);
        assert_eq!(a.refined, n <= 3);
        assert_eq!(a.offset, if n <= 3 { q } else { p });
    }
    let a = step(&mut f, p, &[Some(P(0.26, 0.26)); 2]);
    assert_eq!(a.offset, P(0.505, 0.505));
}
#[test]
fn signed_motion_from_images() {
    let mut f = Field::new(P(20., 24.), &[P(60., 24.), P(100., 24.)]);
    for i in 0..6 {
        step(&mut f, P((i % 2) as f64, 0.), &[]);
    }
    let search = Search {
        radius: 6,
        ..Default::default()
    };
    let mut means = [O; 3];
    let mut power = [0.; 3];
    let mut error = [0.; 3];
    for i in 0..20 {
        let jitter = if i % 2 == 0 { 0.04 } else { -0.04 };
        let truth = P(0.30 + i as f64 * 0.002, -0.125);
        let mut pixels = vec![100u16; 128 * 48];
        for (x, j) in [(20, jitter), (60, -jitter / 2.), (100, -jitter / 4.)] {
            for v in 14..35 {
                for u in x - 10..=x + 10 {
                    let r = P(u as f64 - x as f64 - j, v as f64 - 24.) - truth;
                    pixels[v * 128 + u] +=
                        (20000. * (-r.squared() / (2. * 1.4 * 1.4)).exp()).round() as u16;
                }
            }
        }
        let frame = Frame::new(128, 48, pixels, 0).unwrap();
        let lock = P(20., 24.);
        let primary = search.measure(&frame, None, 20, 24);
        assert!(primary.found());
        let a = f.refine(primary, lock, &mut |_, at| {
            Some(search.measure(&frame, None, at.0.round() as i32, at.1.round() as i32))
        });
        assert_eq!(a.contributors, 3);
        for (k, p) in [truth, P(primary.x, primary.y) - lock, a.offset]
            .into_iter()
            .enumerate()
        {
            means[k] = means[k] + p * 0.05;
            power[k] += p.squared() / 20.;
            error[k] += (p - truth).squared() / 20.;
        }
    }
    let rms = power.map(f64::sqrt);
    let residual = error.map(f64::sqrt);
    println!("truth single field: mean {means:?} RMS {rms:?} residual {residual:?}");
    assert!(residual[2] < 0.01 && residual[2] < residual[1]);
    assert!((means[2] - means[0]).squared() < 0.0001);
    assert!((rms[2] - rms[0]).abs() < 0.01);
}
#[test]
fn no_votes_after_noise_training() {
    let mut f = warm(2);
    let p = P(0.25, 0.25);
    for _ in 0..6 {
        assert!(step(&mut f, p, &[Some(p); 2]).refined);
    }
    let a = step(&mut f, p, &[Some(P(0.5, 0.125)), Some(P(0.75, 0.5))]);
    assert!(!a.refined);
    assert_eq!(a.offset, p);
    assert!(step(&mut f, p, &[Some(p); 2]).refined);
}
#[test]
fn reset_secondary_after_eleven_misses() {
    let mut f = warm(2);
    let p = P(0.25, 0.25);
    for _ in 0..11 {
        let a = step(&mut f, p, &[Some(p), Some(P(8., 8.))]);
        assert_eq!(a.contributors, 2);
    }
    let a = step(&mut f, p, &[Some(p), Some(P(8.01, 8.01))]);
    assert_eq!(a.contributors, 3);
    assert!((a.offset - P(0.2525, 0.2525)).squared().sqrt() < 1e-12);
}
#[test]
fn moved_lock_reacquires_lost_at_original_separation() {
    let mut f = warm(2);
    let p = P(0.25, 0.25);
    step(&mut f, p, &[Some(O), Some(p)]);
    assert!(!step(&mut f, O, &[]).refined);
    f.lock_moved();
    assert!(!step(&mut f, P(20., 20.), &[]).refined);
    let mut calls = vec![];
    for q in [p, P(0.3, 0.3)] {
        let a = f.refine(star(q, 20.), O, &mut |i, at| {
            calls.push((i, at));
            (q != p).then_some(star(q, 20.))
        });
        assert!(!a.refined);
    }
    assert_eq!(calls, vec![(1, p), (1, P(0.3, 0.3))]);
    assert!(step(&mut f, p, &[None, Some(p)]).refined);
}
#[test]
fn pair_keeps_primary_and_cap_counts_finds() {
    let mut f = warm(3);
    f.max_stars = 2;
    let p = P(0.25, 0.25);
    let a = step(&mut f, p, &[None, Some(P(10., 10.)), Some(p)]);
    assert_eq!((a.found, a.offset), (2, p));
    assert!(!a.refined);
    let mut f = warm(1);
    step(&mut f, p, &[Some(O)]);
    assert_eq!(step(&mut f, p, &[Some(p)]).found, 1);
}
#[test]
fn reject_sensor_fixed_only_after_twenty_moving_steps() {
    for amplitude in [0., 0.03] {
        let mut f = warm(3);
        for i in 0..35 {
            let p = P(0.25 + if i % 2 == 0 { amplitude } else { -amplitude }, 0.20);
            let a = step(&mut f, p, &[Some(p), Some(P(0.25, 0.2)), Some(p)]);
            assert_eq!(
                a.contributors,
                if amplitude > 0. && i >= 21 { 3 } else { 4 },
                "frame {i}"
            );
        }
    }
}
#[test]
fn larger_jitter_triggers_primary_fallback() {
    let mut f = warm(2);
    for i in 0..4 {
        let j = if i % 2 == 0 { 0.06 } else { -0.06 };
        let p = P(0.3 + j, -0.125);
        let q = P(0.3 - j / 2., -0.125);
        let a = step(&mut f, p, &[Some(q); 2]);
        assert_eq!(a.offset, if i == 3 { p } else { q });
    }
}
#[test]
fn one_axis_motion_decays_instead_of_resetting_zero_count() {
    let mut f = warm(1);
    let p = P(0.25, 0.25);
    let straight = Some(P(0.25, 0.));
    for _ in 0..4 {
        assert!(step(&mut f, p, &[straight]).refined);
    }
    assert!(step(&mut f, p, &[Some(p)]).refined);
    assert!(step(&mut f, p, &[straight]).refined);
    assert!(!step(&mut f, p, &[straight]).refined);
}
#[test]
fn inclusive_four_sigma_floor_and_translation() {
    for shift in [0., -0.125] {
        let mut f = warm(2);
        let q = P(0.5 + shift, -0.125);
        let a = step(
            &mut f,
            P(0.25 + shift, q.1),
            &[Some(q), Some(P(0.75 + shift, q.1))],
        );
        assert_eq!(a.offset, P(0.4375 + shift, q.1));
    }
    for (dx, n) in [(0.08, 3), (0.080001, 2)] {
        let mut f = warm(2);
        let p = P(0., 0.25);
        assert_eq!(
            step(&mut f, p, &[Some(p), Some(P(dx, p.1))]).contributors,
            n
        );
    }
}
#[test]
fn reference_follow_rounding_at_gate() {
    let mut f = warm(2);
    let p = P(0., 0.25);
    step(&mut f, p, &[Some(p), Some(P(1.586, 0.25))]);
    assert_eq!(
        step(&mut f, p, &[Some(p), Some(P(0.08793000000000001, 0.25))]).contributors,
        2
    );
}
#[test]
fn successful_lock_move_seeds_next_find() {
    let mut f = warm(1);
    let p = P(0.25, 0.25);
    f.lock_moved();
    step(&mut f, p, &[Some(P(3., 2.))]);
    let a = f.refine(star(p, 20.), O, &mut |_, at| {
        assert_eq!(at, P(3., 2.));
        Some(star(at, 10.))
    });
    assert_eq!(a.found, 2);
    assert!(!a.refined);
}

// Independent draws for the fork's lasting-shift experiment. Box-Muller
// produces two independent unit-normal coordinates per point.
fn normal(seed: &mut u64) -> P {
    let mut uniform = || {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((*seed >> 12) as f64 + 0.5) / 4503599627370496.
    };
    let radius = (-2. * uniform().ln()).sqrt();
    let theta = std::f64::consts::TAU * uniform();
    P(theta.cos(), theta.sin()) * radius
}
fn gain(count: usize, shift: f64, common: f64) -> f64 {
    let mut total = 0.;
    let snr = |i: usize| if i == 0 { 70. } else { 60. - 5. * i as f64 };
    let noise = |i| 0.12 * (0.6 + 0.4 * 70. / snr(i));
    for id in 1..=200 {
        let mut seed = id;
        let theta = 0.7 * id as f64;
        let direction = P(theta.cos(), theta.sin());
        let refs: Vec<_> = (1..count).map(|i| normal(&mut seed) * noise(i)).collect();
        let mut f = Field::new(O, &refs);
        for frame in 0..100 {
            let movement = normal(&mut seed) * common;
            let truth = if frame < 60 {
                movement
            } else {
                movement + direction * shift
            };
            let seen: Vec<_> = (0..count)
                .map(|i| star(truth + normal(&mut seed) * noise(i), snr(i)))
                .collect();
            let a = f.refine(seen[0], O, &mut |i, _| Some(seen[i + 1]));
            if frame >= 20 {
                let d = a.offset - movement;
                let projection = d.0 * direction.0 + d.1 * direction.1;
                total += if frame < 60 { -projection } else { projection };
            }
        }
    }
    total / 40. / 200. / shift
}
#[test]
fn sustained_motion_is_reported_in_full() {
    for count in [2, 3, 9] {
        for common in [0., 0.1] {
            for shift in [0.1, 0.2, 0.3, 0.4, 0.5, 0.8] {
                let g = gain(count, shift, common);
                println!("gain {count} {common} {shift} {g}");
                assert!((0.95..=1.10).contains(&g));
            }
        }
    }
}
