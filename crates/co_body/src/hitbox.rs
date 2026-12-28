//! The 39 hit boxes of `co_core::BodyPart`, placed from a `Pose` and sized by
//! `Proportions` (build/muscle drive the radii). Works in ANY space: the body
//! frame is rebuilt from the joints, so a world-space ragdoll pose gives
//! world-space capsules directly.
use crate::{Joint, Pose, Proportions};
use co_core::{BodyPart, Capsule, Ray};
use glam::{Mat4, Vec3};

/// Orthonormal frame of the torso/pelvis rebuilt from the joints.
#[derive(Clone, Copy, Debug)]
pub struct BodyFrame {
    pub right: Vec3,
    pub up: Vec3,
    /// Facing direction (-Z in the rest pose).
    pub fwd: Vec3,
}

impl BodyFrame {
    pub fn from_axes(right_hint: Vec3, up_hint: Vec3) -> Self {
        let up = up_hint.normalize_or(Vec3::Y);
        let mut right = right_hint - up * right_hint.dot(up);
        if right.length_squared() < 1e-8 {
            right = up.any_orthonormal_vector();
        }
        let right = right.normalize();
        let fwd = up.cross(right);
        Self { right, up, fwd }
    }
    /// Chest frame: shoulders give "right", pelvis->neck gives "up".
    pub fn chest(p: &Pose) -> Self {
        Self::from_axes(p.get(Joint::ShoulderR) - p.get(Joint::ShoulderL), p.get(Joint::Neck) - p.get(Joint::SpineMid))
    }
    /// Pelvis frame: hips give "right", pelvis->lower spine gives "up".
    pub fn pelvis(p: &Pose) -> Self {
        Self::from_axes(p.get(Joint::HipR) - p.get(Joint::HipL), p.get(Joint::SpineMid) - p.get(Joint::Pelvis))
    }
}

/// Radii multipliers derived from the silhouette.
#[derive(Clone, Copy, Debug)]
pub struct Girth {
    /// Uniform scale (height / 1.8).
    pub s: f32,
    /// Torso girth (build).
    pub torso: f32,
    /// Limb girth (build + muscle).
    pub limb: f32,
}

impl Girth {
    pub fn from(p: &Proportions) -> Self {
        let b = p.build.clamp(0.0, 1.0);
        let m = p.muscle.clamp(0.0, 1.0);
        Self { s: p.height.max(0.3) / 1.8, torso: 0.85 + 0.35 * b, limb: (0.85 + 0.3 * b) * (0.92 + 0.16 * m) }
    }
}

/// Side-perpendicular "front" direction for a limb segment a->b, using the
/// body's facing as a hint (works for bent and ragdolled limbs).
fn seg_front(a: Vec3, b: Vec3, hint: Vec3) -> Vec3 {
    let d = (b - a).normalize_or(Vec3::NEG_Y);
    let f = hint - d * hint.dot(d);
    if f.length_squared() < 1e-8 {
        // Segment points along the hint (e.g. a horizontal kick): use any perpendicular.
        d.any_orthonormal_vector()
    } else {
        f.normalize()
    }
}

