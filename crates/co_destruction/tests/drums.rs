//! Acceptance of row E2 (council WORLD E2): the ramp of `co_world::maps::ramps`, rebuilt here by its numbers.
use co_core::{Aabb, Vec3};
use co_destruction::drums::*;

const R: f32 = 0.2925;
const LEN: f32 = 0.88;
const RUN: f32 = 12.0;
const RISE: f32 = 2.4;

/// Rolls toward -Z, foot at z = 0.
fn centres() -> Vec<Vec3> {
    let (sin, cos) = (RISE / RUN).atan().sin_cos();
    let pitch = 2.0 * R + 0.02;
    let up = (4.0 * R * R - (pitch * 0.5 / cos).powi(2)).sqrt() + 0.005;
    let mut v = vec![];
    for (s, n) in [(0.55, 0.0), (0.55 + pitch, 0.0), (0.55 + pitch * 0.5, up)] {
        for f in [-1.0f32, 0.0, 1.0] {
            v.push(Vec3::new(f * (LEN + 0.14), RISE * (1.0 - s / RUN) + R / cos + n * cos, RUN - (s + n * sin)));
        }
    }
    v
}

fn ground(p: Vec3) -> f32 {
    (p.z / RUN * RISE).clamp(0.0, RISE)
}

fn pile(seed: u64, lane: f32) -> Pile {
    Pile::new(&centres(), R, LEN, Vec3::ZERO, Vec3::NEG_Z, lane, seed)
}

struct Run {
    p: Pile,
    first_foot: f32,
    foot_speed: f32,
    rest: f32,
    bursts: usize,
}

fn run(seed: u64, fps: f32, lane: f32, blocked: &dyn Fn(&Aabb) -> bool) -> Run {
    let y = Yard { ground: &ground, blocked };
    let mut o = Run { p: pile(seed, lane), first_foot: 0.0, foot_speed: 0.0, rest: 0.0, bursts: 0 };
    for _ in 0..(3.0 * fps) as u32 {
        o.p.step(1.0 / fps, &y);
    }
    assert!(o.p.drums.iter().zip(centres()).all(|(d, c)| d.pos == c) && o.p.drain().is_empty(), "a taut rope holds");
    o.p.cut();
    for i in 1..=(30.0 * fps) as u32 {
        o.p.step(1.0 / fps, &y);
        let t = i as f32 / fps;
        if o.first_foot == 0.0 {
            if let Some(d) = o.p.drums.iter().find(|d| o.p.past_foot(d.pos) > 0.0) {
                (o.first_foot, o.foot_speed) = (t, d.vel.length());
            }
        }
        for e in o.p.drain() {
            match e {
                DrumEvent::AtRest => o.rest = t,
                DrumEvent::Burst { .. } => o.bursts += 1,
                DrumEvent::Lit { .. } | DrumEvent::Fire { .. } => panic!("fire without a flame"),
                _ => {}
            }
        }
    }
    o
}

#[test]
fn nine_roll_three_burst_and_all_rest_inside_the_lane() {
    // The clear lanes of the levels: M0 and M6 14 m, M7 only 9 m.
    for (lane, seed) in [14.0f32, 9.0].into_iter().flat_map(|l| (0..40u64).map(move |s| (l, s))) {
        let o = run(seed, 60.0, lane, &|_| false);
        let far = o.p.drums.iter().map(|d| o.p.past_foot(d.pos)).fold(f32::MIN, f32::max);
        let near = o.p.drums.iter().map(|d| o.p.past_foot(d.pos)).fold(f32::MAX, f32::min);
        if seed < 3 {
            println!("lane {lane} seed {seed}: foot {:.2} s at {:.2} m/s, rest {:.1} s, {near:.1} to {far:.1} m past the foot", o.first_foot, o.foot_speed, o.rest);
        }
        assert!((3.5..=5.5).contains(&o.first_foot), "seed {seed}: first drum at the foot after {} s", o.first_foot);
        assert!((5.0..7.0).contains(&o.foot_speed), "seed {seed}: {} m/s", o.foot_speed);
        assert!(near > 0.0 && far + R <= lane, "seed {seed}: rest from {near} to {far} m");
        assert!(o.rest > 0.0 && o.bursts == 3 && o.p.puddles.len() == 3, "seed {seed}: rest {} bursts {}", o.rest, o.bursts);
        for (i, a) in o.p.drums.iter().enumerate() {
            for b in &o.p.drums[i + 1..] {
                let (to, ax) = (b.pos - a.pos, Vec3::new(-a.head.z, 0.0, a.head.x));
                let deep = (2.0 * R - (to - ax * to.dot(ax)).length()).min(LEN - to.dot(ax).abs());
                assert!(deep < 0.05, "lane {lane} seed {seed}: two drums {deep} m inside each other");
            }
            assert!((a.pos.y - R).abs() < 0.02 || a.pos.y < 2.0 * R + 0.5, "seed {seed}: drum {i} hangs at {}", a.pos.y);
        }
    }
}

