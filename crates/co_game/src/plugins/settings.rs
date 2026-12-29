//! FXHUD3 lane (wave 2; written by INPUT in wave 1b). Settings screen in the comic style
//! (Bevy UI), lettered in the HUD's one hand-lettered family (Shantell Sans Informal):
//! tabs CONTROLS / MOUSE & PAD / VIDEO, click-or-press rebinding with conflict moves,
//! QWERTY/AZERTY label switch, reset, save to settings.json.
//!
//! Open: Esc while the cursor is free, or pad Start (the rebindable `Pause` action).
//! Navigate: mouse (hover + click) | keys (arrows, Enter/Space, Tab / PgUp-PgDn tabs,
//! Del clears, Esc back) | pad (D-pad / left stick, A select, B back, X clear, LB/RB tabs,
//! Start close). Rebinding: select a slot, then press the key / mouse button / wheel /
//! pad button / trigger / stick direction (Esc or pad Start cancels). A control already
//! used elsewhere MOVES to the new action (the message says from where), so the screen
//! never creates a conflict; conflicts loaded from a hand-edited file are drawn in red.
//!
//! Test hook (harness-independent): `CO_INPUT_TEST=open_settings|azerty|tour|help`, or a
//! scenario named `input_*` (tour: drives the screen with injected key / virtual-pad input).
//! Every string on the screen is player-facing (no units like deg/count, no paths, no env
//! names): `screen_text_is_player_facing` checks them against `hud::dev_string`.
//! Also the writer of `SettingsView` (on change) for CAMERA / RENDER / FXHUD.
use super::input::{from_bevy_key, read_devices, InputConfig, InputRuntime, InputTest, INK, PAPER};
use crate::state::*;
use bevy::input::gamepad::{Gamepad, GamepadButton, GamepadConnection, GamepadConnectionEvent, GamepadInput};
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::input::InputSystem;
use bevy::prelude::*;
use co_input::{Action, Binding, Key, Layout, Mods, MouseBtn, PadAxis, PadButton, PressMode, Settings, Slot};

pub struct SettingsPlugin;

const YELLOW: Color = Color::srgb(0.98, 0.82, 0.22);
const RED: Color = Color::srgb(0.82, 0.13, 0.10);
const BLUE: Color = Color::srgb(0.15, 0.35, 0.65);
const WHITE: Color = Color::srgb(1.0, 0.99, 0.95);
const GREY: Color = Color::srgb(0.55, 0.53, 0.50);
const PINK: Color = Color::srgb(1.0, 0.80, 0.76);
/// The HUD's one lettering family (same files as hud.rs).
const FONT_TEXT: &str = "fonts/ShantellSans-InformalBold.ttf";
const FONT_HEAD: &str = "fonts/ShantellSans-InformalExtraBold.ttf";

/// The player-facing line for the settings loader's note (the raw note names files,
/// env hooks and run modes: never shown).
pub fn load_message(note: &str) -> String {
    let n = note.to_ascii_lowercase();
    if n.contains("default") {
        "DEFAULT SETTINGS".into()
    } else if n.contains("fail") || n.contains("error") || n.contains("invalid") {
        "YOUR SAVED SETTINGS COULD NOT BE READ - DEFAULTS IN USE".into()
    } else {
        "YOUR SETTINGS".into()
    }
}

/// The player-facing layout hint (the detection source is internal).
pub fn layout_hint(detected: Option<Layout>) -> String {
    match detected {
        Some(l) => format!("YOUR KEYBOARD LOOKS {}", l.name()),
        None => "PRESS A LETTER KEY AND WE'LL GUESS YOUR KEYBOARD".into(),
    }
}

/// `SettingsView` from the saved settings + the last device used.
pub fn settings_view(s: &Settings, pad_active: bool) -> SettingsView {
    SettingsView {
        fov_deg: s.video.fov_deg,
        camera_shake: s.video.camera_shake,
        hud_scale: s.video.hud_scale,
        comic_panels: s.video.comic_panels,
        onomatopoeia: s.video.onomatopoeia,
        ink_outlines: s.video.ink_outlines,
        fullscreen: s.video.fullscreen,
        vsync: s.video.vsync,
        aim_assist: s.pad.aim_assist,
        azerty: s.layout == Layout::Azerty,
        pad_active,
        hand_label: hand_label(s, pad_active, co_input::PadStyle::default()),
    }
}

/// Printed name of the HAND control on the device in use.
fn hand_label(s: &Settings, pad: bool, style: co_input::PadStyle) -> String {
    use co_input::{Action, Slot};
    let slot = if pad { Slot::Pad(0) } else { Slot::Kbm(0) };
    s.bindings.slot(Action::Interact, slot).or_else(|| s.bindings.slot(Action::Interact, Slot::Kbm(1))).map_or_else(|| "?".into(), |b| b.label(s.layout, style))
}

/// Printed name of STRIKE (Kick) on the device in use, for the context tag. Writer: here, on change. Reader: `context.rs`.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct StrikeLabel(pub String);

impl Default for StrikeLabel {
    fn default() -> Self {
        Self("G".into())
    }
}

pub fn strike_label(s: &Settings, pad: bool, style: co_input::PadStyle) -> String {
    use co_input::{Action, Slot};
    let slot = if pad { Slot::Pad(0) } else { Slot::Kbm(0) };
    s.bindings.slot(Action::Kick, slot).or_else(|| s.bindings.slot(Action::Kick, Slot::Kbm(1))).map_or_else(|| "?".into(), |b| b.label(s.layout, style))
}

fn publish_strike_label(cfg: Res<InputConfig>, rt: Res<InputRuntime>, mut out: ResMut<StrikeLabel>) {
    out.set_if_neq(StrikeLabel(strike_label(&cfg.settings, rt.builder.last_device == co_input::Device::Gamepad, cfg.pad_style)));
}

fn same_view(a: &SettingsView, b: &SettingsView) -> bool {
    a.fov_deg == b.fov_deg
        && a.camera_shake == b.camera_shake
        && a.hud_scale == b.hud_scale
        && a.comic_panels == b.comic_panels
        && a.onomatopoeia == b.onomatopoeia
        && a.ink_outlines == b.ink_outlines
        && a.fullscreen == b.fullscreen
        && a.vsync == b.vsync
        && a.aim_assist == b.aim_assist
        && a.azerty == b.azerty
        && a.pad_active == b.pad_active
        && a.hand_label == b.hand_label
}

/// Writer of `SettingsView` (wave 2): only when a value changed (readers can use
/// `is_changed()`); telemetry `settings_view_writes`.
fn publish_settings_view(cfg: Res<InputConfig>, rt: Res<InputRuntime>, ui: Res<SettingsUi>, mut view: ResMut<SettingsView>, mut tel: ResMut<Telemetry>, mut writes: Local<u32>) {
    let pad = rt.builder.last_device == co_input::Device::Gamepad;
    let mut want = settings_view(&cfg.settings, pad);
    want.hand_label = hand_label(&cfg.settings, pad, cfg.pad_style);
    if !same_view(&view, &want) {
        *view = want;
        *writes += 1;
    }
    tel.set("settings_view_writes", *writes as f64);
    tel.set("settings_fov", view.fov_deg as f64);
    // G9 closure numbers.
    tel.set("settings_open", ui.open as u8 as f64);
    tel.set("settings_tab", Tab::ALL.iter().position(|t| *t == ui.tab).unwrap_or(0) as f64);
    tel.set("settings_tab_steps", ui.tab_steps as f64);
    tel.set("settings_modal", (ui.open && ui.capture.is_some()) as u8 as f64);
    tel.set("settings_swap_prompt", (ui.open && ui.swap.is_some()) as u8 as f64);
    tel.set("settings_swaps", ui.swaps as f64);
    tel.set("settings_rebind_unbound", ui.unbound as f64);
    tel.set("settings_mouse_ads", cfg.settings.mouse.ads_multiplier as f64);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Controls,
    MousePad,
    Video,
}

impl Tab {
    const ALL: [Tab; 3] = [Tab::Controls, Tab::MousePad, Tab::Video];
    fn name(self) -> &'static str {
        match self {
            Tab::Controls => "CONTROLS",
            Tab::MousePad => "MOUSE & PAD",
            Tab::Video => "VIDEO",
        }
    }
    pub fn step(self, d: i32) -> Tab {
        let i = Tab::ALL.iter().position(|t| *t == self).unwrap_or(0) as i32;
        Tab::ALL[(i + d).rem_euclid(3) as usize]
    }
}

