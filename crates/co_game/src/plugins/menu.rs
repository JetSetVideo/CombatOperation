//! FRONT lane (wave 5b; CORE skeleton 5a). The front end in MENU mode (no level; `plugins::MenuPlugins`), drawn as
//! a comic book: a cover (A1), the campaign board (A2) with a dossier panel, the Codex (A4, `codex.rs`) and the
//! settings screen (R3, `settings.rs::MenuSettingsPlugin`).
//!
//! * TITLE (cover): CAMPAIGN, SHOOTING RANGE, CODEX, SETTINGS, QUIT + the featured agent turning on the cover art
//!   (codex.rs preview) + the career tally.
//! * CAMPAIGN: 11 mission cards + the range card, coloured by `flow::CardState` (never played / attempted /
//!   completed / all objectives), each with best time / score / accuracy / kills / headshots / objectives N/M /
//!   deaths / last played; the dossier panel on the right shows the selected mission (briefing, objectives list,
//!   full stats) and a LAUNCH button. Click a card = select, click it again or LAUNCH = play.
//! * Every screen is fully mouse-driven (hover highlight + click), keyboard (arrows / Tab move, Enter / Space
//!   select, Esc / Backspace back) and pad (D-pad / left stick, A select, B back). Mouse hover only takes the focus
//!   when the cursor moves (a rebuilt button under a resting cursor never steals keyboard focus).
//! * Shared UI kit for codex.rs: `Nav` focusables, `BaseColor`, `NavState` (focus / pressed / back), `MenuSet`
//!   order (Nav -> Act -> Build -> Style), fonts, palette, the 1280x720 design scale (`UiScale` follows the window).
//! * Missions launch by re-executing the binary (`flow::relaunch`, CORE). Shortcuts on the board: 1-9 / 0 / - =
//!   missions 1-11, G = range; anywhere: C = codex.
//!
//! QA hooks: `CO_MENU_SHOT=<png>` saves a screenshot after 60 frames and exits (with `CO_MENU_PAGE=title|campaign[:N]|
//! codex[:<entry id>]|settings` choosing the page). `CO_MENU_SCRIPT=<file or inline steps>` drives the REAL Bevy UI
//! picking with an injected cursor: `move:X,Y` (1280x720 design coords), `click`, `key:<KeyCode>`, `wheel:DY`,
//! `wait:N` frames, `shot:<name.png>` (into `CO_MENU_SHOT_DIR`), `quit`; each step logs `[menu-script]` with the
//! screen / focus / codex page, and the trace goes to `<CO_MENU_SHOT_DIR>/script_trace.json`. Launches are dry
//! runs in script mode (`[menu] DRY-RUN launch`). `CO_FLOW_TEST=<dir>`: CORE's round trip (menu.png -> mission ->
//! debrief -> menu_after.png, flow_done.json). Kill switch `CO_FRONT_OFF=1`: no 3-D preview, no settings route,
//! no script hook (the menu itself always runs: it is the app's front door).
use crate::cli::Args;
use crate::flow::{self, CardState, ProgressRes};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use co_world::{missions, CANON, RANGE_LEVEL_ID};

pub struct MenuPlugin;

/// Frame order of the front end (codex.rs joins the same sets).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum MenuSet {
    Nav,
    Act,
    Build,
    Style,
}

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        let page = std::env::var("CO_MENU_PAGE").unwrap_or_default();
        let mut st = MenuState::default();
        let (p, arg) = page.split_once(':').unwrap_or((page.as_str(), ""));
        match p {
            "campaign" => {
                st.screen = Screen::Campaign;
                st.sel = arg.parse().unwrap_or(1);
            }
            "codex" => st.screen = Screen::Codex,
            "settings" => st.open_settings_at_start = true,
            _ => {}
        }
        if st.sel == 0 {
            st.sel = 1;
        }
        app.insert_resource(st)
            .init_resource::<NavState>()
            .init_resource::<MenuScript>()
            .insert_resource(ClearColor(PAPER))
            .configure_sets(Update, (MenuSet::Nav, MenuSet::Act, MenuSet::Build, MenuSet::Style).chain().after(crate::state::CoSet::Input))
            .add_systems(Startup, (setup_menu, make_art))
            .add_systems(PreUpdate, script_inject.after(bevy::input::InputSystem).before(bevy::ui::UiSystem::Focus))
            .add_systems(Update, (ui_scale, nav_input).chain().in_set(MenuSet::Nav))
            .add_systems(Update, (menu_actions, menu_keys).chain().in_set(MenuSet::Act))
            .add_systems(Update, (refresh_screen, refresh_detail, card_style).chain().in_set(MenuSet::Build))
            .add_systems(Update, (nav_style, menu_qa_hooks, script_step).chain().in_set(MenuSet::Style));
    }
}

pub fn front_off() -> bool {
    std::env::var("CO_FRONT_OFF").is_ok_and(|v| v == "1")
}

// ------------------------------------------------------------------ palette + fonts

pub const PAPER: Color = Color::srgb(0.95, 0.91, 0.80);
pub const CREAM: Color = Color::srgb(1.0, 0.97, 0.88);
pub const INK: Color = Color::srgb(0.08, 0.07, 0.10);
pub const RED: Color = Color::srgb(0.80, 0.11, 0.10);
pub const YELLOW: Color = Color::srgb(0.99, 0.82, 0.16);
pub const BLUE: Color = Color::srgb(0.13, 0.33, 0.62);
pub const CYAN: Color = Color::srgb(0.36, 0.74, 0.84);
pub const GREY: Color = Color::srgb(0.48, 0.46, 0.44);
/// Design canvas: every Px value in the front end is in these units; `UiScale` maps them to the window.
pub const DESIGN_W: f32 = 1280.0;
pub const DESIGN_H: f32 = 720.0;

#[derive(Clone)]
pub struct Fonts {
    pub title: Handle<Font>,
    pub text: Handle<Font>,
    pub bold: Handle<Font>,
    pub type_: Handle<Font>,
    pub marker: Handle<Font>,
}

impl Fonts {
    pub fn load(a: &AssetServer) -> Self {
        Self {
            title: a.load("fonts/Bangers-Regular.ttf"),
            text: a.load("fonts/ComicNeue-Regular.ttf"),
            bold: a.load("fonts/ComicNeue-Bold.ttf"),
            type_: a.load("fonts/SpecialElite-Regular.ttf"),
            marker: a.load("fonts/PermanentMarker-Regular.ttf"),
        }
    }
}

