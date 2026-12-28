//! Skeleton: bone hierarchy, bone-length table derived from `Proportions`,
//! rest poses and a two-bone IK helper. Character-local space (origin on the
//! ground between the feet, -Z forward, +Y up, +X right), metres.
use crate::{Joint, Pose, Proportions};
use glam::Vec3;

/// (parent, child) for every bone, parents listed before children, so a single
/// forward pass over this table walks the hierarchy root -> leaves.
pub const BONES: [(Joint, Joint); 28] = {
    use Joint::*;
    [
        (Pelvis, SpineLower),
        (SpineLower, SpineMid),
        (SpineMid, Chest),
        (Chest, Neck),
        (Neck, Head),
        (Head, HeadTop),
        (Chest, ClavicleL),
        (Chest, ClavicleR),
        (ClavicleL, ShoulderL),
        (ClavicleR, ShoulderR),
        (ShoulderL, ElbowL),
        (ShoulderR, ElbowR),
        (ElbowL, WristL),
        (ElbowR, WristR),
        (WristL, FingerTipL),
        (WristR, FingerTipR),
        (Pelvis, HipL),
        (Pelvis, HipR),
        (HipL, KneeL),
        (HipR, KneeR),
        (KneeL, AnkleL),
        (KneeR, AnkleR),
        (AnkleL, HeelL),
        (AnkleR, HeelR),
        (AnkleL, BallL),
        (AnkleR, BallR),
        (BallL, ToeTipL),
        (BallR, ToeTipR),
    ]
};

/// Mirror partner of a joint (L <-> R), centre joints map to themselves.
pub fn mirror(j: Joint) -> Joint {
    use Joint::*;
    match j {
        ClavicleL => ClavicleR,
        ClavicleR => ClavicleL,
        ShoulderL => ShoulderR,
        ShoulderR => ShoulderL,
        ElbowL => ElbowR,
        ElbowR => ElbowL,
        WristL => WristR,
        WristR => WristL,
        FingerTipL => FingerTipR,
        FingerTipR => FingerTipL,
        HipL => HipR,
        HipR => HipL,
        KneeL => KneeR,
        KneeR => KneeL,
        AnkleL => AnkleR,
        AnkleR => AnkleL,
        HeelL => HeelR,
        HeelR => HeelL,
        BallL => BallR,
        BallR => BallL,
        ToeTipL => ToeTipR,
        ToeTipR => ToeTipL,
        other => other,
    }
}

/// Key heights / widths of a body, all derived from `Proportions`.
/// Every value is a multiple of `height` so the whole body scales linearly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyDims {
    pub height: f32,
    /// Hip joint height above the ground (= leg length).
    pub hip_y: f32,
    pub pelvis_y: f32,
    /// Base of the neck (C7).
    pub neck_y: f32,
    /// Skull base / jaw pivot (`Joint::Head`).
    pub head_y: f32,
    /// Chin -> top of skull.
    pub head_len: f32,
    pub ankle_y: f32,
    pub hip_half: f32,
    pub shoulder_half: f32,
    pub clavicle_half: f32,
    pub upper_arm: f32,
    pub forearm: f32,
    pub hand: f32,
    pub thigh: f32,
    pub shin: f32,
    /// Heel -> ball of the foot (horizontal).
    pub foot: f32,
    pub toe: f32,
    /// Heel joint height (sole sphere radius) and ball height.
    pub sole_y: f32,
}

impl BodyDims {
    pub fn from(p: &Proportions) -> Self {
        let h = p.height.max(0.3);
        let hs = p.head_scale.clamp(0.6, 1.8);
        let build = p.build.clamp(0.0, 1.0);
        let leg = p.leg_ratio.clamp(0.40, 0.60);
        let head_len = 0.125 * h * hs;
        let neck_len = 0.045 * h;
        let head_y = h - head_len;
        let neck_y = head_y - neck_len;
        let hip_y = h * leg;
        let pelvis_y = hip_y + 0.03 * h;
        let ankle_y = 0.045 * h;
        let shoulder_half = h * (0.098 + 0.03 * p.shoulder_width.clamp(-1.0, 1.0) + 0.01 * build);
        let arm_total = ((h * p.arm_ratio.clamp(0.85, 1.15) - 2.0 * shoulder_half) * 0.5).max(0.1 * h);
        let leg_len = hip_y - ankle_y;
        Self {
            height: h,
            hip_y,
            pelvis_y,
            neck_y,
            head_y,
            head_len,
            ankle_y,
            hip_half: h * 0.05 * (0.9 + 0.2 * build),
            shoulder_half,
            clavicle_half: 0.02 * h,
            upper_arm: arm_total * 0.43,
            forearm: arm_total * 0.36,
            hand: arm_total * 0.21,
            thigh: leg_len * 0.52,
            shin: leg_len * 0.48,
            foot: 0.105 * h,
            toe: 0.04 * h,
            sole_y: 0.022 * h,
        }
    }
}

