//! INPUT lane. Devices -> `PlayerIntent` through rebindable `co_input::Bindings`.
//!
//! * Keyboard bindings are PHYSICAL key positions (Bevy `KeyCode`): the default WASD
//!   block is ZQSD on AZERTY with no remap; the layout setting changes labels only.
//! * Same frame: Bevy's input systems run in `PreUpdate`; `read_devices` runs first in
//!   `CoSet::Input` (Update), so a key/mouse sample reaches the shot, camera and HUD in the
//!   frame it arrived. Telemetry `input_sample_to_intent_us` = time from the end of Bevy's
//!   input processing (PreUpdate, after `InputSystem`) to `PlayerIntent` written.
//! * Mouse look is raw: `AccumulatedMouseMotion` (OS device deltas) x sensitivity, no
//!   smoothing, no filtering, no added acceleration.
//! * Gamepads: hot-plug via `GamepadConnectionEvent` (toast + glyph style); triggers read
//!   as analog with a configurable threshold; sticks get a radial dead zone + curve.
//! * F1 (rebindable `Help`) toggles the quick controls overlay.
//! Resources here are shared only with `settings.rs` (same lane).
use crate::state::*;
use bevy::input::gamepad::{Gamepad, GamepadAxis, GamepadButton, GamepadConnection, GamepadConnectionEvent};
use bevy::input::keyboard::{Key as LogicalKey, KeyboardInput};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::input::InputSystem;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, PrimaryWindow};
use co_input::{Action, Btn, Device, InputSource, IntentBuilder, Key, Layout, MouseBtn, PadAxis, PadButton, PadStyle, Settings};
use std::time::Instant;

pub struct InputPlugin;

macro_rules! key_maps {
    ($($k:ident),* $(,)?) => {
        /// co_input physical key -> Bevy KeyCode.
        pub fn to_bevy_key(k: Key) -> KeyCode { match k { $(Key::$k => KeyCode::$k),* } }
        /// Bevy KeyCode -> co_input physical key (None = a key we do not bind).
        pub fn from_bevy_key(k: KeyCode) -> Option<Key> { match k { $(KeyCode::$k => Some(Key::$k),)* _ => None } }
    };
}
co_input::with_keys!(key_maps);

pub fn to_bevy_mouse(b: MouseBtn) -> MouseButton {
    match b {
        MouseBtn::Left => MouseButton::Left,
        MouseBtn::Right => MouseButton::Right,
        MouseBtn::Middle => MouseButton::Middle,
        MouseBtn::Back => MouseButton::Back,
        MouseBtn::Forward => MouseButton::Forward,
    }
}

pub fn to_bevy_pad(b: PadButton) -> GamepadButton {
    match b {
        PadButton::South => GamepadButton::South,
        PadButton::East => GamepadButton::East,
        PadButton::West => GamepadButton::West,
        PadButton::North => GamepadButton::North,
        PadButton::LeftTrigger => GamepadButton::LeftTrigger,
        PadButton::RightTrigger => GamepadButton::RightTrigger,
        PadButton::LeftTrigger2 => GamepadButton::LeftTrigger2,
        PadButton::RightTrigger2 => GamepadButton::RightTrigger2,
        PadButton::Select => GamepadButton::Select,
        PadButton::Start => GamepadButton::Start,
        PadButton::Mode => GamepadButton::Mode,
        PadButton::LeftThumb => GamepadButton::LeftThumb,
        PadButton::RightThumb => GamepadButton::RightThumb,
        PadButton::DPadUp => GamepadButton::DPadUp,
        PadButton::DPadDown => GamepadButton::DPadDown,
        PadButton::DPadLeft => GamepadButton::DPadLeft,
        PadButton::DPadRight => GamepadButton::DPadRight,
    }
}

/// Signed value of an analog source on one pad.
pub fn pad_value(pad: &Gamepad, a: PadAxis) -> f32 {
    match a {
        PadAxis::LeftStickX => pad.get(GamepadAxis::LeftStickX),
        PadAxis::LeftStickY => pad.get(GamepadAxis::LeftStickY),
        PadAxis::RightStickX => pad.get(GamepadAxis::RightStickX),
        PadAxis::RightStickY => pad.get(GamepadAxis::RightStickY),
        PadAxis::LeftTrigger2 => pad.get(GamepadButton::LeftTrigger2),
        PadAxis::RightTrigger2 => pad.get(GamepadButton::RightTrigger2),
    }
    .unwrap_or(0.0)
}

