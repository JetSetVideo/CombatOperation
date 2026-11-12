//! One plugin per lane. Each file has exactly one owner (docs/wave1/BRIEF.md).
//! Plugins never `use` each other: they meet in `crate::state` and `SimEvent`.
use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

pub mod ballistics;
pub mod camera;
pub mod combat;
pub mod hud;
pub mod input;
pub mod player;
pub mod render;
pub mod rig;
pub mod bots;
pub mod world;
pub mod destruction;
pub mod net;

pub struct GamePlugins;

impl PluginGroup for GamePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(world::WorldPlugin)
            .add(input::InputPlugin)
            .add(player::PlayerPlugin)
            .add(rig::RigPlugin)
            .add(bots::BotsPlugin)
            .add(combat::CombatPlugin)
            .add(ballistics::BallisticsPlugin)
            .add(destruction::DestructionPlugin)
            .add(camera::CameraPlugin)
            .add(render::RenderPlugin)
            .add(hud::HudPlugin)
            .add(net::NetPlugin)
    }
}
