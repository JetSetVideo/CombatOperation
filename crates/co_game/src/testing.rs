//! Start-up faults without a window (gate 7.1). `headless` builds the plugin list of `main` with no window, no GPU, no sound; the tests
//! below initialise every schedule of it and run its first frames. That finds: two queries that fight for a component (B0001), an event
//! read and written in one system (B0002), sets ordered in a circle, a resource or event nobody inserted, a panic while a level starts.
//! NOT covered: the render world (`ExtractSchedule`, `Render`, pipelines, bind groups, every WGSL file), the winit loop, sound, pads.
use crate::state::*;
use bevy::ecs::schedule::{IntoScheduleConfigs, InternedScheduleLabel, ScheduleLabel, Schedules};
use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;
use bevy::render::settings::{RenderCreation, WgpuSettings};
use bevy::render::RenderPlugin;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{ExitCondition, WindowResolution};
use std::time::Duration;

/// The game of `main` as far as it goes without a window. `mission` counts only outside `AppMode::Menu`. Plugins are finished; no frame has run.
/// Reads no settings and writes no progress of the player.
pub fn headless(mode: AppMode, mission: u32) -> App {
    let own = std::env::temp_dir().join(format!("co_headless_{}", std::process::id()));
    std::env::set_var("CO_PROGRESS_DIR", &own);
    std::env::set_var("CO_INPUT_SETTINGS", own.join("settings.json"));
    let scenario = (mode == AppMode::Scenario).then(|| "tour".to_string());
    let mut app = App::new();
    app.insert_resource(crate::cli::Args { mission, scenario, ..default() }).insert_resource(mode).insert_resource(crate::PacingConfig {
        update_mode: "test".into(),
        app_nap_disabled: false,
        force_focus: false,
        pipelined: false,
        frame_latency: None,
    });
    let window = Window { resolution: WindowResolution::new(1280.0, 720.0), ..default() };
    app.add_plugins(
        DefaultPlugins
            .build()
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::log::LogPlugin>()
            .disable::<bevy::audio::AudioPlugin>()
            .disable::<bevy::gilrs::GilrsPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
            .set(RenderPlugin { render_creation: RenderCreation::Automatic(WgpuSettings { backends: None, ..default() }), ..default() })
            // An entity with a size, so that the HUD lays itself out. Nobody opens it: that is winit's work.
            .set(WindowPlugin { primary_window: Some(window), exit_condition: ExitCondition::DontExit, close_when_requested: false })
            .set(AssetPlugin { file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")), ..default() }),
    )
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(16)));
    crate::add_ours(&mut app, mode);
    app.finish();
    app.cleanup();
    app
}

/// Initialises every schedule of the main world. Returns how many schedules and systems there were.
pub fn init_schedules(app: &mut App) -> (usize, usize) {
    let world = app.world_mut();
    let labels: Vec<InternedScheduleLabel> = world.resource::<Schedules>().iter().map(|(_, s)| s.label()).collect();
    let mut n = 0;
    for label in &labels {
        world.schedule_scope(*label, |w, s| {
            s.initialize(w).unwrap_or_else(|e| panic!("{label:?}: {e}"));
            n += s.systems_len();
        });
    }
    (labels.len(), n)
}

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Probe;

/// For the lanes: `init_all((my_system, other.after(my_system).in_set(CoSet::Hud)))`. Panics on query conflicts, event conflicts and
/// order circles, also against the `CoSet` chain. It does not run them: a missing resource shows only in `World` + `Schedule` tests
/// and in `the_first_frames_run`.
pub fn init_all<M>(systems: impl IntoScheduleConfigs<ScheduleSystem, M>) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatePlugin)).init_schedule(Probe).add_systems(Update, systems);
    init_schedules(&mut app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_schedule_of_the_game_starts() {
        let mut app = headless(AppMode::Scenario, 6);
        let (schedules, systems) = init_schedules(&mut app);
        println!("STARTUP game with harness: {schedules} schedules, {systems} systems");
        assert!(systems > 300, "{systems} systems: the plugin list was not added");
    }

    #[test]
    fn every_schedule_of_the_menu_starts() {
        let (schedules, systems) = init_schedules(&mut headless(AppMode::Menu, 0));
        println!("STARTUP menu: {schedules} schedules, {systems} systems");
        assert!(systems > 100, "{systems} systems");
    }

    /// Resources, events and the spawning of a level: only running finds what is missing.
    #[test]
    fn the_first_frames_run() {
        let mut app = headless(AppMode::Mission, 6);
        for _ in 0..5 {
            app.update();
        }
        let w = app.world_mut();
        let (bots, me) = (w.query_filtered::<(), With<Bot>>().iter(w).count(), w.query_filtered::<(), With<Player>>().iter(w).count());
        println!("STARTUP M6 after 5 frames: {bots} bots, {me} player, {} widgets", w.query_filtered::<(), With<Node>>().iter(w).count());
        assert!(bots > 5 && me == 1);
    }

    #[test]
    fn the_first_frames_of_the_menu_run() {
        let mut app = headless(AppMode::Menu, 0);
        for _ in 0..5 {
            app.update();
        }
        assert!(app.world_mut().query_filtered::<(), With<Text>>().iter(app.world()).count() > 3);
    }

    fn fights(_a: Query<&mut Visibility, With<Bot>>, _b: Query<&mut Visibility, With<Player>>) {}
    fn deaf(_r: EventReader<Wounded>, _w: EventWriter<Wounded>) {}
    fn quiet(_a: Query<&mut Visibility, With<Bot>>, _b: Query<&Transform>) {}

    /// The helper finds what it promises to find.
    #[test]
    fn init_all_finds_planted_faults() {
        let fails = |f: fn()| std::panic::catch_unwind(f).is_err();
        assert!(!fails(|| init_all((quiet, quiet.in_set(CoSet::Hud)))));
        assert!(fails(|| init_all(fights)), "B0001");
        assert!(fails(|| init_all(deaf)), "B0002");
        assert!(fails(|| init_all(quiet.after(CoSet::Destruction).before(CoSet::Ai))), "a circle through the CoSet chain");
    }
}