/// Adjustable values (Mouse & Pad + Video tabs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum V {
    MouseSens,
    MouseAds,
    MouseInvert,
    CrouchMode,
    AimMode,
    SprintMode,
    SneakMode,
    LayoutAuto,
    PadLook,
    PadAds,
    PadInvert,
    PadLookDz,
    PadMoveDz,
    PadOuter,
    PadCurve,
    PadExp,
    PadTrigger,
    AimAssist,
    Fullscreen,
    Vsync,
    Fov,
    Shake,
    HudScale,
    Panels,
    Onomatopoeia,
    Ink,
}

const MOUSE_COL: [V; 8] = [V::MouseSens, V::MouseAds, V::MouseInvert, V::CrouchMode, V::AimMode, V::SprintMode, V::SneakMode, V::LayoutAuto];
const PAD_COL: [V; 10] = [V::PadLook, V::PadAds, V::PadInvert, V::PadLookDz, V::PadMoveDz, V::PadOuter, V::PadCurve, V::PadExp, V::PadTrigger, V::AimAssist];
const VIDEO_COL: [V; 8] = [V::Fullscreen, V::Vsync, V::Fov, V::Shake, V::HudScale, V::Panels, V::Onomatopoeia, V::Ink];

fn v_label(v: V) -> &'static str {
    match v {
        V::MouseSens => "MOUSE SENSITIVITY",
        V::MouseAds => "MOUSE AIM MULTIPLIER",
        V::MouseInvert => "MOUSE INVERT Y",
        V::CrouchMode => "CROUCH",
        V::AimMode => "AIM",
        V::SprintMode => "SPRINT",
        V::SneakMode => "SNEAK",
        V::LayoutAuto => "LAYOUT AUTO-DETECT",
        V::PadLook => "STICK LOOK SPEED",
        V::PadAds => "STICK AIM MULTIPLIER",
        V::PadInvert => "STICK INVERT Y",
        V::PadLookDz => "LOOK DEAD ZONE",
        V::PadMoveDz => "MOVE DEAD ZONE",
        V::PadOuter => "OUTER DEAD ZONE",
        V::PadCurve => "RESPONSE CURVE",
        V::PadExp => "CURVE EXPONENT",
        V::PadTrigger => "TRIGGER THRESHOLD",
        V::AimAssist => "AIM ASSIST",
        V::Fullscreen => "FULLSCREEN",
        V::Vsync => "VSYNC",
        V::Fov => "FIELD OF VIEW",
        V::Shake => "CAMERA SHAKE",
        V::HudScale => "HUD SCALE",
        V::Panels => "COMIC PANELS",
        V::Onomatopoeia => "ONOMATOPOEIA",
        V::Ink => "INK OUTLINES",
    }
}

fn on_off(b: bool) -> String {
    if b { "ON".into() } else { "OFF".into() }
}

pub fn v_text(s: &Settings, v: V) -> String {
    match v {
        V::MouseSens => format!("x{:.2}", s.mouse.sensitivity),
        V::MouseAds => format!("x{:.2}", s.mouse.ads_multiplier),
        V::MouseInvert => on_off(s.mouse.invert_y),
        V::CrouchMode => s.modes.crouch.name().into(),
        V::AimMode => s.modes.aim.name().into(),
        V::SprintMode => s.modes.sprint.name().into(),
        V::SneakMode => s.modes.sneak.name().into(),
        V::LayoutAuto => on_off(s.layout_auto),
        V::PadLook => format!("{:.0}", s.pad.look_speed_deg),
        V::PadAds => format!("x{:.2}", s.pad.ads_multiplier),
        V::PadInvert => on_off(s.pad.invert_y),
        V::PadLookDz => format!("{:.0} %", s.pad.look_deadzone * 100.0),
        V::PadMoveDz => format!("{:.0} %", s.pad.move_deadzone * 100.0),
        V::PadOuter => format!("{:.0} %", s.pad.outer_deadzone * 100.0),
        V::PadCurve => s.pad.curve.name().into(),
        V::PadExp => format!("{:.1}", s.pad.curve_exponent),
        V::PadTrigger => format!("{:.0} %", s.pad.trigger_threshold * 100.0),
        V::AimAssist => on_off(s.pad.aim_assist),
        V::Fullscreen => on_off(s.video.fullscreen),
        V::Vsync => on_off(s.video.vsync),
        V::Fov => format!("{:.0}\u{b0}", s.video.fov_deg),
        V::Shake => format!("{:.0} %", s.video.camera_shake * 100.0),
        V::HudScale => format!("x{:.1}", s.video.hud_scale),
        V::Panels => on_off(s.video.comic_panels),
        V::Onomatopoeia => on_off(s.video.onomatopoeia),
        V::Ink => on_off(s.video.ink_outlines),
    }
}

/// One step in direction `d` (-1 / +1). Bools and enums flip/cycle.
pub fn v_adjust(s: &mut Settings, v: V, d: i32) {
    let f = d as f32;
    let mode = |m: &mut PressMode| *m = m.flip();
    match v {
        V::MouseSens => s.mouse.sensitivity += 0.05 * f,
        V::MouseAds => s.mouse.ads_multiplier += 0.05 * f,
        V::MouseInvert => s.mouse.invert_y = !s.mouse.invert_y,
        V::CrouchMode => mode(&mut s.modes.crouch),
        V::AimMode => mode(&mut s.modes.aim),
        V::SprintMode => mode(&mut s.modes.sprint),
        V::SneakMode => mode(&mut s.modes.sneak),
        V::LayoutAuto => s.layout_auto = !s.layout_auto,
        V::PadLook => s.pad.look_speed_deg += 5.0 * f,
        V::PadAds => s.pad.ads_multiplier += 0.05 * f,
        V::PadInvert => s.pad.invert_y = !s.pad.invert_y,
        V::PadLookDz => s.pad.look_deadzone += 0.01 * f,
        V::PadMoveDz => s.pad.move_deadzone += 0.01 * f,
        V::PadOuter => s.pad.outer_deadzone += 0.01 * f,
        V::PadCurve => {
            s.pad.curve = if d >= 0 { s.pad.curve.next() } else { s.pad.curve.next().next() };
        }
        V::PadExp => s.pad.curve_exponent += 0.1 * f,
        V::PadTrigger => s.pad.trigger_threshold += 0.05 * f,
        V::AimAssist => s.pad.aim_assist = !s.pad.aim_assist,
        V::Fullscreen => s.video.fullscreen = !s.video.fullscreen,
        V::Vsync => s.video.vsync = !s.video.vsync,
        V::Fov => s.video.fov_deg += f,
        V::Shake => s.video.camera_shake += 0.1 * f,
        V::HudScale => s.video.hud_scale += 0.1 * f,
        V::Panels => s.video.comic_panels = !s.video.comic_panels,
        V::Onomatopoeia => s.video.onomatopoeia = !s.video.onomatopoeia,
        V::Ink => s.video.ink_outlines = !s.video.ink_outlines,
    }
    s.sanitize();
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ItemId {
    Tab(Tab),
    Bind(Action, Slot),
    Value(V),
    Layout(Layout),
    Reset,
    Save,
    Close,
}

#[derive(Component, Clone, Copy)]
struct ItemTag(usize);
#[derive(Component, Clone, Copy)]
struct AdjustTag(V, i32);
#[derive(Component)]
struct ScreenRoot;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Normal,
    Selected,
    Empty,
    Capture,
    Conflict,
}

#[derive(Clone, Copy)]
struct ItemDef {
    id: ItemId,
    x: f32,
    y: f32,
    entity: Entity,
    look: Look,
}

#[derive(Clone, Copy, Debug)]
struct Capture {
    action: Action,
    slot: Slot,
    armed_frame: u64,
    /// A modifier went down first: bind Mod+Key if a key follows, the modifier alone on release.
    pending_mod: Option<Key>,
}

/// Commands from the test tour (same effects as a click).
#[derive(Clone, Copy, Debug)]
enum Cmd {
    Open,
    Activate(ItemId),
    Focus(ItemId),
}

#[derive(Resource)]
pub struct SettingsUi {
    pub open: bool,
    pub tab: Tab,
    focus: usize,
    items: Vec<ItemDef>,
    capture: Option<Capture>,
    pub message: String,
    dirty: bool,
    rebuild: bool,
    frame: u64,
    paused_time: bool,
    pending: Vec<Cmd>,
    stick_repeat: f32,
    /// G9: a captured control that is already used elsewhere waits for SWAP / CANCEL.
    swap: Option<SwapAsk>,
    pub tab_steps: u32,
    pub swaps: u32,
    /// Slots a rebind left without any binding (must stay 0: swaps, never silent unbinds).
    pub unbound: u32,
}

/// G9 swap prompt: `binding` was pressed for (action, slot) but `others` already use it.
#[derive(Clone, Debug)]
struct SwapAsk {
    action: Action,
    slot: Slot,
    binding: Binding,
    others: Vec<(Action, Slot)>,
}

