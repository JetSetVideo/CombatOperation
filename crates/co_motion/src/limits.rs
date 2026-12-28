//! MOTION7 (wave 6, ANIM-1): joint angles of a character-local pose in degrees, and the hard limits they must keep.
//! Any lane can test its poses with `limits::measure(&pose)` + `Angles::violations()`.
//!
//! Signs: flexion 0 = straight limb; girdle + = left; ankle + = toes up; trunk + = forward.
use crate::turn::GIRDLE_MAX_DEG;
use co_body::{Joint, Pose};
use glam::Vec3;

pub const KNEE: [f32; 2] = [0.0, 138.0];
/// Thigh against the trunk line (pelvis to neck). The hip itself extends 17 deg, the lumbar spine gives up to 10 more, which
/// a pose of positions cannot tell apart.
pub const HIP_FLEX: [f32; 2] = [-27.0, 130.0];
/// Foot direction against the pelvis.
pub const HIP_YAW: f32 = 40.0;
/// Toes down / toes up (loaded, bent knee).
pub const ANKLE: [f32; 2] = [-50.0, 25.0];
pub const ELBOW: [f32; 2] = [0.0, 145.0];
pub const TRUNK_FLEX: [f32; 2] = [-25.0, 60.0];
pub const TRUNK_SIDE: f32 = 30.0;
/// Glide of the shoulder blades on top of the girdle (MOTION4 protracts the support shoulder 9 cm).
pub const SHOULDER_LINE_MAX_DEG: f32 = GIRDLE_MAX_DEG + 15.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Angles {
    /// Clavicle line against the hip line, about the vertical.
    pub girdle: f32,
    /// Shoulder joints against the hip line (what the rig draws; includes the blade glide).
    pub shoulder_line: f32,
    pub trunk_flex: f32,
    pub trunk_side: f32,
    pub hip_flex: [f32; 2],
    pub hip_yaw: [f32; 2],
    pub knee: [f32; 2],
    pub ankle: [f32; 2],
    pub elbow: [f32; 2],
}

