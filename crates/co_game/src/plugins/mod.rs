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
// wave 5 (CORE): registered up front so no 5b lane edits this file.
pub mod codex; // FRONT (menu mode)
pub mod entrances; // TACTICS4
pub mod heat; // ARMS
pub mod launcher; // ARMS
pub mod menu; // FRONT (CORE skeleton, menu mode)
pub mod progress; // CORE -> FRONT
pub mod props; // PROPS
pub mod range; // SETS5
pub mod robot; // CHAR5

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
            // wave 5
            .add(progress::ProgressPlugin)
            .add(props::PropsPlugin)
            .add(launcher::LauncherPlugin)
            .add(heat::HeatPlugin)
            .add(entrances::EntrancesPlugin)
            .add(robot::RobotPlugin)
            .add(range::RangePlugin)
    }
}

/// MENU mode (wave 5): the front end only — no level, no player, no harness. `main` adds this group INSTEAD of
/// `GamePlugins` when `AppMode::Menu`; launching a mission re-executes the binary (`flow::relaunch`).
pub struct MenuPlugins;

impl PluginGroup for MenuPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>().add(progress::ProgressStorePlugin).add(settings::MenuSettingsPlugin).add(menu::MenuPlugin).add(codex::CodexPlugin)
    }
}