impl Default for SettingsUi {
    fn default() -> Self {
        Self {
            open: false,
            tab: Tab::Controls,
            focus: 0,
            items: Vec::new(),
            capture: None,
            message: String::new(),
            dirty: false,
            rebuild: false,
            frame: 0,
            paused_time: false,
            pending: Vec::new(),
            stick_repeat: 0.0,
            swap: None,
            tab_steps: 0,
            swaps: 0,
            unbound: 0,
        }
    }
}

#[derive(Resource, Clone)]
struct UiFonts {
    title: Handle<Font>,
    bold: Handle<Font>,
    body: Handle<Font>,
}

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SettingsUi>()
            .add_systems(Startup, load_fonts)
            .add_systems(PreUpdate, tour_inject.after(InputSystem))
            .add_systems(Update, (settings_input, rebuild_screen, style_items).chain().in_set(CoSet::Input).before(read_devices))
            .init_resource::<StrikeLabel>()
            .add_systems(Update, (publish_settings_view, publish_strike_label).in_set(CoSet::Input).after(read_devices));
    }
}

/// FRONT (wave 5b, ruling R3): the same settings screen in MENU mode. `InputPlugin` stays out of `MenuPlugins`
/// (its `cursor_grab` locks the cursor on any left click, which would break the mouse-driven menu), so this plugin
/// inserts the resources `SettingsPlugin` reads (`InputConfig` loaded from the player's settings.json, an idle
/// `InputRuntime`, `InputTest`) and adds `SettingsPlugin`. The menu opens the screen by setting
/// `InputRuntime.open_settings_request`; Close / Esc / pad B return to the menu, and edits are saved to the same
/// file the game reads. Kill switch: `CO_FRONT_OFF=1` (the plugin adds nothing; the menu hides SETTINGS).
pub struct MenuSettingsPlugin;

/// The player's settings for menu mode (same path rules as a normal game launch: `CO_INPUT_SETTINGS` or the
/// default settings.json).
pub fn menu_input_config() -> InputConfig {
    let path = std::env::var("CO_INPUT_SETTINGS").ok().filter(|p| !p.is_empty()).map(std::path::PathBuf::from).or_else(co_input::pick_settings_path);
    let (settings, load_note) = match &path {
        Some(p) => match Settings::load(p) {
            Ok(s) => (s, format!("loaded {}", p.display())),
            Err(co_input::LoadError::Missing) => (Settings::default(), "defaults (no file yet)".to_string()),
            Err(e) => (Settings::default(), format!("defaults ({e:?})")),
        },
        None => (Settings::default(), "defaults".to_string()),
    };
    InputConfig { settings, path, load_note, detected: None, pad_style: co_input::PadStyle::Xbox }
}

impl Plugin for MenuSettingsPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("CO_FRONT_OFF").is_ok_and(|v| v == "1") {
            return;
        }
        app.insert_resource(menu_input_config()).init_resource::<InputRuntime>().init_resource::<InputTest>().add_plugins(SettingsPlugin);
    }
}

fn load_fonts(mut commands: Commands, assets: Res<AssetServer>, test: Res<InputTest>, mut ui: ResMut<SettingsUi>) {
    commands.insert_resource(UiFonts {
        title: assets.load(FONT_HEAD),
        bold: assets.load(FONT_TEXT),
        body: assets.load(FONT_TEXT),
    });
    if test.open_settings {
        ui.pending.push(Cmd::Open);
    }
}

fn is_mod(k: KeyCode) -> bool {
    matches!(
        k,
        KeyCode::ShiftLeft | KeyCode::ShiftRight | KeyCode::ControlLeft | KeyCode::ControlRight | KeyCode::AltLeft | KeyCode::AltRight | KeyCode::SuperLeft | KeyCode::SuperRight
    )
}

fn held_mods(keys: &ButtonInput<KeyCode>, except: Option<KeyCode>) -> Mods {
    let h = |a: KeyCode, b: KeyCode| (keys.pressed(a) && Some(a) != except) || (keys.pressed(b) && Some(b) != except);
    Mods {
        shift: h(KeyCode::ShiftLeft, KeyCode::ShiftRight),
        ctrl: h(KeyCode::ControlLeft, KeyCode::ControlRight),
        alt: h(KeyCode::AltLeft, KeyCode::AltRight),
        meta: h(KeyCode::SuperLeft, KeyCode::SuperRight),
    }
}

fn from_bevy_mouse(b: MouseButton) -> Option<MouseBtn> {
    match b {
        MouseButton::Left => Some(MouseBtn::Left),
        MouseButton::Right => Some(MouseBtn::Right),
        MouseButton::Middle => Some(MouseBtn::Middle),
        MouseButton::Back => Some(MouseBtn::Back),
        MouseButton::Forward => Some(MouseBtn::Forward),
        _ => None,
    }
}

fn from_bevy_pad(b: GamepadButton) -> Option<PadButton> {
    PadButton::ALL.into_iter().find(|p| super::input::to_bevy_pad(*p) == b)
}

fn default_focus(tab: Tab) -> ItemId {
    match tab {
        Tab::Controls => ItemId::Bind(Action::MoveForward, Slot::Kbm(0)),
        Tab::MousePad => ItemId::Value(V::MouseSens),
        Tab::Video => ItemId::Value(V::Fullscreen),
    }
}

impl SettingsUi {
    fn focus_id(&self) -> Option<ItemId> {
        self.items.get(self.focus).map(|d| d.id)
    }
    fn set_focus(&mut self, id: ItemId) {
        if let Some(i) = self.items.iter().position(|d| d.id == id) {
            self.focus = i;
        }
    }
    /// Move focus to the nearest item in direction (dx, dy) on the virtual grid.
    fn nav(&mut self, dx: i32, dy: i32) {
        let Some(cur) = self.items.get(self.focus).copied() else {
            self.focus = 0;
            return;
        };
        let mut best: Option<(f32, usize)> = None;
        for (i, d) in self.items.iter().enumerate() {
            let (ex, ey) = (d.x - cur.x, d.y - cur.y);
            let score = match (dx, dy) {
                (0, -1) if ey < -0.01 => -ey + 2.0 * ex.abs(),
                (0, 1) if ey > 0.01 => ey + 2.0 * ex.abs(),
                (-1, 0) if ex < -0.01 => -ex + 3.0 * ey.abs(),
                (1, 0) if ex > 0.01 => ex + 3.0 * ey.abs(),
                _ => continue,
            };
            if best.is_none_or(|(b, _)| score < b) {
                best = Some((score, i));
            }
        }
        if let Some((_, i)) = best {
            self.focus = i;
        }
    }
}

/// Apply one activation. Returns true when the screen should close.
fn activate(id: ItemId, ui: &mut SettingsUi, cfg: &mut InputConfig) -> bool {
    let s = &mut cfg.settings;
    match id {
        ItemId::Tab(t) => {
            ui.tab = t;
            ui.rebuild = true;
        }
        ItemId::Bind(a, slot) => {
            ui.capture = Some(Capture { action: a, slot, armed_frame: ui.frame, pending_mod: None });
            ui.message = match slot {
                Slot::Kbm(_) => format!("PRESS A KEY, MOUSE BUTTON OR WHEEL FOR {}  (ESC CANCELS, DEL CLEARS)", a.label()),
                Slot::Pad(_) => format!("PRESS A PAD BUTTON, TRIGGER OR STICK DIRECTION FOR {}  (START CANCELS)", a.label()),
            };
            ui.rebuild = true;
        }
        ItemId::Value(v) => {
            v_adjust(s, v, 1);
            ui.dirty = true;
            ui.rebuild = true;
        }
        ItemId::Layout(l) => {
            s.layout = l;
            s.layout_auto = false;
            ui.message = format!("LABELS: {}  -  KEYS STAY WHERE THEY ARE (PHYSICAL POSITIONS)", l.name());
            ui.dirty = true;
            ui.rebuild = true;
        }
        ItemId::Reset => {
            let (layout, video) = (s.layout, s.video.clone());
            *s = Settings::default();
            s.layout = layout;
            s.layout_auto = false;
            s.bindings = co_input::Bindings::preset(layout);
            s.video = video;
            ui.message = format!("DEFAULTS RESTORED ({} PRESET)", layout.name());
            ui.dirty = true;
            ui.rebuild = true;
        }
        ItemId::Save => {
            save(ui, cfg);
            ui.rebuild = true;
        }
        ItemId::Close => return true,
    }
    false
}