/// Character-local (or any-space) hit boxes for all 39 parts, in
/// `BodyPart::ALL` order. Allocation-free variant: clears and fills `out`.
pub fn hitboxes_into(pose: &Pose, p: &Proportions, out: &mut Vec<(BodyPart, Capsule)>) {
    use BodyPart as B;
    use Joint as J;
    out.clear();
    let g = Girth::from(p);
    let s = g.s;
    let hs = p.head_scale.clamp(0.6, 1.8);
    let cf = BodyFrame::chest(pose);
    let pf = BodyFrame::pelvis(pose);
    let j = |x: J| pose.get(x);
    let cap = |a: Vec3, b: Vec3, r: f32| Capsule::new(a, b, r);

    // --- head & neck -------------------------------------------------------
    let head = j(J::Head);
    let top = j(J::HeadTop);
    let hup = (top - head).normalize_or(cf.up);
    let hlen = (top - head).length();
    let rh = 0.086 * s * hs;
    let hf = cf.fwd * 0.012 * s;
    let head_a = head + hup * rh.min(hlen * 0.5) + hf;
    let head_b = top - hup * rh.min(hlen * 0.5) + hf;
    let neck_r = 0.052 * s * g.torso;

    // --- torso: front (chest/abdomen) vs back (upper/middle/lower) ---------
    let pel = j(J::Pelvis);
    let neck = j(J::Neck);
    let at = |t: f32| pel + (neck - pel) * t;
    let tw = 0.055 * s * g.torso; // half distance between capsule end centres
    let chest_c = at(0.62);
    let abd_c = at(0.30);
    let chest = cap(chest_c + cf.fwd * 0.035 * s - cf.right * tw, chest_c + cf.fwd * 0.035 * s + cf.right * tw, 0.118 * s * g.torso);
    // Heart: inside the chest capsule, on the character's LEFT (-right), slightly forward.
    let heart_c = chest_c + cf.fwd * 0.045 * s - cf.right * 0.035 * s - cf.up * 0.01 * s;
    let heart = cap(heart_c, heart_c, 0.042 * s);
    let abdomen = cap(abd_c + pf.fwd * 0.03 * s - pf.right * tw * 0.9, abd_c + pf.fwd * 0.03 * s + pf.right * tw * 0.9, 0.105 * s * g.torso);
    let back = |t: f32, r: f32, f: &BodyFrame| {
        let c = at(t) - f.fwd * 0.055 * s;
        cap(c - f.right * tw, c + f.right * tw, r * s * g.torso)
    };
    let upper_back = back(0.64, 0.112, &cf);
    let middle_back = back(0.39, 0.098, &cf);
    let lower_back = back(0.16, 0.096, &pf);

    // --- pelvis ------------------------------------------------------------
    let hips_c = pel - pf.up * 0.04 * s;
    let hips = cap(hips_c - pf.right * 0.075 * s * g.torso, hips_c + pf.right * 0.075 * s * g.torso, 0.095 * s * g.torso);
    let groin_c = pel - pf.up * 0.105 * s + pf.fwd * 0.045 * s;
    let groin = cap(groin_c + pf.up * 0.02 * s, groin_c - pf.up * 0.02 * s, 0.05 * s);
    let butt_c = pel - pf.up * 0.075 * s - pf.fwd * 0.075 * s;
    let buttocks = cap(butt_c - pf.right * 0.06 * s * g.torso, butt_c + pf.right * 0.06 * s * g.torso, 0.082 * s * g.torso);

    out.push((B::Head, cap(head_a, head_b, rh)));
    out.push((B::Neck, cap(neck, head + hup * 0.01 * s, neck_r)));
    out.push((B::Chest, chest));
    out.push((B::Heart, heart));
    out.push((B::Abdomen, abdomen));
    out.push((B::UpperBack, upper_back));
    out.push((B::MiddleBack, middle_back));
    out.push((B::LowerBack, lower_back));
    out.push((B::Hips, hips));
    out.push((B::Groin, groin));
    out.push((B::Buttocks, buttocks));

    // --- arms (L then R per pair, matching BodyPart::ALL order) ------------
    let arm = |right: bool| {
        let (cl, sh, el, wr, ft) = if right {
            (J::ClavicleR, J::ShoulderR, J::ElbowR, J::WristR, J::FingerTipR)
        } else {
            (J::ClavicleL, J::ShoulderL, J::ElbowL, J::WristL, J::FingerTipL)
        };
        let (c, sp, e, w, f) = (j(cl), j(sh), j(el), j(wr), j(ft));
        let ua = e - sp;
        let hand_dir = (f - w).normalize_or((w - e).normalize_or(Vec3::NEG_Y));
        let hand_len = (f - w).length();
        let palm_end = w + hand_dir * hand_len * 0.45;
        [
            cap(c + (sp - c) * 0.35, sp, 0.062 * s * g.limb),
            cap(sp + ua * 0.18, e - ua * 0.12, 0.05 * s * g.limb),
            cap(e, e, 0.047 * s * g.limb),
            cap(e + (w - e) * 0.12, w, 0.04 * s * g.limb),
            cap(w + hand_dir * 0.01 * s, palm_end, 0.034 * s),
            cap(palm_end + hand_dir * 0.012 * s, f - hand_dir * 0.016 * s, 0.02 * s),
        ]
    };
    let (al, ar) = (arm(false), arm(true));
    let arm_parts = [
        (B::ShoulderL, B::ShoulderR),
        (B::UpperArmL, B::UpperArmR),
        (B::ElbowL, B::ElbowR),
        (B::LowerArmL, B::LowerArmR),
        (B::HandL, B::HandR),
        (B::FingersL, B::FingersR),
    ];
    for (i, (l, r)) in arm_parts.iter().enumerate() {
        out.push((*l, al[i]));
        out.push((*r, ar[i]));
    }

    // --- legs: thigh/shin split front vs back ------------------------------
    let leg = |right: bool| {
        let (hp, kn, an, he, ba, to) = if right {
            (J::HipR, J::KneeR, J::AnkleR, J::HeelR, J::BallR, J::ToeTipR)
        } else {
            (J::HipL, J::KneeL, J::AnkleL, J::HeelL, J::BallL, J::ToeTipL)
        };
        let (h, k, a, he, ba, to) = (j(hp), j(kn), j(an), j(he), j(ba), j(to));
        let tf = seg_front(h, k, pf.fwd);
        let sf = seg_front(k, a, pf.fwd);
        let th = k - h;
        let sh = a - k;
        let rt = 0.062 * s * g.limb;
        [
            cap(h + th * 0.06 + tf * 0.032 * s, k - th * 0.14 + tf * 0.022 * s, rt),
            cap(h + th * 0.12 - tf * 0.035 * s, k - th * 0.16 - tf * 0.03 * s, rt * 0.98),
            cap(k, k, 0.054 * s * g.limb),
            cap(k + sh * 0.14 + sf * 0.022 * s, a - sh * 0.12 + sf * 0.012 * s, 0.038 * s * g.limb),
            cap(k + sh * 0.14 - sf * 0.03 * s, a - sh * 0.30 - sf * 0.014 * s, 0.05 * s * g.limb),
            cap(a, a, 0.038 * s * g.limb),
            cap(he, ba, 0.042 * s),
            cap(ba + (to - ba) * 0.15, to - (to - ba).normalize_or(Vec3::NEG_Z) * 0.025 * s, 0.032 * s),
        ]
    };
    let (ll, lr) = (leg(false), leg(true));
    let leg_parts = [
        (B::UpperLegFrontL, B::UpperLegFrontR),
        (B::UpperLegBackL, B::UpperLegBackR),
        (B::KneeL, B::KneeR),
        (B::LowerLegFrontL, B::LowerLegFrontR),
        (B::LowerLegBackL, B::LowerLegBackR),
        (B::AnkleL, B::AnkleR),
        (B::FootL, B::FootR),
        (B::ToesL, B::ToesR),
    ];
    for (i, (l, r)) in leg_parts.iter().enumerate() {
        out.push((*l, ll[i]));
        out.push((*r, lr[i]));
    }
    if let Some((i, k)) = crate::bodies::index_of(p) {
        // A soldier: everything but the hands comes from the ring table he is drawn from (wave 6, A2).
        crate::soldier_boxes::fill(i, k, pose, p, out);
    }
    debug_assert_eq!(out.len(), BodyPart::COUNT);
    // Pushed in BodyPart::ALL order (index == part.index()); no sort => no allocation.
    debug_assert!(out.iter().enumerate().all(|(i, (bp, _))| bp.index() == i));
}

