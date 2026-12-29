//! MOTION7 (wave 6, B2, ANIM-4): the dodge roll. A forward shoulder roll in the direction of travel: left hand, left shoulder,
//! across the back, right hip, left foot. 0.65 s, 3.2 m, no invulnerability: the hit capsules follow the pose, and from 0.12 to
//! 0.46 s none of them is higher than 0.78 m. The controller owns the root ([`speed`]) and the rules ([`CANCEL_S`], [`NEXT_S`]).
use crate::fold::{key_at, lay, Fold, Hand};
use crate::skeleton::Skeleton;
use co_body::Pose;
use glam::{Quat, Vec3};

pub const TOTAL_S: f32 = 0.65;
pub const LENGTH_M: f32 = 3.2;
/// A jump press or a wall before this ends the roll in a crouch; after [`FREE_S`] fire, aim and move take over at once.
pub const CANCEL_S: f32 = 0.10;
pub const FREE_S: f32 = 0.46;
/// From the end of one roll to the start of the next.
pub const NEXT_S: f32 = 1.0;
/// The aim cone is wide until this time after the start.
pub const SPREAD_UNTIL_S: f32 = 0.95;
/// Two contacts are heard like running steps.
pub const NOISE_S: [f32; 2] = [0.12, 0.46];
/// Collision height of the root while rolling.
pub const HEIGHT_M: f32 = 0.75;
/// Low window for the hit capsules and their highest top.
pub const LOW_S: [f32; 2] = [0.12, 0.46];
pub const TOP_M: f32 = 0.78;
/// Radius the folded body rolls on (one turn = 2.83 m).
pub const RADIUS_M: f32 = 0.45;

/// Speed along the path at `t` s for a man who entered at `entry` m/s.
pub fn speed(t: f32, entry: f32) -> f32 {
    let v = entry.clamp(5.5, 5.65);
    if t < 0.06 {
        entry + (v - entry) * (t / 0.06).max(0.0)
    } else if t < 0.36 {
        v
    } else {
        v + (3.0 - v) * ((t - 0.36) / (TOTAL_S - 0.36)).clamp(0.0, 1.0)
    }
}

/// Turn of the body, degrees, 0 to 360, never backward.
pub fn turn_deg(t: f32) -> f32 {
    const K: [(f32, f32); 7] = [(0.0, 0.0), (0.05, 14.0), (0.10, 50.0), (0.20, 140.0), (0.36, 250.0), (0.46, 303.0), (TOTAL_S, 360.0)];
    for w in K.windows(2) {
        if t <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * ((t - w[0].0) / (w[1].0 - w[0].0)).max(0.0);
        }
    }
    360.0
}

/// Share of the roll pose over the running / crouching pose.
pub fn weight(t: f32) -> f32 {
    let s = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    s(t / 0.08) * (1.0 - s((t - 0.55) / (TOTAL_S - 0.55)))
}

/// Lean off the roll axis while on the ground: the contact runs from the left shoulder to the right hip.
const LEAN_DEG: f32 = 45.0;

/// The tuck. Found by search (6 x 10^4 folds) as the one that stays lowest over the whole turn with the skull clear of the
/// ground: top 0.74 m, skull 8 cm up.
fn tucked() -> Fold {
    // Both hands hold the gun along the roll axis, across the shins, bore to the left foot: it never meets the ground.
    Fold {
        trunk: 32.0,
        side: 20.0,
        twist: -30.0,
        neck: 32.0,
        neck_yaw: 0.0,
        neck_side: 0.0,
        hip: [122.0, 130.0],
        spread: [0.0, 0.0],
        knee: [135.0, 132.0],
        ankle: [12.0, 12.0],
        hand: [Hand::knees(-0.05, -0.29, 0.12), Hand::knees(0.16, -0.08, 0.12)],
        point: [Vec3::new(0.8, -0.5, 0.2), Vec3::new(-0.334, -0.928, 0.163)],
        elbow: [Vec3::new(-1.0, -0.4, 0.0), Vec3::new(1.0, -0.4, 0.0)],
    }
}

fn keys() -> [(f32, Fold); 5] {
    let t = tucked();
    let dive = Fold { trunk: 50.0, side: 5.0, twist: -10.0, neck: 40.0, hip: [96.0, 70.0], knee: [92.0, 78.0], ankle: [-5.0, -20.0], hand: [Hand::chest(-0.12, 0.05, 0.44), t.hand[1]], point: [Vec3::new(0.2, 0.5, 0.8), t.point[1]], ..t };
    let rise = Fold { trunk: 38.0, side: 0.0, twist: 0.0, neck: 5.0, hip: [92.0, 74.0], knee: [120.0, 112.0], ankle: [24.0, 24.0], ..t };
    [(0.0, dive), (0.05, dive), (0.12, t), (LOW_S[1], t), (0.60, rise)]
}

/// Joint angles at `t`.
pub fn fold(t: f32) -> Fold {
    key_at(&keys(), t, |a, b, u| a.lerp(b, u))
}

/// Turn of the whole body at `t`. The roll runs over the line left shoulder to right hip: see `LEAN_DEG`.
pub fn turned(t: f32) -> Quat {
    let lean = key_at(&[(0.0, 0.0f32), (0.12, LEAN_DEG), (LOW_S[1], LEAN_DEG), (TOTAL_S, 0.0)], t, |a, b, u| a + (b - a) * u);
    Quat::from_rotation_x(-turn_deg(t).to_radians()) * Quat::from_rotation_z(-lean.to_radians())
}

/// The rolling body at `t`, character-local (he faces the roll).
pub fn pose(sk: &Skeleton, t: f32) -> Pose {
    lay(fold(t).build(sk), turned(t), Vec3::ZERO, &sk.props)
}
