//! Combat Operation — third-person comic-book shooter.
mod cli;
mod harness;
mod plugins;
mod state;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};

fn main() {
    let args = cli::Args::parse();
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