/// Character-local hit boxes for all 39 parts (index == `BodyPart::index`).
pub fn hitboxes(pose: &Pose, p: &Proportions) -> Vec<(BodyPart, Capsule)> {
    let mut v = Vec::with_capacity(BodyPart::COUNT);
    hitboxes_into(pose, p, &mut v);
    v
}

/// Ragdoll variant: the pose joints are already world-space particles, so the
/// capsules come out in world space (the body frame is rebuilt from joints).
pub fn hitboxes_ragdoll(world_pose: &Pose, p: &Proportions) -> Vec<(BodyPart, Capsule)> {
    hitboxes(world_pose, p)
}

/// Transform capsules in place; radii scale with the matrix's largest axis scale.
pub fn to_world(parts: &mut [(BodyPart, Capsule)], m: Mat4) {
    let k = m.x_axis.truncate().length().max(m.y_axis.truncate().length()).max(m.z_axis.truncate().length());
    for (_, c) in parts.iter_mut() {
        c.a = m.transform_point3(c.a);
        c.b = m.transform_point3(c.b);
        c.radius *= k;
    }
}

/// First part hit by `ray` (smallest entry distance), optionally filtered.
pub fn first_hit(parts: &[(BodyPart, Capsule)], ray: &Ray, max_t: f32, filter: impl Fn(BodyPart) -> bool) -> Option<(BodyPart, f32)> {
    let mut best: Option<(BodyPart, f32)> = None;
    for (bp, c) in parts {
        if !filter(*bp) {
            continue;
        }
        if let Some(h) = c.ray(ray, max_t) {
            let t = h.t_enter.max(0.0);
            if best.map_or(true, |(_, bt)| t < bt) {
                best = Some((*bp, t));
            }
        }
    }
    best
}