fn save(ui: &mut SettingsUi, cfg: &InputConfig) {
    let Some(p) = &cfg.path else {
        ui.message = "COULD NOT SAVE YOUR SETTINGS".into();
        return;
    };
    match cfg.settings.save(p) {
        Ok(()) => {
            ui.dirty = false;
            ui.message = "SAVED!".into();
            info!("[input] settings saved to {}", p.display());
        }
        Err(e) => {
            warn!("[settings] save failed: {e}");
            ui.message = "COULD NOT SAVE YOUR SETTINGS".into();
            // Fallback next to the binary.
            if let Some(alt) = co_input::settings_paths().last() {
                if alt != p && cfg.settings.save(alt).is_ok() {
                    ui.dirty = false;
                    ui.message = "SAVED!".into();
                }
            }
        }
    }
}

/// Other (action, slot)s whose binding collides with `b` (the capture target excluded).
fn users_of(bindings: &co_input::Bindings, action: Action, slot: Slot, b: &Binding) -> Vec<(Action, Slot)> {
    bindings.iter().filter(|(a, s, x)| !(*a == action && *s == slot) && x.collides(b)).map(|(a, s, _)| (a, s)).collect()
}

/// The swap prompt's text: "F IS USED BY INTERACT" + what a swap does.
pub fn swap_lines(key: &str, action: &str, others: &[&str], old: Option<&str>) -> (String, String) {
    let who = others.join(", ");
    let head = format!("{key} IS USED BY {who}");
    let what = match old {
        Some(o) => format!("SWAP?  {key} -> {action},  {o} -> {who}"),
        None => format!("SWAP?  {key} -> {action},  {who} KEEPS ITS OTHER KEYS"),
    };
    (head, what)
}

/// A captured control: rebind at once when free, else open the swap prompt (G9: never
/// silently unbind another action).
fn captured(ui: &mut SettingsUi, cfg: &mut InputConfig, cap: Capture, b: Binding) {
    let others = users_of(&cfg.settings.bindings, cap.action, cap.slot, &b);
    if others.is_empty() {
        finish_capture(ui, cfg, cap, b);
        return;
    }
    let (layout, style) = (cfg.settings.layout, cfg.pad_style);
    let names: Vec<&str> = others.iter().map(|(a, _)| a.label()).collect();
    let old = cfg.settings.bindings.slot(cap.action, cap.slot).map(|o| o.label(layout, style));
    let (head, what) = swap_lines(&b.label(layout, style), cap.action.label(), &names, old.as_deref());
    ui.message = format!("{head}  -  {what}");
    ui.swap = Some(SwapAsk { action: cap.action, slot: cap.slot, binding: b, others });
    ui.capture = None;
    ui.rebuild = true;
}

/// Confirm the swap prompt: the pressed control goes to the captured action, the action's
/// previous control goes to every action that lost it.
fn do_swap(ui: &mut SettingsUi, cfg: &mut InputConfig, sw: SwapAsk) {
    let (layout, style) = (cfg.settings.layout, cfg.pad_style);
    let old = cfg.settings.bindings.slot(sw.action, sw.slot);
    match cfg.settings.bindings.rebind(sw.action, sw.slot, sw.binding) {
        Ok(moved) => {
            let mut m = format!("SWAPPED: {} -> {}", sw.binding.label(layout, style), sw.action.label());
            for (a, s) in moved {
                match old {
                    Some(o) if cfg.settings.bindings.rebind(a, s, o).is_ok() => m.push_str(&format!(",  {} -> {}", o.label(layout, style), a.label())),
                    _ => {
                        // Nothing to hand back (the slot was empty): the other action keeps its
                        // remaining keys; say so plainly.
                        if cfg.settings.bindings.get(a).is_none_or(|ab| ab.kbm.iter().chain(ab.pad.iter()).all(|x| x.is_none())) {
                            ui.unbound += 1;
                        }
                        m.push_str(&format!(",  {} USES ITS OTHER KEYS", a.label()));
                    }
                }
            }
            ui.swaps += 1;
            ui.message = m;
            ui.dirty = true;
        }
        Err(e) => {
            info!("[settings] rebind refused: {e}");
            ui.message = "THAT CONTROL CAN'T GO THERE".into();
        }
    }
    ui.rebuild = true;
}

/// Finish a capture with `b` (rebind with conflict move).
fn finish_capture(ui: &mut SettingsUi, cfg: &mut InputConfig, cap: Capture, b: Binding) {
    let (layout, style) = (cfg.settings.layout, cfg.pad_style);
    match cfg.settings.bindings.rebind(cap.action, cap.slot, b) {
        Ok(moved) => {
            let mut m = format!("{} -> {}", b.label(layout, style), cap.action.label());
            if !moved.is_empty() {
                let names: Vec<&str> = moved.iter().map(|(a, _)| a.label()).collect();
                m.push_str(&format!("   (TAKEN FROM {})", names.join(", ")));
            }
            ui.message = m;
            ui.dirty = true;
        }
        Err(e) => {
            info!("[settings] rebind refused: {e}");
            ui.message = "THAT CONTROL CAN'T GO THERE".into();
        }
    }
    ui.capture = None;
    ui.rebuild = true;
}

