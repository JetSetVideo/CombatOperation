//! Bodies by forward kinematics: a `Shape` (pelvis, trunk, feet) becomes a `Pose` whose bone lengths always hold.
use crate::locomotion::PALM_AT;
use co_body::{two_bone_ik, BodyDims, Joint, Pose, Proportions};
use glam::{Quat, Vec3};

/// Whole-body shape; angles in radians. Lean > 0 = forward.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shape {
    pub pelvis: Vec3,
    pub lean: f32,
    /// Chest turn, > 0 = to the left.
    pub turn: f32,
    /// Chin down > 0, on top of the lean.
    pub nod: f32,
    pub ankle: [Vec3; 2],
    /// Sole tilt, heel up > 0.
    pub heel: [f32; 2],
}

fn mixf(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

impl Shape {
    pub fn stand(d: &BodyDims) -> Self {
        let x = d.hip_half * 1.05;
        Self { pelvis: Vec3::Y * d.pelvis_y, lean: 0.0, turn: 0.0, nod: 0.0, ankle: [Vec3::new(-x, d.ankle_y, 0.0), Vec3::new(x, d.ankle_y, 0.0)], heel: [0.0; 2] }
    }
    /// The pelvis and ankles of another pose, trunk upright.
    pub fn on(b: &Pose) -> Self {
        Self { pelvis: b.get(Joint::Pelvis), lean: 0.0, turn: 0.0, nod: 0.0, ankle: [b.get(Joint::AnkleL), b.get(Joint::AnkleR)], heel: [0.0; 2] }
    }
    pub fn mix(a: &Shape, b: &Shape, u: f32) -> Shape {
        let m = |x: f32, y: f32| mixf(x, y, u);
        Shape {
            pelvis: a.pelvis.lerp(b.pelvis, u),
            lean: m(a.lean, b.lean),
            turn: m(a.turn, b.turn),
            nod: m(a.nod, b.nod),
            ankle: [a.ankle[0].lerp(b.ankle[0], u), a.ankle[1].lerp(b.ankle[1], u)],
            heel: [m(a.heel[0], b.heel[0]), m(a.heel[1], b.heel[1])],
        }
    }
    /// Pelvis height for this knee flexion with the feet under the hips.
    pub fn knees(d: &BodyDims, flex_deg: f32) -> f32 {
        let c = flex_deg.to_radians().cos();
        d.ankle_y + (d.thigh * d.thigh + d.shin * d.shin + 2.0 * d.thigh * d.shin * c).sqrt() + (d.pelvis_y - d.hip_y)
    }
}

pub(super) fn smooth(t: f32, a: f32, b: f32) -> f32 {
    let u = ((t - a) / (b - a)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// Nearly constant speed, soft for 12 % at both ends (a body let down by hand).
pub(super) fn lower_ease(t: f32, a: f32, b: f32) -> f32 {
    const K: f32 = 0.12;
    let u = ((t - a) / (b - a)).clamp(0.0, 1.0);
    let v = 1.0 / (1.0 - K);
    if u < K {
        v * u * u / (2.0 * K)
    } else if u > 1.0 - K {
        1.0 - v * (1.0 - u) * (1.0 - u) / (2.0 * K)
    } else {
        v * (u - K * 0.5)
    }
}

/// Legs from the hips to the ankles, feet from the rest offsets tilted by `heel`.
pub(super) fn legs(p: &mut Pose, rest: &Pose, d: &BodyDims, s: &Shape) {
    use Joint::*;
    for (i, [hip, knee, ankle, heel, ball, toe]) in [[HipL, KneeL, AnkleL, HeelL, BallL, ToeTipL], [HipR, KneeR, AnkleR, HeelR, BallR, ToeTipR]].into_iter().enumerate() {
        let side = if i == 0 { -0.12 } else { 0.12 };
        let q = Quat::from_rotation_x(-s.heel[i]);
        // A lifted heel turns the foot about its toes: the ankle rises until nothing is under the floor.
        let lowest = [heel, ball, toe].map(|j| (q * (rest.get(j) - rest.get(ankle))).y).into_iter().fold(0.0, f32::min);
        let mut to = s.ankle[i];
        to.y = to.y.max(d.sole_y * 0.8 - lowest);
        let (k, a) = two_bone_ik(p.get(hip), to, d.thigh, d.shin, Vec3::new(side, 0.05, -1.0));
        p.set(knee, k);
        p.set(ankle, a);
        for j in [heel, ball, toe] {
            p.set(j, a + q * (rest.get(j) - rest.get(ankle)));
        }
    }
}

/// Keep the feet of `base` (a walking pose); solve only the knees. A foot out of reach comes along with its ankle.
pub(super) fn legs_on(p: &mut Pose, base: &Pose, d: &BodyDims) {
    use Joint::*;
    for [hip, knee, ankle, heel, ball, toe] in [[HipL, KneeL, AnkleL, HeelL, BallL, ToeTipL], [HipR, KneeR, AnkleR, HeelR, BallR, ToeTipR]] {
        let pole = (base.get(knee) - base.get(hip).lerp(base.get(ankle), 0.5)).normalize_or(Vec3::NEG_Z) + Vec3::NEG_Z * 0.3;
        let (k, a) = two_bone_ik(p.get(hip), base.get(ankle), d.thigh, d.shin, pole);
        p.set(knee, k);
        let shift = a - base.get(ankle);
        for j in [ankle, heel, ball, toe] {
            p.set(j, base.get(j) + shift);
        }
    }
}

/// Spine, head and shoulder girdle on top of `s.pelvis`.
pub(super) fn trunk(p: &mut Pose, rest: &Pose, s: &Shape) {
    use Joint::*;
    let q = |k: f32| Quat::from_rotation_y(s.turn * k) * Quat::from_rotation_x(-s.lean * k);
    p.set(Pelvis, s.pelvis);
    let mut put = |a: Joint, b: Joint, r: Quat| p.set(b, p.get(a) + r * (rest.get(b) - rest.get(a)));
    put(Pelvis, HipL, Quat::IDENTITY);
    put(Pelvis, HipR, Quat::IDENTITY);
    put(Pelvis, SpineLower, q(0.35));
    put(SpineLower, SpineMid, q(0.7));
    put(SpineMid, Chest, q(1.0));
    put(Chest, Neck, q(1.0));
    put(Neck, Head, q(1.0) * Quat::from_rotation_x(-s.nod * 0.5));
    put(Head, HeadTop, q(1.0) * Quat::from_rotation_x(-s.nod));
    for (c, sh) in [(ClavicleL, ShoulderL), (ClavicleR, ShoulderR)] {
        put(Chest, c, q(1.0));
        put(c, sh, q(1.0));
    }
}

pub fn palm(p: &Pose, right: bool) -> Vec3 {
    let (w, f) = if right { (Joint::WristR, Joint::FingerTipR) } else { (Joint::WristL, Joint::FingerTipL) };
    p.get(w).lerp(p.get(f), PALM_AT)
}

/// Put a palm on `target`, fingers along `dir`. Returns the miss, m.
pub(super) fn palm_to(p: &mut Pose, d: &BodyDims, right: bool, target: Vec3, dir: Vec3, pole: Vec3) -> f32 {
    use Joint::*;
    let (sh, el, wr, ft) = if right { (ShoulderR, ElbowR, WristR, FingerTipR) } else { (ShoulderL, ElbowL, WristL, FingerTipL) };
    let dir = dir.normalize_or(Vec3::NEG_Z);
    let (e, w) = two_bone_ik(p.get(sh), target - dir * PALM_AT * d.hand, d.upper_arm, d.forearm, pole);
    p.set(el, e);
    p.set(wr, w);
    p.set(ft, w + dir * d.hand);
    palm(p, right).distance(target)
}

/// Where an idle palm hangs, relative to its shoulder.
pub(super) fn hang(p: &Pose, right: bool) -> Vec3 {
    let (j, x) = if right { (Joint::ShoulderR, 0.09) } else { (Joint::ShoulderL, -0.09) };
    p.get(j) + Vec3::new(x, -0.44, -0.08)
}

/// Joint-wise blend with the bone lengths put back.
pub fn blend(a: &Pose, b: &Pose, u: f32, props: &Proportions) -> Pose {
    if u >= 1.0 {
        return b.clone();
    }
    let mut p = a.clone();
    for (j, t) in p.joints.iter_mut().zip(&b.joints) {
        *j = j.lerp(*t, u.max(0.0));
    }
    co_body::enforce_lengths(&mut p, props);
    p
}