/// Bone-length table: `len[i]` is the rest length of `BONES[i]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoneLengths {
    pub len: [f32; 28],
}

impl BoneLengths {
    /// Lengths measured on the standing rest pose of these proportions.
    pub fn from(p: &Proportions) -> Self {
        Self::measure(&rest_pose(p))
    }
    pub fn measure(pose: &Pose) -> Self {
        let mut len = [0.0; 28];
        for (i, (a, b)) in BONES.iter().enumerate() {
            len[i] = (pose.get(*b) - pose.get(*a)).length();
        }
        Self { len }
    }
    pub fn get(&self, parent: Joint, child: Joint) -> Option<f32> {
        BONES.iter().position(|(a, b)| *a == parent && *b == child).map(|i| self.len[i])
    }
    /// Re-project every child onto a sphere of its rest length around its
    /// parent, keeping the bone's current direction (root -> leaves pass).
    /// A degenerate (zero-length) bone keeps the rest direction `fallback`.
    pub fn enforce(&self, pose: &mut Pose, fallback: &Pose) {
        for (i, (a, b)) in BONES.iter().enumerate() {
            let pa = pose.get(*a);
            let mut d = pose.get(*b) - pa;
            if !d.is_finite() || d.length_squared() < 1e-12 {
                d = fallback.get(*b) - fallback.get(*a);
            }
            pose.set(*b, pa + d.normalize_or(Vec3::NEG_Y) * self.len[i]);
        }
    }
}

/// Convenience: enforce the rest bone lengths of `p` on `pose`.
pub fn enforce_lengths(pose: &mut Pose, p: &Proportions) {
    let rest = rest_pose(p);
    BoneLengths::measure(&rest).enforce(pose, &rest);
}

/// Analytic two-bone IK. Returns (mid, end) for a chain root->mid->end of
/// lengths `l1`, `l2` reaching for `target`; the mid joint bends toward `pole`.
/// Unreachable targets are clamped to 99.9% of full extension.
pub fn two_bone_ik(root: Vec3, target: Vec3, l1: f32, l2: f32, pole: Vec3) -> (Vec3, Vec3) {
    let to = target - root;
    let dist = to.length();
    let dir = if dist > 1e-6 { to / dist } else { Vec3::NEG_Y };
    let reach = (l1 + l2) * 0.999;
    let d = dist.clamp((l1 - l2).abs() + 1e-4, reach);
    // Law of cosines: distance along `dir` to the mid joint's projection.
    let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let mut bend = pole - dir * pole.dot(dir);
    if bend.length_squared() < 1e-10 {
        bend = dir.any_orthonormal_vector();
    }
    let bend = bend.normalize();
    let mid = root + dir * a + bend * h;
    let end = root + dir * d;
    (mid, end)
}