#[allow(clippy::too_many_arguments)]
fn settings_input(
    mut ui: ResMut<SettingsUi>,
    mut cfg: ResMut<InputConfig>,
    mut rt: ResMut<InputRuntime>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    mut pads: Query<&mut Gamepad>,
    items_q: Query<(&Interaction, &ItemTag), Changed<Interaction>>,
    adjust_q: Query<(&Interaction, &AdjustTag), Changed<Interaction>>,
    mut vtime: ResMut<Time<Virtual>>,
    real: Res<Time<Real>>,
    args: Res<crate::cli::Args>,
) {
    let ui = &mut *ui;
    let cfg = &mut *cfg;
    ui.frame += 1;
    let pending: Vec<Cmd> = ui.pending.drain(..).collect();
    let open_cmd = pending.iter().any(|c| matches!(c, Cmd::Open));
    if !ui.open && (rt.open_settings_request || open_cmd) {
        ui.open = true;
        rt.ui_open = true;
        ui.rebuild = true;
        ui.capture = None;
        ui.swap = None;
        ui.message = load_message(&cfg.load_note);
        ui.items.clear();
        // Solo only: pausing virtual time on a host would freeze the server for everyone.
        let networked = args.host.is_some() || args.join.is_some();
        if args.scenario.is_none() && !networked && !vtime.is_paused() {
            vtime.pause();
            ui.paused_time = true;
        }
    }
    rt.open_settings_request = false;
    if !ui.open {
        return;
    }
    let mut close = false;
    for c in pending {
        match c {
            Cmd::Open => {}
            Cmd::Focus(id) => ui.set_focus(id),
            Cmd::Activate(id) => {
                ui.set_focus(id);
                close |= activate(id, ui, cfg);
            }
        }
    }

    // ---- swap prompt (G9): A / Enter / Space = swap, B / Esc / Start = cancel.
    if let Some(sw) = ui.swap.clone() {
        let pad_yes = pads.iter().any(|p| p.just_pressed(GamepadButton::South));
        let pad_no = pads.iter().any(|p| p.just_pressed(GamepadButton::East) || p.just_pressed(GamepadButton::Start));
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) || keys.just_pressed(KeyCode::Space) || pad_yes {
            ui.swap = None;
            do_swap(ui, cfg, sw);
        } else if keys.just_pressed(KeyCode::Escape) || pad_no {
            ui.swap = None;
            ui.message = "NOTHING CHANGED".into();
            ui.rebuild = true;
        }
        if ui.swap.is_none() {
            keys.clear();
            mouse.clear();
            for mut p in pads.iter_mut() {
                p.digital_mut().clear();
            }
        }
        return;
    }

    // ---- capture mode: the next control pressed becomes the binding
    if let Some(mut cap) = ui.capture {
        if ui.frame <= cap.armed_frame {
            return;
        }
        let is_pad_slot = matches!(cap.slot, Slot::Pad(_));
        let pad_cancel = pads.iter().any(|p| p.just_pressed(GamepadButton::Start));
        if keys.just_pressed(KeyCode::Escape) || pad_cancel {
            ui.capture = None;
            ui.message = "REBIND CANCELLED".into();
            ui.rebuild = true;
        } else if keys.just_pressed(KeyCode::Delete) || keys.just_pressed(KeyCode::Backspace) {
            cfg.settings.bindings.clear(cap.action, cap.slot);
            ui.capture = None;
            ui.message = format!("{} CLEARED", cap.action.label());
            ui.dirty = true;
            ui.rebuild = true;
        } else if !is_pad_slot {
            let mut got: Option<Binding> = None;
            for k in keys.get_just_pressed() {
                if is_mod(*k) {
                    if cap.pending_mod.is_none() {
                        cap.pending_mod = from_bevy_key(*k);
                    }
                    continue;
                }
                if let Some(ck) = from_bevy_key(*k) {
                    got = Some(Binding::key(ck).with_mods(held_mods(&keys, None)));
                    break;
                }
            }
            if got.is_none() {
                if let Some(m) = cap.pending_mod {
                    let mk = super::input::to_bevy_key(m);
                    if keys.just_released(mk) || !keys.pressed(mk) {
                        got = Some(Binding::key(m).with_mods(held_mods(&keys, Some(mk))));
                    }
                }
            }
            if got.is_none() {
                if let Some(b) = mouse.get_just_pressed().find_map(|b| from_bevy_mouse(*b)) {
                    got = Some(Binding::mouse(b).with_mods(held_mods(&keys, None)));
                } else if scroll.delta.y > 0.0 {
                    got = Some(Binding::wheel(co_input::WheelDir::Up));
                } else if scroll.delta.y < 0.0 {
                    got = Some(Binding::wheel(co_input::WheelDir::Down));
                }
            }
            if got.is_none() && pads.iter().any(|p| p.get_just_pressed().next().is_some()) {
                ui.message = "THAT IS A PAD BUTTON - PICK THE PAD COLUMN FOR IT".into();
                ui.rebuild = true;
            }
            match got {
                Some(b) => {
                    captured(ui, cfg, cap, b);
                    keys.clear();
                    mouse.clear();
                }
                None => ui.capture = Some(cap),
            }
        } else {
            let thr = cfg.settings.pad.trigger_threshold;
            let mut got: Option<Binding> = None;
            'pads: for p in pads.iter() {
                for b in p.get_just_pressed() {
                    got = match *b {
                        GamepadButton::LeftTrigger2 => Some(Binding::axis(PadAxis::LeftTrigger2, true, thr)),
                        GamepadButton::RightTrigger2 => Some(Binding::axis(PadAxis::RightTrigger2, true, thr)),
                        other => from_bevy_pad(other).map(Binding::pad),
                    };
                    if got.is_some() {
                        break 'pads;
                    }
                }
                for a in [PadAxis::LeftStickX, PadAxis::LeftStickY, PadAxis::RightStickX, PadAxis::RightStickY] {
                    let v = super::input::pad_value(p, a);
                    if v.abs() > 0.6 {
                        let t = if cap.action.is_analog() { 0.2 } else { 0.5 };
                        got = Some(Binding::axis(a, v > 0.0, t));
                        break 'pads;
                    }
                }
            }
            if got.is_none() && (keys.get_just_pressed().next().is_some() || mouse.get_just_pressed().next().is_some()) {
                ui.message = "THAT IS A KEY - PICK A KEY COLUMN FOR IT (START CANCELS)".into();
                ui.rebuild = true;
            }
            if let Some(b) = got {
                captured(ui, cfg, cap, b);
                for mut p in pads.iter_mut() {
                    p.digital_mut().clear();
                }
            }
        }
        return;
    }

    // ---- mouse
    for (it, tag) in &items_q {
        let Some(def) = ui.items.get(tag.0).copied() else { continue };
        match it {
            // Hover moves focus only when the mouse really moved: a rebuilt button that
            // appears under a resting cursor must not steal pad/keyboard focus.
            Interaction::Hovered if motion.delta != Vec2::ZERO => ui.focus = tag.0,
            Interaction::Hovered => {}
            Interaction::Pressed => {
                ui.focus = tag.0;
                close |= activate(def.id, ui, cfg);
            }
            Interaction::None => {}
        }
    }
    for (it, tag) in &adjust_q {
        if *it == Interaction::Pressed {
            v_adjust(&mut cfg.settings, tag.0, tag.1);
            ui.set_focus(ItemId::Value(tag.0));
            ui.dirty = true;
            ui.rebuild = true;
        }
    }

    // ---- keyboard + pad navigation
    let mut dir = (0, 0);
    let mut act = false;
    let mut back = false;
    let mut clear = false;
    let mut tab_step: i32 = 0;
    let jp = |k: KeyCode| keys.just_pressed(k);
    if jp(KeyCode::ArrowUp) {
        dir = (0, -1);
    } else if jp(KeyCode::ArrowDown) {
        dir = (0, 1);
    } else if jp(KeyCode::ArrowLeft) {
        dir = (-1, 0);
    } else if jp(KeyCode::ArrowRight) {
        dir = (1, 0);
    }
    act |= jp(KeyCode::Enter) || jp(KeyCode::NumpadEnter) || jp(KeyCode::Space);
    back |= jp(KeyCode::Escape);
    clear |= jp(KeyCode::Delete) || jp(KeyCode::Backspace);
    if jp(KeyCode::Tab) {
        tab_step = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) { -1 } else { 1 };
    }
    if jp(KeyCode::PageDown) {
        tab_step = 1;
    }
    if jp(KeyCode::PageUp) {
        tab_step = -1;
    }
    let dt = real.delta_secs();
    let mut stick = Vec2::ZERO;
    for p in pads.iter() {
        let b = |x: GamepadButton| p.just_pressed(x);
        if b(GamepadButton::DPadUp) {
            dir = (0, -1);
        } else if b(GamepadButton::DPadDown) {
            dir = (0, 1);
        } else if b(GamepadButton::DPadLeft) {
            dir = (-1, 0);
        } else if b(GamepadButton::DPadRight) {
            dir = (1, 0);
        }
        act |= b(GamepadButton::South);
        back |= b(GamepadButton::East) || b(GamepadButton::Start);
        clear |= b(GamepadButton::West);
        if b(GamepadButton::RightTrigger) {
            tab_step = 1;
        }
        if b(GamepadButton::LeftTrigger) {
            tab_step = -1;
        }
        let v = Vec2::new(super::input::pad_value(p, PadAxis::LeftStickX), super::input::pad_value(p, PadAxis::LeftStickY));
        if v.length() > stick.length() {
            stick = v;
        }
    }
    // Left stick navigates too, with a 0.22 s repeat.
    if stick.length() > 0.6 {
        ui.stick_repeat -= dt;
        if ui.stick_repeat <= 0.0 && dir == (0, 0) {
            dir = if stick.x.abs() > stick.y.abs() { (stick.x.signum() as i32, 0) } else { (0, -stick.y.signum() as i32) };
            ui.stick_repeat = 0.22;
        }
    } else {
        ui.stick_repeat = 0.0;
    }
    if tab_step != 0 {
        // G9: one press = exactly one tab (one step per frame whatever the device count).
        ui.tab_steps += 1;
        let t = ui.tab.step(tab_step.signum());
        close |= activate(ItemId::Tab(t), ui, cfg);
        ui.rebuild = true;
    }
    let focus = ui.focus_id();
    if dir != (0, 0) {
        match (focus, dir.0) {
            (Some(ItemId::Value(v)), dx) if dx != 0 => {
                v_adjust(&mut cfg.settings, v, dx);
                ui.dirty = true;
                ui.rebuild = true;
            }
            _ => ui.nav(dir.0, dir.1),
        }
    }
    if act {
        if let Some(id) = focus {
            close |= activate(id, ui, cfg);
        }
    }
    if clear {
        if let Some(ItemId::Bind(a, s)) = focus {
            cfg.settings.bindings.clear(a, s);
            ui.message = format!("{} SLOT CLEARED", a.label());
            ui.dirty = true;
            ui.rebuild = true;
        }
    }
    if back || close {
        ui.open = false;
        rt.ui_open = false;
        ui.capture = None;
        ui.swap = None;
        ui.rebuild = true;
        if ui.dirty {
            save(ui, cfg);
        }
        if ui.paused_time {
            vtime.unpause();
            ui.paused_time = false;
        }
        // Whatever closed the screen must not also jump / fire / reopen this frame.
        keys.clear();
        mouse.clear();
        for mut p in pads.iter_mut() {
            p.digital_mut().clear();
        }
    }
}

// ---------------------------------------------------------------- screen building

fn label(p: &mut ChildSpawnerCommands, s: impl Into<String>, font: &Handle<Font>, size: f32, color: Color, width: Option<f32>) {
    let mut n = Node::default();
    if let Some(w) = width {
        n.width = Val::Px(w);
    }
    p.spawn((n, Text::new(s.into()), TextFont { font: font.clone(), font_size: size, ..default() }, TextColor(color)));
}

