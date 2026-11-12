//! Combat Operation — third-person comic-book shooter.
mod cli;
mod harness;
mod plugins;
mod state;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};

fn main() {
    let mut args = cli::Args::parse();
    // Scenario files may pin mission / night / stress; explicit CLI flags still win
    // for night (flag can only turn it on) and the scenario wins over the default mission 0.
    if let Some(name) = &args.scenario {
        let sc = harness::load_scenario(name);
        if let Some(m) = sc.mission {
            if !std::env::args().any(|a| a == "--mission") {
                args.mission = m;
            }
        }
        if sc.night == Some(true) {
            args.night = true;
        }
        if let Some(s) = sc.stress {
            if !std::env::args().any(|a| a == "--stress") {
                args.stress = s;
            }
        }
    }
    let mut app = App::new();
    app.insert_resource(args.clone())
        .insert_resource(ClearColor(Color::srgb(0.93, 0.90, 0.82)))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Combat Operation".into(),
                        resolution: WindowResolution::new(args.width as f32, args.height as f32),
                        present_mode: if args.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync },
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin { file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")), ..default() }),
        )
        .add_plugins(state::StatePlugin)
        .add_plugins(plugins::GamePlugins)
        .add_plugins(harness::HarnessPlugin)
        .run();
}
