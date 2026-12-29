//! Devices -> decoded intent (pure mirror of the client's `PlayerIntent`).
//! Mouse look is raw: counts x sensitivity, no smoothing, no acceleration added.
//! Sticks get a RADIAL dead zone + response curve (per-axis dead zones make diagonals
//! snap to the axes).
use crate::action::Action;
use crate::bindings::{ActionFrame, Bindings, InputSource};
use crate::settings::{PressMode, Settings, MOUSE_BASE_RAD_PER_COUNT};
use glam::Vec2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Intent {
    pub move_axis: Vec2,
    pub look_delta: Vec2,
    pub fire_held: bool,
    pub fire_pressed: bool,
    pub aim_held: bool,
    pub sprint_held: bool,
    pub sneak_held: bool,
    pub crouch_toggle: bool,
    pub prone_toggle: bool,
    pub jump_pressed: bool,
    pub reload_pressed: bool,
    pub interact_pressed: bool,
    pub weapon_slot: Option<u8>,
    pub weapon_cycle: i8,
    pub lean: f32,
    pub thermal_toggle: bool,
    pub night_vision_toggle: bool,
    /// The one goggles button of the pad: off -> night vision -> thermal -> off.
    pub goggles_cycle: bool,
    pub shoulder_swap_pressed: bool,
    pub map_pressed: bool,
    pub kick_pressed: bool,
    pub pause_pressed: bool,
    pub help_pressed: bool,
}

/// Radial dead zone + response curve. Returns a vector of length 0..1.
pub fn stick_response(v: Vec2, inner: f32, outer: f32, curve: crate::settings::Curve, exponent: f32) -> Vec2 {
    let m = v.length();
    if m <= inner || m < 1e-6 {
        return Vec2::ZERO;
    }
    let n = ((m - inner) / (outer - inner).max(1e-3)).clamp(0.0, 1.0);
    v / m * curve.apply(n, exponent)
}

/// Last device family used (for glyphs in prompts and the help overlay).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    KeyboardMouse,
    Gamepad,
}

#[derive(Clone, Debug, Default)]
pub struct IntentBuilder {
    pub prev: ActionFrame,
    pub aim_latched: bool,
    pub sprint_latched: bool,
    pub sneak_latched: bool,
    pub last_device: Device,
}

