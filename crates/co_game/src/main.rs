//! Combat Operation — third-person comic-book shooter.
//!
//! Frame pacing (PERF, see `docs/perf/PACING.md`): Bevy's default `WinitSettings::game()` throttles an
//! UNFOCUSED window to `reactive_low_power(1/60 s)` = one update per 16.7 ms timer + work ≈ 18.5 ms (54 fps).
//! The harness window often opens behind the terminal (unfocused), which explained the 6.6 / 18.5 ms flip.
//! We run continuously whether focused or not, and keep macOS App Nap off while the game runs.
//! A/B knobs (env, harness experiments only): `CO_UPDATE=game` restores Bevy's default throttle,
//! `CO_APPNAP=1` leaves App Nap allowed, `CO_FOCUS=0` (harness) skips the start-up focus request.
//! Input-lag knobs: `CO_PIPELINED=0` disables Bevy's pipelined rendering (render of frame N no longer overlaps the
//! main update of N+1: one frame less between input sample and present), `CO_FRAME_LATENCY=N` sets the surface's
//! desired maximum frame latency (Metal drawable count N+1; wgpu default 2).
//! Swarm hygiene: `CO_FPS_CAP=N` caps the loop at N fps (screenshot runs of non-perf lanes share one GPU).
//! Wave 5 (CORE): launch modes — bare launch / `--menu` = MENU (`plugins::MenuPlugins`), `--mission N` / `--range`
//! = mission (`plugins::GamePlugins`), `--scenario` = harness run exactly as before. Menu <-> mission switches
//! re-execute the binary (`flow::relaunch`), see docs/wave5/CONTRACT.md.
mod cli;
mod codex_data;
mod flow;
mod harness;
mod plugins;
mod state;

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};
use bevy::winit::{UpdateMode, WinitSettings};

/// macOS App Nap / timer coalescing opt-out through `NSProcessInfo.beginActivityWithOptions:reason:`.
/// Plain Objective-C runtime FFI (libobjc + Foundation are already linked by winit/wgpu): no new crate.
#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::{c_char, c_void};
    type Id = *mut c_void;
    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Id;
        fn objc_msgSend();
    }
    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {}

    /// NSActivityUserInitiated (0x00FFFFFF, includes IdleSystemSleepDisabled) | NSActivityLatencyCritical (0xFF00000000).
    const OPTIONS: u64 = 0x00FF_FFFF | 0xFF_0000_0000;

    /// Returns true when the activity token was obtained. The token is retained and never released:
    /// the activity lasts for the life of the process.
    pub fn disable_app_nap() -> bool {
        unsafe {
            let msg = objc_msgSend as unsafe extern "C" fn();
            let send0: unsafe extern "C" fn(Id, Id) -> Id = std::mem::transmute(msg);
            let send_cstr: unsafe extern "C" fn(Id, Id, *const c_char) -> Id = std::mem::transmute(msg);
            let send_act: unsafe extern "C" fn(Id, Id, u64, Id) -> Id = std::mem::transmute(msg);
            let pi_cls = objc_getClass(c"NSProcessInfo".as_ptr());
            let str_cls = objc_getClass(c"NSString".as_ptr());
            if pi_cls.is_null() || str_cls.is_null() {
                return false;
            }
            let pi = send0(pi_cls, sel_registerName(c"processInfo".as_ptr()));
            let reason = send_cstr(str_cls, sel_registerName(c"stringWithUTF8String:".as_ptr()), c"Combat Operation 60 FPS game loop".as_ptr());
            if pi.is_null() || reason.is_null() {
                return false;
            }
            let token = send_act(pi, sel_registerName(c"beginActivityWithOptions:reason:".as_ptr()), OPTIONS, reason);
            if token.is_null() {
                return false;
            }
            let _ = send0(token, sel_registerName(c"retain".as_ptr()));
            true
        }
    }
}

/// Pacing configuration actually applied (published in the harness summary).
#[derive(Resource, Clone, Debug)]
pub struct PacingConfig {
    pub update_mode: String,
    pub app_nap_disabled: bool,
    pub force_focus: bool,
    pub pipelined: bool,
    pub frame_latency: Option<u32>,
}