#[allow(clippy::too_many_arguments)]
fn button(
    p: &mut ChildSpawnerCommands,
    items: &mut Vec<ItemDef>,
    id: ItemId,
    text: &str,
    (w, h): (f32, f32),
    (x, y): (f32, f32),
    font: &Handle<Font>,
    size: f32,
    look: Look,
) {
    let fg = match look {
        Look::Selected | Look::Capture => WHITE,
        Look::Empty => GREY,
        _ => INK,
    };
    let idx = items.len();
    let e = p
        .spawn((
            Button,
            ItemTag(idx),
            Node {
                width: Val::Px(w),
                height: Val::Px(h),
                border: UiRect::all(Val::Px(3.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(WHITE),
            BorderColor(INK),
            Outline::new(Val::Px(0.0), Val::Px(2.0), RED),
        ))
        .with_children(|b| {
            b.spawn((Text::new(text), TextFont { font: font.clone(), font_size: size, ..default() }, TextColor(fg)));
        })
        .id();
    items.push(ItemDef { id, x, y, entity: e, look });
}

fn adjust_btn(p: &mut ChildSpawnerCommands, v: V, d: i32, font: &Handle<Font>) {
    p.spawn((
        Button,
        AdjustTag(v, d),
        Node { width: Val::Px(30.0), height: Val::Px(27.0), border: UiRect::all(Val::Px(3.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
        BackgroundColor(YELLOW),
        BorderColor(INK),
    ))
    .with_children(|b| {
        b.spawn((Text::new(if d < 0 { "-" } else { "+" }), TextFont { font: font.clone(), font_size: 22.0, ..default() }, TextColor(INK)));
    });
}

fn value_rows(p: &mut ChildSpawnerCommands, items: &mut Vec<ItemDef>, s: &Settings, title: &str, vs: &[V], x: f32, f: &UiFonts) {
    label(p, title, &f.title, 30.0, BLUE, None);
    for (i, v) in vs.iter().enumerate() {
        p.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }).with_children(|r| {
            label(r, v_label(*v), &f.bold, 17.0, INK, Some(250.0));
            adjust_btn(r, *v, -1, &f.bold);
            button(r, items, ItemId::Value(*v), &v_text(s, *v), (250.0, 27.0), (x, 1.0 + i as f32), &f.bold, 16.0, Look::Normal);
            adjust_btn(r, *v, 1, &f.bold);
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn rebuild_screen(
    mut commands: Commands,
    mut ui: ResMut<SettingsUi>,
    cfg: Res<InputConfig>,
    rt: Res<InputRuntime>,
    fonts: Option<Res<UiFonts>>,
    roots: Query<Entity, With<ScreenRoot>>,
) {
    if !ui.rebuild {
        return;
    }
    ui.rebuild = false;
    for e in &roots {
        commands.entity(e).despawn();
    }
    let ui = &mut *ui;
    let keep_focus = ui.focus_id();
    ui.items.clear();
    if !ui.open {
        return;
    }
    let Some(f) = fonts else {
        ui.rebuild = true;
        return;
    };
    let f = &*f;
    let s = &cfg.settings;
    let conflicts = s.bindings.conflicts();
    let mut items: Vec<ItemDef> = Vec::new();
    let tab = ui.tab;
    let capture = ui.capture;
    let swap = ui.swap.clone();
    let message = ui.message.clone();
    let (layout, style) = (s.layout, cfg.pad_style);
    commands
        .spawn((
            ScreenRoot,
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
            BackgroundColor(INK.with_alpha(0.55)),
            GlobalZIndex(60),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Percent(95.0),
                    height: Val::Percent(93.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(16.0)),
                    border: UiRect::all(Val::Px(6.0)),
                    row_gap: Val::Px(8.0),
                    ..default()
                },
                BackgroundColor(PAPER),
                BorderColor(INK),
                BoxShadow::new(INK, Val::Px(10.0), Val::Px(10.0), Val::Px(0.0), Val::Px(0.0)),
            ))
            .with_children(|panel| {
                // Header: title + layout switch.
                panel.spawn(Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|h| {
                    h.spawn((Text::new("SETTINGS"), TextFont { font: f.title.clone(), font_size: 60.0, ..default() }, TextColor(RED), TextShadow { offset: Vec2::new(3.0, 3.0), color: INK }));
                    h.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }).with_children(|l| {
                        label(l, "KEYBOARD LABELS", &f.bold, 18.0, INK, None);
                        for (i, lay) in [Layout::Qwerty, Layout::Azerty].into_iter().enumerate() {
                            let look = if s.layout == lay { Look::Selected } else { Look::Normal };
                            button(l, &mut items, ItemId::Layout(lay), lay.name(), (130.0, 38.0), (6.5 + i as f32, -1.0), &f.title, 26.0, look);
                        }
                    });
                });
                // Tabs.
                panel.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(10.0), ..default() }).with_children(|t| {
                    for (i, tb) in Tab::ALL.into_iter().enumerate() {
                        let look = if tb == tab { Look::Selected } else { Look::Normal };
                        button(t, &mut items, ItemId::Tab(tb), tb.name(), (240.0, 42.0), (i as f32 * 3.0, 0.0), &f.title, 30.0, look);
                    }
                });
                // Content.
                panel
                    .spawn((
                        Node { flex_grow: 1.0, flex_direction: FlexDirection::Row, column_gap: Val::Px(34.0), border: UiRect::top(Val::Px(3.0)), padding: UiRect::top(Val::Px(8.0)), ..default() },
                        BorderColor(INK),
                    ))
                    .with_children(|c| match tab {
                        Tab::Controls => {
                            let half = Action::ALL.len().div_ceil(2);
                            for (col, chunk) in Action::ALL.chunks(half).enumerate() {
                                // 1 px of air: 17 rows since the map key; `the_controls_page_fits_the_screen` measures it.
                                c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(1.0), ..default() }).with_children(|cc| {
                                    cc.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(6.0), ..default() }).with_children(|hr| {
                                        label(hr, "ACTION", &f.title, 22.0, BLUE, Some(200.0));
                                        for hd in ["KEY 1", "KEY 2", "PAD"] {
                                            label(hr, hd, &f.title, 22.0, BLUE, Some(150.0));
                                        }
                                    });
                                    for (row, a) in chunk.iter().enumerate() {
                                        cc.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                                            label(r, a.label(), &f.bold, 17.0, INK, Some(200.0));
                                            for (si, slot) in [Slot::Kbm(0), Slot::Kbm(1), Slot::Pad(0)].into_iter().enumerate() {
                                                let b = s.bindings.slot(*a, slot);
                                                let capturing = capture.is_some_and(|c| c.action == *a && c.slot == slot);
                                                let conflict = conflicts.iter().any(|k| k.a == (*a, slot) || k.b == (*a, slot));
                                                let (txt, look) = if capturing {
                                                    ("PRESS...".to_string(), Look::Capture)
                                                } else if let Some(b) = b {
                                                    (b.label(s.layout, cfg.pad_style), if conflict { Look::Conflict } else { Look::Normal })
                                                } else {
                                                    ("--".to_string(), Look::Empty)
                                                };
                                                let x = col as f32 * 4.0 + 1.0 + si as f32;
                                                button(r, &mut items, ItemId::Bind(*a, slot), &txt, (150.0, 27.0), (x, 1.0 + row as f32), &f.bold, 15.0, look);
                                            }
                                        });
                                    }
                                });
                            }
                        }
                        Tab::MousePad => {
                            c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() }).with_children(|cc| {
                                value_rows(cc, &mut items, s, "MOUSE  &  HOLD / TOGGLE", &MOUSE_COL, 1.5, f);
                                let hint = layout_hint(cfg.detected.as_ref().map(|d| d.0));
                                label(cc, hint, &f.body, 15.0, INK, Some(560.0));
                                let pads = if rt.pads.is_empty() { "NO PAD CONNECTED - PLUG ONE IN ANY TIME".to_string() } else { format!("PAD: {}", rt.pads.iter().map(|p| p.1.to_uppercase()).collect::<Vec<_>>().join(", ")) };
                                label(cc, pads, &f.body, 15.0, INK, Some(560.0));
                            });
                            c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() }).with_children(|cc| {
                                value_rows(cc, &mut items, s, "GAMEPAD", &PAD_COL, 5.5, f);
                                label(cc, "HOW THE STICK RESPONDS", &f.body, 15.0, INK, None);
                                cc.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::FlexEnd, column_gap: Val::Px(3.0), height: Val::Px(62.0), ..default() }).with_children(|g| {
                                    for i in 0..32 {
                                        let m = i as f32 / 31.0;
                                        let out = co_input::stick_response(Vec2::new(m, 0.0), s.pad.look_deadzone, s.pad.outer_deadzone, s.pad.curve, s.pad.curve_exponent).x;
                                        g.spawn((Node { width: Val::Px(8.0), height: Val::Px(2.0 + 58.0 * out), ..default() }, BackgroundColor(if out > 0.0 { INK } else { RED })));
                                    }
                                });
                            });
                        }
                        Tab::Video => {
                            c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() }).with_children(|cc| {
                                value_rows(cc, &mut items, s, "VIDEO", &VIDEO_COL, 1.5, f);
                                label(cc, "CHANGES APPLY AS SOON AS YOU MAKE THEM.", &f.body, 15.0, INK, Some(640.0));
                            });
                        }
                    });
                // Message line.
                let (msg, col) = if capture.is_some() { (message.clone(), RED) } else { (message.clone(), BLUE) };
                label(panel, msg, &f.bold, 19.0, col, None);
                // Footer.
                panel.spawn(Node { flex_direction: FlexDirection::Row, justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|ft| {
                    label(
                        ft,
                        "MOUSE: CLICK   \u{2022}   KEYS: ARROWS, ENTER, TAB = TABS, DEL = CLEAR, ESC = BACK   \u{2022}   PAD: D-PAD, A SELECT, B BACK, X CLEAR, LB/RB TABS",
                        &f.body,
                        14.0,
                        INK,
                        Some(900.0),
                    );
                    ft.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(10.0), ..default() }).with_children(|b| {
                        button(b, &mut items, ItemId::Reset, "RESET DEFAULTS", (250.0, 40.0), (2.0, 50.0), &f.title, 24.0, Look::Normal);
                        button(b, &mut items, ItemId::Save, "SAVE", (120.0, 40.0), (5.0, 50.0), &f.title, 24.0, Look::Normal);
                        button(b, &mut items, ItemId::Close, "CLOSE", (120.0, 40.0), (7.0, 50.0), &f.title, 24.0, Look::Normal);
                    });
                });
            });
            // G9: "PRESS A KEY" capture modal / swap prompt over the dimmed screen.
            let modal: Option<(String, String, String)> = if let Some(c) = capture {
                let (big, how) = match c.slot {
                    Slot::Kbm(_) => ("PRESS A KEY", "KEY, MOUSE BUTTON OR WHEEL  \u{2022}  ESC CANCELS  \u{2022}  DEL CLEARS"),
                    Slot::Pad(_) => ("PRESS A BUTTON", "PAD BUTTON, TRIGGER OR STICK  \u{2022}  START CANCELS"),
                };
                Some((big.to_string(), format!("FOR {}", c.action.label()), how.to_string()))
            } else {
                swap.as_ref().map(|sw| {
                    let names: Vec<&str> = sw.others.iter().map(|(a, _)| a.label()).collect();
                    let old = s.bindings.slot(sw.action, sw.slot).map(|o| o.label(layout, style));
                    let (head, what) = swap_lines(&sw.binding.label(layout, style), sw.action.label(), &names, old.as_deref());
                    (head, what, "A / ENTER = SWAP  \u{2022}  B / ESC = CANCEL".to_string())
                })
            };
            if let Some((big, mid, small)) = modal {
                root.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(22.0),
                        top: Val::Percent(34.0),
                        width: Val::Percent(56.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(10.0),
                        padding: UiRect::all(Val::Px(22.0)),
                        border: UiRect::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(YELLOW),
                    BorderColor(INK),
                    BoxShadow::new(INK, Val::Px(12.0), Val::Px(12.0), Val::Px(0.0), Val::Px(0.0)),
                    Transform::from_rotation(Quat::from_rotation_z(-0.015)),
                    GlobalZIndex(70),
                ))
                .with_children(|m| {
                    m.spawn((Text::new(big), Node { width: Val::Percent(100.0), ..default() }, TextFont { font: f.title.clone(), font_size: 54.0, ..default() }, TextColor(RED), TextShadow { offset: Vec2::new(3.0, 3.0), color: INK }, TextLayout::new_with_justify(JustifyText::Center)));
                    m.spawn((Text::new(mid), Node { width: Val::Percent(100.0), ..default() }, TextFont { font: f.title.clone(), font_size: 28.0, ..default() }, TextColor(INK), TextLayout::new_with_justify(JustifyText::Center)));
                    m.spawn((Text::new(small), Node { width: Val::Percent(100.0), ..default() }, TextFont { font: f.bold.clone(), font_size: 18.0, ..default() }, TextColor(INK), TextLayout::new_with_justify(JustifyText::Center)));
                });
            }
        });
    ui.items = items;
    let want = keep_focus.filter(|id| ui.items.iter().any(|d| d.id == *id)).unwrap_or(default_focus(tab));
    ui.focus = 0;
    ui.set_focus(want);
}

