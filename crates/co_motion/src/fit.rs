//! MOTION4 (wave 3, G2): how a held weapon sits on the body.
//!
//! * [`clear_gun`] (runtime, used by `locomotion::step`): pushes the weapon line out of the
//!   torso / head / thigh capsules (BODY's hit boxes = the body volume contract) perpendicular to
//!   the bore, so a stock never passes through a cheek, a vest or a thigh. Only the stock and the
//!   receiver are modelled here (GEAR's real `GunSpec` is not known to co_motion).
//! * [`gun_fit`] (tests + client telemetry): measures the REAL GEAR model placed in the right palm
//!   exactly like `plugins/gear.rs` does (palm = Wrist + 0.42 hand, bore = FingerTip - Wrist,
//!   `co_body::gear::held_transform`) against the same capsules: deepest penetration and the body
//!   part, support-hand gap to the fore-grip point, butt plate to shoulder-pocket contact.
use co_body::gear::{held_transform, GunSpec, Shape};
use co_body::{Joint, Pose, Proportions};
use co_core::{BodyPart, Capsule};
use glam::{Quat, Vec3};

/// Body parts a held weapon must not enter (arms excluded: the hands hold the gun).
pub const GUN_BODY: [BodyPart; 18] = {
    use BodyPart::*;
    [Head, Neck, Chest, Abdomen, UpperBack, MiddleBack, LowerBack, Hips, Groin, Buttocks, ShoulderL, ShoulderR, UpperLegFrontL, UpperLegFrontR, UpperLegBackL, UpperLegBackR, KneeL, KneeR]
};

/// Contact allowance (m): the butt pressed into the shoulder pocket / the cheek on the comb
/// compress cloth and flesh by up to this much; deeper = a clip.
pub const CONTACT_ALLOW: f32 = 0.015;
/// MOTION5 (H1 cheek weld): the HEAD capsule is a sphere around the skull that also covers the jaw;
/// a cheek pressed onto the comb sits this far inside it (V3: the 1.5 cm rule held the stock ~7 cm
/// under the eye, read as "head above the sight line"). Applies to the Head capsule only.
pub const CHEEK_ALLOW: f32 = 0.05;

/// Contact allowance of a body part (m).
pub fn allow(part: BodyPart) -> f32 {
    if part == BodyPart::Head {
        CHEEK_ALLOW
    } else {
        CONTACT_ALLOW
    }
}

/// Closest points between segments p0-p1 and q0-q1 (returns (point on p, point on q)).
pub fn seg_seg(p0: Vec3, p1: Vec3, q0: Vec3, q1: Vec3) -> (Vec3, Vec3) {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.length_squared();
    let e = d2.length_squared();
    let f = d2.dot(r);
    let (s, t);
    if a <= 1e-9 && e <= 1e-9 {
        return (p0, q0);
    }
    if a <= 1e-9 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= 1e-9 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let den = a * e - b * b;
            let mut s0 = if den > 1e-9 { ((b * f - c * e) / den).clamp(0.0, 1.0) } else { 0.0 };
            let mut t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                t0 = 0.0;
                s0 = (-c / a).clamp(0.0, 1.0);
            } else if t0 > 1.0 {
                t0 = 1.0;
                s0 = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = s0;
            t = t0;
        }
    }
    (p0 + d1 * s, q0 + d2 * t)
}

/// Torso, head and thigh capsules of `pose` (character-local), as (part, capsule) for the parts
/// in [`GUN_BODY`]. The arm joints are not read (they may be unset when this runs).
pub fn body_caps(pose: &Pose, props: &Proportions, out: &mut Vec<(BodyPart, Capsule)>) {
    let mut all = Vec::with_capacity(BodyPart::COUNT);
    co_body::hitbox::hitboxes_into(pose, props, &mut all);
    out.clear();
    out.extend(all.into_iter().filter(|(p, _)| GUN_BODY.contains(p)));
}