#[test]
fn same_seed_same_end_at_any_frame_rate() {
    let end = |fps| run(7, fps, 14.0, &|_| false).p.drums.iter().map(|d| d.pos).collect::<Vec<_>>();
    let (a, b, c) = (end(60.0), end(60.0), end(8.0));
    assert_eq!(a, b);
    for (x, y) in a.iter().zip(&c) {
        assert!(x.distance(*y) < 0.01, "{x} {y}");
    }
}

#[test]
fn a_wall_stops_them_and_nobody_is_inside_it() {
    let wall = Aabb::new(Vec3::new(-6.0, 0.0, -9.0), Vec3::new(6.0, 2.0, -6.0));
    let blocked = |b: &Aabb| b.intersects(&wall);
    for seed in 0..10 {
        let o = run(seed, 60.0, 14.0, &blocked);
        for i in 0..9 {
            let b = o.p.aabb(i);
            assert!(!Aabb::new(b.min + Vec3::Y * 0.25, b.max).intersects(&wall), "seed {seed} drum {i} at {}", o.p.drums[i].pos);
        }
    }
}

#[test]
fn a_bullet_bubbles_a_flame_burns() {
    let open = |_: &Aabb| false;
    let y = Yard { ground: &ground, blocked: &open };
    let mut o = run(3, 60.0, 14.0, &open);
    let at = o.p.puddles[0].pos;
    for _ in 0..50 {
        assert!(o.p.shoot_ground(at));
    }
    o.p.step(0.1, &y);
    let ev = o.p.drain();
    assert_eq!(ev.iter().filter(|e| matches!(e, DrumEvent::Blp { .. })).count(), 50);
    assert!(!ev.iter().any(|e| matches!(e, DrumEvent::Lit { .. })) && o.p.puddles.iter().all(|q| !q.burning()), "fifty rounds light nothing");
    assert!(!o.p.shoot_ground(at + Vec3::X * 40.0), "dry ground is dry");
    assert!(o.p.flame(at + Vec3::X, 0.1), "one flame does");
    let mut fires = 0;
    let mut t = 0.0;
    while t < BURN_S + 1.0 {
        o.p.step(0.05, &y);
        t += 0.05;
        fires += o.p.drain().iter().filter(|e| matches!(e, DrumEvent::Fire { .. })).count();
    }
    assert!(fires >= 12, "{fires} spots burnt");
    assert!(!o.p.puddles[0].burning() && !o.p.flame(at, 1.0), "burnt out stays out");
}

#[test]
fn the_front_takes_its_time_and_a_closed_drum_in_it_gives_way() {
    let open = |_: &Aabb| false;
    let y = Yard { ground: &|_| 0.0, blocked: &open };
    let mut p = Pile::new(&[Vec3::new(0.0, R, 0.0), Vec3::new(1.2, R, 0.0)], R, LEN, Vec3::ZERO, Vec3::NEG_Z, 14.0, 1);
    p.shoot_drum(0, &y);
    p.shoot_drum(0, &y);
    assert_eq!(p.puddles.len(), 1, "one hole, one puddle");
    for _ in 0..140 {
        p.step(0.05, &y);
    }
    let r = p.puddles[0].r;
    assert!((r - PUDDLE_R * 0.5).abs() < 0.05, "{r}");
    p.flame(p.puddles[0].pos + Vec3::X * r, 0.05);
    let far = p.puddles[0].pos - Vec3::X * r * 0.9;
    let mut t = 0.0;
    while !p.puddles[0].flame_at(far) {
        p.step(0.05, &y);
        t += 0.05;
        assert!(t < 12.0);
    }
    // Lit at 0.9 r (the flame is pulled inside the edge), measured at -0.9 r: front area pi (1.8 r)^2 at 2 m2/s.
    let want = std::f32::consts::PI * (1.8 * r).powi(2) / FRONT_M2_S;
    assert!((t - want).abs() < 0.6, "crossed in {t} s, wanted {want}");
    for _ in 0..200 {
        p.step(0.05, &y);
    }
    assert!(p.drums.iter().all(|d| d.burst), "drums lying in the fire burst");
}

/// Gate 6.3, M7: a barrel 9 m past the foot, at the end of the clear lane, stands in the oil when all has come to rest.
#[test]
fn the_oil_reaches_what_stands_at_the_end_of_a_short_lane() {
    let open = |_: &Aabb| false;
    let y = Yard { ground: &ground, blocked: &open };
    let (mut reached, mut spread, n) = (0, 0, 40);
    for seed in 0..n {
        let mut o = run(seed, 60.0, 9.0, &open);
        let row = [0.0f32, 1.0].map(|x| Vec3::new(x, 0.0, -8.7));
        reached += row.iter().any(|b| o.p.puddles.iter().any(|q| (q.pos - *b).with_y(0.0).length() < q.r + 0.4)) as u32;
        let first = o.p.puddles[0].pos;
        assert!(o.p.flame(first, 0.1));
        for _ in 0..400 {
            o.p.step(0.05, &y);
        }
        spread += (o.p.puddles[2].fire.is_some()) as u32;
    }
    println!("oil at the row: {reached} of {n} seeds; fire from the first puddle got to the last: {spread}");
    assert!(reached * 10 >= n as u32 * 9, "{reached} of {n}");
}
