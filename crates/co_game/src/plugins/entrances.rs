//! TACTICS4 lane (wave 5b). CORE stub (wave 5a): registered, adds nothing yet.
//!
//! D5 scripted enemy entrances from `LevelDef::entrances` (rappel, door breach, van, lift, parachute); emits `state::EntranceTrigger`. Registered in `GamePlugins`.
//! Kill switch for every runtime behaviour added here: `CO_TACTICS4_OFF=1`.
use bevy::prelude::*;

pub struct EntrancesPlugin;

impl Plugin for EntrancesPlugin {
    fn build(&self, _app: &mut App) {}
}
