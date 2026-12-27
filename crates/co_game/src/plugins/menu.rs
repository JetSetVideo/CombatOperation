//! CORE skeleton (wave 5a) -> FRONT owns it in 5b (comic-cover look, A1/A2/A5).
//!
//! Main menu in MENU mode (no level is built; `plugins::MenuPlugins`): CAMPAIGN board of every CANON mission
//! (cards colour-coded by `flow::CardState` with best time / score / accuracy / kills / headshots / objectives /
//! deaths / last played), SHOOTING RANGE, CODEX (placeholder until FRONT's codex.rs), QUIT. Clicking a card
//! re-executes the binary with `--mission N` (or `--range`) and exits (`flow::relaunch`).
//! Keys: 1-9 / 0 / - launch missions 1-11, G = range, C = codex, Esc = back / quit.
//!
//! QA hooks: `CO_MENU_SHOT=<png>` saves a screenshot of the menu and exits. `CO_FLOW_TEST=<dir>` runs the round
//! trip: stage 1 screenshots `<dir>/menu.png` and launches mission `CO_FLOW_TEST_MISSION` (default 1) exactly like
//! a click, with `CO_MISSION_TEST_DEBRIEF=1`; progress.rs brings the debrief back with `CO_FLOW_STAGE=menu2`, which
//! screenshots `<dir>/menu_after.png`, writes `<dir>/flow_done.json` (the progress.json it read) and exits.
use crate::cli::Args;
use crate::flow::{self, CardState, ProgressRes};
use bevy::prelude::*;
use co_world::{missions, CANON, RANGE_LEVEL_ID};

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MenuState>()
            .insert_resource(ClearColor(PAPER))
            .add_systems(Startup, setup_menu)
            .add_systems(Update, (menu_buttons, menu_keys, refresh_screen, menu_qa_hooks).chain());
    }
}

const PAPER: Color = Color::srgb(0.93, 0.89, 0.78);
const INK: Color = Color::srgb(0.08, 0.07, 0.10);
const RED: Color = Color::srgb(0.78, 0.12, 0.10);

/// What a button does.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Campaign,
    Launch(u32),
    Codex,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Campaign,
    Codex,
}

/// Menu screen + pending launch. Writer: menu.rs (FRONT). Readers: codex.rs (FRONT) shows its pages when
/// `screen == Codex`.
#[derive(Resource, Default)]
pub struct MenuState {
    pub screen: Screen,
    shown: Option<Screen>,
    pub error: Option<String>,
    frames: u32,
    shot_at: Option<u32>,
    launched: bool,
}

#[derive(Component)]
struct MenuRoot;

#[derive(Component)]
struct Body;

#[derive(Component, Clone, Copy)]
struct BaseColor(Color);

struct Fonts {
    title: Handle<Font>,
    text: Handle<Font>,
    bold: Handle<Font>,
}

impl Fonts {
    fn load(a: &AssetServer) -> Self {
        Self { title: a.load("fonts/Bangers-Regular.ttf"), text: a.load("fonts/ComicNeue-Regular.ttf"), bold: a.load("fonts/ComicNeue-Bold.ttf") }
    }
}

fn txt(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (Text::new(s), TextFont { font: font.clone(), font_size: size, ..default() }, TextColor(color))
}

/// Card colour per board state (A2): never played = plain paper, attempted = amber, completed = green,
/// all objectives = gold.
pub fn card_color(s: CardState) -> Color {
    match s {
        CardState::NeverPlayed => Color::srgb(0.82, 0.79, 0.71),
        CardState::Attempted => Color::srgb(0.95, 0.66, 0.30),
        CardState::Completed => Color::srgb(0.52, 0.74, 0.46),
        CardState::AllObjectives => Color::srgb(0.98, 0.83, 0.22),
    }
}

pub fn state_label(s: CardState) -> &'static str {
    match s {
        CardState::NeverPlayed => "NEVER PLAYED",
        CardState::Attempted => "ATTEMPTED",
        CardState::Completed => "COMPLETED",
        CardState::AllObjectives => "ALL OBJECTIVES",
    }
}

