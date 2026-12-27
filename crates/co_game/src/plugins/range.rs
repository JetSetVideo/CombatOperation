//! SETS5 lane (wave 5b). CORE stub (wave 5a): registered, adds nothing yet.
//!
//! D6 shooting range logic for level 12 (`--range`): weapon table, pop-up / moving targets at 10/25/50/100 m, score board, timer course, per-weapon stats (feeds the Codex). Must do nothing unless `LevelInfo.mission_id == co_world::RANGE_LEVEL_ID`. Registered in `GamePlugins`.
//! Kill switch for every runtime behaviour added here: `CO_SETS5_OFF=1`.
use bevy::prelude::*;

pub struct RangePlugin;

impl Plugin for RangePlugin {
    fn build(&self, _app: &mut App) {}
}
