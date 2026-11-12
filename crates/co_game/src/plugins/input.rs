//! INPUT lane. Devices -> `PlayerIntent`. Keyboard bindings are PHYSICAL key
//! positions (Bevy `KeyCode`), so the default WASD block is ZQSD on AZERTY with
//! no remap; the layout setting only changes the labels shown to the player.
use crate::state::*;
use bevy::input::gamepad::{Gamepad, GamepadAxis, GamepadButton};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, PrimaryWindow};

pub struct InputPlugin;

#[derive(Resource, Clone, Debug)]
pub struct LookSettings {
    /// Radians per mouse count.
    pub mouse_sens: f32,
    /// Radians per second at full stick.
    pub stick_sens: f32,
    pub invert_y: bool,
}

impl Default for LookSettings {
    fn default() -> Self {
        Self { mouse_sens: 0.0022, stick_sens: 3.2, invert_y: false }
    }
}

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LookSettings>()
            .add_systems(Update, (cursor_grab, read_devices).chain().in_set(CoSet::Input));
    }
}

fn cursor_grab(mut windows: Query<&mut Window, With<PrimaryWindow>>, mouse: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>, args: Res<crate::cli::Args>) {
    if args.scenario.is_some() {
        return;
    }
    let Ok(mut w) = windows.single_mut() else { return };
    if mouse.just_pressed(MouseButton::Left) {
        w.cursor_options.grab_mode = CursorGrabMode::Locked;
        w.cursor_options.visible = false;
    }
    if keys.just_pressed(KeyCode::Escape) {
        w.cursor_options.grab_mode = CursorGrabMode::None;
        w.cursor_options.visible = true;
    }
}

fn dead(v: f32) -> f32 {
    if v.abs() < 0.12 { 0.0 } else { (v - 0.12 * v.signum()) / 0.88 }
}

#[allow(clippy::too_many_arguments)]
fn read_devices(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    pads: Query<&Gamepad>,
    settings: Res<LookSettings>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut intent: ResMut<PlayerIntent>,
) {
    let grabbed = windows.single().map(|w| w.cursor_options.grab_mode != CursorGrabMode::None).unwrap_or(false);
    let mut it = PlayerIntent { sampled_at: real.elapsed_secs_f64(), ..default() };
    let mut mv = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyW) { mv.y += 1.0; }
    if keys.pressed(KeyCode::KeyS) { mv.y -= 1.0; }
    if keys.pressed(KeyCode::KeyD) { mv.x += 1.0; }
    if keys.pressed(KeyCode::KeyA) { mv.x -= 1.0; }
    if grabbed {
        let inv = if settings.invert_y { -1.0 } else { 1.0 };
        it.look_delta = Vec2::new(motion.delta.x, -motion.delta.y * inv) * settings.mouse_sens;
    }
    it.fire_held = mouse.pressed(MouseButton::Left) && grabbed;
    it.fire_pressed = mouse.just_pressed(MouseButton::Left) && grabbed;
    it.aim_held = mouse.pressed(MouseButton::Right);
    it.sprint_held = keys.pressed(KeyCode::ShiftLeft);
    it.sneak_held = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::KeyV);
    it.crouch_toggle = keys.just_pressed(KeyCode::KeyC) || keys.just_pressed(KeyCode::ControlLeft);
    it.prone_toggle = keys.just_pressed(KeyCode::KeyX);
    it.jump_pressed = keys.just_pressed(KeyCode::Space);
    it.reload_pressed = keys.just_pressed(KeyCode::KeyR);
    it.interact_pressed = keys.just_pressed(KeyCode::KeyF);
    it.shoulder_swap_pressed = keys.just_pressed(KeyCode::Tab);
    it.thermal_toggle = keys.just_pressed(KeyCode::KeyT);
    it.night_vision_toggle = keys.just_pressed(KeyCode::KeyN);
    it.pause_pressed = keys.just_pressed(KeyCode::Escape);
    for (i, k) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5].iter().enumerate() {
        if keys.just_pressed(*k) {
            it.weapon_slot = Some(i as u8);
        }
    }
    if keys.pressed(KeyCode::KeyQ) { it.lean -= 1.0; }
    if keys.pressed(KeyCode::KeyE) { it.lean += 1.0; }

    let dt = time.delta_secs();
    for pad in &pads {
        let lx = dead(pad.get(GamepadAxis::LeftStickX).unwrap_or(0.0));
        let ly = dead(pad.get(GamepadAxis::LeftStickY).unwrap_or(0.0));
        let rx = dead(pad.get(GamepadAxis::RightStickX).unwrap_or(0.0));
        let ry = dead(pad.get(GamepadAxis::RightStickY).unwrap_or(0.0));
        if lx != 0.0 || ly != 0.0 {
            mv = Vec2::new(lx, ly);
        }
        // Cubic response curve: precise near centre, fast at the edge.
        let curve = |v: f32| v * v * v * 0.6 + v * 0.4;
        it.look_delta += Vec2::new(curve(rx), curve(ry)) * settings.stick_sens * dt;
        let rt = pad.get(GamepadButton::RightTrigger2).unwrap_or(0.0);
        let lt = pad.get(GamepadButton::LeftTrigger2).unwrap_or(0.0);
        it.fire_held |= rt > 0.35;
        it.fire_pressed |= pad.just_pressed(GamepadButton::RightTrigger2);
        it.aim_held |= lt > 0.35;
        it.sprint_held |= pad.pressed(GamepadButton::LeftThumb);
        it.crouch_toggle |= pad.just_pressed(GamepadButton::East);
        it.jump_pressed |= pad.just_pressed(GamepadButton::South);
        it.reload_pressed |= pad.just_pressed(GamepadButton::West);
        it.interact_pressed |= pad.just_pressed(GamepadButton::West);
        it.shoulder_swap_pressed |= pad.just_pressed(GamepadButton::RightThumb);
        if pad.just_pressed(GamepadButton::North) { it.weapon_cycle = 1; }
        if pad.just_pressed(GamepadButton::DPadUp) { it.thermal_toggle = true; }
        if pad.pressed(GamepadButton::LeftTrigger) { it.lean -= 1.0; }
        if pad.pressed(GamepadButton::RightTrigger) { it.lean += 1.0; }
    }
    it.move_axis = if mv.length() > 1.0 { mv.normalize() } else { mv };
    it.lean = it.lean.clamp(-1.0, 1.0);
    *intent = it;
}
