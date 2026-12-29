//! The one-man jobs: a sleeper, a rope, the bomb. `point` is always in the agent's frame.
use super::build::*;
use super::*;
use co_body::{relaxed_pose, BodyDims, Joint, Pose, Proportions};
use glam::Vec3;

fn one(agent: Pose, miss: f32, knife: bool) -> Frame {
    Frame { agent, victim: None, victim_off: Vec3::ZERO, miss, knife }
}

/// Kneel before `point`, `w` 0..1. The arms are still to be placed.
fn kneel(pa: &Proportions, point: Vec3, w: f32, left_down: bool) -> (Pose, BodyDims) {
    let d = BodyDims::from(pa);
    let rest = relaxed_pose(pa);
    let s0 = Shape::stand(&d);
    let mut s1 = s0;
    let (down, up) = if left_down { (0, 1) } else { (1, 0) };
    let side = |i: usize| if i == 0 { -1.0 } else { 1.0 };
    // Floor work: sit on the heel and come closer.
    let floor = ((0.62 - point.y) / 0.40).clamp(0.0, 1.0);
    s1.pelvis = Vec3::new(0.0, d.shin + 0.10 - 0.16 * floor, 0.10 - 0.06 * floor);
    s1.ankle[down] = Vec3::new(side(down) * 0.12, d.ankle_y + 0.05, 0.12 + d.shin * 0.86);
    s1.heel[down] = 1.1;
    s1.ankle[up] = Vec3::new(side(up) * 0.17, d.ankle_y, -0.30);
    // 35 deg of trunk at 0.75 m; lower work needs more.
    let low = (0.75 - point.y).clamp(-0.4, 0.75);
    s1.lean = (35.0 + low * 55.0).to_radians();
    s1.nod = (40.0 - low.max(0.0) * 60.0).to_radians();
    let s = Shape::mix(&s0, &s1, w);
    let mut p = rest.clone();
    trunk(&mut p, &rest, &s);
    legs(&mut p, &rest, &d, &s);
    (p, d)
}

pub(super) fn sleeper(t: f32, pa: &Proportions, chest: Vec3) -> Frame {
    let w = smooth(t, 0.0, 0.35) * (1.0 - smooth(t, 0.62, SLEEPER_S));
    let (mut p, d) = kneel(pa, chest, w, false);
    let go = smooth(t, 0.30, SLEEPER_STRIKE) * (1.0 - smooth(t, 0.55, 0.70));
    let l = hang(&p, false).lerp(chest + Vec3::new(-0.10, 0.03, 0.0), w);
    let ml = palm_to(&mut p, &d, false, l, Vec3::new(0.0, -0.5, -0.8), Vec3::new(-1.0, 0.2, 0.3));
    let r = hang(&p, true).lerp(chest + Vec3::new(0.08, 0.05, 0.02), go);
    let mr = palm_to(&mut p, &d, true, r, Vec3::new(-0.1, -0.9, -0.3), Vec3::new(1.0, 0.2, 0.3));
    let at = (t - SLEEPER_STRIKE).abs() < 0.02;
    one(p, if at { ml.max(mr) } else { 0.0 }, (0.18..SLEEPER_S - 0.1).contains(&t))
}

/// A man without a gun shoves with both hands (BRAIN's `disarm::Blow`): `back` = palms drawn to his chest, `out` = arms out and the
/// weight behind them, 0..1 each, over the legs of `base`.
pub fn shove(base: &Pose, props: &Proportions, back: f32, out: f32) -> Pose {
    let d = BodyDims::from(props);
    let w = back.max(out).clamp(0.0, 1.0);
    let mut s = Shape::on(base);
    s.pelvis += Vec3::new(0.0, -0.05 * w, 0.03 * (w - out) - 0.10 * out);
    s.lean = (-8f32).to_radians() * (w - out).max(0.0) + 24f32.to_radians() * out;
    s.nod = (-6f32).to_radians() * w - 14f32.to_radians() * out;
    let mut p = base.clone();
    trunk(&mut p, &relaxed_pose(props), &s);
    legs_on(&mut p, base, &d);
    let f = co_body::BodyFrame::chest(&p);
    for (right, side) in [(false, -1.0), (true, 1.0)] {
        let sh = p.get(if right { Joint::ShoulderR } else { Joint::ShoulderL });
        // Drawn: palms before the ribs, elbows behind. Out: arms nearly straight at chest height, fingers up.
        let drawn = sh + f.fwd * 0.16 - Vec3::Y * 0.16 - f.right * side * 0.03;
        let far = sh + (Vec3::NEG_Z * 0.97 - Vec3::Y * 0.12) * (d.upper_arm + d.forearm + d.hand * 0.4) * 0.94 - Vec3::X * side * 0.05;
        let at = palm(base, right).lerp(drawn.lerp(far, out), w);
        palm_to(&mut p, &d, right, at, Vec3::new(0.0, -0.4, -0.9).lerp(Vec3::new(0.0, 0.75, -0.65), w), f.right * side * 0.7 - f.up);
    }
    blend(base, &p, w * 3.0, props)
}