pub fn mmss(t: f32) -> String {
    let s = t.max(0.0).round() as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Unix seconds -> "YYYY-MM-DD" (UTC, civil-from-days; no date crate).
pub fn ymd(unix: u64) -> String {
    let z = (unix / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// One stats line for a card.
pub fn stats_line(m: &flow::MissionProgress) -> String {
    if m.attempts == 0 {
        return "No dossier yet.".into();
    }
    format!(
        "best {} · {} pts · acc {:.0}% · K {} · HS {} · obj {}/{} · deaths {} · tries {} · last {}",
        m.best_time_s.map_or("--:--".into(), mmss),
        m.best_score,
        m.accuracy * 100.0,
        m.kills,
        m.headshots,
        m.objectives_done,
        m.objectives_total,
        m.deaths,
        m.attempts,
        ymd(m.last_played)
    )
}

fn setup_menu(mut commands: Commands) {
    commands.spawn((Camera2d, Name::new("menu camera")));
}

fn button(p: &mut ChildSpawnerCommands, f: &Fonts, label: &str, action: MenuAction, bg: Color) {
    p.spawn((
        Button,
        action,
        BaseColor(bg),
        Node { padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)), margin: UiRect::bottom(Val::Px(10.0)), border: UiRect::all(Val::Px(3.0)), ..default() },
        BorderColor(INK),
        BackgroundColor(bg),
    ))
    .with_children(|b| {
        b.spawn(txt(&f.title, label, 28.0, INK));
    });
}

fn spawn_screen(commands: &mut Commands, assets: &AssetServer, progress: &ProgressRes, st: &MenuState) {
    let f = Fonts::load(assets);
    commands
        .spawn((MenuRoot, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(20.0)), ..default() }))
        .with_children(|root| {
            root.spawn(txt(&f.title, "COMBAT OPERATION", 48.0, RED));
            root.spawn(txt(&f.bold, "A secret-agent comic in eleven issues, 1954-2014", 20.0, INK));
            root.spawn(Node { flex_direction: FlexDirection::Row, margin: UiRect::top(Val::Px(14.0)), flex_grow: 1.0, ..default() }).with_children(|row| {
                // left: main entries
                row.spawn(Node { flex_direction: FlexDirection::Column, width: Val::Px(200.0), margin: UiRect::right(Val::Px(14.0)), ..default() }).with_children(|col| {
                    button(col, &f, "CAMPAIGN", MenuAction::Campaign, if st.screen == Screen::Campaign { card_color(CardState::AllObjectives) } else { PAPER });
                    button(col, &f, "SHOOTING RANGE", MenuAction::Launch(RANGE_LEVEL_ID), PAPER);
                    button(col, &f, "CODEX", MenuAction::Codex, if st.screen == Screen::Codex { card_color(CardState::AllObjectives) } else { PAPER });
                    button(col, &f, "QUIT", MenuAction::Quit, PAPER);
                    let r = progress.progress.get(RANGE_LEVEL_ID);
                    col.spawn(txt(&f.text, format!("Range visits: {}", r.attempts), 16.0, INK));
                    if let Some(flow::LoadOutcome::Reset(bak)) = &progress.outcome {
                        col.spawn(txt(&f.bold, format!("Save file was unreadable: kept as {}", bak.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), 14.0, RED));
                    }
                    if let Some(e) = &st.error {
                        col.spawn(txt(&f.bold, e.clone(), 16.0, RED));
                    }
                });
                // right: board
                row.spawn((Body, Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, align_content: AlignContent::FlexStart, flex_grow: 1.0, ..default() })).with_children(|board| match st.screen {
                    Screen::Campaign => campaign_cards(board, &f, progress),
                    Screen::Codex => codex_placeholder(board, &f),
                });
            });
        });
}

