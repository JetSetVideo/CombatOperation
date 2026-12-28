//! H1: the idle acts of a guard with time on his hands (council ANIM-10). Pure: `pose` lays one act over MOTION's standing
//! pose; the client owns clock, scene and rules. Every act can stop at any moment (blend out `OUT_S`, under 0.25 s).
//!
//! The RIGHT hand may be busy with the gun: then `free` is false and the left hand does the act alone.
use crate::locomotion::PALM_AT;
use co_body::{two_bone_ik, BodyDims, Joint, Pose, Proportions};
use glam::{Quat, Vec3};

pub const IN_S: f32 = 0.45;
pub const OUT_S: f32 = 0.22;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// Pack, lips, lighter, flame, first smoke.
    LightUp,
    /// One drag on a cigarette that burns already.
    Smoke,
    WarmHands,
    Lean,
    Talk,
    Listen,
    Stretch,
    /// A palm goes to `Idle::hand` and stays there.
    HandTo,
}

impl Act {
    pub const ALL: [Act; 8] = [Act::LightUp, Act::Smoke, Act::WarmHands, Act::Lean, Act::Talk, Act::Listen, Act::Stretch, Act::HandTo];
    /// Natural length, s (loops: one round).
    pub fn total(self) -> f32 {
        match self {
            Act::LightUp => 4.6,
            Act::Smoke => 1.6,
            Act::WarmHands => 3.5,
            Act::Lean => 9.0,
            Act::Talk | Act::Listen => 6.6,
            Act::Stretch => 3.0,
            Act::HandTo => 2.4,
        }
    }
}

/// The lighter burns (seconds of `Act::LightUp`): the only moment that blinds him.
pub const FLAME: [f32; 2] = [2.4, 3.6];

pub fn flame(act: Act, t: f32) -> bool {
    act == Act::LightUp && (FLAME[0]..FLAME[1]).contains(&t)
}

#[derive(Clone, Copy, Debug)]
pub struct Idle {
    pub act: Act,
    pub t: f32,
    /// How long this one lasts.
    pub dur: f32,
    /// Both hands free (the gun hangs on its sling).
    pub free: bool,
    /// A veteran leans 12 deg instead of 18.
    pub upright: bool,
    /// `HandTo`: the point, character-local.
    pub hand: Vec3,
}

/// The act laid over `base`, and how far a palm missed the point it should touch, m.
pub fn pose(base: &Pose, props: &Proportions, i: &Idle) -> (Pose, f32) {
    let d = BodyDims::from(props);
    let w = smooth(i.t / IN_S) * smooth((i.dur - i.t) / OUT_S);
    let (full, miss) = act(base, &d, props.height / 1.8, i);
    if w <= 0.0 {
        return (base.clone(), 0.0);
    }
    (crate::pair::blend(base, &full, w, props), if w >= 1.0 { miss } else { 0.0 })
}

