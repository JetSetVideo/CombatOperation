//! ARMS lane (wave 5b). CORE stub (wave 5a): registered, adds nothing yet.
//!
//! B1 grenade launcher: arcing 40 mm projectile (gravity + drag), trajectory preview, impact/fuse detonation, blast falloff, fragments, knockback. Emits `state::Explosion { source: Grenade }`. Registered in `GamePlugins`.
//! Kill switch for every runtime behaviour added here: `CO_ARMS_OFF=1`.
use bevy::prelude::*;

pub struct LauncherPlugin;

impl Plugin for LauncherPlugin {
    fn build(&self, _app: &mut App) {}
}
