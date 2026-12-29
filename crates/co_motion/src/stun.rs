//! MOTION7 (wave 6, E5, ANIM-6): stunned on his feet. The head snaps away and the gun sinks, then the body sways in a slow
//! circle with the head a quarter turn behind, one foot catches him every 0.9 s; in the last half second a hand goes to the
//! forehead, the head shakes once and the gun comes back. Input = the clock of `ConditionC`.
use glam::Vec3;
use std::f32::consts::TAU;

pub const SWAY_HZ: f32 = 0.7;
/// Radius of the pelvis circle, m (x body scale).
pub const SWAY_M: f32 = 0.06;
pub const TRUNK: f32 = 0.122;
pub const HEAD: f32 = 0.262;
pub const SNAP: f32 = 0.436;
/// Gun below level, rad.
pub const GUN_DOWN: f32 = 0.785;
pub const STEP_EVERY_S: f32 = 0.9;
pub const STEP_M: f32 = 0.20;
/// Top speed of the hand on its way to the forehead and back, m/s (x body scale).
pub const HAND_M_S: f32 = 5.0;
/// The recovery beat before the end.
pub const LAST_S: f32 = 0.5;
/// The circle lies this far ahead of where he stands at ease (m, x body scale): his knees give, so his weight comes forward.
/// Round the point he stands on, 6 cm of sway and the trunk behind it would carry him 13 cm behind his feet.
pub const HUNCH_M: f32 = 0.045;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StunIn {
    /// Seconds since it began and seconds left.
    pub t: f32,
    pub left: f32,
    /// 1 for a guard, 0.4 for the player (his body sways, his camera does not).
    pub gain: f32,
    /// Where the blow came from travels on, character-local; zero = from the front.
    pub away: Vec3,
}

/// What the pose adds this frame (character-local, rad and m).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StunOut {
    /// 0..1 how much he is out of it.
    pub w: f32,
    pub pelvis: Vec3,
    /// Extra knee give, m.
    pub sag: f32,
    pub lean: f32,
    pub roll: f32,
    pub head_pitch: f32,
    pub head_roll: f32,
    pub head_yaw: f32,
    /// 0..1 support palm on the forehead.
    pub hand: f32,
    /// A catch step starts now, this way.
    pub step: Option<Vec3>,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn sample(i: &StunIn, dt: f32) -> StunOut {
    let into = smooth(i.t / 0.15);
    let out = smooth(i.left / 0.35);
    let w = into * out;
    let g = i.gain * w;
    let a = i.t * TAU * SWAY_HZ;
    let (s, c) = a.sin_cos();
    // The head follows the trunk a quarter turn late.
    let (hs, hc) = (a - TAU * 0.25).sin_cos();
    let snap = SNAP * i.gain * smooth(i.t / 0.06) * (1.0 - smooth((i.t - 0.15) / 0.45));
    let away = Vec3::new(i.away.x, 0.0, i.away.z).normalize_or(Vec3::Z);
    // One shake of the head, 3 Hz, inside the last half second.
    let u = (LAST_S - i.left).clamp(0.0, LAST_S);
    let shake = if u > 0.12 && u < 0.12 + 1.0 / 3.0 { 0.349 * i.gain * ((u - 0.12) * 3.0 * TAU).sin() } else { 0.0 };
    let n = (i.t / STEP_EVERY_S).floor();
    let step = (n >= 1.0 && (i.t - dt) / STEP_EVERY_S < n && i.left > 0.7).then(|| Vec3::new(s, 0.0, -c) * STEP_M * i.gain);
    StunOut {
        w,
        pelvis: (Vec3::new(s, 0.0, -c) * SWAY_M + Vec3::NEG_Z * HUNCH_M) * g,
        sag: (0.035 + 0.02 * (2.0 * a).sin()) * g,
        lean: TRUNK * c * g,
        roll: TRUNK * s * g,
        head_pitch: HEAD * hc * g - snap * away.z,
        head_roll: HEAD * hs * g + snap * away.x,
        head_yaw: shake,
        hand: smooth((LAST_S + 0.25 - i.left) / 0.4) * smooth(i.left / 0.30) * i.gain.min(1.0).ceil(),
        step,
    }
}