/// Settings + where they live. Writer: INPUT (input.rs loads, settings.rs edits/saves).
#[derive(Resource, Clone, Debug)]
pub struct InputConfig {
    pub settings: Settings,
    /// None = do not persist.
    pub path: Option<std::path::PathBuf>,
    pub load_note: String,
    /// Layout hint and its source ("macOS input source", "key event", "--layout", "CO_INPUT_TEST").
    pub detected: Option<(Layout, String)>,
    pub pad_style: PadStyle,
}

/// Per-frame runtime state. `ui_open` is written by settings.rs.
#[derive(Resource, Default)]
pub struct InputRuntime {
    pub builder: IntentBuilder,
    /// Settings screen is up: gameplay intent is neutral, cursor free.
    pub ui_open: bool,
    /// Pause action fired with gameplay focus: settings.rs opens the screen.
    pub open_settings_request: bool,
    pub help_open: bool,
    pub pads: Vec<(Entity, String)>,
    pub toast: Option<(String, f64)>,
    /// Cursor captured by the game at the moment `read_devices` ran.
    pub grabbed: bool,
}

/// Instant at which Bevy finished processing this frame's input events.
#[derive(Resource)]
pub struct InputStamp(pub Instant);

/// Harness-independent test hooks: `CO_INPUT_TEST=open_settings,azerty,tour,help`
/// (`,` `|` or space separated). A scenario named `input_*` implies `tour`.
#[derive(Resource, Clone, Debug, Default)]
pub struct InputTest {
    pub open_settings: bool,
    pub azerty: bool,
    pub tour: bool,
    pub help: bool,
}

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        let args = app.world().get_resource::<crate::cli::Args>().cloned().unwrap_or_default();
        let env = std::env::var("CO_INPUT_TEST").unwrap_or_default().to_ascii_lowercase();
        let has = |w: &str| env.split([',', '|', ' ']).any(|t| t == w);
        let scen_tour = args.scenario.as_deref().is_some_and(|s| s.starts_with("input_"));
        let test = InputTest {
            open_settings: has("open_settings") || has("tour") || scen_tour,
            azerty: has("azerty"),
            tour: has("tour") || scen_tour,
            help: has("help"),
        };
        app.insert_resource(load_config(&args, &test))
            .insert_resource(test)
            .insert_resource(InputStamp(Instant::now()))
            .init_resource::<InputRuntime>()
            .add_systems(PreUpdate, stamp_input.after(InputSystem))
            .add_systems(Startup, spawn_overlays)
            .add_systems(Update, (pad_hotplug, layout_hint, cursor_grab, read_devices).chain().in_set(CoSet::Input))
            .add_systems(Update, update_overlays.in_set(CoSet::Hud));
    }
}

fn load_config(args: &crate::cli::Args, test: &InputTest) -> InputConfig {
    let scripted = args.scenario.is_some();
    let path = match std::env::var("CO_INPUT_SETTINGS") {
        Ok(p) if !p.is_empty() => Some(std::path::PathBuf::from(p)),
        // Harness runs never touch the player's file; they save next to their shots.
        _ if scripted => args.shots.as_ref().map(|d| std::path::PathBuf::from(d).join("settings.json")),
        _ => co_input::pick_settings_path(),
    };
    let (mut settings, mut note) = match (&path, scripted) {
        (Some(p), false) => match Settings::load(p) {
            Ok(s) => (s, format!("loaded {}", p.display())),
            Err(co_input::LoadError::Missing) => (Settings::default(), format!("defaults (no file yet at {})", p.display())),
            Err(e) => (Settings::default(), format!("defaults ({e:?} in {})", p.display())),
        },
        _ => (Settings::default(), "defaults (scripted run)".to_string()),
    };
    let mut detected = None;
    match args.layout.as_str() {
        "azerty" => detected = Some((Layout::Azerty, "--layout".to_string())),
        "qwerty" => detected = Some((Layout::Qwerty, "--layout".to_string())),
        _ if !scripted => detected = detect_macos_layout(),
        _ => {}
    }
    if test.azerty {
        detected = Some((Layout::Azerty, "CO_INPUT_TEST".to_string()));
    }
    if let Some((l, src)) = &detected {
        // The OS hint only applies while the player has not picked a layout; flags always win.
        if settings.layout_auto || src != "macOS input source" {
            settings.layout = *l;
            note.push_str(&format!("; layout {} from {src}", l.name()));
        }
    }
    let conflicts = settings.bindings.conflicts().len();
    if conflicts > 0 {
        note.push_str(&format!("; {conflicts} binding conflict(s)"));
    }
    info!("[input] settings: {note}");
    InputConfig { settings, path, load_note: note, detected, pad_style: PadStyle::Xbox }
}