/// QA BUG-005: under GPU contention wgpu's device teardown panics ("timed out waiting on the last successful
/// submission", wgpu-core queue.rs:192) AFTER the harness wrote summary.json, so the process exits 101. Every
/// writer has finished by the time `AppExit` is read in `Last` (harness waits 0.5 s for its last screenshot; the
/// mission debrief hook waits 3 s), so exit the process right there with the requested code and skip the GPU
/// teardown. `CO_CLEAN_EXIT=1` keeps Bevy's normal shutdown.
fn fast_exit(mut ev: EventReader<AppExit>) {
    if let Some(e) = ev.read().last() {
        use std::io::Write;
        let _ = std::io::stdout().flush();
        let code = match e {
            AppExit::Success => 0,
            AppExit::Error(c) => c.get() as i32,
        };
        std::process::exit(code);
    }
}

/// `CO_FPS_CAP=N` (N > 0): sleep at the end of each frame so the loop runs at most N fps. For swarm screenshot runs
/// only (10 lanes rendering uncapped saturate the shared GPU and wreck each other's numbers); never for perf runs.
fn fps_cap(mut last: Local<Option<std::time::Instant>>, cap: Res<FpsCap>) {
    let budget = std::time::Duration::from_secs_f64(1.0 / cap.0 as f64);
    if let Some(prev) = *last {
        let spent = prev.elapsed();
        if spent < budget {
            std::thread::sleep(budget - spent);
        }
    }
    *last = Some(std::time::Instant::now());
}

#[derive(Resource)]
struct FpsCap(u32);

fn env_is(k: &str, v: &str) -> bool {
    std::env::var(k).map(|x| x == v).unwrap_or(false)
}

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
    let bevy_default_pacing = env_is("CO_UPDATE", "game");
    let winit = if bevy_default_pacing {
        WinitSettings::game()
    } else {
        WinitSettings { focused_mode: UpdateMode::Continuous, unfocused_mode: UpdateMode::Continuous }
    };
    #[cfg(target_os = "macos")]
    let app_nap_disabled = if env_is("CO_APPNAP", "1") { false } else { macos::disable_app_nap() };
    #[cfg(not(target_os = "macos"))]
    let app_nap_disabled = false;
    let pacing = PacingConfig {
        update_mode: if bevy_default_pacing { "game(unfocused=reactive_low_power 16.7ms)".into() } else { "continuous".into() },
        app_nap_disabled,
        force_focus: !env_is("CO_FOCUS", "0"),
        // Gate A/B (12/12 clean rounds, artifacts/perf/gate_pacing.log): pipelining off gives the same
        // frame time (p50 5.39 ms, p95 6.56 ms) and one frame less input lag, so it is the default.
        // `CO_PIPELINED=1` turns it back on.
        pipelined: env_is("CO_PIPELINED", "1"),
        frame_latency: std::env::var("CO_FRAME_LATENCY").ok().and_then(|v| v.parse().ok()).filter(|&n: &u32| n >= 1),
    };
    let mode = args.mode();
    let frame_latency = pacing.frame_latency.and_then(std::num::NonZero::new);
    let pipelined = pacing.pipelined;
    let mut app = App::new();
    let mut defaults = DefaultPlugins.build();
    if !pipelined {
        defaults = defaults.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    app.insert_resource(args.clone())
        .insert_resource(mode)
        .insert_resource(pacing)
        .insert_resource(winit)
        .insert_resource(ClearColor(Color::srgb(0.93, 0.90, 0.82)))
        .add_plugins(
            defaults
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Combat Operation".into(),
                        // Render scale: `CO_RENDER_SCALE=1` renders at the logical size (1600x900) and lets
                        // macOS upscale — 4x fewer pixels for every full-screen pass (ink, grade, FXAA) on
                        // Retina. Default: the display's native factor.
                        resolution: match std::env::var("CO_RENDER_SCALE").ok().and_then(|v| v.parse::<f32>().ok()) {
                            Some(s) if s > 0.0 => WindowResolution::new(args.width as f32, args.height as f32).with_scale_factor_override(s),
                            _ => WindowResolution::new(args.width as f32, args.height as f32),
                        },
                        present_mode: if args.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync },
                        desired_maximum_frame_latency: frame_latency,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin { file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")), ..default() }),
        )
        .add_plugins(state::StatePlugin);
    if mode == state::AppMode::Menu {
        app.add_plugins(plugins::MenuPlugins);
    } else {
        app.add_plugins(plugins::GamePlugins).add_plugins(harness::HarnessPlugin);
    }
    if let Some(cap) = std::env::var("CO_FPS_CAP").ok().and_then(|v| v.parse::<u32>().ok()).filter(|&c| c > 0) {
        app.insert_resource(FpsCap(cap)).add_systems(Last, fps_cap);
    }
    if !env_is("CO_CLEAN_EXIT", "1") {
        app.add_systems(Last, fast_exit);
    }
    app.run();
}
