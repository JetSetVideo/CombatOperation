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
// wave 6 (gate 6.0): registered up front so no lane edits this file.
pub mod bomb; // PROPS
pub mod context; // ARMS
pub mod dogs; // DOG
pub mod hats; // GEAR
pub mod knife; // ARMS
pub mod letter_pass; // FX
pub mod skin; // BODY
pub mod status; // ARMS
// wave 8 (gate 8.0): registered up front so no lane edits this file.
pub mod beams; // LIGHT
pub mod doors; // SWITCH
pub mod gauges; // GAUGE
pub mod secrets; // SECRETS (gate 8.2)
pub mod switches; // SWITCH
pub mod water; // RAIN
// wave 7 (gate 7.1): registered up front so no lane edits this file.
pub mod packs; // VITALS7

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
            // wave 6
            .add(status::StatusPlugin)
            .add(context::ContextPlugin)
            .add(knife::KnifePlugin)
            .add(bomb::BombPlugin)
            .add(dogs::DogsPlugin)
            .add(hats::HatsPlugin)
            .add(skin::SkinPlugin)
            .add(letter_pass::LetterPassPlugin)
            // wave 8
            .add(beams::BeamsPlugin)
            .add(switches::SwitchesPlugin)
            .add(doors::DoorsPlugin)
            .add(water::WaterPlugin)
            .add(gauges::GaugesPlugin)
            .add(secrets::SecretsPlugin)
            // wave 7
            .add(packs::PacksPlugin)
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