/// macOS keeps the current keyboard input source in the HIToolbox defaults domain.
/// One `defaults read` at startup (normal launches only, not harness runs). See INPUT-NOTES.
fn detect_macos_layout() -> Option<(Layout, String)> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = std::process::Command::new("defaults").args(["read", "com.apple.HIToolbox", "AppleCurrentKeyboardLayoutInputSourceID"]).output().ok()?;
    let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Layout::from_macos_source_id(&id).map(|l| (l, "macOS input source".to_string()))
}

fn stamp_input(mut s: ResMut<InputStamp>) {
    s.0 = Instant::now();
}

fn pad_hotplug(mut ev: EventReader<GamepadConnectionEvent>, mut rt: ResMut<InputRuntime>, mut cfg: ResMut<InputConfig>, real: Res<Time<Real>>) {
    for e in ev.read() {
        match &e.connection {
            GamepadConnection::Connected { name, vendor_id, .. } => {
                rt.pads.retain(|(id, _)| *id != e.gamepad);
                rt.pads.push((e.gamepad, name.clone()));
                cfg.pad_style = PadStyle::from_vendor_or_name(*vendor_id, name);
                rt.toast = Some((format!("PAD CONNECTED: {}", name.to_uppercase()), real.elapsed_secs_f64()));
            }
            GamepadConnection::Disconnected => {
                let name = rt.pads.iter().find(|(id, _)| *id == e.gamepad).map(|p| p.1.clone()).unwrap_or_default();
                rt.pads.retain(|(id, _)| *id != e.gamepad);
                rt.toast = Some((format!("PAD DISCONNECTED {}", name.to_uppercase()), real.elapsed_secs_f64()));
            }
        }
    }
}

/// Runtime layout hint: the character the OS produced for a physical letter key.
fn layout_hint(mut ev: EventReader<KeyboardInput>, mut cfg: ResMut<InputConfig>, mut rt: ResMut<InputRuntime>, real: Res<Time<Real>>) {
    for e in ev.read() {
        let (Some(k), LogicalKey::Character(s)) = (from_bevy_key(e.key_code), &e.logical_key) else { continue };
        let Some(ch) = s.chars().next() else { continue };
        let Some(l) = Layout::from_key_char(k, ch) else { continue };
        if cfg.detected.as_ref().map(|d| d.0) != Some(l) {
            cfg.detected = Some((l, "key event".to_string()));
            if cfg.settings.layout_auto && cfg.settings.layout != l {
                cfg.settings.layout = l;
                rt.toast = Some((format!("KEYBOARD LOOKS {} - LABELS SWITCHED", l.name()), real.elapsed_secs_f64()));
            }
        }
    }
}

fn cursor_grab(
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    args: Res<crate::cli::Args>,
    mut rt: ResMut<InputRuntime>,
) {
    let Ok(mut w) = windows.single_mut() else { return };
    let locked = w.cursor_options.grab_mode != CursorGrabMode::None;
    if args.scenario.is_some() {
        rt.grabbed = false;
        return;
    }
    if rt.ui_open || !w.focused {
        if locked {
            w.cursor_options.grab_mode = CursorGrabMode::None;
            w.cursor_options.visible = true;
        }
        rt.grabbed = false;
        return;
    }
    if locked && keys.just_pressed(KeyCode::Escape) {
        w.cursor_options.grab_mode = CursorGrabMode::None;
        w.cursor_options.visible = true;
        rt.grabbed = false;
        return;
    }
    if !locked && mouse.just_pressed(MouseButton::Left) {
        w.cursor_options.grab_mode = CursorGrabMode::Locked;
        w.cursor_options.visible = false;
        // The capturing click is not a shot: `grabbed` stays false this frame.
        rt.grabbed = false;
        return;
    }
    rt.grabbed = locked;
}

/// `InputSource` over Bevy's resources for one frame.
struct BevySource<'a> {
    keys: &'a ButtonInput<KeyCode>,
    mouse: &'a ButtonInput<MouseButton>,
    wheel: f32,
    pads: Vec<&'a Gamepad>,
    /// Mouse buttons count only while the game owns the cursor (UI clicks are not shots).
    mouse_live: bool,
}

