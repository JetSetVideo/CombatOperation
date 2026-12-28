//! The two-man acts: takedown from behind, and the shield.
use super::build::*;
use super::touch::*;
use super::*;
use co_body::{relaxed_pose, BodyDims, BodyFrame, Joint, Pose, Proportions};
use co_core::BodyPart;
use glam::{Quat, Vec3};

/// What the shield is doing: the agent's aim and how hard the captive fights.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hold {
    pub aim_pitch: f32,
    /// 0 = pistol by his ear, 1 = aiming.
    pub ads: f32,
    /// Elbow jerk, -1..1 (last 2 s).
    pub jerk: f32,
    /// 0 = reaching for him, 1 = held.
    pub w: f32,
}

/// Shield: both bodies over their own legs (`agent`, `victim` = this frame's locomotion poses).
pub fn hold(agent: &Pose, pa: &Proportions, victim: &Pose, pv: &Proportions, h: &Hold) -> Frame {
    let (da, dv) = (BodyDims::from(pa), BodyDims::from(pv));
    let w = h.w.clamp(0.0, 1.0);
    let off = Vec3::new(-SHIELD_LEFT, 0.0, -shield_ahead(pa, pv));
    // The captive leans back on the arm, knees soft.
    let mut s = Shape::on(victim);
    s.pelvis.y += (s.pelvis.y.min(Shape::knees(&dv, 30.0)) - s.pelvis.y) * w;
    (s.lean, s.nod, s.turn) = ((-12f32).to_radians() * w, (-10f32).to_radians() * w, h.jerk * 0.35);
    let mut v = victim.clone();
    trunk(&mut v, &relaxed_pose(pv), &s);
    legs_on(&mut v, victim, &dv);
    // The agent stands a little low behind him, chest turned to the left, head to the right of his.
    let mut s = Shape::on(agent);
    s.pelvis.y += (s.pelvis.y.min(Shape::knees(&da, 22.0)) - s.pelvis.y) * w;
    s.pelvis.x += 0.03 * w;
    s.turn = 25f32.to_radians() * w;
    // He leans in over a shorter man.
    s.lean = (da.height - dv.height).clamp(0.0, 0.3) * 0.35 * w;
    let mut p = agent.clone();
    trunk(&mut p, &relaxed_pose(pa), &s);
    legs_on(&mut p, agent, &da);
    let (t, dir) = collarbone(&v, pv, off);
    let miss = palm_to(&mut p, &da, false, palm(agent, false).lerp(t, w), dir, Vec3::new(-0.8, -0.7, 0.1));
    // Pistol beside his right ear, clear of the head.
    let aim = Quat::from_rotation_x(h.aim_pitch) * Vec3::NEG_Z;
    let head = cap(&v, pv, BodyPart::Head);
    let ear = off + head.a + Vec3::X * (head.radius + 0.10);
    let sh = p.get(Joint::ShoulderR);
    let reach = (da.upper_arm + da.forearm) * (0.55 + 0.40 * h.ads.clamp(0.0, 1.0));
    let gun = Vec3::new(ear.x.max(sh.x + 0.02), sh.y + 0.04, sh.z) + aim * reach;
    palm_to(&mut p, &da, true, palm(agent, true).lerp(gun, w), aim, Vec3::new(0.7, -0.9, 0.1));
    hands_on_arm(&mut v, pv, off, &p, w);
    Frame { agent: p, victim: Some(v), victim_off: off, miss: if w >= 1.0 { miss } else { 0.0 }, knife: false }
}

/// Skull speed of a man let down by hand, m/s (ANIM-7: under 1.5).
const LOWER_SPEED: f32 = 1.38;