fn base_pose(p: &Proportions) -> (Pose, BodyDims) {
    use Joint::*;
    let d = BodyDims::from(p);
    let h = d.height;
    let mut pose = Pose::default();
    let torso = d.neck_y - d.pelvis_y;
    // Slight natural S-curve: chest a touch forward of the pelvis.
    pose.set(Pelvis, Vec3::new(0.0, d.pelvis_y, 0.0));
    pose.set(SpineLower, Vec3::new(0.0, d.pelvis_y + torso * 0.22, 0.004 * h));
    pose.set(SpineMid, Vec3::new(0.0, d.pelvis_y + torso * 0.48, 0.002 * h));
    pose.set(Chest, Vec3::new(0.0, d.pelvis_y + torso * 0.74, -0.004 * h));
    pose.set(Neck, Vec3::new(0.0, d.neck_y, 0.0));
    pose.set(Head, Vec3::new(0.0, d.head_y, -0.006 * h));
    pose.set(HeadTop, Vec3::new(0.0, h, 0.0));
    let sh_y = d.neck_y - 0.022 * h;
    for s in [-1.0f32, 1.0] {
        let (cl, sh, hip, knee, ankle, heel, ball, toe) = if s < 0.0 {
            (ClavicleL, ShoulderL, HipL, KneeL, AnkleL, HeelL, BallL, ToeTipL)
        } else {
            (ClavicleR, ShoulderR, HipR, KneeR, AnkleR, HeelR, BallR, ToeTipR)
        };
        pose.set(cl, Vec3::new(s * d.clavicle_half, d.neck_y - 0.012 * h, -0.01 * h));
        pose.set(sh, Vec3::new(s * d.shoulder_half, sh_y, 0.0));
        let hip_p = Vec3::new(s * d.hip_half, d.hip_y, 0.0);
        pose.set(hip, hip_p);
        let ankle_p = Vec3::new(s * d.hip_half * 1.05, d.ankle_y, 0.0);
        // Knees very slightly unlocked, bending forward (-Z).
        let (k, a) = two_bone_ik(hip_p, ankle_p, d.thigh, d.shin, Vec3::NEG_Z);
        pose.set(knee, k);
        pose.set(ankle, a);
        let heel_p = Vec3::new(a.x, d.sole_y, a.z + 0.03 * h);
        let ball_p = Vec3::new(a.x + s * 0.008 * h, d.sole_y, heel_p.z - d.foot);
        pose.set(heel, heel_p);
        pose.set(ball, ball_p);
        pose.set(toe, Vec3::new(ball_p.x, d.sole_y * 0.8, ball_p.z - d.toe));
    }
    (pose, d)
}

fn set_arm(pose: &mut Pose, d: &BodyDims, right: bool, wrist_target: Vec3, pole: Vec3, hand_dir: Vec3) {
    use Joint::*;
    let (sh, el, wr, ft) = if right { (ShoulderR, ElbowR, WristR, FingerTipR) } else { (ShoulderL, ElbowL, WristL, FingerTipL) };
    let (e, w) = two_bone_ik(pose.get(sh), wrist_target, d.upper_arm, d.forearm, pole);
    pose.set(el, e);
    pose.set(wr, w);
    pose.set(ft, w + hand_dir.normalize() * d.hand);
}

/// Standing, rifle-ready: right hand on the grip at chest height, left hand
/// forward on the handguard, elbows down and out.
pub fn rest_pose(p: &Proportions) -> Pose {
    let (mut pose, d) = base_pose(p);
    let h = d.height;
    let chest = pose.get(Joint::Chest);
    let grip = chest + Vec3::new(0.06 * h, -0.07 * h, -0.17 * h);
    let guard = chest + Vec3::new(-0.01 * h, -0.035 * h, -0.30 * h);
    set_arm(&mut pose, &d, true, grip, Vec3::new(1.0, -1.0, 0.3), Vec3::new(-0.35, -0.25, -1.0));
    set_arm(&mut pose, &d, false, guard, Vec3::new(-0.6, -1.0, 0.0), Vec3::new(0.25, -0.1, -1.0));
    pose
}

/// Standing, arms relaxed along the body (civilians, line-ups, tests that
/// need the torso unobstructed).
pub fn relaxed_pose(p: &Proportions) -> Pose {
    let (mut pose, d) = base_pose(p);
    for right in [false, true] {
        let s = if right { 1.0 } else { -1.0 };
        let sh = pose.get(if right { Joint::ShoulderR } else { Joint::ShoulderL });
        let reach = (d.upper_arm + d.forearm) * 0.985;
        let target = sh + Vec3::new(s * 0.12, -1.0, 0.02).normalize() * reach;
        set_arm(&mut pose, &d, right, target, Vec3::new(0.0, 0.0, 1.0), Vec3::new(s * 0.05, -1.0, -0.05));
    }
    pose
}