impl InputSource for BevySource<'_> {
    fn key(&self, k: Key) -> Btn {
        let c = to_bevy_key(k);
        Btn { held: self.keys.pressed(c), pressed: self.keys.just_pressed(c), released: self.keys.just_released(c) }
    }
    fn mouse(&self, b: MouseBtn) -> Btn {
        if !self.mouse_live {
            return Btn::default();
        }
        let c = to_bevy_mouse(b);
        Btn { held: self.mouse.pressed(c), pressed: self.mouse.just_pressed(c), released: self.mouse.just_released(c) }
    }
    fn wheel(&self) -> f32 {
        if self.mouse_live { self.wheel } else { 0.0 }
    }
    fn pad_button(&self, b: PadButton) -> Btn {
        let c = to_bevy_pad(b);
        let mut out = Btn::default();
        for p in &self.pads {
            out.held |= p.pressed(c);
            out.pressed |= p.just_pressed(c);
            out.released |= p.just_released(c);
        }
        out
    }
    fn pad_axis(&self, a: PadAxis) -> f32 {
        let mut best = 0.0f32;
        for p in &self.pads {
            let v = pad_value(p, a);
            if v.abs() > best.abs() {
                best = v;
            }
        }
        best
    }
}

#[allow(clippy::too_many_arguments)]
pub fn read_devices(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    pads: Query<&Gamepad>,
    cfg: Res<InputConfig>,
    mut rt: ResMut<InputRuntime>,
    time: Res<Time<Real>>,
    stamp: Res<InputStamp>,
    args: Res<crate::cli::Args>,
    mut intent: ResMut<PlayerIntent>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = Instant::now();
    let wheel = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    let scripted = args.scenario.is_some();
    let rt = &mut *rt;
    let src = BevySource { keys: &keys, mouse: &mouse, wheel, pads: pads.iter().collect(), mouse_live: rt.grabbed || scripted };
    let s = &cfg.settings;
    // Real (unscaled) dt: look rate must not stall when the sim is paused or slowed.
    let dt = time.delta_secs().min(0.1);
    let mut it = rt.builder.update(&s.bindings, s, &src, motion.delta, rt.grabbed, dt);
    if rt.ui_open {
        // Settings screen owns the devices; gameplay sees a neutral intent.
        it = co_input::Intent::default();
        rt.builder.reset();
    } else if it.pause_pressed {
        rt.open_settings_request = true;
    }
    if it.help_pressed {
        rt.help_open = !rt.help_open;
    }
    let out = PlayerIntent {
        move_axis: it.move_axis,
        look_delta: it.look_delta,
        fire_held: it.fire_held,
        fire_pressed: it.fire_pressed,
        aim_held: it.aim_held,
        sprint_held: it.sprint_held,
        sneak_held: it.sneak_held,
        crouch_toggle: it.crouch_toggle,
        prone_toggle: it.prone_toggle,
        jump_pressed: it.jump_pressed,
        reload_pressed: it.reload_pressed,
        interact_pressed: it.interact_pressed,
        weapon_slot: it.weapon_slot,
        weapon_cycle: it.weapon_cycle,
        lean: it.lean,
        thermal_toggle: it.thermal_toggle,
        night_vision_toggle: it.night_vision_toggle,
        goggles_cycle: it.goggles_cycle,
        shoulder_swap_pressed: it.shoulder_swap_pressed,
        map_pressed: it.map_pressed,
        kick_pressed: it.kick_pressed,
        pause_pressed: it.pause_pressed,
        sampled_at: time.elapsed_secs_f64(),
    };
    // Our own decode, recorded before the harness (CoSet::Script) may override the intent.
    tel.set("input_move_x", out.move_axis.x as f64);
    tel.set("input_move_y", out.move_axis.y as f64);
    tel.set("input_look_x_mrad", (out.look_delta.x * 1000.0) as f64);
    tel.set("input_fire", out.fire_held as u8 as f64);
    *intent = out;
    let now = Instant::now();
    tel.set("input_sample_to_intent_us", now.duration_since(stamp.0).as_secs_f64() * 1e6);
    tel.set("input_system_us", now.duration_since(t0).as_secs_f64() * 1e6);
    tel.set("input_pads", rt.pads.len().max(pads.iter().count()) as f64);
    tel.set("input_device_pad", (rt.builder.last_device == Device::Gamepad) as u8 as f64);
    tel.set("input_layout_azerty", (s.layout == Layout::Azerty) as u8 as f64);
    tel.set("input_ui_open", rt.ui_open as u8 as f64);
}

// ---------------------------------------------------------------- overlays (F1 help, toast)

#[derive(Component)]
struct HelpRoot;
#[derive(Component)]
struct HelpText;
#[derive(Component)]
struct ToastRoot;
#[derive(Component)]
struct ToastText;

pub const INK: Color = Color::srgb(0.08, 0.07, 0.10);
pub const PAPER: Color = Color::srgb(0.97, 0.94, 0.85);