pub fn txt(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> (Text, TextFont, TextColor) {
    (Text::new(s), TextFont { font: font.clone(), font_size: size, ..default() }, TextColor(color))
}

/// Comic lettering: text with a hard ink drop shadow.
pub fn inked(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color, off: f32) -> impl Bundle {
    (txt(font, s, size, color), TextShadow { offset: Vec2::splat(off), color: INK })
}

/// Generated comic art (menu.rs `make_art`): sunburst + halftone paper. Readers: menu.rs, codex.rs.
#[derive(Resource, Clone)]
pub struct MenuArt {
    pub sunburst: Handle<Image>,
    pub paper: Handle<Image>,
    pub dots: Handle<Image>,
}

// ------------------------------------------------------------------ nav kit (shared with codex.rs)

/// A focusable button of the front end (mouse, keys and pad all go through `NavState`).
#[derive(Component)]
pub struct Nav;

/// Background colour at rest (hover/focus/press tints are derived from it).
#[derive(Component, Clone, Copy)]
pub struct BaseColor(pub Color);

/// Preferred initial focus on a screen.
#[derive(Component)]
pub struct NavDefault;

/// Front-end focus. Writer: menu.rs `nav_input` (+ builders via `want_focus`). Readers: menu.rs, codex.rs.
#[derive(Resource, Default)]
pub struct NavState {
    pub focus: Option<Entity>,
    /// Activated this frame (click, Enter/Space, pad A).
    pub pressed: Option<Entity>,
    /// Back this frame (Esc, Backspace, pad B, mouse back button).
    pub back: bool,
    /// Direction requested this frame by keys/pad (codex uses left/right for pages when nothing else consumes it).
    pub dir: Option<IVec2>,
    /// The settings screen is (or just was) on top: the menu ignores input.
    pub blocked: bool,
    /// A builder asks for this focus once its entity exists.
    pub want_focus: Option<Entity>,
    last_cursor: Option<Vec2>,
    stick_cool: f32,
    settings_cool: u32,
    /// The last focus change came from keys/pad (true) or the mouse (false).
    pub by_keys: bool,
}

fn ui_scale(windows: Query<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>, settings: Option<Res<super::settings::SettingsUi>>) {
    let Ok(w) = windows.single() else { return };
    // the settings screen (FXHUD3 layout) is drawn for a 1600x900 window
    let (dw, dh) = if settings.is_some_and(|s| s.open) { (1600.0, 900.0) } else { (DESIGN_W, DESIGN_H) };
    let s = (w.width() / dw).min(w.height() / dh).max(0.3);
    if (scale.0 - s).abs() > 1e-4 {
        scale.0 = s;
    }
}

#[allow(clippy::too_many_arguments)]
fn nav_input(
    mut nav: ResMut<NavState>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    pads: Query<&Gamepad>,
    windows: Query<&Window, With<PrimaryWindow>>,
    items: Query<(Entity, &Interaction, &GlobalTransform, &ComputedNode, Option<&NavDefault>, &InheritedVisibility), With<Nav>>,
    changed: Query<(Entity, &Interaction), (With<Nav>, Changed<Interaction>)>,
    settings: Option<Res<super::settings::SettingsUi>>,
    real: Res<Time<Real>>,
) {
    nav.pressed = None;
    nav.back = false;
    nav.dir = None;
    let settings_open = settings.is_some_and(|s| s.open);
    if settings_open {
        nav.settings_cool = 3;
    } else if nav.settings_cool > 0 {
        nav.settings_cool -= 1;
    }
    nav.blocked = settings_open || nav.settings_cool > 0;
    let cursor = windows.single().ok().and_then(|w| w.cursor_position());
    let moved = match (cursor, nav.last_cursor) {
        (Some(a), Some(b)) => a.distance(b) > 0.5,
        (Some(_), None) => true,
        _ => false,
    };
    nav.last_cursor = cursor;
    if nav.blocked {
        return;
    }
    // focus housekeeping: lost entity -> requested / default / top-left
    if let Some(w) = nav.want_focus {
        if items.get(w).is_ok() {
            nav.focus = Some(w);
            nav.want_focus = None;
        }
    }
    if nav.focus.is_some_and(|f| items.get(f).is_err()) {
        nav.focus = None;
    }
    if nav.focus.is_none() {
        let mut best: Option<(Entity, f32)> = None;
        for (e, _, gt, _, def, vis) in &items {
            if !vis.get() {
                continue;
            }
            let p = gt.translation().truncate();
            let score = if def.is_some() { -1e9 } else { p.y * 4.0 + p.x };
            if best.is_none_or(|b| score < b.1) {
                best = Some((e, score));
            }
        }
        nav.focus = best.map(|b| b.0);
    }
    // mouse: hover follows only a moving cursor; a press activates
    for (e, i) in &changed {
        match i {
            Interaction::Pressed => {
                nav.focus = Some(e);
                nav.pressed = Some(e);
                nav.by_keys = false;
            }
            Interaction::Hovered if moved => {
                nav.focus = Some(e);
                nav.by_keys = false;
            }
            _ => {}
        }
    }
    if moved {
        if let Some((e, _, ..)) = items.iter().find(|(_, i, ..)| **i == Interaction::Hovered) {
            if nav.focus != Some(e) {
                nav.focus = Some(e);
                nav.by_keys = false;
            }
        }
    }
    // keys + pad
    let pad = |b: GamepadButton| pads.iter().any(|p| p.just_pressed(b));
    let mut dir = IVec2::ZERO;
    if keys.just_pressed(KeyCode::ArrowUp) || pad(GamepadButton::DPadUp) {
        dir.y = -1;
    }
    if keys.just_pressed(KeyCode::ArrowDown) || pad(GamepadButton::DPadDown) {
        dir.y = 1;
    }
    if keys.just_pressed(KeyCode::ArrowLeft) || pad(GamepadButton::DPadLeft) {
        dir.x = -1;
    }
    if keys.just_pressed(KeyCode::ArrowRight) || pad(GamepadButton::DPadRight) {
        dir.x = 1;
    }
    let tab = keys.just_pressed(KeyCode::Tab);
    nav.stick_cool = (nav.stick_cool - real.delta_secs()).max(0.0);
    if dir == IVec2::ZERO && nav.stick_cool <= 0.0 {
        if let Some(s) = pads.iter().map(|p| p.left_stick()).find(|s| s.length() > 0.6) {
            dir = if s.x.abs() > s.y.abs() { IVec2::new(s.x.signum() as i32, 0) } else { IVec2::new(0, -s.y.signum() as i32) };
            nav.stick_cool = 0.22;
        }
    }
    if dir != IVec2::ZERO || tab {
        nav.by_keys = true;
        let cur = nav.focus.and_then(|f| items.get(f).ok()).map(|(_, _, gt, ..)| gt.translation().truncate());
        if let Some(cur) = cur {
            let mut best: Option<(Entity, f32)> = None;
            let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
            for (e, _, gt, cn, _, vis) in &items {
                if Some(e) == nav.focus || !vis.get() || cn.size().x < 1.0 {
                    continue;
                }
                let d = gt.translation().truncate() - cur;
                let score = if tab {
                    // reading order (next / previous)
                    let key = d.y.signum() * 1e6 * f32::from(d.y.abs() > 4.0) + d.x;
                    if (key > 0.0) != shift || key == 0.0 {
                        continue;
                    }
                    key.abs()
                } else {
                    let dv = dir.as_vec2();
                    let along = d.dot(dv);
                    if along <= 2.0 {
                        continue;
                    }
                    let perp = (d - dv * along).length();
                    along + perp * 2.5
                };
                if best.is_none_or(|b| score < b.1) {
                    best = Some((e, score));
                }
            }
            if let Some((e, _)) = best {
                nav.focus = Some(e);
            } else if dir != IVec2::ZERO {
                nav.dir = Some(dir);
            }
        }
        if dir != IVec2::ZERO && nav.dir.is_none() {
            // codex pages also listen to the raw direction when focus moved inside the list
        }
    }
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) || keys.just_pressed(KeyCode::Space) || pad(GamepadButton::South) {
        nav.pressed = nav.focus;
        nav.by_keys = true;
    }
    if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::Backspace) || pad(GamepadButton::East) || mouse.just_pressed(MouseButton::Back) {
        nav.back = true;
    }
}

/// Hover / focus / press look for every `Nav` button: lighter fill + red outline on focus, red flash on press.
fn nav_style(nav: Res<NavState>, mut q: Query<(Entity, &Interaction, &BaseColor, &mut BackgroundColor, Option<&mut Outline>), With<Nav>>, mut commands: Commands) {
    for (e, i, base, mut bg, outline) in &mut q {
        let focused = nav.focus == Some(e);
        let c = if *i == Interaction::Pressed {
            RED
        } else if focused || *i == Interaction::Hovered {
            base.0.mix(&Color::WHITE, 0.45)
        } else {
            base.0
        };
        if bg.0 != c {
            bg.0 = c;
        }
        let want = if focused { Outline::new(Val::Px(4.0), Val::Px(2.0), RED) } else { Outline::new(Val::Px(0.0), Val::Px(0.0), Color::NONE) };
        match outline {
            Some(mut o) => {
                if o.width != want.width || o.color != want.color {
                    *o = want;
                }
            }
            None => {
                commands.entity(e).insert(want);
            }
        }
    }
}

