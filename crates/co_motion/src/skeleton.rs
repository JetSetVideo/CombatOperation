//! Bone lengths and rest offsets derived from `co_body::Proportions`, measured on BODY's
//! `co_body::rest_pose` / `BodyDims` so MOTION poses match the rig meshes bone for bone.
//!
//! Foot convention (BODY's): `Heel`, `Ball`, `ToeTip` are sole-sphere centres `sole_y` above
//! the ground when planted flat; `Ankle` sits `ankle_h` above them.
use co_body::{BodyDims, Joint, Pose, Proportions};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skeleton {
    pub props: Proportions,
    pub height: f32,
    /// height / 1.8 (reference adult).
    pub s: f32,
    /// Hip-joint height of the standing leg above the ground.
    pub leg: f32,
    pub thigh: f32,
    pub shin: f32,
    /// Ankle above the sole-sphere centres.
    pub ankle_h: f32,
    /// Sole-sphere centre height above the ground (heel/ball joints when planted).
    pub sole_y: f32,
    pub heel_back: f32,
    pub ball_fwd: f32,
    pub toe_len: f32,
    /// Hip joints sit this far below the pelvis joint.
    pub hip_drop: f32,
    pub hip_half: f32,
    /// Lateral half distance of the feet at rest.
    pub foot_half: f32,
    /// Pelvis->SpineLower, ->SpineMid, ->Chest, ->Neck, ->Head, ->HeadTop.
    pub spine: [f32; 6],
    pub clav_half: f32,
    /// Clavicle below the neck joint.
    pub clav_drop: f32,
    /// Shoulder below the neck joint.
    pub shoulder_drop: f32,
    pub shoulder_half: f32,
    pub upper_arm: f32,
    pub forearm: f32,
    pub hand: f32,
    /// Pelvis height in BODY's rest pose.
    pub stand_pelvis: f32,
    /// Row B1: read slopes over 22 deg as slopes, not as steps (`locomotion::plant_height`). Set by `step`.
    pub slopes: bool,
}

impl Skeleton {
    /// Hip to ankle when the knee is bent by `deg`, m.
    pub fn leg_at(&self, deg: f32) -> f32 {
        (self.thigh * self.thigh + self.shin * self.shin + 2.0 * self.thigh * self.shin * deg.to_radians().cos()).sqrt()
    }

    pub fn new(p: &Proportions) -> Self {
        let d = BodyDims::from(p);
        let rest = co_body::rest_pose(p);
        let h = d.height;
        let seg = |a: Joint, b: Joint| (rest.get(b) - rest.get(a)).length();
        use Joint::*;
        let spine = [seg(Pelvis, SpineLower), seg(SpineLower, SpineMid), seg(SpineMid, Chest), seg(Chest, Neck), seg(Neck, Head), seg(Head, HeadTop)];
        Self {
            props: *p,
            height: h,
            s: h / 1.8,
            leg: d.hip_y,
            thigh: d.thigh,
            shin: d.shin,
            ankle_h: d.ankle_y - d.sole_y,
            slopes: false,
            sole_y: d.sole_y,
            heel_back: 0.03 * h,
            ball_fwd: d.foot - 0.03 * h,
            toe_len: d.toe,
            hip_drop: d.pelvis_y - d.hip_y,
            hip_half: d.hip_half,
            foot_half: d.hip_half * 1.05,
            spine,
            clav_half: d.clavicle_half,
            clav_drop: 0.012 * h,
            shoulder_drop: 0.022 * h,
            shoulder_half: d.shoulder_half,
            upper_arm: d.upper_arm,
            forearm: d.forearm,
            hand: d.hand,
            stand_pelvis: d.pelvis_y,
        }
    }

    pub fn reach(&self) -> f32 {
        self.thigh + self.shin
    }

    /// BODY's standing rifle-ready rest pose (character-local).
    pub fn rest_pose(&self) -> Pose {
        co_body::rest_pose(&self.props)
    }
}

/// Primary bones (parent, child) — BODY's skeleton tree.
pub use co_body::BONES;