fn campaign_cards(board: &mut ChildSpawnerCommands, f: &Fonts, progress: &ProgressRes) {
    for c in CANON.iter() {
        let id = c.0;
        let m = progress.progress.get(id);
        let state = m.state();
        let (codename, title) = missions::mission(id).map_or((String::new(), String::new()), |d| (d.codename, d.title));
        let bg = card_color(state);
        board
            .spawn((
                Button,
                MenuAction::Launch(id),
                BaseColor(bg),
                Node { width: Val::Percent(23.6), margin: UiRect::all(Val::Px(4.0)), padding: UiRect::all(Val::Px(6.0)), flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(3.0)), ..default() },
                BorderColor(INK),
                BackgroundColor(bg),
            ))
            .with_children(|card| {
                card.spawn(txt(&f.title, format!("#{id}  {}  {codename}", c.1), 20.0, INK));
                card.spawn(txt(&f.bold, title, 13.0, INK));
                card.spawn(txt(&f.text, format!("{}, {}", c.3, c.4), 12.0, INK));
                card.spawn(txt(&f.title, state_label(state), 14.0, if state == CardState::NeverPlayed { INK } else { RED }));
                card.spawn(txt(&f.text, stats_line(&m), 11.0, INK));
            });
    }
}

fn codex_placeholder(board: &mut ChildSpawnerCommands, f: &Fonts) {
    let e = crate::codex_data::entries();
    board.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
        col.spawn(txt(&f.title, format!("CODEX — {} PAGES (FRONT lane builds them)", e.len()), 30.0, INK));
        for x in e.iter().take(18) {
            col.spawn(txt(&f.text, format!("{:?} · {} · {} · {}", x.kind, x.name, x.faction, x.era), 15.0, INK));
        }
        col.spawn(txt(&f.text, "... Esc / CAMPAIGN to go back", 15.0, INK));
    });
}