/// A comic button: ink border, flat fill, lettering.
pub fn button(p: &mut ChildSpawnerCommands, label: &str, font: &Handle<Font>, size: f32, bg: Color, node: Node, extra: impl Bundle) -> Entity {
    p.spawn((Button, Nav, BaseColor(bg), Node { border: UiRect::all(Val::Px(3.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..node }, BorderColor(INK), BackgroundColor(bg), extra))
        .with_children(|b| {
            b.spawn(txt(font, label, size, INK));
        })
        .id()
}

// ------------------------------------------------------------------ state

/// What a menu button does.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Campaign,
    Range,
    Codex,
    Settings,
    Quit,
    Back,
    /// Campaign card: select (click again = launch).
    Select(u32),
    LaunchSelected,
    Launch(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    Title,
    Campaign,
    Codex,
}

/// Menu screen + selection + pending launch. Writer: menu.rs (FRONT). Readers: codex.rs (builds its pages when
/// `screen == Codex`, sets `screen = Title` on back).
#[derive(Resource, Default)]
pub struct MenuState {
    pub screen: Screen,
    shown: Option<Screen>,
    /// Selected campaign card (mission id or `RANGE_LEVEL_ID`).
    pub sel: u32,
    detail_shown: Option<u32>,
    pub error: Option<String>,
    frames: u32,
    shot_at: Option<u32>,
    launched: bool,
    open_settings_at_start: bool,
    /// Last launch request (dry runs in script mode).
    pub last_launch: Option<Vec<String>>,
    pub rebuild: bool,
}

#[derive(Component)]
struct MenuRoot;
#[derive(Component)]
struct DetailRoot;
#[derive(Component)]
struct LaunchLabel;
/// Campaign card of a level id (selection border restyled in place, no rebuild: focus and hover survive).
#[derive(Component)]
struct CardId(u32);

/// Card colour per board state (A2): never played = plain newsprint, attempted = amber, completed = green,
/// all objectives = gold.
pub fn card_color(s: CardState) -> Color {
    match s {
        CardState::NeverPlayed => Color::srgb(0.84, 0.82, 0.76),
        CardState::Attempted => Color::srgb(0.96, 0.63, 0.28),
        CardState::Completed => Color::srgb(0.50, 0.75, 0.45),
        CardState::AllObjectives => Color::srgb(0.99, 0.84, 0.20),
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

/// Era band colour for a card header (one hue per decade, as the comic's palette drifts).
pub fn era_color(year: u32) -> Color {
    match year {
        0..=1959 => Color::srgb(0.12, 0.38, 0.52),
        1960..=1969 => Color::srgb(0.74, 0.14, 0.12),
        1970..=1979 => Color::srgb(0.62, 0.34, 0.10),
        1980..=1989 => Color::srgb(0.66, 0.14, 0.46),
        1990..=1999 => Color::srgb(0.36, 0.22, 0.56),
        2000..=2009 => Color::srgb(0.20, 0.24, 0.30),
        _ => Color::srgb(0.10, 0.08, 0.10),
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

/// One stats line for a card (kept for tests / CORE tools).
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

/// Full stats rows for the dossier panel (every A2 field, player-facing labels).
pub fn stat_rows(m: &flow::MissionProgress) -> Vec<(&'static str, String)> {
    let dash = || "—".to_string();
    let played = m.attempts > 0;
    vec![
        ("BEST TIME", m.best_time_s.map_or_else(dash, mmss)),
        ("BEST SCORE", if played { m.best_score.to_string() } else { dash() }),
        ("ACCURACY", if played { format!("{:.0}%", m.accuracy * 100.0) } else { dash() }),
        ("KILLS", if played { m.kills.to_string() } else { dash() }),
        ("HEADSHOTS", if played { m.headshots.to_string() } else { dash() }),
        ("OBJECTIVES", if m.objectives_total > 0 { format!("{}/{}", m.objectives_done, m.objectives_total) } else { dash() }),
        ("DEATHS", m.deaths.to_string()),
        ("ATTEMPTS", m.attempts.to_string()),
        ("CLEARED", m.completions.to_string()),
        ("LAST PLAYED", if m.last_played > 0 { ymd(m.last_played) } else { "never".into() }),
    ]
}

/// Career tally across the campaign (cover strip).
pub fn tally(p: &flow::Progress) -> (u32, u32, u32, u32, u32) {
    let (mut cleared, mut gold, mut kills, mut hs, mut deaths) = (0, 0, 0, 0, 0);
    for c in CANON.iter() {
        let m = p.get(c.0);
        cleared += u32::from(m.completions > 0);
        gold += u32::from(m.state() == CardState::AllObjectives);
        kills += m.kills;
        hs += m.headshots;
        deaths += m.deaths;
    }
    (cleared, gold, kills, hs, deaths)
}

// ------------------------------------------------------------------ art (generated in code)

fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            data.extend_from_slice(&f(x, y));
        }
    }
    Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

fn rgb8(c: [f32; 3]) -> [u8; 4] {
    [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]
}

/// Halftone dot coverage at pixel (x, y) for tone 0..1 on a 45-degree lattice of `cell` px.
pub fn halftone(x: f32, y: f32, cell: f32, tone: f32) -> bool {
    let (u, v) = ((x + y) * std::f32::consts::FRAC_1_SQRT_2, (x - y) * std::f32::consts::FRAC_1_SQRT_2);
    let (fu, fv) = ((u / cell).fract() - 0.5, (v / cell).fract() - 0.5);
    let r = (tone.clamp(0.0, 1.0) / std::f32::consts::PI).sqrt();
    fu.abs().hypot(fv.abs()) < r
}

/// Sunburst + halftone + paper images for the cover and panels.
pub fn build_art(images: &mut Assets<Image>) -> MenuArt {
    let sun = img(640, 640, |x, y| {
        let (dx, dy) = (x as f32 - 320.0, y as f32 - 380.0);
        let a = dy.atan2(dx);
        let ray = ((a * 18.0 / std::f32::consts::PI).rem_euclid(2.0)) < 1.0;
        let r = dx.hypot(dy) / 460.0;
        let base = if ray { [0.99, 0.80, 0.16] } else { [0.99, 0.62, 0.12] };
        let dot = halftone(x as f32, y as f32, 9.0, (r - 0.35).max(0.0) * 0.55);
        rgb8(if dot { [0.85, 0.20, 0.10] } else { base })
    });
    let paper = img(640, 360, |x, y| {
        let n = ((x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) % 1000) as f32 / 1000.0;
        let dot = halftone(x as f32, y as f32, 7.0, 0.05 + 0.05 * (y as f32 / 360.0));
        let c = if dot { [0.86, 0.80, 0.68] } else { [0.95 - n * 0.02, 0.91 - n * 0.02, 0.80 - n * 0.02] };
        rgb8(c)
    });
    let dots = img(256, 256, |x, y| {
        let t = 0.15 + 0.45 * (x as f32 / 256.0);
        if halftone(x as f32, y as f32, 8.0, t) {
            [20, 18, 26, 70]
        } else {
            [0, 0, 0, 0]
        }
    });
    MenuArt { sunburst: images.add(sun), paper: images.add(paper), dots: images.add(dots) }
}

fn make_art(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(build_art(&mut images));
}

fn setup_menu(mut commands: Commands, mut st: ResMut<MenuState>, mut rt: Option<ResMut<super::input::InputRuntime>>) {
    commands.spawn((Camera2d, IsDefaultUiCamera, Name::new("menu camera")));
    if st.open_settings_at_start {
        if let Some(rt) = rt.as_deref_mut() {
            rt.open_settings_request = true;
        }
        st.open_settings_at_start = false;
    }
}

// ------------------------------------------------------------------ screens

fn root_node() -> Node {
    Node { width: Val::Px(DESIGN_W), height: Val::Px(DESIGN_H), flex_direction: FlexDirection::Column, ..default() }
}

/// Centred design canvas over the paper background (full window).
fn spawn_canvas(commands: &mut Commands, art: &MenuArt, f: impl FnOnce(&mut ChildSpawnerCommands)) {
    commands
        .spawn((MenuRoot, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(PAPER)))
        .with_children(|full| {
            full.spawn((ImageNode::new(art.paper.clone()).with_mode(NodeImageMode::Stretch), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
            full.spawn(root_node()).with_children(f);
        });
}

fn spawn_title(commands: &mut Commands, f: &Fonts, art: &MenuArt, progress: &ProgressRes, st: &MenuState, preview: Option<Handle<Image>>, featured: u32) {
    let (cleared, gold, kills, hs, deaths) = tally(&progress.progress);
    let range = progress.progress.get(RANGE_LEVEL_ID);
    let fm = missions::mission(featured);
    spawn_canvas(commands, art, |root| {
        // masthead
        root.spawn((Node { height: Val::Px(150.0), flex_shrink: 0.0, margin: UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(18.0), Val::Px(0.0)), border: UiRect::all(Val::Px(5.0)), align_items: AlignItems::Center, padding: UiRect::horizontal(Val::Px(18.0)), ..default() }, BorderColor(INK), BackgroundColor(RED)))
            .with_children(|m| {
                m.spawn((Node { flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(3.0)), padding: UiRect::all(Val::Px(6.0)), margin: UiRect::right(Val::Px(18.0)), align_items: AlignItems::Center, ..default() }, BorderColor(INK), BackgroundColor(CREAM)))
                    .with_children(|b| {
                        b.spawn(txt(&f.title, "No. 11", 30.0, INK));
                        b.spawn(txt(&f.bold, "1954-2014", 14.0, INK));
                        b.spawn(txt(&f.title, "12¢", 26.0, RED));
                    });
                m.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, ..default() }).with_children(|t| {
                    t.spawn(inked(&f.title, "COMBAT OPERATION", 104.0, YELLOW, 6.0));
                    t.spawn(txt(&f.bold, "A SECRET-AGENT COMIC IN ELEVEN ISSUES · SIXTY YEARS OF DIRTY TRICKS", 18.0, CREAM));
                });
                m.spawn((Node { width: Val::Px(120.0), height: Val::Px(120.0), border: UiRect::all(Val::Px(4.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, flex_direction: FlexDirection::Column, ..default() }, BorderColor(INK), BorderRadius::all(Val::Px(60.0)), BackgroundColor(YELLOW)))
                    .with_children(|s| {
                        s.spawn(txt(&f.title, "C.O.D.", 28.0, INK));
                        s.spawn(txt(&f.bold, "COMICS", 14.0, INK));
                        s.spawn(txt(&f.bold, "GROUP", 14.0, INK));
                    });
            });
        // body: menu column + cover art
        root.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, min_height: Val::Px(0.0), margin: UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(14.0), Val::Px(0.0)), ..default() }).with_children(|row| {
            row.spawn(Node { flex_direction: FlexDirection::Column, width: Val::Px(470.0), margin: UiRect::right(Val::Px(20.0)), ..default() }).with_children(|col| {
                let entries: [(&str, String, MenuAction, Color); 5] = [
                    ("CAMPAIGN", format!("11 missions · {cleared} cleared · {gold} gold"), MenuAction::Campaign, YELLOW),
                    ("SHOOTING RANGE", format!("every gun on one table · {} visits", range.attempts), MenuAction::Range, CREAM),
                    ("CODEX", "who's who in the spy trade".into(), MenuAction::Codex, CREAM),
                    ("SETTINGS", "keys, pad and picture".into(), MenuAction::Settings, CREAM),
                    ("QUIT", "back to real life (boring)".into(), MenuAction::Quit, CREAM),
                ];
                for (i, (label, sub, action, bg)) in entries.into_iter().enumerate() {
                    if action == MenuAction::Settings && front_off() {
                        continue;
                    }
                    let mut e = col.spawn((
                        Button,
                        Nav,
                        action,
                        BaseColor(bg),
                        Node { flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(4.0)), padding: UiRect::new(Val::Px(16.0), Val::Px(10.0), Val::Px(2.0), Val::Px(5.0)), margin: UiRect::bottom(Val::Px(12.0)), ..default() },
                        BorderColor(INK),
                        BackgroundColor(bg),
                        BoxShadow::new(INK, Val::Px(6.0), Val::Px(6.0), Val::Px(0.0), Val::Px(0.0)),
                    ));
                    if i == 0 {
                        e.insert(NavDefault);
                    }
                    e.with_children(|b| {
                        b.spawn(txt(&f.title, label, 38.0, INK));
                        b.spawn(txt(&f.bold, sub, 15.0, INK));
                    });
                }
                if let Some(flow::LoadOutcome::Reset(bak)) = &progress.outcome {
                    col.spawn(txt(&f.bold, format!("Save file was unreadable: kept as {}", bak.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()), 14.0, RED));
                }
                if let Some(e) = &st.error {
                    col.spawn(txt(&f.bold, e.clone(), 16.0, RED));
                }
            });
            // cover art panel
            row.spawn((Node { flex_grow: 1.0, border: UiRect::all(Val::Px(5.0)), overflow: Overflow::clip(), ..default() }, BorderColor(INK), BackgroundColor(YELLOW), BoxShadow::new(INK, Val::Px(8.0), Val::Px(8.0), Val::Px(0.0), Val::Px(0.0))))
                .with_children(|art_p| {
                    art_p.spawn((ImageNode::new(art.sunburst.clone()).with_mode(NodeImageMode::Stretch), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
                    if let Some(h) = preview {
                        art_p.spawn((ImageNode::new(h).with_mode(NodeImageMode::Stretch), Node { position_type: PositionType::Absolute, left: Val::Px(150.0), top: Val::Px(0.0), width: Val::Px(400.0), height: Val::Px(400.0), ..default() }));
                    }
                    // speech balloon
                    art_p.spawn((
                        Node { position_type: PositionType::Absolute, left: Val::Px(18.0), top: Val::Px(18.0), width: Val::Px(250.0), padding: UiRect::all(Val::Px(10.0)), border: UiRect::all(Val::Px(3.0)), ..default() },
                        BorderColor(INK),
                        BorderRadius::all(Val::Px(26.0)),
                        BackgroundColor(Color::WHITE),
                    ))
                    .with_children(|b| {
                        b.spawn(txt(&f.bold, featured_line(featured), 17.0, INK));
                    });
                    // caption box
                    if let Some(m) = &fm {
                        art_p.spawn((
                            Node { position_type: PositionType::Absolute, right: Val::Px(14.0), bottom: Val::Px(14.0), padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)), border: UiRect::all(Val::Px(3.0)), flex_direction: FlexDirection::Column, ..default() },
                            BorderColor(INK),
                            BackgroundColor(CREAM),
                        ))
                        .with_children(|c| {
                            c.spawn(txt(&f.title, format!("FEATURING {}", m.agent_name.to_uppercase()), 24.0, INK));
                            c.spawn(txt(&f.type_, format!("Operation {} · {}, {}", m.codename, m.city, m.year), 14.0, INK));
                        });
                    }
                });
        });
        // tally + hint strip
        root.spawn((Node { height: Val::Px(42.0), flex_shrink: 0.0, margin: UiRect::new(Val::Px(24.0), Val::Px(24.0), Val::Px(10.0), Val::Px(14.0)), border: UiRect::all(Val::Px(3.0)), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, padding: UiRect::horizontal(Val::Px(12.0)), ..default() }, BorderColor(INK), BackgroundColor(INK)))
            .with_children(|s| {
                s.spawn(txt(&f.title, format!("CLEARED {cleared}/11  ·  ALL OBJECTIVES {gold}  ·  KILLS {kills}  ·  HEADSHOTS {hs}  ·  DEATHS {deaths}"), 22.0, YELLOW));
                s.spawn(txt(&f.bold, "MOUSE: CLICK  ·  KEYS: ARROWS + ENTER, ESC  ·  PAD: A / B", 14.0, CREAM));
            });
    });
}