/// Every part a ray passes through, sorted by entry distance (penetrating
/// rounds: a chest hit continues into the Heart behind it).
pub fn all_hits(parts: &[(BodyPart, Capsule)], ray: &Ray, max_t: f32) -> Vec<(BodyPart, f32, f32)> {
    let mut v: Vec<(BodyPart, f32, f32)> =
        parts.iter().filter_map(|(bp, c)| c.ray(ray, max_t).map(|h| (*bp, h.t_enter.max(0.0), h.t_exit))).collect();
    v.sort_by(|a, b| a.1.total_cmp(&b.1));
    v
}

/// Mirror partner of a body part (L <-> R).
pub fn mirror_part(bp: BodyPart) -> BodyPart {
    let name = format!("{bp:?}");
    let target = if bp == BodyPart::Heart {
        return bp;
    } else if let Some(stem) = name.strip_suffix('L') {
        format!("{stem}R")
    } else if let Some(stem) = name.strip_suffix('R') {
        format!("{stem}L")
    } else {
        return bp;
    };
    BodyPart::ALL.iter().copied().find(|p| format!("{p:?}") == target).unwrap_or(bp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skeleton::{relaxed_pose, rest_pose};
    use co_core::BodyRegion;

    fn finite(c: &Capsule) -> bool {
        c.a.is_finite() && c.b.is_finite() && c.radius.is_finite() && c.radius > 0.0
    }

    #[test]
    fn all_39_present_finite_in_order() {
        for p in [Proportions::default(), Proportions { height: 1.55, build: 0.0, muscle: 0.0, ..Default::default() }, Proportions { height: 2.05, build: 1.0, muscle: 1.0, shoulder_width: 1.0, ..Default::default() }] {
            for pose in [rest_pose(&p), relaxed_pose(&p)] {
                let hb = hitboxes(&pose, &p);
                assert_eq!(hb.len(), BodyPart::COUNT);
                for (i, (bp, c)) in hb.iter().enumerate() {
                    assert_eq!(bp.index(), i);
                    assert!(finite(c), "{bp:?} {c:?}");
                    assert!(c.radius < 0.2 * p.height, "{bp:?} radius {}", c.radius);
                }
            }
        }
    }

    #[test]
    fn left_right_symmetric() {
        let p = Proportions::default();
        let hb = hitboxes(&relaxed_pose(&p), &p);
        let mirror_c = |c: &Capsule| Capsule::new(c.a * Vec3::new(-1., 1., 1.), c.b * Vec3::new(-1., 1., 1.), c.radius);
        let mut checked = 0;
        for (bp, c) in &hb {
            let m = mirror_part(*bp);
            if m == *bp {
                continue;
            }
            let other = hb[m.index()].1;
            let mc = mirror_c(c);
            // Endpoints may be swapped for capsules spanning both sides.
            let same = (mc.a - other.a).length() < 1e-4 && (mc.b - other.b).length() < 1e-4;
            assert!(same && (mc.radius - other.radius).abs() < 1e-6, "{bp:?} vs {m:?}: {mc:?} / {other:?}");
            checked += 1;
        }
        assert_eq!(checked, 28);
        // Centre parts spanning both sides are symmetric about x = 0.
        for bp in [BodyPart::Chest, BodyPart::UpperBack, BodyPart::Hips, BodyPart::Buttocks, BodyPart::Head] {
            let c = hb[bp.index()].1;
            assert!((c.a.x + c.b.x).abs() < 1e-4, "{bp:?}");
        }
        // Heart is on the character's left (-X).
        assert!(hb[BodyPart::Heart.index()].1.a.x < -0.01);
    }

    #[test]
    fn heart_inside_chest() {
        let p = Proportions::default();
        let hb = hitboxes(&rest_pose(&p), &p);
        let heart = hb[BodyPart::Heart.index()].1;
        let chest = hb[BodyPart::Chest.index()].1;
        // Whole heart sphere within the chest capsule.
        let d = (heart.a - chest.closest_on_segment(heart.a)).length();
        assert!(d + heart.radius <= chest.radius, "d {d} r {} R {}", heart.radius, chest.radius);
    }

    fn chest_y(p: &Proportions) -> f32 {
        let pose = rest_pose(p);
        let pel = pose.get(Joint::Pelvis);
        (pel + (pose.get(Joint::Neck) - pel) * 0.62).y
    }

    #[test]
    fn front_ray_chest_back_ray_upper_back() {
        let p = Proportions::default();
        let y = chest_y(&p);
        // Rest pose (rifle-ready): the arms legitimately cover the sternum, so ignore arms.
        let hb = hitboxes(&rest_pose(&p), &p);
        let no_arms = |bp: BodyPart| bp.region() != BodyRegion::Arm;
        let front = Ray::new(Vec3::new(-0.03, y, -5.0), Vec3::Z);
        let (bp, _) = first_hit(&hb, &front, 20.0, no_arms).unwrap();
        assert!(matches!(bp, BodyPart::Chest | BodyPart::Heart), "front hit {bp:?}");
        let back = Ray::new(Vec3::new(-0.03, y, 5.0), -Vec3::Z);
        assert_eq!(first_hit(&hb, &back, 20.0, no_arms).unwrap().0, BodyPart::UpperBack);
        // Relaxed pose: nothing filtered at all.
        let hb2 = hitboxes(&relaxed_pose(&p), &p);
        for x in [-0.08, 0.0, 0.08] {
            let f = first_hit(&hb2, &Ray::new(Vec3::new(x, y, -5.0), Vec3::Z), 20.0, |_| true).unwrap().0;
            assert!(matches!(f, BodyPart::Chest | BodyPart::Heart), "x {x}: {f:?}");
            let b = first_hit(&hb2, &Ray::new(Vec3::new(x, y, 5.0), -Vec3::Z), 20.0, |_| true).unwrap().0;
            assert_eq!(b, BodyPart::UpperBack, "x {x}");
        }
        // A penetrating ray through the left chest passes the Heart.
        let hits = all_hits(&hb2, &Ray::new(Vec3::new(-0.035, y - 0.01, -5.0), Vec3::Z), 20.0);
        assert_eq!(hits[0].0, BodyPart::Chest);
        assert!(hits.iter().any(|h| h.0 == BodyPart::Heart));
    }

    #[test]
    fn head_ray_and_low_rays() {
        let p = Proportions::default();
        let hb = hitboxes(&rest_pose(&p), &p);
        let r = Ray::new(Vec3::new(0.0, p.height - 0.1, -5.0), Vec3::Z);
        assert_eq!(first_hit(&hb, &r, 20.0, |_| true).unwrap().0, BodyPart::Head);
        let r = Ray::new(Vec3::new(0.0, p.height - 0.1, 5.0), -Vec3::Z);
        assert_eq!(first_hit(&hb, &r, 20.0, |_| true).unwrap().0, BodyPart::Head);
        // Mid-thigh of the left leg: front part from the front, back part from behind.
        let pose = rest_pose(&p);
        let th = (pose.get(Joint::HipL) + pose.get(Joint::KneeL)) * 0.5;
        let f = first_hit(&hb, &Ray::new(Vec3::new(th.x, th.y, -5.0), Vec3::Z), 20.0, |_| true).unwrap().0;
        assert_eq!(f, BodyPart::UpperLegFrontL);
        let b = first_hit(&hb, &Ray::new(Vec3::new(th.x, th.y, 5.0), -Vec3::Z), 20.0, |_| true).unwrap().0;
        assert_eq!(b, BodyPart::UpperLegBackL);
        let sh = (pose.get(Joint::KneeR) + pose.get(Joint::AnkleR)) * 0.5;
        let f = first_hit(&hb, &Ray::new(Vec3::new(sh.x, sh.y, -5.0), Vec3::Z), 20.0, |_| true).unwrap().0;
        assert_eq!(f, BodyPart::LowerLegFrontR);
        let b = first_hit(&hb, &Ray::new(Vec3::new(sh.x, sh.y, 5.0), -Vec3::Z), 20.0, |_| true).unwrap().0;
        assert_eq!(b, BodyPart::LowerLegBackR);
        // Pelvis band from behind hits the buttocks, groin from the front below the belt.
        let pel = pose.get(Joint::Pelvis);
        let b = first_hit(&hb, &Ray::new(Vec3::new(0.0, pel.y - 0.08, 5.0), -Vec3::Z), 20.0, |_| true).unwrap().0;
        assert_eq!(b, BodyPart::Buttocks);
        let g = first_hit(&hb, &Ray::new(Vec3::new(0.0, pel.y - 0.11, -5.0), Vec3::Z), 20.0, |_| true).unwrap().0;
        assert_eq!(g, BodyPart::Groin);
        // A vertical ray down onto the toes.
        let to = pose.get(Joint::ToeTipL);
        let bl = pose.get(Joint::BallL);
        let tp = bl + (to - bl) * 0.5;
        let t = first_hit(&hb, &Ray::new(Vec3::new(tp.x, 0.5, tp.z), -Vec3::Y), 2.0, |_| true).unwrap().0;
        assert_eq!(t, BodyPart::ToesL);
    }

    #[test]
    fn height_scales_capsules() {
        let a = Proportions::default();
        let b = Proportions { height: 2.0, ..a };
        let k = 2.0 / 1.8;
        let ha = hitboxes(&rest_pose(&a), &a);
        let hb = hitboxes(&rest_pose(&b), &b);
        for ((pa, ca), (_, cb)) in ha.iter().zip(&hb) {
            assert!((ca.a * k - cb.a).length() < 1e-4, "{pa:?}");
            assert!((ca.b * k - cb.b).length() < 1e-4, "{pa:?}");
            assert!((ca.radius * k - cb.radius).abs() < 1e-5, "{pa:?}");
        }
        // Build widens the torso, muscle thickens limbs.
        let heavy = Proportions { build: 1.0, ..a };
        let hh = hitboxes(&rest_pose(&heavy), &heavy);
        assert!(hh[BodyPart::Chest.index()].1.radius > ha[BodyPart::Chest.index()].1.radius * 1.1);
        let musc = Proportions { muscle: 1.0, ..a };
        let hm = hitboxes(&rest_pose(&musc), &musc);
        assert!(hm[BodyPart::UpperArmR.index()].1.radius > ha[BodyPart::UpperArmR.index()].1.radius);
    }

    #[test]
    fn world_and_ragdoll_agree() {
        let p = Proportions::default();
        let pose = rest_pose(&p);
        let m = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(0.7), Vec3::new(3.0, 1.0, -2.0));
        let mut local = hitboxes(&pose, &p);
        to_world(&mut local, m);
        let mut wp = pose.clone();
        for jt in wp.joints.iter_mut() {
            *jt = m.transform_point3(*jt);
        }
        let rag = hitboxes_ragdoll(&wp, &p);
        for ((bp, a), (_, b)) in local.iter().zip(&rag) {
            assert!((a.a - b.a).length() < 1e-4 && (a.b - b.b).length() < 1e-4, "{bp:?}");
        }
        // A ragdoll lying on its back stays finite.
        let lie = Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        for jt in wp.joints.iter_mut() {
            *jt = lie.transform_point3(*jt);
        }
        assert!(hitboxes_ragdoll(&wp, &p).iter().all(|(_, c)| finite(c)));
        // Fully collapsed pose (all joints equal) stays finite too.
        let mut col = Pose::default();
        col.joints = [Vec3::new(1.0, 0.2, 1.0); Joint::COUNT];
        assert!(hitboxes(&col, &p).iter().all(|(_, c)| finite(c)));
    }
}
