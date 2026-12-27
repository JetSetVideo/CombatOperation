//! CHAR5 lane (wave 5b). CORE stub (wave 5a): registered, adds nothing yet.
//!
//! D7 robot boss model + part loss: owns `state::RobotState` (plates fall off, arm off = weapon lost, leg off = crawl), maps hits with `co_core::RobotPart::from_body_part`. TACTICS4 drives its AI/phases from bots.rs. Registered in `GamePlugins`.
//! Kill switch for every runtime behaviour added here: `CO_CHAR5_OFF=1`.
use bevy::prelude::*;

pub struct RobotPlugin;

impl Plugin for RobotPlugin {
    fn build(&self, _app: &mut App) {}
}
