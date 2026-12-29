//! ARMS (E1): ANIM-7's acceptance for the knife poses, on hit capsules.
use co_body::{pose_is_valid, relaxed_pose, BoneLengths, Joint, Pose, Proportions};
use co_motion::pair::*;
use glam::Vec3;

const DT: f32 = 1.0 / 120.0;

fn captives() -> Vec<Proportions> {
    let mut v = Vec::new();
    for height in [1.54, 1.67, 1.80, 1.94] {
        for build in [0.15, 0.5, 0.85] {
            v.push(Proportions { height, build, ..Default::default() });
        }
    }
    v
}

fn bones_ok(p: &Pose, props: &Proportions, what: &str) {
    assert!(pose_is_valid(p), "{what}");
    let (a, b) = (BoneLengths::measure(p), BoneLengths::from(props));
    for i in 0..28 {
        assert!((a.len[i] - b.len[i]).abs() < 2e-3, "{what}: bone {:?} {} vs {}", co_body::BONES[i], a.len[i], b.len[i]);
    }
    for j in Joint::ALL {
        assert!(p.get(j).y > -0.02, "{what}: {j:?} under the floor {}", p.get(j).y);
    }
}

#[test]
fn takedown_touches_and_never_overlaps() {
    let me = Proportions::default();
    let (mut miss, mut deep, mut skull) = (0.0f32, (f32::MIN, String::new()), 0.0f32);
    for v in captives() {
        let mut last: Option<Vec3> = None;
        for i in 0..=(KILL_S / DT) as usize {
            let t = i as f32 * DT;
            let f = frame(Act::Kill, t, &me, &v, Vec3::ZERO, (0.0, 0.0));
            let vp = f.victim.as_ref().unwrap();
            let tag = format!("h {} b {} t {t:.2}", v.height, v.build);
            bones_ok(&f.agent, &me, &tag);
            bones_ok(vp, &v, &tag);
            miss = miss.max(f.miss);
            let o = overlap(&f.agent, &me, vp, &v, f.victim_off);
            if o.0 > deep.0 {
                deep = (o.0, format!("{tag} {:?}/{:?}", o.1, o.2));
            }
            let h = vp.get(Joint::HeadTop);
            if let (Some(l), true) = (last, t > KILL_LOWER) {
                skull = skull.max((h - l).length() / DT);
            }
            last = Some(h);
        }
    }
    println!("takedown: miss {:.1} cm, overlap {:.1} cm ({}), skull {skull:.2} m/s", miss * 100.0, deep.0 * 100.0, deep.1);
    assert!(miss <= 0.02 && deep.0 <= 0.03 && skull < 1.5);
}

#[test]
fn shield_holds_any_man_and_leaves_the_agent_an_eye() {
    let me = Proportions::default();
    for v in captives() {
        for ads in [0.0, 1.0] {
            let h = Hold { ads, w: 1.0, ..Default::default() };
            let f = hold(&relaxed_pose(&me), &me, &relaxed_pose(&v), &v, &h);
            let vp = f.victim.as_ref().unwrap();
            let tag = format!("h {} b {} ads {ads}", v.height, v.build);
            bones_ok(&f.agent, &me, &tag);
            bones_ok(vp, &v, &tag);
            let o = overlap(&f.agent, &me, vp, &v, f.victim_off);
            println!("shield {tag}: ahead {:.3} miss {:.1} cm overlap {:.1} cm {:?}/{:?}", -f.victim_off.z, f.miss * 100.0, o.0 * 100.0, o.1, o.2);
            assert!(f.miss <= 0.02 && o.0 <= 0.03, "{tag}");
            let eye = f.agent.get(Joint::Head).x - (vp.get(Joint::Head) + f.victim_off).x;
            assert!(eye > 0.06, "{tag}: head beside his, {eye}");
        }
    }
}