impl IntentBuilder {
    /// One frame. `mouse_counts` = raw mouse motion this frame (x right, y DOWN, as the
    /// OS reports it); `look_enabled` = cursor captured (mouse look only then);
    /// `dt` = frame seconds (stick/arrow look is a rate).
    pub fn update(&mut self, b: &Bindings, s: &Settings, src: &dyn InputSource, mouse_counts: Vec2, look_enabled: bool, dt: f32) -> Intent {
        let f = b.evaluate(src, &self.prev);
        let mut it = Intent::default();
        if f.pad_used {
            self.last_device = Device::Gamepad;
        } else if f.kbm_used || mouse_counts != Vec2::ZERO {
            self.last_device = Device::KeyboardMouse;
        }

        // --- move: keys are digital, the stick is analog with a radial dead zone.
        let kx = f.digital(Action::MoveRight) - f.digital(Action::MoveLeft);
        let ky = f.digital(Action::MoveForward) - f.digital(Action::MoveBack);
        let keys = Vec2::new(kx, ky);
        let stick_raw = Vec2::new(f.analog(Action::MoveRight) - f.analog(Action::MoveLeft), f.analog(Action::MoveForward) - f.analog(Action::MoveBack));
        let stick = stick_response(stick_raw, s.pad.move_deadzone, s.pad.outer_deadzone, crate::settings::Curve::Linear, 1.0);
        let mv = if keys != Vec2::ZERO { keys } else { stick };
        it.move_axis = if mv.length() > 1.0 { mv.normalize() } else { mv };

        // --- buttons
        let p = |a: Action| f.pressed(a);
        it.fire_held = f.held(Action::Fire);
        it.fire_pressed = p(Action::Fire);
        it.jump_pressed = p(Action::Jump);
        it.reload_pressed = p(Action::Reload);
        it.interact_pressed = p(Action::Interact);
        it.prone_toggle = p(Action::Prone);
        it.goggles_cycle = p(Action::Thermal) && f.pressed_pad[Action::Thermal.index()];
        it.thermal_toggle = p(Action::Thermal) && !it.goggles_cycle;
        it.night_vision_toggle = p(Action::NightVision);
        it.shoulder_swap_pressed = p(Action::ShoulderSwap);
        it.map_pressed = p(Action::Map);
        it.kick_pressed = p(Action::Kick);
        it.pause_pressed = p(Action::Pause);
        it.help_pressed = p(Action::Help);
        for (i, a) in [Action::Slot1, Action::Slot2, Action::Slot3, Action::Slot4, Action::Slot5].iter().enumerate() {
            if p(*a) {
                it.weapon_slot = Some(i as u8);
            }
        }
        if p(Action::WeaponNext) {
            it.weapon_cycle = 1;
        } else if p(Action::WeaponPrev) {
            it.weapon_cycle = -1;
        }
        if f.held(Action::LeanLeft) {
            it.lean -= 1.0;
        }
        if f.held(Action::LeanRight) {
            it.lean += 1.0;
        }

        // --- hold vs toggle
        it.aim_held = match s.modes.aim {
            PressMode::Hold => f.held(Action::Aim),
            PressMode::Toggle => {
                if p(Action::Aim) {
                    self.aim_latched = !self.aim_latched;
                }
                self.aim_latched
            }
        };
        it.sprint_held = match s.modes.sprint {
            PressMode::Hold => f.held(Action::Sprint),
            PressMode::Toggle => {
                if p(Action::Sprint) {
                    self.sprint_latched = !self.sprint_latched;
                }
                // Toggle sprint ends when the player stops pushing forward or aims.
                if it.move_axis.y < 0.1 || it.aim_held {
                    self.sprint_latched = false;
                }
                self.sprint_latched
            }
        };
        it.sneak_held = match s.modes.sneak {
            PressMode::Hold => f.held(Action::Sneak),
            PressMode::Toggle => {
                if p(Action::Sneak) {
                    self.sneak_latched = !self.sneak_latched;
                }
                if it.sprint_held {
                    self.sneak_latched = false;
                }
                self.sneak_latched
            }
        };
        // MOTION flips stance on `crouch_toggle`; HOLD mode flips on press AND release.
        it.crouch_toggle = match s.modes.crouch {
            PressMode::Toggle => p(Action::Crouch),
            PressMode::Hold => p(Action::Crouch) || f.released(Action::Crouch),
        };

        // --- look
        let ads = it.aim_held;
        if look_enabled {
            let inv = if s.mouse.invert_y { -1.0 } else { 1.0 };
            let k = MOUSE_BASE_RAD_PER_COUNT * s.mouse.sensitivity * if ads { s.mouse.ads_multiplier } else { 1.0 };
            it.look_delta = Vec2::new(mouse_counts.x, -mouse_counts.y * inv) * k;
        }
        let rate = s.pad.look_speed_deg.to_radians() * if ads { s.pad.ads_multiplier } else { 1.0 } * dt;
        let look_raw = Vec2::new(f.analog(Action::LookRight) - f.analog(Action::LookLeft), f.analog(Action::LookUp) - f.analog(Action::LookDown));
        let mut stick = stick_response(look_raw, s.pad.look_deadzone, s.pad.outer_deadzone, s.pad.curve, s.pad.curve_exponent);
        if s.pad.invert_y {
            stick.y = -stick.y;
        }
        let keys_look = Vec2::new(f.digital(Action::LookRight) - f.digital(Action::LookLeft), f.digital(Action::LookUp) - f.digital(Action::LookDown));
        // Arrow keys look at 60 % of full stick speed (keyboard-only accessibility).
        it.look_delta += (stick + keys_look * 0.6) * rate;

        it.lean = it.lean.clamp(-1.0, 1.0);
        self.prev = f;
        it
    }

