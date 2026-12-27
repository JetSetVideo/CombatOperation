//! CORE (wave 5a) -> FRONT (UI reads). Persistent progress + the debrief's way back to the menu.
//!
//! * `ProgressStorePlugin` (menu mode): loads `progress.json` into `flow::ProgressRes` at PreStartup.
//! * `ProgressPlugin` (mission mode, in `GamePlugins`): when `MissionStatus.finished` rises (the debrief opens) it
//!   merges the run into `progress.json` (atomic) and, in an interactive mission, shows a "return to menu" strip:
//!   M / Enter / pad South = menu, R / pad West = retry (both re-execute the binary, see `flow::relaunch`).
//!   Harness runs (`--scenario`) never relaunch and only write progress when `CO_PROGRESS_DIR` is set, so QA
//!   never touches the owner's save. `CO_PROGRESS_OFF=1` disables the write.
//! * `CO_FLOW_TEST=<dir>` (round-trip proof, with menu.rs): in the mission child it closes the briefing by
//!   injecting a Space press, screenshots `<dir>/debrief.png` once the debrief is up, then returns to the menu
//!   (`CO_FLOW_STAGE=menu2`).
use crate::cli::Args;
use crate::flow::{self, Progress, ProgressRes, RunResult};
use crate::state::*;
use bevy::prelude::*;

pub struct ProgressStorePlugin;

impl Plugin for ProgressStorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ProgressRes>().add_systems(PreStartup, load_progress);
    }
}

pub struct ProgressPlugin;

impl Plugin for ProgressPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ProgressRes>()
            .init_resource::<DebriefFlow>()
            .add_systems(PreStartup, load_progress)
            .add_systems(PreUpdate, flow_test_briefing_key.after(bevy::input::InputSystem))
            .add_systems(Update, (record_debrief, return_to_menu).chain().after(CoSet::Hud).before(CoSet::Harness));
    }
}

fn load_progress(mut res: ResMut<ProgressRes>) {
    let dir = flow::progress_dir();
    let (p, outcome) = Progress::load(&dir);
    if let flow::LoadOutcome::Reset(bak) = &outcome {
        warn!("progress.json was unreadable: backed up to {} and reset", bak.display());
    }
    *res = ProgressRes { progress: p, dir, outcome: Some(outcome) };
}

#[derive(Resource, Default)]
struct DebriefFlow {
    was_finished: bool,
    recorded_at: Option<f32>,
    flow_dir: Option<Option<std::path::PathBuf>>,
    shot: bool,
    leaving: bool,
    briefing_key_frames: u32,
}

impl DebriefFlow {
    fn flow_dir(&mut self) -> Option<std::path::PathBuf> {
        self.flow_dir.get_or_insert_with(|| std::env::var("CO_FLOW_TEST").ok().filter(|s| !s.is_empty()).map(std::path::PathBuf::from)).clone()
    }
}

#[derive(Component)]
struct ReturnStrip;

/// Write progress at debrief in interactive missions, or in harness runs that opted in with `CO_PROGRESS_DIR`.
fn should_write(mode: AppMode) -> bool {
    if std::env::var("CO_PROGRESS_OFF").is_ok_and(|v| v == "1") {
        return false;
    }
    match mode {
        AppMode::Mission => true,
        AppMode::Scenario => std::env::var("CO_PROGRESS_DIR").is_ok_and(|v| !v.is_empty()),
        AppMode::Menu => false,
    }
}

/// Run result from the shared `MissionStatus` (writer MISSIONS).
pub fn run_result(level_id: u32, s: &MissionStatus, when_unix: u64) -> RunResult {
    RunResult {
        level_id,
        completed: s.completed,
        died: s.player_dead,
        time_s: s.elapsed_s,
        score: s.score,
        shots: s.shots_fired,
        hits: s.shots_hit,
        kills: s.kills,
        headshots: s.headshots,
        objectives_done: s.objectives.iter().filter(|o| o.2).count() as u32,
        objectives_total: s.objectives.len() as u32,
        when_unix,
    }
}