#[test]
fn rope_blade_stays_on_the_rope() {
    let me = Proportions::default();
    for y in [0.7f32, 0.9, 1.1, 1.3, 1.5] {
        let at = Vec3::new(0.0, y, -Act::RopeCut.stand_off());
        let mut worst = (0.0f32, 0.0f32);
        for i in 0..=(ROPE_S / DT) as usize {
            let t = i as f32 * DT;
            let f = frame(Act::RopeCut, t, &me, &me, at, (0.0, 0.0));
            bones_ok(&f.agent, &me, &format!("rope {y} t {t:.2}"));
            if ROPE_STROKES.iter().any(|b| (t - b).abs() <= 0.06) {
                let (a, b) = blade(&f.agent);
                let (p, q) = co_motion::fit::seg_seg(a, b, at - Vec3::Y * 0.5, at + Vec3::Y * 0.5);
                worst = (worst.0.max(p.distance(q)), worst.1.max(f.miss));
            }
        }
        println!("rope at {y} m: blade off the rope {:.1} cm, palms {:.1} cm", worst.0 * 100.0, worst.1 * 100.0);
        assert!(worst.0 <= 0.02 && worst.1 <= 0.02, "{y}");
    }
}

#[test]
fn defuse_palms_reach_the_case() {
    let me = Proportions::default();
    for y in [0.45f32, 0.6, 0.75, 0.9] {
        let at = Vec3::new(0.0, y, -Act::Defuse.stand_off());
        let mut miss = 0.0f32;
        for i in 0..=(Act::Defuse.total() / DT) as usize {
            let t = i as f32 * DT;
            let f = frame(Act::Defuse, t, &me, &me, at, (0.0, 1.0));
            bones_ok(&f.agent, &me, &format!("defuse {y} t {t:.2}"));
            miss = miss.max(f.miss);
        }
        println!("defuse at {y} m: palms {:.1} cm", miss * 100.0);
        assert!(miss <= 0.03, "{y}: {miss}");
    }
}

#[test]
fn sleeper_is_reached_on_the_floor() {
    let me = Proportions::default();
    for y in [0.12f32, 0.22, 0.32] {
        let at = Vec3::new(0.0, y, -Act::KillSleeper.stand_off());
        let f = frame(Act::KillSleeper, SLEEPER_STRIKE, &me, &me, at, (0.0, 0.0));
        println!("sleeper at {y} m: palms {:.1} cm", f.miss * 100.0);
        bones_ok(&f.agent, &me, "sleeper");
        assert!(f.miss <= 0.02);
    }
}

/// The shove of a man without a gun: drawn back it can be read, out it reaches the other's chest, and the feet stay where they are.
#[test]
fn a_shove_is_drawn_back_and_reaches() {
    for v in captives() {
        let rest = relaxed_pose(&v);
        assert!(shove(&rest, &v, 0.0, 0.0) == rest || shove(&rest, &v, 0.0, 0.0).joints.iter().zip(&rest.joints).all(|(a, b)| a.distance(*b) < 2e-3));
        let mut last: Option<Pose> = None;
        for i in 0..=60 {
            let u = i as f32 / 60.0;
            let (back, out) = ((u * 3.0).min(1.0), ((u - 0.6) / 0.3).clamp(0.0, 1.0));
            let p = shove(&rest, &v, back, out);
            bones_ok(&p, &v, &format!("shove h {} b {} u {u:.2}", v.height, v.build));
            if let Some(l) = &last {
                let jump = p.joints.iter().zip(&l.joints).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
                assert!(jump < 0.12, "{jump}");
            }
            last = Some(p);
        }
        let (drawn, out) = (shove(&rest, &v, 1.0, 0.0), shove(&rest, &v, 1.0, 1.0));
        for right in [false, true] {
            let (a, b) = (palm(&drawn, right), palm(&out, right));
            assert!(a.z > -0.45 && b.z < -0.62 * v.height / 1.8 && b.y > 0.6 * v.height, "{a} -> {b}");
        }
        for j in [Joint::AnkleL, Joint::AnkleR] {
            assert!(out.get(j).distance(rest.get(j)) < 0.03);
        }
    }
}