fn between(a: Vec3, b: Vec3) -> f32 {
    a.normalize_or_zero().dot(b.normalize_or_zero()).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Yaw of a horizontal direction pointing to the character's right (0 = +X), + = left turn.
fn right_yaw(v: Vec3) -> f32 {
    (-v.z).atan2(v.x)
}

fn wrap(d: f32) -> f32 {
    (d + 540.0).rem_euclid(360.0) - 180.0
}

/// Works for upright poses (stand, crouch, run, landing). A rolling or lying body has no vertical: only its hinges
/// (`knee`, `ankle`, `elbow`) are then meaningful, see [`Angles::hinge_violations`].
pub fn measure(p: &Pose) -> Angles {
    use Joint::*;
    let g = |j: Joint| p.get(j);
    let hips = g(HipR) - g(HipL);
    let hy = right_yaw(hips);
    let yaw_of = |v: Vec3| wrap((right_yaw(v) - hy).to_degrees());
    let r = Vec3::new(hips.x, 0.0, hips.z).normalize_or(Vec3::X);
    let f = Vec3::Y.cross(r);
    let trunk = g(Neck) - g(Pelvis);
    let mut a = Angles {
        girdle: yaw_of(g(ClavicleR) - g(ClavicleL)),
        shoulder_line: yaw_of(g(ShoulderR) - g(ShoulderL)),
        trunk_flex: trunk.dot(f).atan2(trunk.y).to_degrees(),
        trunk_side: trunk.dot(r).atan2(trunk.y).to_degrees(),
        ..Default::default()
    };
    for (i, (h, k, an, he, ba, s, e, w)) in [(HipL, KneeL, AnkleL, HeelL, BallL, ShoulderL, ElbowL, WristL), (HipR, KneeR, AnkleR, HeelR, BallR, ShoulderR, ElbowR, WristR)].into_iter().enumerate() {
        let (thigh, shin, foot) = (g(k) - g(h), g(an) - g(k), g(ba) - g(he));
        a.hip_flex[i] = thigh.dot(f).atan2(-thigh.y).to_degrees() + a.trunk_flex;
        a.knee[i] = between(thigh, shin);
        a.ankle[i] = 90.0 - between(-shin, foot);
        let ff = Vec3::new(foot.x, 0.0, foot.z);
        // A foot hanging toe-down has no yaw of its own.
        a.hip_yaw[i] = if ff.length() > 0.35 * foot.length() { yaw_of(ff.cross(Vec3::Y)) } else { 0.0 };
        a.elbow[i] = between(g(e) - g(s), g(w) - g(e));
    }
    a
}

impl Angles {
    /// Every hard limit broken by more than `tol` degrees, as text.
    pub fn violations(&self, tol: f32) -> Vec<String> {
        let mut out = self.hinge_violations(tol);
        let mut chk = |name: &str, v: f32, lo: f32, hi: f32| {
            if !(v >= lo - tol && v <= hi + tol) {
                out.push(format!("{name} {v:.1} not in {lo}..{hi}"));
            }
        };
        chk("girdle", self.girdle, -GIRDLE_MAX_DEG, GIRDLE_MAX_DEG);
        chk("shoulder line", self.shoulder_line, -SHOULDER_LINE_MAX_DEG, SHOULDER_LINE_MAX_DEG);
        chk("trunk flexion", self.trunk_flex, TRUNK_FLEX[0], TRUNK_FLEX[1]);
        chk("trunk side bend", self.trunk_side, -TRUNK_SIDE, TRUNK_SIDE);
        for (i, s) in ["left", "right"].into_iter().enumerate() {
            chk(&format!("{s} hip flexion"), self.hip_flex[i], HIP_FLEX[0], HIP_FLEX[1]);
            chk(&format!("{s} hip yaw"), self.hip_yaw[i], -HIP_YAW, HIP_YAW);
        }
        out
    }

    /// Knees, ankles and elbows only (valid in any orientation).
    pub fn hinge_violations(&self, tol: f32) -> Vec<String> {
        let mut out = Vec::new();
        for (i, s) in ["left", "right"].into_iter().enumerate() {
            for (name, v, [lo, hi]) in [("knee", self.knee[i], KNEE), ("ankle", self.ankle[i], ANKLE), ("elbow", self.elbow[i], ELBOW)] {
                if !(v >= lo - tol && v <= hi + tol) {
                    out.push(format!("{s} {name} {v:.1} not in {lo}..{hi}"));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_body::Proportions;
    use glam::Quat;

    #[test]
    fn rest_pose_reads_as_a_standing_man() {
        let a = measure(&co_body::rest_pose(&Proportions::default()));
        assert!(a.girdle.abs() < 1.0 && a.trunk_flex.abs() < 12.0 && a.knee[0] < 25.0 && a.ankle[0].abs() < 15.0 && a.hip_yaw[0].abs() < 20.0, "{a:?}");
    }

    #[test]
    fn a_known_twist_and_a_known_knee_are_measured() {
        let mut p = co_body::rest_pose(&Proportions::default());
        let before = measure(&p);
        let q = Quat::from_rotation_y(50f32.to_radians());
        for j in [Joint::ClavicleL, Joint::ClavicleR] {
            p.set(j, q * p.get(j));
        }
        let (h, k) = (p.get(Joint::HipL), p.get(Joint::KneeL));
        let thigh = (k - h).normalize();
        // Fold the left shin back until it is parallel to the thigh: 180 deg of flexion, far past the limit.
        p.set(Joint::AnkleL, k - thigh * 0.39);
        let a = measure(&p);
        assert!((a.girdle - before.girdle - 50.0).abs() < 0.5, "{a:?}");
        assert!((a.knee[0] - 180.0).abs() < 0.5);
        let v = a.violations(1.0).join("; ");
        assert!(v.contains("girdle") && v.contains("left knee"), "{v}");
    }
}
