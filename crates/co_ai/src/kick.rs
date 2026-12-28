//! Kick reactions (wave 5 C1, lane TACTICS4). MOTION6 lands the kick and writes `KickHit { impulse, dir }`;
//! the client (`plugins/bots.rs`) turns it into a stagger or a knockdown with this pure rule.
//!
//! Model: the kick's impulse J (N*s) gives the body a speed change dv = J / m. A planted, crouched body resists more
//! (x0.7), a kick from behind or to a running body tips it more easily (x1.4). dv thresholds were chosen so MOTION6's
//! default kick (~90-110 N*s on an 80 kg guard: dv ~1.2) knocks an unaware guard down from behind and staggers a
//! braced, alert one from the front.

/// What the kicked body does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reaction {
    /// Too weak to matter (robot plate, a tap).
    None,
    /// Stumbles back: no fire, root shove, balance dips (MOTION3 animates from `Kinematics.balance`).
    Stagger,
    /// Falls: on the ground for `down_s`, then gets up (no fire, no move).
    Knockdown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outcome {
    pub reaction: Reaction,
    /// Root shove speed along the kick (m/s), decays in the mover.
    pub shove: f32,
    /// Seconds without firing / acting (stagger), or on the ground (knockdown) incl. getting up.
    pub stun_s: f32,
    /// Seconds lying down before the get-up (knockdown only).
    pub down_s: f32,
    /// Balance the body is left with (0..1, `Kinematics.balance`).
    pub balance: f32,
}

pub const STAGGER_DV: f32 = 0.35;
pub const KNOCKDOWN_DV: f32 = 1.4;
/// Default body masses (kg).
pub const HUMAN_KG: f32 = 80.0;
pub const DOG_KG: f32 = 30.0;
pub const ROBOT_KG: f32 = 900.0;
/// Get-up time after lying (s).
pub const GET_UP_S: f32 = 0.9;

/// Speed change a body of `mass_kg` gets from `impulse` N*s, scaled by stance and where the kick came from.
pub fn effective_dv(impulse: f32, mass_kg: f32, crouched: bool, from_behind: bool, moving: bool) -> f32 {
    let mut dv = impulse.max(0.0) / mass_kg.max(1.0);
    if crouched {
        dv *= 0.7;
    }
    if from_behind || moving {
        dv *= 1.4;
    }
    dv
}

/// The reaction. `crawling` = a robot without a leg (already on the ground: it only shudders).
pub fn react(impulse: f32, mass_kg: f32, crouched: bool, from_behind: bool, moving: bool) -> Outcome {
    let dv = effective_dv(impulse, mass_kg, crouched, from_behind, moving);
    if dv < STAGGER_DV {
        return Outcome { reaction: Reaction::None, shove: dv * 0.5, stun_s: 0.0, down_s: 0.0, balance: 1.0 - dv };
    }
    if dv < KNOCKDOWN_DV {
        let k = (dv - STAGGER_DV) / (KNOCKDOWN_DV - STAGGER_DV);
        return Outcome { reaction: Reaction::Stagger, shove: 1.2 + 2.0 * k, stun_s: 0.5 + 0.6 * k, down_s: 0.0, balance: 0.5 - 0.35 * k };
    }
    let down = (1.6 + 0.6 * (dv - KNOCKDOWN_DV)).min(3.0);
    Outcome { reaction: Reaction::Knockdown, shove: (2.5 + dv).min(5.0), stun_s: down + GET_UP_S, down_s: down, balance: 0.0 }
}

/// True when the kick direction `kick_dir` (unit, horizontal) arrives at the body's back (`facing` = body forward).
pub fn from_behind(kick_dir: co_core::Vec3, facing: co_core::Vec3) -> bool {
    // The kick pushes along kick_dir; it comes from behind when it pushes the body forward.
    kick_dir.with_y(0.0).normalize_or_zero().dot(facing.with_y(0.0).normalize_or_zero()) > 0.5
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_core::Vec3;

    #[test]
    fn kick_scale_tap_stagger_knockdown() {
        assert_eq!(react(10.0, HUMAN_KG, false, false, false).reaction, Reaction::None);
        assert_eq!(react(50.0, HUMAN_KG, false, false, false).reaction, Reaction::Stagger);
        assert_eq!(react(100.0, HUMAN_KG, false, false, false).reaction, Reaction::Stagger, "braced front kick");
        assert_eq!(react(100.0, HUMAN_KG, false, true, false).reaction, Reaction::Knockdown, "same kick from behind");
        assert_eq!(react(100.0, HUMAN_KG, true, false, false).reaction, Reaction::Stagger, "crouched resists");
        assert_eq!(react(100.0, DOG_KG, false, false, false).reaction, Reaction::Knockdown);
        // GOLIATH: a man's kick barely registers; a legless robot is already down.
        assert_eq!(react(110.0, ROBOT_KG, false, true, false).reaction, Reaction::None);
        assert!(react(400.0, ROBOT_KG, false, false, false).reaction == Reaction::Stagger);
    }

    #[test]
    fn outcomes_are_monotonic_and_bounded() {
        let mut prev = react(0.0, HUMAN_KG, false, false, false);
        for i in 1..400 {
            let o = react(i as f32, HUMAN_KG, false, false, false);
            assert!(o.shove >= prev.shove - 1e-4 && o.stun_s >= prev.stun_s - 1e-4, "J={i}");
            assert!((0.0..=1.0).contains(&o.balance) && o.shove <= 5.0 && o.stun_s <= 3.0 + GET_UP_S);
            prev = o;
        }
    }

    #[test]
    fn behind_means_pushing_the_body_forward() {
        let fwd = Vec3::new(0.0, 0.0, -1.0);
        assert!(from_behind(Vec3::new(0.0, 0.0, -1.0), fwd));
        assert!(!from_behind(Vec3::new(0.0, 0.0, 1.0), fwd));
        assert!(!from_behind(Vec3::new(1.0, 0.0, 0.0), fwd));
    }
}