/// Blade line (palm end, tip) in the agent's frame.
pub fn blade(p: &Pose) -> (Vec3, Vec3) {
    let b = palm(p, true);
    (b, b + (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize_or(Vec3::NEG_Z) * BLADE_M)
}

pub(super) fn rope(t: f32, pa: &Proportions, point: Vec3) -> Frame {
    let d = BodyDims::from(pa);
    let rest = relaxed_pose(pa);
    let w = smooth(t, 0.0, 0.20) * (1.0 - smooth(t, 0.68, ROPE_S));
    let s0 = Shape::stand(&d);
    let mut s1 = s0;
    (s1.lean, s1.nod) = (20f32.to_radians(), 12f32.to_radians());
    // Bend the knees for a low rope instead of folding the back.
    let drop = (d.neck_y - 0.022 * d.height - 0.25 - point.y).clamp(0.0, 0.46);
    s1.lean += (drop - 0.25).max(0.0) * 1.6;
    s1.pelvis += Vec3::new(0.0, -0.03 - drop, 0.06 + drop * 0.20);
    s1.ankle[0].z -= 0.16;
    s1.ankle[1].z += 0.16;
    let s = Shape::mix(&s0, &s1, w);
    let mut p = rest.clone();
    trunk(&mut p, &rest, &s);
    legs(&mut p, &rest, &d, &s);
    let l = hang(&p, false).lerp(point + Vec3::Y * 0.10, w);
    let ml = palm_to(&mut p, &d, false, l, Vec3::new(0.75, 0.15, -0.65), Vec3::new(-1.0, -0.6, 0.2));
    // The blade crosses the rope at 45 deg; three strokes of 12 cm along the blade.
    let along = Vec3::new(-0.45, 0.707, -0.545).normalize();
    let phase = ROPE_STROKES.iter().map(|b| smooth(t, b - 0.06, b + 0.06)).sum::<f32>();
    let saw = 1.0 - (phase.rem_euclid(2.0) - 1.0).abs();
    let r = hang(&p, true).lerp(point - along * (BLADE_M * 0.5 + 0.06 * (1.0 - 2.0 * saw)), w);
    let mr = palm_to(&mut p, &d, true, r, Vec3::new(0.0, -0.4, -0.9).lerp(along, w), Vec3::new(1.0, -0.7, 0.2));
    one(p, if (0.20..=ROPE_FREE).contains(&t) { ml.max(mr) } else { 0.0 }, (0.10..0.76).contains(&t))
}

/// Palms on the case at work time `k`: (left, right) offsets from the work point. MIL's beats.
fn case_hands(k: f32) -> (Vec3, Vec3) {
    let v = Vec3::new;
    let mix = |a: (Vec3, Vec3), b: (Vec3, Vec3), u: f32| (a.0.lerp(b.0, u), a.1.lerp(b.1, u));
    // Knife along the edge of the cover; flat hand on the case, listening; stop the clock; take the plug.
    let cover = (v(-0.13, 0.02, 0.03), v(0.13, 0.06 - 0.10 * smooth(k, 0.1, 0.7), 0.03));
    let mut h = mix(cover, (v(-0.03, 0.02, 0.02), v(0.16, -0.06, 0.05)), smooth(k, 0.8, 1.0));
    h = mix(h, (v(-0.12, 0.0, 0.03), v(0.02, 0.03, 0.03)), smooth(k, 1.8, 2.05));
    h = mix(h, (v(-0.12, 0.0, 0.03), v(0.07, -0.05, 0.03)), smooth(k, 2.4, 2.8));
    // The plug comes 9 cm straight out, then nothing moves.
    h.1 += Vec3::Z * 0.09 * smooth(k, 2.95, 3.2);
    h
}

/// `t` = in, work, out in one clock; `done` = work seconds of earlier tries, skipped; `tremor` 0..1 (last seconds of the bomb).
pub(super) fn defuse(t: f32, pa: &Proportions, point: Vec3, done: f32, tremor: f32) -> Frame {
    let out_at = DEFUSE_IN + DEFUSE_WORK - done;
    let w = smooth(t, 0.0, DEFUSE_IN) * (1.0 - smooth(t, out_at, out_at + DEFUSE_OUT));
    let k = done + (t - DEFUSE_IN).clamp(0.0, DEFUSE_WORK - done);
    let (mut p, d) = kneel(pa, point, w, true);
    let (lo, ro) = case_hands(k);
    let shake = |ph: f32| Vec3::new((t * 56.5 + ph).sin(), (t * 56.5 + ph * 1.7).cos(), 0.0) * 0.003 * tremor.clamp(0.0, 1.0);
    let lt = hang(&p, false).lerp(point + lo + shake(0.0), w);
    let ml = palm_to(&mut p, &d, false, lt, Vec3::new(0.35, 0.1, -0.9), Vec3::new(-0.8, -0.8, 0.2));
    let rt = hang(&p, true).lerp(point + ro + shake(2.0), w);
    let mr = palm_to(&mut p, &d, true, rt, Vec3::new(-0.35, 0.1, -0.9), Vec3::new(0.8, -0.8, 0.2));
    let at = (DEFUSE_IN..=out_at).contains(&t);
    one(p, if at { ml.max(mr) } else { 0.0 }, at && k < 0.8)
}