pub(super) fn kill(t: f32, pa: &Proportions, pv: &Proportions) -> Frame {
    let (da, dv) = (BodyDims::from(pa), BodyDims::from(pv));
    let (ra, rv) = (relaxed_pose(pa), relaxed_pose(pv));
    let off = Vec3::new(0.0, 0.0, -KILL_AHEAD);
    let (pull, low) = (smooth(t, KILL_GRIP, 0.45), lower_ease(t, KILL_LOWER, KILL_S));
    // Victim: stands, is drawn back off his heels, is let down to sit against the agent's knee.
    let v0 = Shape::stand(&dv);
    let mut v1 = v0;
    v1.pelvis = Vec3::new(0.0, Shape::knees(&dv, 50.0), -0.03);
    (v1.lean, v1.nod) = ((-20f32).to_radians(), (-6f32).to_radians());
    let mut v2 = v1;
    v2.pelvis = Vec3::new(0.0, 0.17 * dv.height / 1.8, -0.10);
    (v2.lean, v2.nod) = ((-14f32).to_radians(), 24f32.to_radians());
    for (i, a) in v2.ankle.iter_mut().enumerate() {
        a.x *= 1.5;
        a.z = -0.10 - 0.80 * (dv.thigh + dv.shin) - 0.05 * i as f32;
    }
    let build = |s: &Shape| {
        let mut v = rv.clone();
        trunk(&mut v, &rv, s);
        legs(&mut v, &rv, &dv, s);
        v
    };
    // Let down by hand: his head may not travel faster than `LOWER_SPEED`, so a tall man is let go a little higher (the
    // ragdoll takes the last centimetres).
    let skull = |s: &Shape| build(s).get(Joint::HeadTop);
    let room = LOWER_SPEED * (KILL_S - KILL_LOWER) * 0.88 / skull(&v2).distance(skull(&v1)).max(0.01);
    let v2 = Shape::mix(&v1, &v2, room.min(1.0));
    let mut v = build(&Shape::mix(&Shape::mix(&v0, &v1, pull), &v2, low));
    // Agent: closes in, sinks with him, ends on the right knee behind him.
    let a0 = Shape::stand(&da);
    let tall = (dv.height - da.height).clamp(-0.3, 0.3);
    let mut a1 = a0;
    a1.pelvis = Vec3::new(0.0, Shape::knees(&da, (40.0 - 110.0 * tall).clamp(18.0, 74.0)), 0.07);
    a1.lean = 6f32.to_radians();
    a1.ankle = [Vec3::new(-0.05, da.ankle_y, -0.13), Vec3::new(0.16, da.ankle_y + 0.02, 0.24)];
    a1.heel = [0.0, 0.35];
    let mut a2 = a1;
    a2.pelvis = Vec3::new(0.02, da.shin * 0.92 + 0.10, 0.36);
    a2.lean = 24f32.to_radians();
    a2.ankle = [Vec3::new(-0.33, da.ankle_y, -0.02), Vec3::new(0.14, da.ankle_y + 0.05, 0.36 + da.shin * 0.80)];
    a2.heel = [0.0, 1.1];
    let mut s = Shape::mix(&Shape::mix(&a0, &a1, smooth(t, 0.0, KILL_GRIP)), &a2, low);
    // Chest to back for the grip, giving way again while he is drawn back.
    let close = smooth(t, 0.05, KILL_GRIP) * (1.0 - pull);
    let lean = 0.08 + 0.4 * tall.max(0.0);
    s.pelvis.z += (shield_ahead(pa, pv) - KILL_AHEAD - 0.07 + 0.22 * lean) * close;
    s.lean += lean * close;
    s.turn -= 0.30 * close;
    let mut p = ra.clone();
    trunk(&mut p, &ra, &s);
    legs(&mut p, &ra, &da, &s);
    // Left hand: mouth, then down to the collarbones to carry him.
    let ((m, md), (c, cd)) = (mouth(&v, pv, off), collarbone(&v, pv, off));
    let carry = smooth(t, KILL_LOWER, KILL_LOWER + 0.15);
    let lt = hang(&p, false).lerp(m, smooth(t, 0.02, KILL_GRIP)).lerp(c, carry);
    let ml = palm_to(&mut p, &da, false, lt, md.lerp(cd, carry), Vec3::new(-1.0, -0.35, 0.2));
    // Right hand: drawn back at the hip, one short push that stops at the coat, then away.
    let b = cap(&v, pv, BodyPart::MiddleBack);
    let f = BodyFrame::chest(&v);
    let coat = off + b.b - f.fwd * (b.radius + 0.02) + f.right * 0.02;
    let back = p.get(Joint::ShoulderR) + Vec3::new(0.10, -0.36, 0.10);
    let go = smooth(t, 0.40, KILL_STRIKE) * (1.0 - smooth(t, KILL_LOWER, KILL_LOWER + 0.14));
    let mr = palm_to(&mut p, &da, true, back.lerp(coat, go), Vec3::new(0.0, -0.6, -0.8).lerp(f.fwd + f.up * 0.15, go), Vec3::new(0.9, -0.3, 0.8));
    let ml = if (KILL_GRIP..=KILL_LOWER).contains(&t) { ml } else { 0.0 };
    let mr = if (KILL_STRIKE..=KILL_LOWER).contains(&t) { mr } else { 0.0 };
    hands_on_arm(&mut v, pv, off, &p, smooth(t, 0.22, 0.40) * (1.0 - smooth(t, 0.55, 0.80)));
    Frame { agent: p, victim: Some(v), victim_off: off, miss: ml.max(mr), knife: (0.18..KILL_S - 0.05).contains(&t) }
}
