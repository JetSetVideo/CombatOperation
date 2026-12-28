//! co_combat — weapons, loadout, switching, reticle stability, recoil, health
//! regeneration, injuries, state of mind and the camera-FX drive. Pure Rust, no Bevy.
//! Owner: lane COMBAT (see docs/wave1/BRIEF.md). Formulas are documented at the top
//! of each module; the client plugin (`co_game/src/plugins/combat.rs`) only wires them.
pub mod dart;
pub mod disarm;
pub mod flash;
pub mod heat;
pub mod health;
pub mod loadout;
pub mod mind;
pub mod stability;
pub mod stun;
pub mod weapons;

pub use health::{Injuries, RegenConfig, VitalEvent, Vitals};
pub use loadout::{movement_modifiers, Loadout, MovementModifiers};
pub use mind::{camera_fx, CameraFxDrive, CameraFxOut, Mind, StateOfMind, StressModel};
pub use stability::{stability, Breath, RecoilState, Stability, StabilityInput, StanceK};
pub use heat::{barrel_spec, barrel_spec_for_caliber, BarrelHeat, BarrelSpec, Climate};
pub use weapons::{LauncherSpec, GL40, by_id, catalogue, era_loadout, switch_time, FireMode, Throwable, WeaponClass, WeaponDef};

/// Cone half-angle (degrees) for an AI shooter.
///
/// ```text
/// base      = 0.6 + 3.4 * (1 - skill)                 (a veteran ~0.6 deg, a recruit ~4 deg)
/// surprise  = 1 + 1.5 * (1 - awareness)               (unaware/startled shooters are wild)
/// reaction  = 0.25 + 0.30 * (1 - skill)  seconds
/// lead_err  = degrees(target_speed / max(distance, 1) * reaction)   (tracking a mover)
/// range     = 1 + 0.004 * distance * (1 - skill)       (sight picture degrades with range)
/// spread    = clamp(base * surprise * range + lead_err, 0.3, 20)
/// ```
pub fn bot_spread(skill: f32, awareness: f32, distance: f32, target_speed: f32) -> f32 {
    let skill = skill.clamp(0.0, 1.0);
    let awareness = awareness.clamp(0.0, 1.0);
    let distance = distance.max(0.0);
    let base = 0.6 + 3.4 * (1.0 - skill);
    let surprise = 1.0 + 1.5 * (1.0 - awareness);
    let reaction = 0.25 + 0.30 * (1.0 - skill);
    let lead_err = (target_speed.max(0.0) / distance.max(1.0) * reaction).to_degrees();
    let range = 1.0 + 0.004 * distance * (1.0 - skill);
    (base * surprise * range + lead_err).clamp(0.3, 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bot_spread_rules() {
        let b = |s, a, d, v| bot_spread(s, a, d, v);
        assert!(b(0.9, 1.0, 20.0, 0.0) < b(0.3, 1.0, 20.0, 0.0), "skill tightens");
        assert!(b(0.5, 1.0, 20.0, 0.0) < b(0.5, 0.2, 20.0, 0.0), "awareness tightens");
        assert!(b(0.5, 1.0, 20.0, 5.0) > b(0.5, 1.0, 20.0, 0.0), "moving targets are harder");
        assert!(b(0.5, 1.0, 60.0, 0.0) > b(0.5, 1.0, 10.0, 0.0), "range loosens the sight picture");
        for s in 0..=10 {
            for v in [0.0, 3.0, 7.0] {
                let x = b(s as f32 / 10.0, 0.5, 30.0, v);
                assert!((0.3..=20.0).contains(&x));
            }
        }
    }

    /// End-to-end: the same scripted fight produces more spread and stronger FX than calm.
    #[test]
    fn combat_loop_integration() {
        let lo = Loadout::from_ids(&era_loadout(1972));
        let mut st = StressModel::default();
        let mut mind = Mind::default();
        let mut fx = CameraFxDrive::default();
        let base = stability(&StabilityInput::default().with_weapon(lo.active_def()));
        let mut out = CameraFxOut::default();
        for f in 0..180 {
            if f % 15 == 0 {
                st.near_miss(0.8);
                fx.near_miss(0.8);
            }
            st.step(false, 0.2, 1.0 / 60.0);
            mind.step(st.drive(), 1.0 / 60.0);
            out = fx.step(0.0, 1.0 / 60.0);
        }
        let i = StabilityInput { suppression: st.suppression, adrenaline: st.adrenaline, mind: mind.state, ..StabilityInput::default() }.with_weapon(lo.active_def());
        assert!(stability(&i).spread_deg > base.spread_deg);
        assert!(mind.state >= StateOfMind::Focused, "{:?} arousal {}", mind.state, mind.arousal);
        assert!(out.suppression > 0.3 && out.trauma > 0.2);
    }
}
