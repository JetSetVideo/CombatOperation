//! co_motion — procedural locomotion, foot IK, ragdoll, hit reactions.
//! Owner: lane MOTION. See docs/wave1/BRIEF.md and docs/wave1/MOTION-NOTES.md.
//!
//! Per actor per frame: `let pose = co_motion::step(&mut state, &input, dt);` — the pose is
//! character-local (co_body convention: origin between the feet, facing -Z, +Y up).
//! `state.foot_contact` / `state.balance` (0..1) feed reticle stability through `Kinematics`.
//! On death: `Ragdoll::from_world(&world_joints, velocity)` + `impulse(at, dv)` + `step(dt, ground)`.
pub mod action;
pub mod cycle; // gate 8.2
pub mod dogfolk;
pub mod fit;
pub mod fold;
pub mod footstep;
pub mod gait;
pub mod hit;
/// Wave 6 stubs (BRAIN, ARMS, DOG).
pub mod idle;
pub mod ik;
pub mod interact; // wave 8
pub mod limits;
pub mod locomotion;
pub mod pair;
pub mod quad;
pub mod ragdoll;
pub mod raise;
pub mod react;
pub mod roll;
pub mod skeleton;
pub mod stun;
pub mod thrown;
pub mod turn;
pub mod view;

pub use footstep::{landing_loudness, material_factor, material_name, step_loudness, Footfall, FootfallKind};
pub use gait::{load_of, Gait, GaitMode, LoadMults, MotionParams, Stance};
pub use hit::HitReactions;
pub use ik::two_bone;
pub use action::{ActionPose, Cue, Driver, ReloadClass, ReloadPlan};
pub use locomotion::{ang_diff, basis, foot_points, step, to_world, ActionOut, FootState, GripInput, MotionExtra, MotionInput, MotionState};
pub use ragdoll::Ragdoll;
pub use react::{idle_shift, shot_momentum, Recoil};
pub use skeleton::{Skeleton, BONES};
pub use turn::{hip_yaw, track, TwoYaws};

/// Takeoff wind-up (pre-jump crouch) in seconds. The player controller delays the launch by
/// this much after the jump press and the animation drives `MotionInput::jump_charge` 0 -> 1
/// over the same window, so both sides agree without sharing a component.
pub const JUMP_WINDUP: f32 = 0.07;

/// Free-function form of [`MotionState::apply_hit`].
pub fn apply_hit(state: &mut MotionState, part: co_core::BodyPart, dir: glam::Vec3, energy_j: f32) {
    state.apply_hit(part, dir, energy_j);
}

/// Ragdoll impulse (velocity change, m/s) from a hit's delivered energy. Game-tuned.
pub fn ragdoll_dv(dir: glam::Vec3, energy_j: f32) -> glam::Vec3 {
    dir.normalize_or_zero() * (energy_j.max(0.0) * 0.0015).clamp(0.6, 4.0)
}