fn refresh_screen(mut commands: Commands, mut st: ResMut<MenuState>, assets: Res<AssetServer>, progress: Res<ProgressRes>, roots: Query<Entity, With<MenuRoot>>) {
    if st.shown == Some(st.screen) && !progress.is_changed() {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    spawn_screen(&mut commands, &assets, &progress, &st);
    st.shown = Some(st.screen);
}

fn act(a: MenuAction, st: &mut MenuState, args: &Args, exit: &mut EventWriter<AppExit>, env: &[(&str, String)]) {
    match a {
        MenuAction::Campaign => st.screen = Screen::Campaign,
        MenuAction::Codex => st.screen = Screen::Codex,
        MenuAction::Quit => {
            exit.write(AppExit::Success);
        }
        MenuAction::Launch(id) => {
            if st.launched {
                return;
            }
            let la = flow::launch_args(id);
            match flow::relaunch(&la, &args.passthrough, env) {
                Ok(pid) => {
                    info!("[menu] launched {la:?} as pid {pid}");
                    st.launched = true;
                    exit.write(AppExit::Success);
                }
                Err(e) => {
                    st.error = Some(format!("launch failed: {e}"));
                    st.shown = None;
                }
            }
        }
    }
}

fn menu_buttons(
    mut q: Query<(&Interaction, &MenuAction, &BaseColor, &mut BackgroundColor), Changed<Interaction>>,
    mut st: ResMut<MenuState>,
    args: Res<Args>,
    mut exit: EventWriter<AppExit>,
) {
    let mut pressed = None;
    for (i, a, base, mut bg) in &mut q {
        bg.0 = match i {
            Interaction::Pressed => {
                pressed = Some(*a);
                RED
            }
            Interaction::Hovered => base.0.mix(&Color::WHITE, 0.35),
            Interaction::None => base.0,
        };
    }
    if let Some(a) = pressed {
        act(a, &mut st, &args, &mut exit, &[]);
    }
}

fn menu_keys(keys: Res<ButtonInput<KeyCode>>, mut st: ResMut<MenuState>, args: Res<Args>, mut exit: EventWriter<AppExit>) {
    const DIGITS: [KeyCode; 11] =
        [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9, KeyCode::Digit0, KeyCode::Minus];
    let mut a = DIGITS.iter().position(|k| keys.just_pressed(*k)).map(|i| MenuAction::Launch(i as u32 + 1));
    if keys.just_pressed(KeyCode::KeyG) {
        a = Some(MenuAction::Launch(RANGE_LEVEL_ID));
    }
    if keys.just_pressed(KeyCode::KeyC) {
        a = Some(MenuAction::Codex);
    }
    if keys.just_pressed(KeyCode::Escape) {
        a = Some(if st.screen == Screen::Campaign { MenuAction::Quit } else { MenuAction::Campaign });
    }
    if let Some(a) = a {
        act(a, &mut st, &args, &mut exit, &[]);
    }
}

/// `CO_MENU_SHOT` / `CO_FLOW_TEST` (see the module doc).
fn menu_qa_hooks(mut commands: Commands, mut st: ResMut<MenuState>, args: Res<Args>, progress: Res<ProgressRes>, mut exit: EventWriter<AppExit>) {
    st.frames += 1;
    let shot_env = std::env::var("CO_MENU_SHOT").ok().filter(|s| !s.is_empty());
    let flow_dir = std::env::var("CO_FLOW_TEST").ok().filter(|s| !s.is_empty()).map(std::path::PathBuf::from);
    let stage2 = std::env::var("CO_FLOW_STAGE").is_ok_and(|s| s == "menu2");
    let png = match (&shot_env, &flow_dir) {
        (Some(p), _) => std::path::PathBuf::from(p),
        (None, Some(d)) => d.join(if stage2 { "menu_after.png" } else { "menu.png" }),
        _ => return,
    };
    // 60 frames: fonts loaded and the UI laid out.
    if st.shot_at.is_none() && st.frames >= 60 {
        if let Some(parent) = png.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::remove_file(&png);
        commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(png.clone()));
        st.shot_at = Some(st.frames);
    }
    let Some(at) = st.shot_at else { return };
    let ready = png.exists() && st.frames >= at + 20 || st.frames >= at + 600;
    if !ready || st.launched {
        return;
    }
    if shot_env.is_some() {
        info!("[menu] CO_MENU_SHOT saved {}", png.display());
        exit.write(AppExit::Success);
        return;
    }
    let Some(dir) = flow_dir else { return };
    if stage2 {
        let json = serde_json::to_string_pretty(&progress.progress).unwrap_or_default();
        let done = format!("{{\"progress_dir\":{:?},\"menu_after_png\":{},\"progress\":{json}}}", progress.dir.display().to_string(), png.exists());
        let _ = std::fs::write(dir.join("flow_done.json"), &done);
        println!("[flow] ROUND TRIP DONE progress.json = {json}");
        st.launched = true;
        exit.write(AppExit::Success);
    } else {
        let mission: u32 = std::env::var("CO_FLOW_TEST_MISSION").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
        let env = [("CO_FLOW_STAGE", "mission".to_string()), ("CO_MISSION_TEST_DEBRIEF", "1".to_string()), ("CO_PROGRESS_DIR", progress.dir.display().to_string())];
        act(MenuAction::Launch(mission), &mut st, &args, &mut exit, &env);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_colours_and_dates() {
        assert_eq!(ymd(0), "1970-01-01");
        assert_eq!(ymd(1_798_329_600), "2026-12-27");
        assert_eq!(mmss(185.4), "3:05");
        let states = [CardState::NeverPlayed, CardState::Attempted, CardState::Completed, CardState::AllObjectives];
        for (i, a) in states.iter().enumerate() {
            for b in &states[i + 1..] {
                assert_ne!(card_color(*a), card_color(*b));
                assert_ne!(state_label(*a), state_label(*b));
            }
        }
        assert_eq!(stats_line(&flow::MissionProgress::default()), "No dossier yet.");
    }
}
