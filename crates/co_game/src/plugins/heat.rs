//! ARMS lane (wave 5b). CORE stub (wave 5a): registered, adds nothing yet.
//!
//! B4 barrel heat: writes `state::WeaponHeat` (shots add heat, Newton cooling toward `LevelDef::ambient_c`, rain faster, over-heat cool-down, spread/recoil multipliers). Registered in `GamePlugins`.
//! Kill switch for every runtime behaviour added here: `CO_ARMS_OFF=1`.
use bevy::prelude::*;

pub struct HeatPlugin;

impl Plugin for HeatPlugin {
    fn build(&self, _app: &mut App) {}
}
