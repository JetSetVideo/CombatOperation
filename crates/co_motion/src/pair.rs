//! Wave 6, lane ARMS (E1): two bodies in one pose, and the one-man knife jobs. Pure: `frame` / `hold` give the poses for a
//! clock; `plugins/knife.rs` owns the clock, the roots and the rules. Beats are ANIM-7's (with MIL's bomb).
//!
//! * One clock and one root for both: everything is in the AGENT's frame (his root, facing -Z). `Frame::victim_off` is the
//!   victim's root in that frame; the victim's pose is in his own frame, same yaw.
//! * Hands aim at joints and capsules of the other body, never at fixed heights.
//! * Tone: silhouette and timing. The blade stops at the coat; nothing here draws a wound.
use co_body::{Pose, Proportions};
use glam::Vec3;

mod build;
mod touch;
mod two;
mod work;

pub use build::{blend, palm};
pub use touch::{overlap, shield_ahead};
pub use two::{hold, Hold};
pub use work::{blade, shove};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// Takedown from behind.
    Kill,
    /// The same on a man who lies asleep.
    KillSleeper,
    /// Take a man as a shield (poses: `hold` with `w` rising).
    Grab,
    RopeCut,
    Defuse,
}

pub const KILL_GRIP: f32 = 0.25;
pub const KILL_STRIKE: f32 = 0.50;
pub const KILL_LOWER: f32 = 0.65;
pub const KILL_S: f32 = 1.10;
pub const SLEEPER_STRIKE: f32 = 0.45;
pub const SLEEPER_S: f32 = 0.90;
/// Step in, then the arm closes, then he is pulled in.
pub const GRAB_STEP: f32 = 0.25;
pub const GRAB_S: f32 = 0.70;
pub const ROPE_STROKES: [f32; 3] = [0.25, 0.42, 0.60];
pub const ROPE_FREE: f32 = 0.65;
pub const ROPE_S: f32 = 0.80;
pub const DEFUSE_IN: f32 = 0.60;
pub const DEFUSE_WORK: f32 = 4.0;
pub const DEFUSE_OUT: f32 = 0.50;
/// Ends of the bomb's beats on the work clock: cover off, listened, clock stopped, plug pulled, held still.
pub const DEFUSE_BEATS: [f32; 5] = [0.8, 1.8, 2.2, 3.2, 4.0];
/// Blend into and out of any act.
pub const BLEND_S: f32 = 0.15;
/// Root of a knifed man ahead of the agent's root.
pub const KILL_AHEAD: f32 = 0.42;
pub const SHIELD_LEFT: f32 = 0.10;
/// Blade beyond the palm.
pub const BLADE_M: f32 = 0.17;

impl Act {
    pub fn total(self) -> f32 {
        match self {
            Act::Kill => KILL_S,
            Act::KillSleeper => SLEEPER_S,
            Act::Grab => GRAB_S,
            Act::RopeCut => ROPE_S,
            Act::Defuse => DEFUSE_IN + DEFUSE_WORK + DEFUSE_OUT,
        }
    }
    /// One-man jobs: distance of the root from the work point (horizontal), facing it.
    pub fn stand_off(self) -> f32 {
        match self {
            Act::Defuse => 0.62,
            Act::KillSleeper => 0.55,
            Act::RopeCut => 0.50,
            Act::Kill | Act::Grab => KILL_AHEAD,
        }
    }
}

/// One moment of an act.
#[derive(Clone, Debug)]
pub struct Frame {
    pub agent: Pose,
    pub victim: Option<Pose>,
    pub victim_off: Vec3,
    /// Largest distance between a palm and the point it touches at this moment, m (0 = nothing to touch now).
    pub miss: f32,
    /// The knife is in the right palm.
    pub knife: bool,
}

/// Every act but `Grab`. `point`: rope, case or sleeper's chest in the agent's frame. `bomb` = (work seconds already done
/// before this try, tremor 0..1 of the last seconds).
pub fn frame(act: Act, t: f32, agent: &Proportions, victim: &Proportions, point: Vec3, bomb: (f32, f32)) -> Frame {
    match act {
        Act::Kill | Act::Grab => two::kill(t, agent, victim),
        Act::KillSleeper => work::sleeper(t, agent, point),
        Act::RopeCut => work::rope(t, agent, point),
        Act::Defuse => work::defuse(t, agent, point, bomb.0, bomb.1),
    }
}