/// True when a pose looks like a real skeleton (not the zeroed default).
pub fn pose_is_valid(pose: &Pose) -> bool {
    pose.joints.iter().all(|j| j.is_finite()) && (pose.get(Joint::HeadTop) - pose.get(Joint::Pelvis)).length() > 0.2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bones_cover_every_joint_once() {
        let mut seen = [0u8; Joint::COUNT];
        for (_, c) in BONES {
            seen[c.index()] += 1;
        }
        assert_eq!(seen[Joint::Pelvis.index()], 0);
        assert!(seen.iter().enumerate().all(|(i, n)| i == 0 || *n == 1));
        // Parents appear before children.
        for (i, (a, _)) in BONES.iter().enumerate() {
            if *a != Joint::Pelvis {
                assert!(BONES[..i].iter().any(|(_, c)| c == a), "{a:?} used before defined");
            }
        }
    }

    #[test]
    fn rest_pose_dimensions() {
        let p = Proportions::default();
        let pose = rest_pose(&p);
        assert!(pose_is_valid(&pose));
        assert!((pose.get(Joint::HeadTop).y - 1.8).abs() < 1e-5);
        assert!(pose.joints.iter().all(|j| j.y >= 0.0 && j.y <= 1.8 + 1e-4));
        // Hands forward of the chest (rifle ready), right hand on the right.
        assert!(pose.get(Joint::WristL).z < -0.3 && pose.get(Joint::WristR).z < -0.15);
        assert!(pose.get(Joint::WristR).x > pose.get(Joint::WristL).x);
        // Arm bones keep their table lengths through IK.
        let d = BodyDims::from(&p);
        assert!(((pose.get(Joint::ElbowR) - pose.get(Joint::ShoulderR)).length() - d.upper_arm).abs() < 1e-4);
        assert!(((pose.get(Joint::WristL) - pose.get(Joint::ElbowL)).length() - d.forearm).abs() < 1e-4);
    }

    #[test]
    fn feet_planted_on_ground() {
        // Boot mesh sole sits 0.045 H below the ankle (rig.rs boot_mesh at s = H/1.8),
        // so the rest ankle must be 0.045 H above the ground and heels/balls at sole height.
        for h in [1.55f32, 1.8, 2.05] {
            let p = Proportions { height: h, ..Default::default() };
            let pose = rest_pose(&p);
            let d = BodyDims::from(&p);
            for j in [Joint::AnkleL, Joint::AnkleR] {
                assert!((pose.get(j).y - 0.045 * h).abs() < 0.003, "{j:?} {} at h {h}", pose.get(j).y);
            }
            for j in [Joint::HeelL, Joint::HeelR, Joint::BallL, Joint::BallR] {
                assert!((pose.get(j).y - d.sole_y).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn relaxed_pose_symmetric() {
        let pose = relaxed_pose(&Proportions::default());
        for j in Joint::ALL {
            let a = pose.get(j);
            let b = pose.get(mirror(j));
            assert!((a - Vec3::new(-b.x, b.y, b.z)).length() < 1e-4, "{j:?} {a} vs {b}");
        }
    }

    #[test]
    fn enforce_restores_lengths() {
        let p = Proportions { height: 1.7, build: 0.8, ..Default::default() };
        let lens = BoneLengths::from(&p);
        let mut pose = rest_pose(&p);
        // Stretch a leg and an arm, collapse a bone to zero.
        pose.set(Joint::KneeL, pose.get(Joint::KneeL) + Vec3::new(0.0, -0.3, -0.2));
        pose.set(Joint::WristR, pose.get(Joint::WristR) * 1.5);
        pose.set(Joint::HeadTop, pose.get(Joint::Head));
        enforce_lengths(&mut pose, &p);
        let after = BoneLengths::measure(&pose);
        for i in 0..28 {
            assert!((after.len[i] - lens.len[i]).abs() < 1e-4, "bone {:?}", BONES[i]);
        }
    }

    #[test]
    fn ik_reaches_and_clamps() {
        let (m, e) = two_bone_ik(Vec3::ZERO, Vec3::new(0.0, -0.5, 0.0), 0.3, 0.3, Vec3::NEG_Z);
        assert!((m.length() - 0.3).abs() < 1e-4 && ((e - m).length() - 0.3).abs() < 1e-4);
        assert!((e - Vec3::new(0.0, -0.5, 0.0)).length() < 1e-4);
        assert!(m.z < 0.0, "bends toward pole");
        let (_, e2) = two_bone_ik(Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0), 0.3, 0.3, Vec3::Y);
        assert!(e2.x < 0.6 && e2.x > 0.59);
    }

    #[test]
    fn dims_scale_with_height() {
        let a = BodyDims::from(&Proportions::default());
        let b = BodyDims::from(&Proportions { height: 2.0, ..Default::default() });
        let k = 2.0 / 1.8;
        assert!((b.thigh / a.thigh - k).abs() < 1e-5 && (b.upper_arm / a.upper_arm - k).abs() < 1e-5);
    }
}