/// Simplified held-weapon volume for the runtime clearance: (segment start, end, radius) along
/// the bore frame (`d` bore, `gu` up). Stock + receiver from the butt to just past the grip.
fn gun_segments(butt: Vec3, d: Vec3, gu: Vec3, len: f32, gfb: f32) -> [(Vec3, Vec3, f32); 3] {
    let stock_end = (gfb + 0.10).min(len);
    [
        // comb / upper stock + receiver top (the part that meets the cheek)
        (butt - gu * 0.005, butt + d * stock_end - gu * 0.005, 0.024),
        // lower stock / toe (meets the shoulder pocket and the vest)
        (butt - gu * 0.05, butt + d * gfb.max(0.05) - gu * 0.04, 0.026),
        // fore-end / barrel (the low-ready muzzle meets the thigh when crouched)
        (butt + d * stock_end, butt + d * len, 0.02),
    ]
}

/// Push (m, perpendicular to the bore) that takes the simplified weapon out of the capsules,
/// allowing [`CONTACT_ALLOW`] of contact. `butt` = bore point at the butt plate.
pub fn clear_gun(butt: Vec3, d: Vec3, gu: Vec3, len: f32, gfb: f32, caps: &[(BodyPart, Capsule)]) -> Vec3 {
    let mut push = Vec3::ZERO;
    for _ in 0..4 {
        let mut worst = (0.0f32, Vec3::ZERO);
        for (a, b, r) in gun_segments(butt + push, d, gu, len, gfb) {
            for (bp, c) in caps {
                let (pg, pc) = seg_seg(a, b, c.a, c.b);
                let v = pg - pc;
                let dist = v.length();
                let pen = c.radius + r - allow(*bp) - dist;
                if pen > worst.0 {
                    // A translation keeps the bore direction (the aim); push along the contact normal.
                    worst = (pen, v.normalize_or(gu));
                }
            }
        }
        if worst.0 <= 1e-4 {
            break;
        }
        push += worst.1 * (worst.0 + 0.002);
    }
    push
}

/// Weapon-local sample points of a GEAR model for the runtime clearance: the same dense set the
/// closure test measures ([`gun_points`]; local frame: -Z = bore, +Y = up).
pub fn spec_points(spec: &GunSpec) -> Vec<Vec3> {
    let mut v = Vec::with_capacity(spec.parts.len() * 30);
    gun_points_step(spec, (Vec3::ZERO, Quat::IDENTITY), 0.07, |q, _| v.push(q));
    v
}

/// [`clear_gun`] on the REAL model points (`pts` from [`spec_points`], placed with the butt origin
/// at `origin`, bore `d`, up `gu`): push perpendicular to the bore, [`CONTACT_ALLOW`] of contact.
/// Largest distance of a model point from the bore axis (m): the cheap capsule prefilter radius.
pub fn points_bound(pts: &[Vec3]) -> f32 {
    pts.iter().map(|q| (q.x * q.x + q.y * q.y).sqrt()).fold(0.0, f32::max)
}

