//! co_body — skeleton, silhouette/proportion parameters and per-part hit boxes.
//! Owner: lane BODY. `Joint`, `Pose`, `Proportions` below are the PARENT-frozen
//! contract that MOTION (pose producer) and the client rig (consumer) share:
//! add fields only by asking PARENT; implement everything else freely.
//!
//! Space: character-local, metres, origin on the ground between the feet,
//! facing -Z, +Y up, +X = character's right.
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Joint {
    Pelvis,
    SpineLower,
    SpineMid,
    Chest,
    Neck,
    Head,
    HeadTop,
    ClavicleL,
    ClavicleR,
    ShoulderL,
    ShoulderR,
    ElbowL,
    ElbowR,
    WristL,
    WristR,
    FingerTipL,
    FingerTipR,
    HipL,
    HipR,
    KneeL,
    KneeR,
    AnkleL,
    AnkleR,
    HeelL,
    HeelR,
    BallL,
    BallR,
    ToeTipL,
    ToeTipR,
}

impl Joint {
    pub const COUNT: usize = 29;
    pub const ALL: [Joint; Self::COUNT] = {
        use Joint::*;
        [
            Pelvis, SpineLower, SpineMid, Chest, Neck, Head, HeadTop, ClavicleL, ClavicleR, ShoulderL, ShoulderR,
            ElbowL, ElbowR, WristL, WristR, FingerTipL, FingerTipR, HipL, HipR, KneeL, KneeR, AnkleL, AnkleR, HeelL,
            HeelR, BallL, BallR, ToeTipL, ToeTipR,
        ]
    };
    pub fn index(self) -> usize {
        self as usize
    }
}

/// Joint positions for one frame, character-local. Produced by `co_motion`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub joints: [Vec3; Joint::COUNT],
    /// Whole-body root offset already folded into `joints` (for debugging/telemetry).
    pub root_offset: Vec3,
}

/// Rolls of the limbs beside the frozen `Pose`, radians, default 0. The rig spreads each roll along its limb: 0 at the top
/// end, full at the bottom. Index 0 = left, 1 = right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PoseTwist {
    pub neck: f32,
    pub forearm: [f32; 2],
    pub thigh: [f32; 2],
    pub shin: [f32; 2],
    pub foot_roll: [f32; 2],
}

impl Default for Pose {
    fn default() -> Self {
        Self { joints: [Vec3::ZERO; Joint::COUNT], root_offset: Vec3::ZERO }
    }
}

impl Pose {
    pub fn get(&self, j: Joint) -> Vec3 {
        self.joints[j.index()]
    }
    pub fn set(&mut self, j: Joint, p: Vec3) {
        self.joints[j.index()] = p;
    }
}

/// Silhouette parameters. Body models adapt to these: bone lengths, girths and
/// hit box radii all derive from them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Proportions {
    /// Standing height, metres.
    pub height: f32,
    /// 0 = slim .. 1 = heavy.
    pub build: f32,
    /// 0 = narrow .. 1 = broad shoulders. Down to -1 for the women of `bodies.rs`.
    pub shoulder_width: f32,
    /// Leg length as a fraction of height (~0.47..0.53).
    pub leg_ratio: f32,
    /// Arm span / height (~0.95..1.06).
    pub arm_ratio: f32,
    /// Head size multiplier (comic stylisation; 1 = realistic).
    pub head_scale: f32,
    /// 0..1 muscle definition (affects limb taper).
    pub muscle: f32,
}

impl Default for Proportions {
    fn default() -> Self {
        Self { height: 1.8, build: 0.5, shoulder_width: 0.5, leg_ratio: 0.5, arm_ratio: 1.0, head_scale: 1.0, muscle: 0.5 }
    }
}

// ---------------------------------------------------------------------------
// BODY lane modules (everything below the frozen contract is lane-owned).
pub mod archetype;
/// Wave 6, A2: LEAN, STOCKY, BIG and the one ring table.
pub mod bodies;
pub mod cloth;
/// Wave 6 stubs (DOG, GEAR).
pub mod dog;
pub mod face;
pub mod gear;
pub mod guns8; // wave 8
/// Wave 6, A1: eight hand poses.
pub mod hands;
/// Wave 6: heads and faces of the soldiers.
pub mod heads;
pub mod hitbox;
pub mod props6;
pub mod robot;
pub mod settle;
/// Wave 6: the one-piece skin behind `CO_RIG=skin`.
pub mod skin;
pub mod skeleton;
pub mod soldier_boxes;
pub mod wardrobe;

/// Mesh operators, for every crate that already depends on co_body.
pub use co_mesh;
pub use archetype::{Archetype, Era, Headgear, HairStyle, Jacket, OutfitHint, Sex};
pub use cloth::{Chain, ChainParams};
pub use hitbox::{all_hits, first_hit, hitboxes, hitboxes_into, hitboxes_ragdoll, mirror_part, to_world, BodyFrame, Girth};
pub use skeleton::{enforce_lengths, pose_is_valid, relaxed_pose, rest_pose, two_bone_ik, BodyDims, BoneLengths, BONES};
