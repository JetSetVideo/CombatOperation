//! What one body touches on the other, read from its hit capsules (so any height or girth works), and how deep they overlap.
use super::build::*;
use co_body::{hitboxes_into, relaxed_pose, BodyDims, BodyFrame, Joint, Pose, Proportions};
use co_core::{BodyPart, Capsule};
use glam::Vec3;

/// Torso, head and legs: what may not push into the other body (arms, hands and feet are meant to touch).
fn solid_part(b: BodyPart) -> bool {
    use BodyPart::*;
    !matches!(b, ShoulderL | ShoulderR | UpperArmL | UpperArmR | ElbowL | ElbowR | LowerArmL | LowerArmR | HandL | HandR | FingersL | FingersR | FootL | FootR | ToesL | ToesR | AnkleL | AnkleR)
}

/// Deepest overlap of the two bodies, m (> 0 = one inside the other), and the two parts. `off` = b's root in a's frame.
pub fn overlap(a: &Pose, pa: &Proportions, b: &Pose, pb: &Proportions, off: Vec3) -> (f32, BodyPart, BodyPart) {
    let (mut ca, mut cb): (Vec<(BodyPart, Capsule)>, Vec<_>) = (Vec::new(), Vec::new());
    hitboxes_into(a, pa, &mut ca);
    hitboxes_into(b, pb, &mut cb);
    let mut worst = (f32::MIN, BodyPart::Chest, BodyPart::Chest);
    for (x, c) in ca.iter().filter(|c| solid_part(c.0)) {
        for (y, e) in cb.iter().filter(|c| solid_part(c.0)) {
            let (p, q) = crate::fit::seg_seg(c.a, c.b, e.a + off, e.b + off);
            let pen = c.radius + e.radius - p.distance(q);
            if pen > worst.0 {
                worst = (pen, *x, *y);
            }
        }
    }
    worst
}

pub(super) fn cap(p: &Pose, props: &Proportions, part: BodyPart) -> Capsule {
    let mut v = Vec::new();
    hitboxes_into(p, props, &mut v);
    v.into_iter().find(|c| c.0 == part).map_or(Capsule::new(Vec3::ZERO, Vec3::ZERO, 0.0), |c| c.1)
}

pub(super) fn mid(c: &Capsule) -> Vec3 {
    (c.a + c.b) * 0.5
}

/// How far ahead of the agent a captive stands: the agent's front depth + the captive's back depth + 4 cm (2 for the coats, the rest for the
/// sway of four walking legs).
pub fn shield_ahead(agent: &Proportions, victim: &Proportions) -> f32 {
    use BodyPart::*;
    let (a, v) = (relaxed_pose(agent), relaxed_pose(victim));
    let front = [Chest, Abdomen, Hips].map(|b| { let c = cap(&a, agent, b); c.radius - mid(&c).z }).into_iter().fold(0.0, f32::max);
    let back = [UpperBack, LowerBack, Buttocks].map(|b| { let c = cap(&v, victim, b); c.radius + mid(&c).z }).into_iter().fold(0.0, f32::max);
    front + back + 0.040
}

/// Hand over the mouth: (palm target, finger direction) in the agent's frame.
pub(super) fn mouth(v: &Pose, pv: &Proportions, off: Vec3) -> (Vec3, Vec3) {
    let c = cap(v, pv, BodyPart::Head);
    let f = BodyFrame::chest(v);
    (off + c.a + f.fwd * (c.radius + 0.01) - f.right * 0.02, f.right * 0.9 + f.up * 0.25 - f.fwd * 0.25)
}

/// Forearm across the upper chest, palm on the coat at the inner end of his right collarbone. Never on the throat.
pub(super) fn collarbone(v: &Pose, pv: &Proportions, off: Vec3) -> (Vec3, Vec3) {
    let f = BodyFrame::chest(v);
    let c = cap(v, pv, BodyPart::Chest);
    let to = v.get(Joint::ClavicleR).lerp(v.get(Joint::ShoulderR), 0.25) - mid(&c);
    let up = to.dot(f.up).min(c.radius * 0.80);
    let out = (c.radius * c.radius - up * up).max(0.0).sqrt() + 0.02;
    (off + mid(&c) + f.up * up + f.right * to.dot(f.right) + f.fwd * out, f.right + f.up * 0.35)
}

/// His own two hands on the arm that holds him; `w` 0..1.
pub(super) fn hands_on_arm(v: &mut Pose, pv: &Proportions, off: Vec3, agent: &Pose, w: f32) {
    let d = BodyDims::from(pv);
    let (e, wr) = (agent.get(Joint::ElbowL) - off, agent.get(Joint::WristL) - off);
    let f = BodyFrame::chest(v);
    for (right, at, side) in [(false, 0.45, -0.8), (true, 0.95, 0.8)] {
        let t = hang(v, right).lerp(e.lerp(wr, at) + f.fwd * 0.05, w);
        palm_to(v, &d, right, t, Vec3::NEG_Y.lerp(f.up - f.fwd * 0.3, w), f.right * side - f.up);
    }
}