fn spawn_overlays(mut commands: Commands, assets: Res<AssetServer>) {
    let font = assets.load("fonts/ComicNeue-Bold.ttf");
    let title = assets.load("fonts/Bangers-Regular.ttf");
    commands
        .spawn((
            HelpRoot,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(18.0),
                top: Val::Px(90.0),
                width: Val::Px(470.0),
                padding: UiRect::all(Val::Px(12.0)),
                border: UiRect::all(Val::Px(4.0)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(PAPER.with_alpha(0.96)),
            BorderColor(INK),
            Visibility::Hidden,
            GlobalZIndex(40),
        ))
        .with_children(|p| {
            p.spawn((Text::new("CONTROLS"), TextFont { font: title, font_size: 30.0, ..default() }, TextColor(Color::srgb(0.80, 0.12, 0.08))));
            p.spawn((HelpText, Text::new(""), TextFont { font: font.clone(), font_size: 15.0, ..default() }, TextColor(INK)));
        });
    commands
        .spawn((
            ToastRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(30.0),
                width: Val::Percent(40.0),
                top: Val::Px(14.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(3.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.98, 0.82, 0.22)),
            BorderColor(INK),
            Visibility::Hidden,
            GlobalZIndex(45),
        ))
        .with_children(|p| {
            p.spawn((ToastText, Text::new(""), TextFont { font, font_size: 18.0, ..default() }, TextColor(INK)));
        });
}

/// Text of the quick-help overlay for the current bindings, layout and pad style.
pub fn help_text(cfg: &InputConfig) -> String {
    let s = &cfg.settings;
    let lbl = |a: Action| -> String {
        let Some(ab) = s.bindings.get(a) else { return "-".into() };
        let kb: Vec<String> = ab.kbm.iter().flatten().map(|b| b.label(s.layout, cfg.pad_style)).collect();
        let pad: Vec<String> = ab.pad.iter().flatten().map(|b| b.label(s.layout, cfg.pad_style)).collect();
        let kb = if kb.is_empty() { "-".to_string() } else { kb.join(" / ") };
        if pad.is_empty() { kb } else { format!("{kb}   |  pad {}", pad.join(" / ")) }
    };
    let mv = |a: Action| s.bindings.slot(a, co_input::Slot::Kbm(0)).map(|b| b.label(s.layout, cfg.pad_style)).unwrap_or_else(|| "-".into());
    let mut t = format!(
        "{} layout - keys are physical positions\nMOVE  {}{}{}{}   |  pad L-STICK\nLOOK  MOUSE / ARROWS   |  pad R-STICK\n",
        s.layout.name(),
        mv(Action::MoveForward),
        mv(Action::MoveLeft),
        mv(Action::MoveBack),
        mv(Action::MoveRight)
    );
    for a in [
        Action::Fire,
        Action::Aim,
        Action::Sprint,
        Action::Sneak,
        Action::Crouch,
        Action::Prone,
        Action::Jump,
        Action::Reload,
        Action::Interact,
        Action::WeaponNext,
        Action::LeanLeft,
        Action::LeanRight,
        Action::Thermal,
        Action::NightVision,
        Action::ShoulderSwap,
        Action::Map,
        Action::Kick,
        Action::Pause,
    ] {
        t.push_str(&format!("{}  {}\n", a.label(), lbl(a)));
    }
    t.push_str("WEAPONS 1-5 on the digit row\nF1 hide  -  Esc (cursor free) / pad Start: SETTINGS & REBIND");
    t
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update_overlays(
    cfg: Res<InputConfig>,
    rt: Res<InputRuntime>,
    real: Res<Time<Real>>,
    test: Res<InputTest>,
    mut help: Query<&mut Visibility, (With<HelpRoot>, Without<ToastRoot>)>,
    mut help_text_q: Query<&mut Text, (With<HelpText>, Without<ToastText>)>,
    mut toast: Query<&mut Visibility, (With<ToastRoot>, Without<HelpRoot>)>,
    mut toast_text: Query<&mut Text, (With<ToastText>, Without<HelpText>)>,
    mut last_shown: Local<bool>,
) {
    let show = (rt.help_open || (test.help && !test.tour)) && !rt.ui_open;
    if let Ok(mut v) = help.single_mut() {
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if show && (!*last_shown || cfg.is_changed()) {
        if let Ok(mut t) = help_text_q.single_mut() {
            t.0 = help_text(&cfg);
        }
    }
    *last_shown = show;
    let now = real.elapsed_secs_f64();
    let active = rt.toast.as_ref().filter(|(_, t0)| now - t0 < 3.0);
    if let Ok(mut v) = toast.single_mut() {
        let want = if active.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if let (Some((msg, _)), Ok(mut t)) = (active, toast_text.single_mut()) {
        if &t.0 != msg {
            t.0 = msg.clone();
        }
    }
}