/// The cover balloon for the featured agent (comic voice).
pub fn featured_line(mission: u32) -> &'static str {
    match mission {
        1 => "\"Snow, ravens and a castle full of traitors. Pack the white coat.\"",
        2 => "\"Champagne on the Riviera. Somebody else is paying. Somebody else is lying.\"",
        3 => "\"A mine with no mine and a beam over the bay. Naturally I'm invited.\"",
        4 => "\"Dinner jacket, yacht, a shark called Le Requin. Tuesday.\"",
        5 => "\"Wagon Seven. Fog. Dogs. I hate trains.\"",
        6 => "\"Marseille, a silver case, and every forger on the quay wants it.\"",
        7 => "\"Rain, coffee and a colonel who forgot he lost.\"",
        8 => "\"Silent night at Halcyon Tower. It won't stay silent.\"",
        9 => "\"Glass atrium, dirty money, clean shoes.\"",
        10 => "\"Rooftops of the White City. The programme is closed. I'm not.\"",
        _ => "\"Eleven missions. Sixty years. One very tired tuxedo.\"",
    }
}

fn spawn_campaign(commands: &mut Commands, f: &Fonts, art: &MenuArt, progress: &ProgressRes, st: &MenuState) {
    spawn_canvas(commands, art, |root| {
        // top bar
        root.spawn(Node { height: Val::Px(70.0), margin: UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::Px(12.0), Val::Px(6.0)), align_items: AlignItems::Center, ..default() }).with_children(|bar| {
            button(bar, "< BACK", &f.title, 28.0, CREAM, Node { width: Val::Px(120.0), height: Val::Px(52.0), margin: UiRect::right(Val::Px(18.0)), ..default() }, MenuAction::Back);
            bar.spawn(inked(&f.title, "CAMPAIGN BOARD", 58.0, RED, 4.0));
            bar.spawn(Node { flex_grow: 1.0, ..default() });
            for s in [CardState::NeverPlayed, CardState::Attempted, CardState::Completed, CardState::AllObjectives] {
                bar.spawn((Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), margin: UiRect::left(Val::Px(6.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor(INK), BackgroundColor(card_color(s))))
                    .with_children(|c| {
                        c.spawn(txt(&f.title, state_label(s), 16.0, INK));
                    });
            }
        });
        root.spawn(Node { flex_grow: 1.0, min_height: Val::Px(0.0), margin: UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::Px(0.0), Val::Px(16.0)), ..default() }).with_children(|row| {
            // card grid 4 x 3
            row.spawn(Node { width: Val::Px(808.0), flex_shrink: 0.0, flex_wrap: FlexWrap::Wrap, align_content: AlignContent::FlexStart, ..default() }).with_children(|grid| {
                for c in CANON.iter() {
                    mission_card(grid, f, c.0, progress, st);
                }
                range_card(grid, f, progress, st);
            });
            // dossier
            row.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, min_width: Val::Px(0.0), flex_direction: FlexDirection::Column, margin: UiRect::left(Val::Px(14.0)), ..default() }).with_children(|col| {
                col.spawn((DetailRoot, Node { flex_grow: 1.0, flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(4.0)), padding: UiRect::all(Val::Px(12.0)), overflow: Overflow::clip(), ..default() }, BorderColor(INK), BackgroundColor(CREAM), BoxShadow::new(INK, Val::Px(6.0), Val::Px(6.0), Val::Px(0.0), Val::Px(0.0))));
                col.spawn((
                    Button,
                    Nav,
                    MenuAction::LaunchSelected,
                    BaseColor(RED),
                    Node { height: Val::Px(62.0), margin: UiRect::top(Val::Px(12.0)), border: UiRect::all(Val::Px(4.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                    BorderColor(INK),
                    BackgroundColor(RED),
                    BoxShadow::new(INK, Val::Px(6.0), Val::Px(6.0), Val::Px(0.0), Val::Px(0.0)),
                ))
                .with_children(|b| {
                    b.spawn((LaunchLabel, inked(&f.title, launch_label(st.sel), 36.0, YELLOW, 3.0)));
                });
            });
        });
    });
}