    /// Clear latches (settings screen opened, respawn).
    pub fn reset(&mut self) {
        *self = IntentBuilder { last_device: self.last_device, ..Default::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binding::*;
    use crate::bindings::Btn;
    use crate::settings::Curve;
    use std::collections::{HashMap, HashSet};

    #[derive(Default)]
    struct Fake {
        held: HashSet<Key>,
        just: HashSet<Key>,
        released: HashSet<Key>,
        mouse: HashSet<MouseBtn>,
        pad: HashSet<PadButton>,
        axes: HashMap<PadAxis, f32>,
        wheel: f32,
    }
    impl InputSource for Fake {
        fn key(&self, k: Key) -> Btn {
            Btn { held: self.held.contains(&k), pressed: self.just.contains(&k), released: self.released.contains(&k) }
        }
        fn mouse(&self, b: MouseBtn) -> Btn {
            Btn { held: self.mouse.contains(&b), pressed: self.mouse.contains(&b), released: false }
        }
        fn wheel(&self) -> f32 {
            self.wheel
        }
        fn pad_button(&self, b: PadButton) -> Btn {
            Btn { held: self.pad.contains(&b), pressed: false, released: false }
        }
        fn pad_axis(&self, a: PadAxis) -> f32 {
            *self.axes.get(&a).unwrap_or(&0.0)
        }
    }

    fn press(f: &mut Fake, k: Key) {
        f.held.insert(k);
        f.just.insert(k);
    }

    #[test]
    fn physical_w_moves_forward_on_both_layouts() {
        for layout in [Layout::Qwerty, Layout::Azerty] {
            let mut s = Settings::default();
            s.layout = layout;
            s.bindings = Bindings::preset(layout);
            let mut f = Fake::default();
            press(&mut f, Key::KeyW); // printed Z on AZERTY
            press(&mut f, Key::KeyA); // printed Q on AZERTY
            let it = IntentBuilder::default().update(&s.bindings, &s, &f, Vec2::ZERO, true, 1.0 / 60.0);
            assert!(it.move_axis.y > 0.7 && it.move_axis.x < -0.7, "{layout:?} {:?}", it.move_axis);
            assert!((it.move_axis.length() - 1.0).abs() < 1e-5, "diagonal normalised");
        }
    }

    #[test]
    fn mouse_look_is_raw_and_same_frame() {
        let s = Settings::default();
        let f = Fake::default();
        let mut b = IntentBuilder::default();
        let it = b.update(&s.bindings, &s, &f, Vec2::new(100.0, 50.0), true, 1.0 / 60.0);
        assert!((it.look_delta.x - 100.0 * MOUSE_BASE_RAD_PER_COUNT).abs() < 1e-7);
        assert!((it.look_delta.y + 50.0 * MOUSE_BASE_RAD_PER_COUNT).abs() < 1e-7, "mouse down = pitch down");
        // Next frame with no motion: zero (no smoothing tail).
        let it2 = b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 1.0 / 60.0);
        assert_eq!(it2.look_delta, Vec2::ZERO);
        // Uncaptured cursor: no look.
        let it3 = b.update(&s.bindings, &s, &f, Vec2::new(100.0, 0.0), false, 1.0 / 60.0);
        assert_eq!(it3.look_delta, Vec2::ZERO);
        // Invert Y.
        let mut s2 = Settings::default();
        s2.mouse.invert_y = true;
        let it4 = b.update(&s2.bindings, &s2, &f, Vec2::new(0.0, 50.0), true, 1.0 / 60.0);
        assert!(it4.look_delta.y > 0.0);
    }

    #[test]
    fn radial_deadzone_and_curve() {
        assert_eq!(stick_response(Vec2::new(0.1, 0.05), 0.15, 0.95, Curve::Linear, 1.0), Vec2::ZERO);
        let full = stick_response(Vec2::new(0.7, 0.7), 0.15, 0.95, Curve::Linear, 1.0);
        assert!((full.length() - 1.0).abs() < 1e-5);
        // Diagonal stays diagonal (no axis snapping).
        let d = stick_response(Vec2::new(0.3, 0.3), 0.15, 0.95, Curve::Classic, 2.0);
        assert!((d.x - d.y).abs() < 1e-6 && d.x > 0.0);
        // Classic is gentler than linear at half travel.
        let l = stick_response(Vec2::new(0.55, 0.0), 0.15, 0.95, Curve::Linear, 1.0).x;
        let c = stick_response(Vec2::new(0.55, 0.0), 0.15, 0.95, Curve::Classic, 1.0).x;
        assert!(c < l);
    }

    #[test]
    fn pad_drives_everything_and_triggers_use_threshold() {
        let s = Settings::default();
        let mut f = Fake::default();
        f.axes.insert(PadAxis::LeftStickY, 1.0);
        f.axes.insert(PadAxis::RightStickX, 1.0);
        f.axes.insert(PadAxis::RightTrigger2, 0.4); // past 0.35, below Bevy's 0.75 press point
        f.pad.insert(PadButton::South);
        let mut b = IntentBuilder::default();
        let it = b.update(&s.bindings, &s, &f, Vec2::ZERO, false, 0.1);
        assert!(it.move_axis.y > 0.99);
        assert!(it.fire_held && it.fire_pressed && it.jump_pressed);
        let expect = 185f32.to_radians() * 0.1;
        assert!((it.look_delta.x - expect).abs() < 1e-4, "{} vs {expect}", it.look_delta.x);
        assert_eq!(b.last_device, Device::Gamepad);
        // Held next frame: no new press edge.
        let it2 = b.update(&s.bindings, &s, &f, Vec2::ZERO, false, 0.1);
        assert!(it2.fire_held && !it2.fire_pressed && !it2.jump_pressed);
    }

    #[test]
    fn toggle_modes() {
        let mut s = Settings::default();
        s.modes.aim = PressMode::Toggle;
        s.modes.crouch = PressMode::Hold;
        let mut b = IntentBuilder::default();
        let mut f = Fake::default();
        f.mouse.insert(MouseBtn::Right);
        assert!(b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016).aim_held);
        f.mouse.clear();
        assert!(b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016).aim_held, "toggle latched");
        f.mouse.insert(MouseBtn::Right);
        assert!(!b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016).aim_held, "second press unlatches");
        f.mouse.clear();
        // Crouch HOLD: toggle on press and on release.
        press(&mut f, Key::KeyC);
        assert!(b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016).crouch_toggle);
        f.just.clear();
        assert!(!b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016).crouch_toggle);
        f.held.clear();
        assert!(b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016).crouch_toggle, "release flips back");
    }

    #[test]
    fn tap_inside_one_frame_is_not_lost_and_modifiers_shadow() {
        let mut s = Settings::default();
        let mut f = Fake::default();
        f.just.insert(Key::KeyR); // pressed + released within the frame: held=false
        let mut b = IntentBuilder::default();
        assert!(b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016).reload_pressed);
        // Ctrl+R bound to interact shadows plain R (reload) only while Ctrl is held.
        s.bindings
            .rebind(Action::Interact, crate::bindings::Slot::Kbm(1), Binding::key(Key::KeyR).with_mods(Mods { ctrl: true, ..Mods::NONE }))
            .unwrap();
        f.held.insert(Key::ControlRight);
        let it = b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016);
        assert!(it.interact_pressed && !it.reload_pressed);
        // Shift (sprint) + R still reloads: plain bindings ignore unrelated modifiers.
        f.held.clear();
        f.held.insert(Key::ShiftLeft);
        let it = b.update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016);
        assert!(it.reload_pressed && it.sprint_held && !it.interact_pressed);
    }

    #[test]
    fn wheel_cycles_and_slots() {
        let s = Settings::default();
        let mut f = Fake::default();
        f.wheel = -1.0;
        press(&mut f, Key::Digit3);
        let it = IntentBuilder::default().update(&s.bindings, &s, &f, Vec2::ZERO, true, 0.016);
        assert_eq!(it.weapon_cycle, 1);
        assert_eq!(it.weapon_slot, Some(2));
    }
}
