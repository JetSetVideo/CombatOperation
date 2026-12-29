// RADAR's review of VITALS: tries to break bounds and seams. Prints one line per attempt.
use co_law::ammo::*;
use co_law::param::{storm, Tunable};
use co_law::radar::{arcs, Disc, RadarLaw};
use co_law::vitals::*;
use glam::{Quat, Vec3};
use std::panic::catch_unwind;

fn say(ok: bool, what: &str, got: String) {
    println!("{} {what}: {got}", if ok { "PASS" } else { "FAIL" });
}

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let law = VitalsLaw::default();

    // 1. All parameters at random, hostile damage and time: does a segment ever come back?
    let (mut bad, mut runs) = (0, 0);
    storm::<VitalsLaw>(400, 11, |l, _| {
        let mut b = Body::default();
        for (i, d) in [3.0, f32::NAN, 9.0, -4.0, 14.0, f32::INFINITY.min(6.0), 2.0, 20.0].into_iter().enumerate() {
            b.hit(Part::ALL[(i * 5) % 12], d, l);
            let (lost, hp, st) = (b.lost(l), b.hp, b.sting);
            for dt in [0.05, f32::NAN, -1.0, 9.0, 0.2].iter().cycle().take(400) {
                b.step(*dt, l);
            }
            runs += 1;
            bad += (b.lost(l) != lost || b.hp > hp + st + 0.01 || !b.hp.is_finite()) as u32;
        }
    });
    say(bad == 0, "no segment returns, random laws, hostile dt", format!("{bad} bad of {runs}"));

    // 2. Frame rate.
    let end = |fps: f32| {
        let mut b = Body::default();
        b.hit(Part::Arm(Side::L), 14.0, &law);
        (0..(9.0 * fps) as u32).for_each(|_| b.step(1.0 / fps, &law));
        b.hp
    };
    say((end(20.0) - end(144.0)).abs() < 0.1, "9 s after a 14 hp arm hit at 20 / 144 fps", format!("{:.3} / {:.3} hp", end(20.0), end(144.0)));

    // 3. Does feeling return at the upper bound of `scar`?
    for scar in [0.35, 0.59, 0.6] {
        let mut l = VitalsLaw::default();
        l.set("vitals.scar", scar);
        let mut g = GuardLimbs::default();
        g.hit(Part::Arm(Side::R), 19.0, Some(true), &l);
        (0..12000).for_each(|_| g.step(0.05, &l));
        say(g.may_hold(true, &l), &format!("scar {scar}: guard may hold a rifle 10 min after one arm hit"), format!("{}", g.may_hold(true, &l)));
    }

    // 4. A mark on the thigh while the leg swings up and past the horizontal (crouch, kick, stairs).
    let hip = Vec3::new(0.1, 0.9, 0.0);
    let thigh = |deg: f32| hip + Vec3::new(0.0, -deg.to_radians().cos(), -deg.to_radians().sin()) * 0.42;
    let (u, w) = to_local(hip, thigh(0.0), Quat::IDENTITY, hip + Vec3::new(0.0, -0.2, -0.07));
    let mut worst = (0.0f32, 0.0f32);
    for d in 0..130 {
        let (p, q) = (to_world(hip, thigh(d as f32), Quat::IDENTITY, 0.07, u, w), to_world(hip, thigh(d as f32 + 1.0), Quat::IDENTITY, 0.07, u, w));
        if p.distance(q) > worst.0 {
            worst = (p.distance(q), d as f32);
        }
    }
    say(worst.0 < 0.02, "front-of-thigh mark, largest move per degree of swing", format!("{:.3} m at {} deg", worst.0, worst.1));

    // 4b. A shin folding backward under a hanging thigh (heel to the buttock), leaning 3 deg sideways as a real one does.
    let knee = Vec3::new(0.1, 0.5, 0.0);
    let shin = |deg: f32| knee + Quat::from_rotation_z(0.05) * Vec3::new(0.0, -deg.to_radians().cos(), deg.to_radians().sin()) * 0.42;
    let (u, w) = to_local(knee, shin(0.0), Quat::IDENTITY, knee + Vec3::new(0.0, -0.2, -0.05));
    for top in [90, 110, 120, 130, 150] {
        let step = |d: i32| to_world(knee, shin(d as f32), Quat::IDENTITY, 0.05, u, w).distance(to_world(knee, shin(d as f32 + 1.0), Quat::IDENTITY, 0.05, u, w));
        let (m, at) = (0..top).map(|d| (step(d), d)).fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
        say(m < 0.01, &format!("front-of-shin mark, knee bent 0 to {top} deg, largest move per degree"), format!("{m:.4} m at {at} deg"));
    }

    // 5. A mark with a broken angle.
    let mut book = MarkBook::default();
    book.add(Mark { part: 3, u: 0.5, angle: f32::NAN, kind: MarkKind::Blood, size: 1.0, age: 0.0 });
    let p = to_world(hip, thigh(0.0), Quat::IDENTITY, 0.07, book.marks[0].u, book.marks[0].angle);
    say(p.is_finite(), "MarkBook::add with angle NaN, drawn at", format!("{p}"));

    // 6. Seam: my arc with 3..8 segments at the smallest disc.
    let r = RadarLaw::default();
    let mut least = f32::MAX;
    for n in 3..=8 {
        let mut l = VitalsLaw::default();
        l.set("vitals.segments", n as f32);
        let (f, k) = segment_fill(37.0, 100.0, &l);
        let a = arcs(&Disc::new(0.58, 0.85, &r), 0.58, 0.85, &r);
        assert_eq!(k, n);
        for i in 0..k {
            assert!((0.0..=1.0).contains(&f[i]));
            least = least.min(a.segment(i, k).len_px());
        }
    }
    say(least > 5.0, "shortest segment on my arc, 8 segments, 720p, OpenFire", format!("{least:.1} px"));

    // 7. Lesser sting replaces a larger one.
    let mut b = Body::default();
    b.hit(Part::Arm(Side::L), 14.0, &law);
    let first = b.sting;
    b.hit(Part::Arm(Side::L), 0.5, &law);
    println!("NOTE 14 hp arm hit leaves sting {first:.1}; a 0.5 hp graze after it leaves {:.1}", b.sting);

    // 8. Ammunition: extreme arguments and icon size.
    let t = catch_unwind(|| Gun::new(100, 0, 0, false).take(5, u32::MAX));
    say(t.is_ok(), "Gun::take(5, u32::MAX) on loose rounds", format!("{t:?}").chars().take(30).collect());
    let t = catch_unwind(|| Gun { cap: 0, loaded: 0, feed: Feed::Loose(3) }.spares());
    say(t.is_ok(), "Gun{cap:0}.spares()", format!("{t:?}").chars().take(30).collect());
    for (n, id) in [(7, "Acp45"), (15, "Para9"), (30, "Nato556"), (100, "Nato762")] {
        let l = row_layout(n, 220.0, 44.0, &cartridge(id), &AmmoLaw::default());
        say(l.icon.x >= 3.0 && l.icon.y >= 8.0, &format!("{n} x {id} in 220x44 px"), format!("{} rows, icon {:.1}x{:.1} px", l.rows, l.icon.x, l.icon.y));
    }
}