pub fn launch_label(sel: u32) -> String {
    if sel == RANGE_LEVEL_ID {
        "OPEN THE RANGE  >>".into()
    } else {
        format!("LAUNCH MISSION {sel}  >>")
    }
}

const CARD_W: f32 = 194.0;
const CARD_H: f32 = 196.0;

fn mission_card(grid: &mut ChildSpawnerCommands, f: &Fonts, id: u32, progress: &ProgressRes, st: &MenuState) {
    let m = progress.progress.get(id);
    let state = m.state();
    let canon = CANON.iter().find(|c| c.0 == id);
    let year = canon.map_or(0, |c| c.1);
    let (codename, city) = missions::mission(id).map_or((String::new(), String::new()), |d| (d.codename, d.city));
    let bg = card_color(state);
    let selected = st.sel == id;
    let mut e = grid.spawn((
        Button,
        Nav,
        MenuAction::Select(id),
        CardId(id),
        BaseColor(bg),
        Node { width: Val::Px(CARD_W), height: Val::Px(CARD_H), margin: UiRect::all(Val::Px(4.0)), flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(if selected { 6.0 } else { 3.0 })), overflow: Overflow::clip(), ..default() },
        BorderColor(if selected { RED } else { INK }),
        BackgroundColor(bg),
    ));
    if selected {
        e.insert(NavDefault);
    }
    e.with_children(|card| {
        card.spawn((Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)), justify_content: JustifyContent::SpaceBetween, ..default() }, BackgroundColor(era_color(year)))).with_children(|h| {
            h.spawn(txt(&f.title, format!("#{id}"), 24.0, CREAM));
            h.spawn(txt(&f.title, year.to_string(), 24.0, YELLOW));
        });
        card.spawn(Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)), ..default() }).with_children(|b| {
            b.spawn(txt(&f.title, codename, 30.0, INK));
            b.spawn(txt(&f.bold, city, 14.0, INK));
            b.spawn((txt(&f.marker, state_label(state), 15.0, if state == CardState::NeverPlayed { GREY } else { RED }), Node { margin: UiRect::vertical(Val::Px(2.0)), ..default() }));
            if m.attempts == 0 {
                b.spawn(txt(&f.text, "No dossier yet.", 13.0, INK));
            } else {
                b.spawn(txt(&f.bold, format!("{}  ·  {} pts", m.best_time_s.map_or("--:--".into(), mmss), m.best_score), 13.0, INK));
                b.spawn(txt(&f.text, format!("acc {:.0}%  K {}  HS {}", m.accuracy * 100.0, m.kills, m.headshots), 13.0, INK));
                b.spawn(txt(&f.text, format!("obj {}/{}  deaths {}", m.objectives_done, m.objectives_total, m.deaths), 13.0, INK));
                b.spawn(txt(&f.text, format!("last {}", ymd(m.last_played)), 12.0, INK));
            }
        });
    });
}