/// `warm` = last frame's push (warm start: the pose moves little between frames, so the solver
/// usually needs one or two passes); it is relaxed toward zero so the gun settles back into contact.
pub fn clear_points(pts: &[Vec3], origin: Vec3, d: Vec3, gu: Vec3, len: f32, caps: &[(BodyPart, Capsule)], warm: Vec3) -> Vec3 {
    let gr = d.cross(gu);
    let mut push = warm * 0.85;
    let bound = points_bound(pts) + 0.03;
    // Capsules that can touch the gun at all (bore segment within radius + the model's bound).
    let mut near: [usize; 24] = [0; 24];
    let mut nn = 0;
    for (i, (_, c)) in caps.iter().enumerate() {
        let (pg, pc) = seg_seg(origin + push, origin + push + d * len, c.a, c.b);
        if (pg - pc).length() < c.radius + bound + 0.08 && nn < near.len() {
            near[nn] = i;
            nn += 1;
        }
    }
    if nn == 0 {
        return Vec3::ZERO;
    }
    // Relaxation: every iteration each touching capsule pushes along its own deepest contact normal
    // (summed, 0.9 x): converges where a single "worst contact" push oscillates (cheek vs shoulder).
    let mut deep = [(0.0f32, Vec3::ZERO); 24];
    for _ in 0..16 {
        let o = origin + push;
        for x in deep[..nn].iter_mut() {
            *x = (0.0, Vec3::ZERO);
        }
        for q in pts {
            let w = o + gr * q.x + gu * q.y - d * q.z;
            for (k, &i) in near[..nn].iter().enumerate() {
                let c = &caps[i].1;
                let v = w - c.closest_on_segment(w);
                let pen = c.radius - allow(caps[i].0) - v.length();
                if pen > deep[k].0 {
                    deep[k] = (pen, v.normalize_or(gu));
                }
            }
        }
        let mut step = Vec3::ZERO;
        let mut worst = 0.0f32;
        for (pen, n) in deep[..nn].iter() {
            if *pen > 0.0 {
                step += *n * (*pen + 0.003);
                worst = worst.max(*pen);
            }
        }
        if worst <= 5e-4 {
            break;
        }
        push += step * 0.9;
    }
    push
}

/// Placement of GEAR's model in the right palm of `pose` (character-local), GEAR's rule.
pub fn held_place(pose: &Pose, spec: &GunSpec) -> (Vec3, Quat) {
    let w = pose.get(Joint::WristR);
    let t = pose.get(Joint::FingerTipR);
    let palm = w + (t - w) * crate::locomotion::PALM_AT;
    let dir = (t - w).normalize_or(Vec3::NEG_Z);
    held_transform(spec, palm, dir, Vec3::Y, 0.0)
}

/// Dense sample points of a placed gun model (box/cylinder/ball parts: a 3 x 3 grid over the
/// cross-section at up to 9 stations along the part).
pub fn gun_points(spec: &GunSpec, place: (Vec3, Quat), f: impl FnMut(Vec3, co_body::gear::PartTag)) {
    gun_points_step(spec, place, 0.04, f)
}

/// [`gun_points`] with stations every `step` m along each part (max 9 stations).
pub fn gun_points_step(spec: &GunSpec, place: (Vec3, Quat), step: f32, mut f: impl FnMut(Vec3, co_body::gear::PartTag)) {
    for p in &spec.parts {
        let h = p.size * 0.5;
        let n = ((p.size.z / step).ceil() as usize).clamp(1, 8);
        let round = matches!(p.shape, Shape::Cyl | Shape::Ball);
        for iz in 0..=n {
            let z = -h.z + p.size.z * iz as f32 / n as f32;
            for ix in [-1.0f32, 0.0, 1.0] {
                for iy in [-1.0f32, 0.0, 1.0] {
                    let (mut x, mut y) = (ix * h.x, iy * h.y);
                    if round && ix != 0.0 && iy != 0.0 {
                        x *= 0.707;
                        y *= 0.707;
                    }
                    f(place.0 + place.1 * (p.center + p.rot * Vec3::new(x, y, z)), p.tag);
                }
            }
        }
    }
}

/// How the real weapon model sits on the body (all metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunFit {
    /// Deepest penetration of any model point into a [`GUN_BODY`] capsule (> 0 = inside).
    pub pen: f32,
    pub pen_part: BodyPart,
    /// Deepest point beyond its part's allowance ([`allow`]: cheek 5 cm, elsewhere 1.5 cm), >= 0:
    /// a clip (stock through cheek / vest / thigh).
    pub clip: f32,
    /// Left palm to the model's support point (fore-grip for long guns, grip for handguns).
    pub fore_gap: f32,
    /// Butt plate centre to the nearest surface of the Chest / ShoulderR capsules (< 0 = pressed in).
    pub butt_contact: f32,
    /// Left palm to the handguard line (fore-grip height, from the rear to the front of the model's
    /// handguard / fore-end; handguns: the grip point): "support hand ON the handguard".
    pub hg_gap: f32,
}