/// Focus + state colours (≤ ~110 items, only while the screen is open).
fn style_items(ui: Res<SettingsUi>, mut q: Query<(&mut BackgroundColor, &mut BorderColor, &mut Outline), With<ItemTag>>) {
    if !ui.open {
        return;
    }
    for (i, d) in ui.items.iter().enumerate() {
        let Ok((mut bg, mut border, mut outline)) = q.get_mut(d.entity) else { continue };
        let focused = i == ui.focus;
        let base = match d.look {
            Look::Selected => BLUE,
            Look::Capture => RED,
            Look::Conflict => PINK,
            _ => WHITE,
        };
        let want_bg = if focused && d.look != Look::Capture && d.look != Look::Selected { YELLOW } else { base };
        let want_border = if focused || d.look == Look::Conflict { RED } else { INK };
        let want_w = if focused { Val::Px(3.0) } else { Val::Px(0.0) };
        if bg.0 != want_bg {
            bg.0 = want_bg;
        }
        if border.0 != want_border {
            border.0 = want_border;
        }
        if outline.width != want_w {
            outline.width = want_w;
        }
    }
}

// ---------------------------------------------------------------- test tour

#[derive(Clone, Copy, Debug)]
enum Step {
    Ui(Cmd),
    VirtualPad,
    Pad(GamepadButton),
    Key(KeyCode),
    Help,
}

/// Timeline (seconds after the harness' 30 warm-up frames). Device steps inject REAL
/// input after Bevy's `InputSystem` (keyboard `ButtonInput`, a virtual `Gamepad` entity
/// announced by a `GamepadConnectionEvent`), so the capture / pad-navigation / binding
/// paths run exactly as with hardware.
///
/// G9 timing (wave 3): the jury reel keeps the `input_settings` shots at 3.0 / 7.3 / 11.2 s, so
/// those land on (1) the PRESS A KEY modal, (2) the swap prompt, (3) MOUSE & PAD after ONE RB
/// with MOUSE AIM MULTIPLIER 0.70 -> 0.80. `fxhud4_settings.json` shoots every state.
const TOUR: &[(f32, Step)] = &[
    (1.0, Step::Ui(Cmd::Activate(ItemId::Layout(Layout::Azerty)))),
    (1.6, Step::VirtualPad),
    (2.0, Step::Pad(GamepadButton::DPadDown)),
    (2.2, Step::Pad(GamepadButton::DPadDown)),
    (2.4, Step::Ui(Cmd::Focus(ItemId::Bind(Action::Reload, Slot::Kbm(0))))),
    (2.6, Step::Pad(GamepadButton::South)),
    (4.6, Step::Key(KeyCode::KeyF)),
    (8.0, Step::Pad(GamepadButton::South)),
    (8.8, Step::Pad(GamepadButton::RightTrigger)),
    (9.3, Step::Pad(GamepadButton::DPadDown)),
    (9.7, Step::Pad(GamepadButton::DPadRight)),
    (10.1, Step::Pad(GamepadButton::DPadRight)),
    (11.9, Step::Pad(GamepadButton::RightTrigger)),
    (12.4, Step::Ui(Cmd::Activate(ItemId::Reset))),
    (12.6, Step::Ui(Cmd::Activate(ItemId::Save))),
    (13.1, Step::Ui(Cmd::Activate(ItemId::Tab(Tab::Controls)))),
    (13.4, Step::Pad(GamepadButton::East)),
    (13.6, Step::Help),
];

#[derive(Default)]
struct TourState {
    frames: u32,
    t: f32,
    next: usize,
    vpad: Option<Entity>,
    release_pad: Vec<GamepadButton>,
    release_key: Vec<KeyCode>,
}

