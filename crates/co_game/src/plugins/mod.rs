//! One plugin per lane. Each file has exactly one owner (docs/wave1/BRIEF.md).
//! Plugins never `use` each other: they meet in `crate::state` and `SimEvent`.
use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

pub mod animation;
pub mod ballistics;
pub mod bots;
pub mod camera;
pub mod combat;
pub mod destruction;
pub mod fx;
pub mod gear;
pub mod hud;
pub mod input;
pub mod mission;
pub mod net;
pub mod player;
pub mod render;
pub mod rig;
pub mod settings;
pub mod world;

pub struct GamePlugins;

impl PluginGroup for GamePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(world::WorldPlugin)
            .add(input::InputPlugin)
            .add(settings::SettingsPlugin)
            .add(player::PlayerPlugin)
            .add(animation::AnimationPlugin)
            .add(rig::RigPlugin)
            .add(gear::GearPlugin)
            .add(bots::BotsPlugin)
            .add(combat::CombatPlugin)
            .add(ballistics::BallisticsPlugin)
            .add(destruction::DestructionPlugin)
            .add(camera::CameraPlugin)
            .add(render::RenderPlugin)
            .add(fx::FxPlugin)
            .add(hud::HudPlugin)
            .add(mission::MissionPlugin)
            .add(net::NetPlugin)
    }
}