#[allow(clippy::too_many_arguments)]
fn record_debrief(
    mut commands: Commands,
    mut st: ResMut<DebriefFlow>,
    mut res: ResMut<ProgressRes>,
    status: Res<MissionStatus>,
    args: Res<Args>,
    mode: Res<AppMode>,
    real: Res<Time<Real>>,
    assets: Res<AssetServer>,
    mut tel: ResMut<Telemetry>,
) {
    let rising = status.finished && !st.was_finished;
    st.was_finished = status.finished;
    if !rising {
        return;
    }
    st.recorded_at = Some(real.elapsed_secs());
    if should_write(*mode) {
        let r = run_result(args.mission, &status, flow::unix_now());
        res.progress.record(&r);
        match res.progress.save(&res.dir) {
            Ok(p) => {
                info!("[progress] level {} recorded -> {}", r.level_id, p.display());
                tel.set("progress_written", 1.0);
            }
            Err(e) => {
                warn!("[progress] could not write {}: {e}", res.dir.display());
                tel.set("progress_written", -1.0);
            }
        }
    }
    if *mode == AppMode::Mission {
        let font = assets.load("fonts/Bangers-Regular.ttf");
        commands
            .spawn((
                ReturnStrip,
                Node { position_type: PositionType::Absolute, bottom: Val::Px(4.0), left: Val::Percent(50.0), margin: UiRect::left(Val::Px(-260.0)), width: Val::Px(520.0), padding: UiRect::all(Val::Px(5.0)), justify_content: JustifyContent::Center, ..default() },
                BackgroundColor(Color::srgb(0.08, 0.07, 0.10)),
                // above MISSIONS' debrief (GlobalZIndex 210)
                GlobalZIndex(220),
            ))
            .with_children(|p| {
                p.spawn((Text::new("[M] / ENTER  RETURN TO MENU      [R]  RETRY"), TextFont { font, font_size: 22.0, ..default() }, TextColor(Color::srgb(0.98, 0.84, 0.25))));
            });
    }
}

#[allow(clippy::too_many_arguments)]
fn return_to_menu(
    mut commands: Commands,
    mut st: ResMut<DebriefFlow>,
    status: Res<MissionStatus>,
    args: Res<Args>,
    mode: Res<AppMode>,
    real: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut exit: EventWriter<AppExit>,
) {
    if *mode != AppMode::Mission || !status.finished || st.leaving {
        return;
    }
    let Some(at) = st.recorded_at else { return };
    let since = real.elapsed_secs() - at;
    let flow_dir = st.flow_dir();
    let mut go_menu = keys.just_pressed(KeyCode::KeyM) || keys.just_pressed(KeyCode::Enter) || pads.iter().any(|p| p.just_pressed(GamepadButton::South));
    let retry = keys.just_pressed(KeyCode::KeyR) || pads.iter().any(|p| p.just_pressed(GamepadButton::West));
    let mut env: Vec<(&str, String)> = Vec::new();
    if let Some(dir) = &flow_dir {
        if !st.shot && since >= 1.5 {
            st.shot = true;
            commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(dir.join("debrief.png")));
        }
        if since >= 4.0 && (dir.join("debrief.png").exists() || since >= 12.0) {
            go_menu = true;
            env.push(("CO_FLOW_STAGE", "menu2".into()));
        }
    }
    if !(go_menu || retry) {
        return;
    }
    let launch = if retry { flow::launch_args(args.mission) } else { vec!["--menu".to_string()] };
    match flow::relaunch(&launch, &args.passthrough, &env) {
        Ok(pid) => {
            info!("[flow] relaunched {launch:?} as pid {pid}; exiting");
            st.leaving = true;
            exit.write(AppExit::Success);
        }
        Err(e) => warn!("[flow] relaunch failed: {e}"),
    }
}

/// `CO_FLOW_TEST`: close the briefing like a player would (Space), in an interactive mission only.
fn flow_test_briefing_key(mut st: ResMut<DebriefFlow>, status: Res<MissionStatus>, mode: Res<AppMode>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    if *mode != AppMode::Mission || st.flow_dir().is_none() {
        return;
    }
    if keys.pressed(KeyCode::Space) {
        keys.release(KeyCode::Space);
        return;
    }
    if status.briefing_open {
        st.briefing_key_frames += 1;
        if st.briefing_key_frames >= 60 {
            keys.press(KeyCode::Space);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_result_reads_mission_status() {
        let s = MissionStatus {
            objectives: vec![(11, "a".into(), true, false), (12, "b".into(), false, true), (13, "c".into(), true, true)],
            shots_fired: 10,
            shots_hit: 4,
            headshots: 1,
            score: 1234,
            finished: true,
            kills: 3,
            elapsed_s: 99.5,
            completed: true,
            ..default()
        };
        let r = run_result(1, &s, 7);
        assert_eq!((r.objectives_done, r.objectives_total, r.kills, r.score, r.when_unix), (2, 3, 3, 1234, 7));
        assert!(r.completed && !r.died);
    }
}