/// Rear and front of the support-hand zone along the bore (distances from the butt, m).
pub fn handguard_span(spec: &GunSpec) -> (f32, f32) {
    if spec.family.is_handgun() {
        return (spec.foregrip_from_butt, spec.foregrip_from_butt);
    }
    let mut span: Option<(f32, f32)> = None;
    for p in spec.parts.iter().filter(|p| p.tag == co_body::gear::PartTag::Handguard) {
        let (a, b) = (-p.center.z - p.size.z * 0.5, -p.center.z + p.size.z * 0.5);
        span = Some(span.map_or((a, b), |(x, y)| (x.min(a), y.max(b))));
    }
    let f = spec.foregrip_from_butt;
    let (a, b) = span.unwrap_or((f - 0.06, f + 0.06));
    (a.min(f), b.max(f))
}

pub fn gun_fit(pose: &Pose, props: &Proportions, spec: &GunSpec) -> GunFit {
    gun_fit_pts(pose, props, spec, &spec_points(spec))
}

/// [`gun_fit`] with the model's points precomputed ([`spec_points`], e.g. `MotionState::gun_pts`).
pub fn gun_fit_pts(pose: &Pose, props: &Proportions, spec: &GunSpec, pts: &[Vec3]) -> GunFit {
    let mut caps = Vec::new();
    body_caps(pose, props, &mut caps);
    let place = held_place(pose, spec);
    let mut pen = (f32::MIN, BodyPart::Chest);
    // Deepest penetration beyond the part's own contact allowance (cheek vs vest).
    let mut clip = 0.0f32;
    let (d, bound) = (place.1 * Vec3::NEG_Z, points_bound(pts) + 0.03);
    for (bp, c) in &caps {
        let (pg, pc) = seg_seg(place.0, place.0 + d * spec.length, c.a, c.b);
        let gap = (pg - pc).length() - c.radius - bound;
        if gap > 0.0 {
            // Can't touch: its clearance is at least `gap` (keeps `pen` meaningful when far).
            if -gap > pen.0 {
                pen = (-gap, *bp);
            }
            continue;
        }
        for q in pts {
            let w = place.0 + place.1 * *q;
            let v = c.radius - (w - c.closest_on_segment(w)).length();
            if v > pen.0 {
                pen = (v, *bp);
            }
            clip = clip.max(v - allow(*bp));
        }
    }
    let wl = pose.get(Joint::WristL);
    let palm_l = wl + (pose.get(Joint::FingerTipL) - wl) * crate::locomotion::PALM_AT;
    let fore = place.0 + place.1 * spec.foregrip_point();
    let plate = place.0 + place.1 * Vec3::new(0.0, -0.03, 0.0);
    let mut contact = f32::MAX;
    for (bp, c) in &caps {
        if matches!(bp, BodyPart::Chest | BodyPart::ShoulderR) {
            contact = contact.min((plate - c.closest_on_segment(plate)).length() - c.radius);
        }
    }
    let (h0, h1) = handguard_span(spec);
    let fy = spec.foregrip_point().y;
    let (ha, hb) = (place.0 + place.1 * Vec3::new(0.0, fy, -h0), place.0 + place.1 * Vec3::new(0.0, fy, -h1));
    let hg = co_core::Capsule::new(ha, hb, 0.0);
    let hg_gap = (palm_l - hg.closest_on_segment(palm_l)).length();
    GunFit { pen: pen.0, pen_part: pen.1, clip, fore_gap: (palm_l - fore).length(), butt_contact: contact, hg_gap }
}
