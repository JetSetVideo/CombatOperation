//! PROPS lane (wave 5b). CORE stub (wave 5a): registered, adds nothing yet.
//!
//! D3/D4 physical props from `LevelDef::phys_props` (explosive barrels, ammo crates, fuel tanks, window glass): burning, smoke, chain reactions, glass cracks/shards. Emits `state::{Explosion (Barrel/FuelTank/AmmoCrate), Ignite, GlassBreak}`; reads `KickHit`, `Explosion`. Registered in `GamePlugins`.
//! Kill switch for every runtime behaviour added here: `CO_PROPS_OFF=1`.
use bevy::prelude::*;

pub struct PropsPlugin;

impl Plugin for PropsPlugin {
    fn build(&self, _app: &mut App) {}
}