fn range_card(grid: &mut ChildSpawnerCommands, f: &Fonts, progress: &ProgressRes, st: &MenuState) {
    let m = progress.progress.get(RANGE_LEVEL_ID);
    let selected = st.sel == RANGE_LEVEL_ID;
    grid.spawn((
        Button,
        Nav,
        MenuAction::Select(RANGE_LEVEL_ID),
        CardId(RANGE_LEVEL_ID),
        BaseColor(CYAN),
        Node { width: Val::Px(CARD_W), height: Val::Px(CARD_H), margin: UiRect::all(Val::Px(4.0)), flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(if selected { 6.0 } else { 3.0 })), overflow: Overflow::clip(), ..default() },
        BorderColor(if selected { RED } else { INK }),
        BackgroundColor(CYAN),
    ))
    .with_children(|card| {
        card.spawn((Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)), ..default() }, BackgroundColor(INK))).with_children(|h| {
            h.spawn(txt(&f.title, "TRAINING", 24.0, YELLOW));
        });
        card.spawn(Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)), ..default() }).with_children(|b| {
            b.spawn(txt(&f.title, "SHOOTING RANGE", 28.0, INK));
            b.spawn(txt(&f.bold, "10 · 25 · 50 · 100 m", 14.0, INK));
            b.spawn(txt(&f.text, "Every gun on one table. No objectives, no excuses.", 13.0, INK));
            b.spawn(txt(&f.bold, format!("visits {}", m.attempts), 13.0, INK));
            if m.last_played > 0 {
                b.spawn(txt(&f.text, format!("last {}", ymd(m.last_played)), 12.0, INK));
            }
        });
    });
}

/// Dossier panel for the selected card (rebuilt only when the selection changes).
fn spawn_detail(p: &mut ChildSpawnerCommands, f: &Fonts, sel: u32, progress: &ProgressRes) {
    let m = progress.progress.get(sel);
    if sel == RANGE_LEVEL_ID {
        p.spawn(inked(&f.title, "THE RANGE", 44.0, YELLOW, 3.0));
        p.spawn(txt(&f.type_, "Training ground · open all hours", 15.0, INK));
        p.spawn((txt(&f.text, "Every weapon in the armoury laid out on a long table. Pop-up targets at 10, 25, 50 and 100 metres, a timer course and a scoreboard that does not care about your feelings. Esc or M takes you back to this board.", 16.0, INK), Node { margin: UiRect::vertical(Val::Px(10.0)), ..default() }));
        stats_table(p, f, &m);
        return;
    }
    let Some(d) = missions::mission(sel) else { return };
    let state = m.state();
    p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|h| {
        h.spawn(inked(&f.title, format!("OPERATION {}", d.codename), 40.0, YELLOW, 3.0));
        h.spawn((Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor(INK), BackgroundColor(card_color(state)))).with_children(|s| {
            s.spawn(txt(&f.title, state_label(state), 15.0, INK));
        });
    });
    p.spawn(txt(&f.bold, format!("\"{}\"", d.title), 17.0, INK));
    p.spawn(txt(&f.type_, format!("{}, {} · {} · {}", d.city, d.country, d.year, missions::conditions_line(&d)), 13.0, INK));
    p.spawn(txt(&f.type_, format!("Agent {} · {}", d.agent_name, d.agent_matricule), 13.0, INK));
    if let Some(b) = d.briefing.first() {
        let short: String = if b.chars().count() > 190 { format!("{}…", b.chars().take(188).collect::<String>()) } else { b.clone() };
        p.spawn((txt(&f.text, short, 14.0, INK), Node { margin: UiRect::vertical(Val::Px(6.0)), ..default() }));
    }
    p.spawn(txt(&f.title, "OBJECTIVES", 22.0, RED));
    let specs = missions::objective_specs(sel);
    let done = m.objectives_done as usize;
    for (i, o) in specs.iter().enumerate() {
        // The save keeps the best run's count, not which ones: tick the first N of the best run.
        let ticked = i < done;
        p.spawn(Node { align_items: AlignItems::Center, margin: UiRect::vertical(Val::Px(1.0)), ..default() }).with_children(|r| {
            r.spawn((Node { width: Val::Px(14.0), height: Val::Px(14.0), border: UiRect::all(Val::Px(2.0)), margin: UiRect::right(Val::Px(7.0)), ..default() }, BorderColor(INK), BackgroundColor(if ticked { RED } else { Color::WHITE })));
            r.spawn(txt(&f.bold, o.label.to_string(), 14.0, INK));
            if o.optional {
                r.spawn((txt(&f.text, "  (optional)", 12.0, GREY), Node::default()));
            }
        });
    }
    p.spawn(Node { height: Val::Px(6.0), ..default() });
    stats_table(p, f, &m);
}