#[allow(clippy::too_many_arguments)]
fn tour_inject(
    test: Res<InputTest>,
    real: Res<Time<Real>>,
    mut st: Local<TourState>,
    mut commands: Commands,
    mut conn: EventWriter<GamepadConnectionEvent>,
    mut pads: Query<&mut Gamepad>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut ui: ResMut<SettingsUi>,
    mut rt: ResMut<InputRuntime>,
    mut tel: ResMut<Telemetry>,
) {
    if !test.tour {
        return;
    }
    let st = &mut *st;
    st.frames += 1;
    if st.frames <= 30 {
        return;
    }
    st.t += real.delta_secs();
    // Release last frame's taps.
    if let Some(e) = st.vpad {
        if let Ok(mut p) = pads.get_mut(e) {
            for b in st.release_pad.drain(..) {
                p.digital_mut().release(b);
            }
        }
    }
    for k in st.release_key.drain(..) {
        keys.release(k);
    }
    while st.next < TOUR.len() && TOUR[st.next].0 <= st.t {
        match TOUR[st.next].1 {
            Step::Ui(c) => ui.pending.push(c),
            Step::VirtualPad => {
                let e = commands.spawn_empty().id();
                conn.write(GamepadConnectionEvent::new(e, GamepadConnection::Connected { name: "Virtual pad".into(), vendor_id: None, product_id: None }));
                st.vpad = Some(e);
            }
            Step::Pad(b) => {
                if let Some(Ok(mut p)) = st.vpad.map(|e| pads.get_mut(e)) {
                    p.digital_mut().press(b);
                    p.analog_mut().set(GamepadInput::Button(b), 1.0);
                    st.release_pad.push(b);
                }
            }
            Step::Key(k) => {
                keys.press(k);
                st.release_key.push(k);
            }
            Step::Help => rt.help_open = true,
        }
        st.next += 1;
    }
    // Analog bookkeeping: released buttons read 0.
    if let Some(Ok(mut p)) = st.vpad.map(|e| pads.get_mut(e)) {
        for b in [GamepadButton::DPadDown, GamepadButton::DPadRight, GamepadButton::South, GamepadButton::East, GamepadButton::RightTrigger] {
            if !p.pressed(b) {
                p.analog_mut().set(GamepadInput::Button(b), 0.0);
            }
        }
    }
    // After the screen closes: hold physical KeyW + KeyA (Z + Q on AZERTY) -> forward-left.
    if st.t > 13.8 && st.t < 16.0 {
        keys.press(KeyCode::KeyW);
        keys.press(KeyCode::KeyA);
    } else if st.t >= 16.0 && keys.pressed(KeyCode::KeyW) {
        keys.release(KeyCode::KeyW);
        keys.release(KeyCode::KeyA);
    }
    tel.set("input_tour_t", st.t as f64);
    tel.set("input_settings_open", ui.open as u8 as f64);
}



#[cfg(test)]
mod tests {
    use super::*;

    /// A new action adds a row to a page that has no scroll bar. In the menu every button lies on a 720 px screen; inside a mission, where
    /// the page is not scaled, it has run over the edge since wave 2 (32 px at 1280x720): that may not grow.
    #[test]
    fn the_controls_page_fits_the_screen() {
        for (mode, most) in [(AppMode::Menu, 720.0), (AppMode::Mission, 752.0)] {
            let mut app = crate::testing::headless(mode, 0);
            app.update();
            {
                let mut ui = app.world_mut().resource_mut::<SettingsUi>();
                (ui.open, ui.tab, ui.rebuild) = (true, Tab::Controls, true);
            }
            // The fonts load on other threads; without them every text is 0 px high.
            let mut ready = 0;
            for _ in 0..400 {
                app.update();
                std::thread::sleep(std::time::Duration::from_millis(5));
                let w = app.world_mut();
                let lettered = w.query_filtered::<&ComputedNode, (With<Text>, With<ChildOf>)>().iter(w).filter(|n| n.size.y > 10.0).count();
                ready += (lettered > 100) as u32;
                if ready > 5 {
                    break;
                }
            }
            assert!(ready > 5, "{mode:?}: no font was loaded");
            let w = app.world_mut();
            assert_eq!(w.query::<&Window>().single(w).unwrap().height(), 720.0);
            let ends: Vec<f32> = w.query_filtered::<(&ComputedNode, &GlobalTransform), With<ItemTag>>().iter(w).map(|(n, t)| t.translation().y + n.size.y * 0.5).collect();
            let last = ends.iter().copied().fold(0.0, f32::max);
            println!("PAGE {mode:?}: {} buttons, the last ends at {last}", ends.len());
            assert!(ends.len() > Action::ALL.len() * 3 && last <= most, "{mode:?}: the last button ends at {last}, allowed {most}");
        }
    }
    use crate::plugins::hud::dev_string;

    const ALL_V: [V; 26] = [
        V::MouseSens, V::MouseAds, V::MouseInvert, V::CrouchMode, V::AimMode, V::SprintMode, V::SneakMode, V::LayoutAuto, V::PadLook, V::PadAds,
        V::PadInvert, V::PadLookDz, V::PadMoveDz, V::PadOuter, V::PadCurve, V::PadExp, V::PadTrigger, V::AimAssist, V::Fullscreen, V::Vsync,
        V::Fov, V::Shake, V::HudScale, V::Panels, V::Onomatopoeia, V::Ink,
    ];

    /// The tag showed "G" or "R3" whatever the player had bound to STRIKE; the pad kicks with the D-pad.
    #[test]
    fn the_strike_label_is_the_bound_key() {
        use co_input::{Action, Binding, Key, PadStyle, Slot};
        let mut s = Settings::default();
        assert_eq!((strike_label(&s, false, PadStyle::default()), StrikeLabel::default().0), ("G".to_string(), "G".to_string()));
        let pad = strike_label(&s, true, PadStyle::default());
        assert!(pad != "G" && pad != "R3" && pad != "?", "{pad}");
        s.bindings.rebind(Action::Kick, Slot::Kbm(0), Binding::key(Key::KeyT)).unwrap();
        assert_eq!(strike_label(&s, false, PadStyle::default()), "T");
    }

    #[test]
    fn screen_text_is_player_facing() {
        // F7 closure: every label / value / message the screen can show passes the HUD's
        // developer-string rule (no deg/count, CO_, slot, scripted run, file paths).
        let mut s = Settings::default();
        let mut texts: Vec<String> = Vec::new();
        for _ in 0..3 {
            for v in ALL_V {
                texts.push(v_label(v).into());
                texts.push(v_text(&s, v));
                v_adjust(&mut s, v, 1);
            }
        }
        for t in Tab::ALL {
            texts.push(t.name().into());
        }
        for a in Action::ALL {
            texts.push(a.label().into());
        }
        for note in ["defaults (scripted run)", "loaded /Users/x/settings.json", "parse error in settings.json: line 3", "defaults (no file)"] {
            texts.push(load_message(note));
        }
        texts.push(layout_hint(Some(Layout::Azerty)));
        texts.push(layout_hint(None));
        for t in &texts {
            assert_eq!(dev_string(t), None, "{t:?}");
        }
        assert!(!texts.iter().any(|t| t.contains("deg/count")));
    }

    #[test]
    fn one_tab_per_press_and_swaps_never_unbind() {
        // G9: RB / LB move exactly one tab and wrap.
        assert_eq!(Tab::Controls.step(1), Tab::MousePad);
        assert_eq!(Tab::MousePad.step(1), Tab::Video);
        assert_eq!(Tab::Video.step(1), Tab::Controls);
        assert_eq!(Tab::Controls.step(-1), Tab::Video);
        // A key used elsewhere is detected before the rebind (-> swap prompt)...
        let mut cfg = InputConfig { settings: Settings::default(), path: None, load_note: String::new(), detected: None, pad_style: co_input::PadStyle::default() };
        let b = &mut cfg.settings.bindings;
        let f = Binding::key(co_input::Key::KeyF);
        let users = users_of(b, Action::Reload, Slot::Kbm(0), &f);
        assert!(!users.is_empty(), "F is a default binding of some action");
        let (other, oslot) = users[0];
        let old = b.slot(Action::Reload, Slot::Kbm(0));
        assert!(old.is_some());
        // ...and the confirmed swap hands RELOAD's old key to the other action.
        let mut ui = SettingsUi::default();
        do_swap(&mut ui, &mut cfg, SwapAsk { action: Action::Reload, slot: Slot::Kbm(0), binding: f, others: users.clone() });
        let b = &cfg.settings.bindings;
        assert_eq!(b.slot(Action::Reload, Slot::Kbm(0)), Some(f));
        assert_eq!(b.slot(other, oslot), old, "the other action got RELOAD's old key");
        assert!(b.conflicts().is_empty());
        assert_eq!((ui.swaps, ui.unbound), (1, 0));
        let (h, w) = swap_lines("F", "RELOAD", &["INTERACT"], Some("R"));
        assert_eq!(h, "F IS USED BY INTERACT");
        assert!(w.contains("R -> INTERACT"));
        assert_eq!(dev_string(&h), None);
        assert_eq!(dev_string(&w), None);
    }

    #[test]
    fn settings_view_mirrors_the_saved_settings() {
        let mut s = Settings::default();
        s.video.fov_deg = 82.0;
        s.video.comic_panels = false;
        s.layout = Layout::Azerty;
        let v = settings_view(&s, true);
        assert_eq!(v.fov_deg, 82.0);
        assert!(!v.comic_panels && v.azerty && v.pad_active);
        assert!(same_view(&v, &settings_view(&s, true)));
        assert!(!same_view(&v, &settings_view(&s, false)));
    }
}