fn smooth(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn between(t: f32, a: f32, b: f32) -> f32 {
    smooth((t - a) / (b - a))
}

/// Fingers of an arm that hangs.
const HANG: Vec3 = Vec3::new(0.0, -1.0, -0.2);

/// Fingers turn from `a` to `b` by way of straight ahead, never through a point.
fn fingers(a: Vec3, b: Vec3, u: f32) -> Vec3 {
    let mid = Vec3::new((a.x + b.x) * 0.5, 0.0, -1.0);
    let (a, b) = (a.normalize_or(mid), b.normalize_or(mid));
    (a * (1.0 - u) * (1.0 - u) + mid * 2.0 * u * (1.0 - u) + b * u * u).normalize_or(mid)
}

/// A hand on its way up swings out in front of the shoulder instead of through it.
fn swing(u: f32, side: f32) -> Vec3 {
    Vec3::new(0.10 * side, 0.0, -0.20) * 4.0 * u * (1.0 - u)
}

/// Mouth of a head turned by `q`.
fn mouth(p: &Pose, q: Quat, s: f32) -> Vec3 {
    p.get(Joint::Head) + q * Vec3::new(0.0, 0.055, -0.125) * s
}

/// Bend the trunk (forward > 0) and nod, keeping every bone.
fn trunk(p: &mut Pose, base: &Pose, bend: f32, nod: f32) -> Quat {
    use Joint::*;
    let q = |k: f32| Quat::from_rotation_x(-bend * k);
    let mut put = |a: Joint, b: Joint, r: Quat| p.set(b, p.get(a) + r * (base.get(b) - base.get(a)));
    put(Pelvis, SpineLower, q(0.35));
    put(SpineLower, SpineMid, q(0.7));
    put(SpineMid, Chest, q(1.0));
    put(Chest, Neck, q(1.0));
    let head = q(1.0) * Quat::from_rotation_x(-nod);
    put(Neck, Head, q(1.0) * Quat::from_rotation_x(-nod * 0.5));
    put(Head, HeadTop, head);
    for (c, sh, el, wr, ft) in [(ClavicleL, ShoulderL, ElbowL, WristL, FingerTipL), (ClavicleR, ShoulderR, ElbowR, WristR, FingerTipR)] {
        for (a, b) in [(Chest, c), (c, sh), (sh, el), (el, wr), (wr, ft)] {
            put(a, b, q(1.0));
        }
    }
    head
}

/// Palm on `target`, fingers along `dir`; returns the miss.
fn palm_to(p: &mut Pose, d: &BodyDims, right: bool, target: Vec3, dir: Vec3) -> f32 {
    use Joint::*;
    let (sh, el, wr, ft, x) = if right { (ShoulderR, ElbowR, WristR, FingerTipR, 0.6) } else { (ShoulderL, ElbowL, WristL, FingerTipL, -0.6) };
    let dir = dir.normalize_or(Vec3::NEG_Z);
    let (e, w) = two_bone_ik(p.get(sh), target - dir * PALM_AT * d.hand, d.upper_arm, d.forearm, Vec3::new(x, -1.0, 0.25));
    p.set(el, e);
    p.set(wr, w);
    p.set(ft, w + dir * d.hand);
    (w + dir * PALM_AT * d.hand).distance(target)
}

fn palm(p: &Pose, right: bool) -> Vec3 {
    let (w, f) = if right { (Joint::WristR, Joint::FingerTipR) } else { (Joint::WristL, Joint::FingerTipL) };
    p.get(w).lerp(p.get(f), PALM_AT)
}

/// Pelvis-side slant of the whole man over his planted feet, `a` > 0 = to his right.
fn slant(p: &mut Pose, base: &Pose, d: &BodyDims, a: f32) {
    use Joint::*;
    let foot = (base.get(AnkleL) + base.get(AnkleR)) * 0.5;
    let q = Quat::from_rotation_z(-a);
    for j in Joint::ALL {
        if !matches!(j, KneeL | KneeR | AnkleL | AnkleR | HeelL | HeelR | BallL | BallR | ToeTipL | ToeTipR) {
            p.set(j, foot + q * (p.get(j) - foot));
        }
    }
    // The legs keep their feet; the free one crosses in front.
    let cross = Vec3::new(0.24, 0.0, -0.14);
    for (hip, knee, ankle, rest, shift) in [(HipL, KneeL, AnkleL, [HeelL, BallL, ToeTipL], cross), (HipR, KneeR, AnkleR, [HeelR, BallR, ToeTipR], Vec3::ZERO)] {
        let (k, an) = two_bone_ik(p.get(hip), base.get(ankle) + shift, d.thigh, d.shin, Vec3::new(0.0, 0.05, -1.0));
        p.set(knee, k);
        p.set(ankle, an);
        for j in rest {
            p.set(j, an + base.get(j) - base.get(ankle));
        }
    }
}

fn act(base: &Pose, d: &BodyDims, s: f32, i: &Idle) -> (Pose, f32) {
    use std::f32::consts::TAU;
    let mut p = base.clone();
    let t = i.t;
    let up = Vec3::Y;
    let deg = |x: f32| x.to_radians();
    match i.act {
        Act::LightUp => {
            // Chest pocket, lips, then both hands (or the left alone) round the flame with the head down.
            let bow = between(t, 1.9, 2.3) * (1.0 - between(t, 3.6, 3.9));
            let head = trunk(&mut p, base, deg(6.0) * bow, deg(4.0) + deg(26.0) * bow);
            let m = mouth(&p, head, s);
            let pocket = p.get(Joint::Chest) + Vec3::new(-0.07, 0.02, -0.17) * s;
            let cup = |x: f32| m + head * Vec3::new(x, -0.02, -0.08) * s;
            let left = pocket.lerp(cup(-0.035), between(t, 1.2, 1.8));
            let down = 1.0 - between(t, 3.9, 4.4) * 0.85;
            let rest = palm(&p, false);
            let lift = between(t, 0.0, 0.5) * down;
            let mut miss = palm_to(&mut p, d, false, rest.lerp(left, lift), fingers(HANG, Vec3::new(0.35, 0.9, -0.2), lift));
            if i.free {
                let rest = palm(&p, true);
                let on = between(t, 1.7, 2.2) * (1.0 - between(t, 3.6, 4.0));
                miss = miss.max(palm_to(&mut p, d, true, rest.lerp(cup(0.035), on), fingers(HANG, Vec3::new(-0.35, 0.9, -0.2), on)));
            }
            (p, miss)
        }
        Act::Smoke => {
            let on = between(t, 0.0, 0.8) * (1.0 - between(t, 1.0, 1.6));
            let head = trunk(&mut p, base, 0.0, -deg(8.0) * between(t, 1.0, 1.3));
            let m = mouth(&p, head, s) + head * Vec3::new(-0.03, -0.02, -0.055) * s;
            // Between drags the hand waits beside the hip, not on the gun.
            let low = p.get(Joint::ShoulderL) + Vec3::new(-0.10, -0.47, -0.10) * s;
            let miss = palm_to(&mut p, d, false, low.lerp(m, on) + swing(on, -1.0) * s, fingers(HANG, Vec3::new(0.45, 0.85, -0.1), on));
            (p, miss)
        }
        Act::WarmHands => {
            let c = t % 3.5;
            let blow = between(c, 1.4, 1.7) * (1.0 - between(c, 2.3, 2.6));
            let head = trunk(&mut p, base, deg(12.0), deg(10.0) + deg(8.0) * blow);
            let low = p.get(Joint::Chest) + Vec3::new(0.0, -0.13, -0.27) * s;
            let lift = between(t, 0.0, 0.55) * (1.0 - between(t, i.dur - 0.55, i.dur));
            let at = low.lerp(mouth(&p, head, s) + head * Vec3::new(0.0, -0.05, -0.09) * s, blow);
            let rub = 0.03 * s * (c * 2.0 * TAU).sin() * (1.0 - blow);
            let rest = palm(&p, false);
            let mut miss = palm_to(&mut p, d, false, rest.lerp(at + Vec3::new(-0.025 * s, 0.0, rub), lift), fingers(HANG, Vec3::new(0.5, 0.75, -0.45), lift));
            if i.free {
                let rest = palm(&p, true);
                miss = miss.max(palm_to(&mut p, d, true, rest.lerp(at + Vec3::new(0.025 * s, 0.0, -rub), lift), fingers(HANG, Vec3::new(-0.5, 0.75, -0.45), lift)));
            }
            (p, miss)
        }
        Act::Lean => {
            slant(&mut p, base, d, deg(if i.upright { 12.0 } else { 18.0 }));
            (p, 0.0)
        }
        Act::Talk => {
            // One gesture every 2.2 s: the hand comes up above the elbow, opens, falls.
            let c = t % 2.2;
            let g = between(c, 0.2, 0.55) * (1.0 - between(c, 1.1, 1.5));
            trunk(&mut p, base, deg(3.0) * g, deg(5.0) * (t * 2.9).sin());
            let low = palm(&p, false);
            let sweep = Vec3::new(-0.10 * between(c, 0.6, 1.0), 0.0, 0.0);
            let open = p.get(Joint::ShoulderL) + (Vec3::new(-0.02, -0.12, -0.34) + sweep) * s;
            let miss = palm_to(&mut p, d, false, low.lerp(open, g), fingers(HANG, Vec3::new(-0.3, 0.8, -0.5), g));
            (p, miss)
        }
        Act::Listen => {
            // He nods 0.4 s after each gesture.
            let c = (t - 0.4).max(0.0) % 2.2;
            let n = between(c, 0.6, 0.8) * (1.0 - between(c, 0.9, 1.15));
            trunk(&mut p, base, deg(2.0), deg(14.0) * n);
            (p, 0.0)
        }
        Act::Stretch => {
            let u = between(t, 0.0, 1.15) * (1.0 - between(t, 1.7, 2.95));
            trunk(&mut p, base, -deg(15.0) * u, -deg(16.0) * u);
            let hi = |p: &Pose, sh: Joint, x: f32| p.get(sh) + Vec3::new(x, 0.50, 0.04) * s;
            let rest = palm(&p, false);
            let to = rest.lerp(hi(&p, Joint::ShoulderL, 0.02), u) + swing(u, -1.0) * 1.6 * s;
            let mut miss = palm_to(&mut p, d, false, to, fingers(HANG, Vec3::new(0.2, 1.0, 0.1), u));
            if i.free {
                let rest = palm(&p, true);
                let to = rest.lerp(hi(&p, Joint::ShoulderR, -0.02), u) + swing(u, 1.0) * 1.6 * s;
                miss = miss.max(palm_to(&mut p, d, true, to, fingers(HANG, Vec3::new(-0.2, 1.0, 0.1), u)));
            }
            (p, miss)
        }
        Act::HandTo => {
            let on = between(t, 0.0, 0.5) * (1.0 - between(t, i.dur - 0.4, i.dur));
            // Points out of reach bring the shoulders along.
            let far = (i.hand - p.get(Joint::ShoulderL)).length() - (d.upper_arm + d.forearm + PALM_AT * d.hand) * 0.97;
            trunk(&mut p, base, (far.max(0.0) * 1.6).min(0.45) * on, deg(6.0) * on);
            let low = palm(&p, false);
            let dir = (i.hand - p.get(Joint::ShoulderL)).normalize_or(Vec3::NEG_Z);
            let miss = palm_to(&mut p, d, false, low.lerp(i.hand, on), dir + up * 0.3);
            (p, if on >= 1.0 { miss } else { 0.0 })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_body::{relaxed_pose, BoneLengths, BONES};

    fn at(a: Act, t: f32, free: bool) -> (Pose, f32, Pose) {
        let pr = Proportions::default();
        let base = relaxed_pose(&pr);
        let i = Idle { act: a, t, dur: a.total(), free, upright: false, hand: Vec3::new(-0.25, 1.1, -0.45) };
        let (p, m) = pose(&base, &pr, &i);
        (p, m, base)
    }

    #[test]
    fn every_act_keeps_bones_feet_and_touches_its_point() {
        let _ = BoneLengths::measure(&relaxed_pose(&Proportions::default()));
        let mut bad = vec![];
        for a in Act::ALL {
            for free in [true, false] {
                let (mut worst_bone, mut worst_miss, mut step, mut low) = (0.0f32, 0.0f32, 0.0f32, 1.0f32);
                let mut fast = (Joint::Head, 0.0);
                let mut last: Option<Pose> = None;
                for k in 0..=(a.total() * 60.0) as usize {
                    let (p, m, base) = at(a, k as f32 / 60.0, free);
                    for (x, y) in BONES {
                        worst_bone = worst_bone.max((p.get(x).distance(p.get(y)) - base.get(x).distance(base.get(y))).abs());
                    }
                    worst_miss = worst_miss.max(m);
                    for j in Joint::ALL {
                        assert!(p.get(j).is_finite());
                        low = low.min(p.get(j).y - base.get(j).y.min(0.0));
                        if let Some(l) = &last {
                            let v = p.get(j).distance(l.get(j));
                            if v > step {
                                (step, fast) = (v, (j, k as f32 / 60.0));
                            }
                        }
                    }
                    last = Some(p);
                }
                println!("IDLE {a:?} free {free}: bone {:.1} mm, palm miss {:.1} cm, fastest joint {:.1} m/s {fast:?}", worst_bone * 1e3, worst_miss * 100.0, step * 60.0);
                if worst_bone > 0.004 || worst_miss > 0.03 || step * 60.0 > 4.5 || low < -0.02 {
                    bad.push(format!("{a:?} free {free}: bone {worst_bone:.4} palm {worst_miss:.3} speed {:.1} floor {low:.3}", step * 60.0));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    #[test]
    fn starts_and_ends_in_the_pose_it_found() {
        for a in Act::ALL {
            for t in [0.0, a.total()] {
                let (p, _, base) = at(a, t, true);
                assert!(p.joints.iter().zip(&base.joints).all(|(x, y)| x.distance(*y) < 1e-4), "{a:?} {t}");
            }
        }
    }

    #[test]
    fn a_busy_gun_hand_stays_and_only_the_lighter_blinds() {
        for a in [Act::LightUp, Act::Smoke, Act::Talk, Act::HandTo] {
            let (p, _, base) = at(a, a.total() * 0.5, false);
            assert!(p.get(Joint::WristR).distance(base.get(Joint::WristR)) < 0.16, "{a:?} {}", p.get(Joint::WristR).distance(base.get(Joint::WristR)));
        }
        for a in Act::ALL {
            let n = (0..(a.total() * 60.0) as usize).filter(|k| flame(a, *k as f32 / 60.0)).count();
            assert_eq!(n > 0, a == Act::LightUp);
        }
    }
}