fn stats_table(p: &mut ChildSpawnerCommands, f: &Fonts, m: &flow::MissionProgress) {
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|t| {
        for (k, v) in stat_rows(m) {
            t.spawn(Node { width: Val::Percent(50.0), justify_content: JustifyContent::SpaceBetween, padding: UiRect::new(Val::Px(0.0), Val::Px(10.0), Val::Px(1.0), Val::Px(1.0)), ..default() }).with_children(|r| {
                r.spawn(txt(&f.title, k, 16.0, GREY));
                r.spawn(txt(&f.bold, v, 15.0, INK));
            });
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn refresh_screen(
    mut commands: Commands,
    mut st: ResMut<MenuState>,
    assets: Res<AssetServer>,
    progress: Res<ProgressRes>,
    art: Option<Res<MenuArt>>,
    roots: Query<Entity, With<MenuRoot>>,
    mut nav: ResMut<NavState>,
    mut preview: Option<ResMut<super::codex::CodexPreview>>,
) {
    let Some(art) = art else { return };
    if st.shown == Some(st.screen) && !progress.is_changed() && !st.rebuild {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    st.detail_shown = None;
    st.rebuild = false;
    nav.focus = None;
    let f = Fonts::load(&assets);
    // featured agent: the latest played mission, else mission 1
    let featured = CANON.iter().map(|c| c.0).max_by_key(|id| progress.progress.get(*id).last_played).filter(|id| progress.progress.get(*id).last_played > 0).unwrap_or(1);
    if let Some(p) = preview.as_deref_mut() {
        if st.screen == Screen::Title {
            p.want = Some(format!("agent_m{featured}"));
        }
    }
    match st.screen {
        Screen::Title => spawn_title(&mut commands, &f, &art, &progress, &st, preview.as_ref().map(|p| p.image.clone()), featured),
        Screen::Campaign => spawn_campaign(&mut commands, &f, &art, &progress, &st),
        Screen::Codex => {} // codex.rs builds its own root
    }
    st.shown = Some(st.screen);
}

fn card_style(st: Res<MenuState>, mut cards: Query<(&CardId, &mut Node, &mut BorderColor)>) {
    if st.screen != Screen::Campaign {
        return;
    }
    for (c, mut n, mut b) in &mut cards {
        let sel = c.0 == st.sel;
        let w = Val::Px(if sel { 6.0 } else { 3.0 });
        if n.border.left != w {
            n.border = UiRect::all(w);
        }
        let col = if sel { RED } else { INK };
        if b.0 != col {
            b.0 = col;
        }
    }
}

fn refresh_detail(mut commands: Commands, mut st: ResMut<MenuState>, assets: Res<AssetServer>, progress: Res<ProgressRes>, roots: Query<(Entity, Option<&Children>), With<DetailRoot>>, mut labels: Query<&mut Text, With<LaunchLabel>>) {
    if st.screen != Screen::Campaign || st.detail_shown == Some(st.sel) {
        return;
    }
    let Ok((root, children)) = roots.single() else { return };
    if let Some(ch) = children {
        for c in ch.iter() {
            commands.entity(c).despawn();
        }
    }
    let f = Fonts::load(&assets);
    let sel = st.sel;
    commands.entity(root).with_children(|p| spawn_detail(p, &f, sel, &progress));
    for mut t in &mut labels {
        t.0 = launch_label(sel);
    }
    st.detail_shown = Some(sel);
}

// ------------------------------------------------------------------ actions

fn dry_run() -> bool {
    std::env::var("CO_MENU_SCRIPT").is_ok_and(|s| !s.is_empty()) || std::env::var("CO_MENU_DRYRUN").is_ok_and(|v| v == "1")
}

fn act(a: MenuAction, st: &mut MenuState, args: &Args, exit: &mut EventWriter<AppExit>, env: &[(&str, String)], rt: Option<&mut super::input::InputRuntime>) {
    match a {
        MenuAction::Campaign => st.screen = Screen::Campaign,
        MenuAction::Codex => st.screen = Screen::Codex,
        MenuAction::Back => {
            if st.screen != Screen::Title {
                st.screen = Screen::Title;
            }
        }
        MenuAction::Settings => {
            if let Some(rt) = rt {
                rt.open_settings_request = true;
            }
        }
        MenuAction::Quit => {
            if dry_run() {
                info!("[menu] DRY-RUN quit");
                st.last_launch = Some(vec!["quit".into()]);
                return;
            }
            exit.write(AppExit::Success);
        }
        MenuAction::Select(id) => {
            if st.sel == id {
                act(MenuAction::Launch(id), st, args, exit, env, None);
            } else {
                st.sel = id;
            }
        }
        MenuAction::LaunchSelected => {
            let id = st.sel;
            act(MenuAction::Launch(id), st, args, exit, env, None);
        }
        MenuAction::Range => act(MenuAction::Launch(RANGE_LEVEL_ID), st, args, exit, env, None),
        MenuAction::Launch(id) => {
            if st.launched {
                return;
            }
            let la = flow::launch_args(id);
            if dry_run() && std::env::var("CO_FLOW_TEST").is_err() {
                info!("[menu] DRY-RUN launch {la:?}");
                st.last_launch = Some(la);
                return;
            }
            match flow::relaunch(&la, &args.passthrough, env) {
                Ok(pid) => {
                    info!("[menu] launched {la:?} as pid {pid}");
                    st.launched = true;
                    st.last_launch = Some(la);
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

fn menu_actions(nav: Res<NavState>, actions: Query<&MenuAction>, mut st: ResMut<MenuState>, args: Res<Args>, mut exit: EventWriter<AppExit>, mut rt: Option<ResMut<super::input::InputRuntime>>) {
    if nav.blocked {
        return;
    }
    if let Some(a) = nav.pressed.and_then(|e| actions.get(e).ok()) {
        act(*a, &mut st, &args, &mut exit, &[], rt.as_deref_mut());
    } else if nav.back && st.screen == Screen::Campaign {
        act(MenuAction::Back, &mut st, &args, &mut exit, &[], None);
    }
    // keyboard focus on a card selects it (the dossier follows the keys; the mouse selects by clicking)
    if st.screen == Screen::Campaign && nav.by_keys {
        if let Some(MenuAction::Select(id)) = nav.focus.and_then(|e| actions.get(e).ok()).copied() {
            if st.sel != id {
                st.sel = id;
            }
        }
    }
}

fn menu_keys(keys: Res<ButtonInput<KeyCode>>, mut nav: ResMut<NavState>, mut st: ResMut<MenuState>, args: Res<Args>, mut exit: EventWriter<AppExit>, actions: Query<(Entity, &MenuAction)>) {
    if nav.blocked {
        return;
    }
    const DIGITS: [KeyCode; 11] =
        [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9, KeyCode::Digit0, KeyCode::Minus];
    let mut a = None;
    if st.screen == Screen::Campaign {
        a = DIGITS.iter().position(|k| keys.just_pressed(*k)).map(|i| MenuAction::Launch(i as u32 + 1));
        if keys.just_pressed(KeyCode::KeyG) {
            a = Some(MenuAction::Launch(RANGE_LEVEL_ID));
        }
    }
    if keys.just_pressed(KeyCode::KeyC) && st.screen != Screen::Codex {
        a = Some(MenuAction::Codex);
    }
    // Esc on the cover moves the focus to QUIT (a second Enter quits): no accidental exits.
    if nav.back && st.screen == Screen::Title {
        if let Some((e, _)) = actions.iter().find(|(_, a)| **a == MenuAction::Quit) {
            nav.focus = Some(e);
            nav.by_keys = true;
        }
    }
    if let Some(a) = a {
        act(a, &mut st, &args, &mut exit, &[], None);
    }
}

// ------------------------------------------------------------------ QA hooks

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
    // 60 frames: fonts loaded, the UI laid out and the preview turned a little.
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
        act(MenuAction::Launch(mission), &mut st, &args, &mut exit, &env, None);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Move(Vec2),
    Click,
    /// Mouse button held (drag) / released.
    Down,
    Up,
    Key(KeyCode),
    Wheel(f32),
    Wait(u32),
    Shot(String),
    Quit,
}

/// Parse a click-path script (`;` or newline separated).
pub fn parse_script(s: &str) -> Vec<Step> {
    let key = |n: &str| -> Option<KeyCode> {
        Some(match n {
            "Escape" | "Esc" => KeyCode::Escape,
            "Enter" => KeyCode::Enter,
            "Space" => KeyCode::Space,
            "Tab" => KeyCode::Tab,
            "Backspace" => KeyCode::Backspace,
            "ArrowUp" | "Up" => KeyCode::ArrowUp,
            "ArrowDown" | "Down" => KeyCode::ArrowDown,
            "ArrowLeft" | "Left" => KeyCode::ArrowLeft,
            "ArrowRight" | "Right" => KeyCode::ArrowRight,
            "KeyC" => KeyCode::KeyC,
            "PageUp" => KeyCode::PageUp,
            "PageDown" => KeyCode::PageDown,
            _ => return None,
        })
    };
    s.split([';', '\n'])
        .filter_map(|t| {
            let t = t.trim();
            let (k, v) = t.split_once(':').unwrap_or((t, ""));
            Some(match k {
                "move" => {
                    let (x, y) = v.split_once(',')?;
                    Step::Move(Vec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
                }
                "click" => Step::Click,
                "down" => Step::Down,
                "up" => Step::Up,
                "key" => Step::Key(key(v.trim())?),
                "wheel" => Step::Wheel(v.trim().parse().ok()?),
                "wait" => Step::Wait(v.trim().parse().ok()?),
                "shot" => Step::Shot(v.trim().to_string()),
                "quit" => Step::Quit,
                _ => return None,
            })
        })
        .collect()
}

/// `CO_MENU_SCRIPT` runner state.
#[derive(Resource, Default)]
pub struct MenuScript {
    steps: Vec<Step>,
    loaded: bool,
    i: usize,
    wait: u32,
    release_mouse: bool,
    release_key: Option<KeyCode>,
    pending: Option<Step>,
    shot_wait: Option<(std::path::PathBuf, u32)>,
    trace: Vec<String>,
    frames: u32,
}

fn script_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("CO_MENU_SHOT_DIR").unwrap_or_else(|_| "artifacts/qa-wave5/FRONT".into()))
}

/// PreUpdate (after input, before UI focus): applies the pending step's cursor / button / key / wheel.
fn script_inject(mut sc: ResMut<MenuScript>, mut windows: Query<&mut Window, With<PrimaryWindow>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut keys: ResMut<ButtonInput<KeyCode>>, mut wheel: EventWriter<MouseWheel>, scale: Res<UiScale>) {
    if !sc.loaded {
        sc.loaded = true;
        if front_off() {
            return;
        }
        if let Ok(s) = std::env::var("CO_MENU_SCRIPT") {
            let text = std::fs::read_to_string(&s).unwrap_or(s);
            sc.steps = parse_script(&text);
            info!("[menu-script] {} steps", sc.steps.len());
        }
    }
    if sc.release_mouse {
        mouse.release(MouseButton::Left);
        sc.release_mouse = false;
    }
    if let Some(k) = sc.release_key.take() {
        keys.release(k);
    }
    let Some(step) = sc.pending.take() else { return };
    let Ok(mut w) = windows.single_mut() else { return };
    match step {
        Step::Move(p) => {
            // design coords -> logical: the canvas is centred and scaled by UiScale
            let (ww, wh) = (w.width(), w.height());
            let s = scale.0;
            let off = Vec2::new((ww - DESIGN_W * s) * 0.5, (wh - DESIGN_H * s) * 0.5);
            let logical = off + p * s;
            let sf = w.scale_factor() as f64;
            w.set_physical_cursor_position(Some(bevy::math::DVec2::new(logical.x as f64 * sf, logical.y as f64 * sf)));
        }
        Step::Click => {
            mouse.press(MouseButton::Left);
            sc.release_mouse = true;
        }
        Step::Down => mouse.press(MouseButton::Left),
        Step::Up => mouse.release(MouseButton::Left),
        Step::Key(k) => {
            keys.press(k);
            sc.release_key = Some(k);
        }
        Step::Wheel(dy) => {
            wheel.write(MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y: dy, window: Entity::PLACEHOLDER });
        }
        _ => {}
    }
}

/// Update: advances the script one step when the previous one settled; logs the state after each step.
#[allow(clippy::too_many_arguments)]
fn script_step(
    mut commands: Commands,
    mut sc: ResMut<MenuScript>,
    st: Res<MenuState>,
    nav: Res<NavState>,
    names: Query<&Children>,
    texts: Query<&Text>,
    settings: Option<Res<super::settings::SettingsUi>>,
    codex: Option<Res<super::codex::CodexState>>,
    preview: Option<Res<super::codex::CodexPreview>>,
    mut exit: EventWriter<AppExit>,
) {
    if sc.steps.is_empty() {
        return;
    }
    sc.frames += 1;
    if sc.frames < 45 {
        return; // fonts + first layout
    }
    if let Some((png, at)) = sc.shot_wait.clone() {
        if !(png.exists() && sc.frames >= at + 10 || sc.frames >= at + 300) {
            return;
        }
        sc.shot_wait = None;
    }
    if sc.wait > 0 {
        sc.wait -= 1;
        return;
    }
    // label of the focused button (first text child)
    // label of the focused button: first Text among its children / grandchildren, in order
    let focus_label = nav
        .focus
        .and_then(|e| names.get(e).ok())
        .and_then(|ch| ch.iter().find_map(|c| texts.get(c).ok().map(|t| t.0.clone()).or_else(|| names.get(c).ok().and_then(|g| g.iter().find_map(|x| texts.get(x).ok().map(|t| t.0.clone()))))))
        .unwrap_or_default();
    if sc.i > 0 {
        let line = format!(
            "{{\"step\":{},\"cmd\":{:?},\"screen\":\"{:?}\",\"sel\":{},\"focus\":{:?},\"settings_open\":{},\"codex_page\":{:?},\"preview_yaw\":{:.3},\"last_launch\":{:?}}}",
            sc.i - 1,
            format!("{:?}", sc.steps[sc.i - 1]),
            st.screen,
            st.sel,
            focus_label,
            settings.as_ref().is_some_and(|s| s.open),
            codex.as_ref().map(|c| c.page_id()).unwrap_or_default(),
            preview.as_ref().map_or(0.0, |p| p.yaw),
            st.last_launch.as_ref().map(|l| l.join(" ")).unwrap_or_default()
        );
        info!("[menu-script] {line}");
        sc.trace.push(line);
    }
    if sc.i >= sc.steps.len() {
        let dir = script_dir();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("script_trace.json"), format!("[\n{}\n]\n", sc.trace.join(",\n")));
        info!("[menu-script] DONE {} steps -> {}", sc.trace.len(), dir.join("script_trace.json").display());
        sc.steps.clear();
        exit.write(AppExit::Success);
        return;
    }
    let step = sc.steps[sc.i].clone();
    sc.i += 1;
    match step {
        Step::Wait(n) => sc.wait = n,
        Step::Shot(name) => {
            let dir = script_dir();
            let _ = std::fs::create_dir_all(&dir);
            let png = dir.join(&name);
            let _ = std::fs::remove_file(&png);
            commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(png.clone()));
            sc.shot_wait = Some((png, sc.frames));
        }
        Step::Quit => {
            sc.i = sc.steps.len();
        }
        other => {
            sc.pending = Some(other);
            sc.wait = 6; // let picking + the rebuild settle
        }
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

    #[test]
    fn dossier_rows_cover_every_a2_field() {
        let m = flow::MissionProgress { attempts: 3, completions: 1, best_time_s: Some(185.0), best_score: 900, accuracy: 0.42, kills: 7, headshots: 2, objectives_done: 3, objectives_total: 4, deaths: 2, last_played: 1_798_329_600 };
        let rows = stat_rows(&m);
        let labels: Vec<&str> = rows.iter().map(|r| r.0).collect();
        for want in ["BEST TIME", "BEST SCORE", "ACCURACY", "KILLS", "HEADSHOTS", "OBJECTIVES", "DEATHS", "LAST PLAYED"] {
            assert!(labels.contains(&want), "{want}");
        }
        let get = |k: &str| rows.iter().find(|r| r.0 == k).unwrap().1.clone();
        assert_eq!(get("BEST TIME"), "3:05");
        assert_eq!(get("ACCURACY"), "42%");
        assert_eq!(get("OBJECTIVES"), "3/4");
        assert_eq!(get("LAST PLAYED"), "2026-12-27");
        let empty = stat_rows(&flow::MissionProgress::default());
        assert_eq!(empty.iter().find(|r| r.0 == "LAST PLAYED").unwrap().1, "never");
    }

    #[test]
    fn script_parser_and_era_colours() {
        let s = parse_script("move:100,200; click; key:Escape\nwait:5;shot:a.png;wheel:-3;quit;bogus");
        assert_eq!(s, vec![Step::Move(Vec2::new(100.0, 200.0)), Step::Click, Step::Key(KeyCode::Escape), Step::Wait(5), Step::Shot("a.png".into()), Step::Wheel(-3.0), Step::Quit]);
        let years: Vec<u32> = CANON.iter().map(|c| c.1).collect();
        let mut cols: Vec<String> = years.iter().map(|y| format!("{:?}", era_color(*y))).collect();
        cols.dedup();
        assert!(cols.len() >= 6, "one hue per decade: {cols:?}");
        // dot centres sit at u = v = cell / 2 on the 45-degree lattice
        assert!(halftone(4.0 * std::f32::consts::SQRT_2, 0.0, 8.0, 0.3) && !halftone(0.0, 0.0, 8.0, 0.3));
    }
}
