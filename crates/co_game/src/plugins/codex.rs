//! FRONT lane (wave 5b). CORE stub (wave 5a): registered, adds nothing yet.
//!
//! A4 Codex screen: one page per `crate::codex_data::entries()` row, turning 3-D preview of the real model, concept panel, blurb, stats. Registered in `MenuPlugins` (menu mode only). The menu skeleton (menu.rs) shows a placeholder list until this lands; FRONT replaces both.
//! Kill switch for every runtime behaviour added here: `CO_FRONT_OFF=1`.
use bevy::prelude::*;

pub struct CodexPlugin;

impl Plugin for CodexPlugin {
    fn build(&self, _app: &mut App) {}
}
