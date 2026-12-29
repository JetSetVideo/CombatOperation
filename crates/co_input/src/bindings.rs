//! `Bindings`: action -> keyboard/mouse slots + gamepad slots, presets, conflicts,
//! rebinding, and per-frame evaluation against any `InputSource`.
use crate::action::Action;
use crate::binding::*;
use serde::{Deserialize, Serialize};

/// Keyboard/mouse slots per action (primary, secondary) and gamepad slots.
pub const KBM_SLOTS: usize = 2;
pub const PAD_SLOTS: usize = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActionBinds {
    pub action: Action,
    #[serde(default)]
    pub kbm: [Option<Binding>; KBM_SLOTS],
    #[serde(default)]
    pub pad: [Option<Binding>; PAD_SLOTS],
}

/// Which slot of an action (UI addressing).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Kbm(usize),
    Pad(usize),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bindings {
    pub actions: Vec<ActionBinds>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    pub binding: Binding,
    pub a: (Action, Slot),
    pub b: (Action, Slot),
}

/// Pressed this frame / held / released for one button-like control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Btn {
    pub held: bool,
    pub pressed: bool,
    pub released: bool,
}

/// What the devices say this frame. The client implements it over Bevy resources;
/// tests implement it over a plain struct.
pub trait InputSource {
    fn key(&self, k: Key) -> Btn;
    fn mouse(&self, b: MouseBtn) -> Btn;
    /// Wheel lines this frame (+ = up).
    fn wheel(&self) -> f32;
    /// Any connected pad.
    fn pad_button(&self, b: PadButton) -> Btn;
    /// Strongest deflection over connected pads, -1..1 (triggers 0..1).
    fn pad_axis(&self, a: PadAxis) -> f32;
    fn mods(&self) -> Mods {
        let h = |a: Key, b: Key| self.key(a).held || self.key(b).held;
        Mods {
            shift: h(Key::ShiftLeft, Key::ShiftRight),
            ctrl: h(Key::ControlLeft, Key::ControlRight),
            alt: h(Key::AltLeft, Key::AltRight),
            meta: h(Key::SuperLeft, Key::SuperRight),
        }
    }
}

/// One frame of evaluated actions.
#[derive(Clone, Debug)]
pub struct ActionFrame {
    pub held: [bool; Action::ALL.len()],
    pub pressed: [bool; Action::ALL.len()],
    pub released: [bool; Action::ALL.len()],
    /// The press came from the pad.
    pub pressed_pad: [bool; Action::ALL.len()],
    /// 0..1 digital strength (keys = 1).
    pub digital: [f32; Action::ALL.len()],
    /// 0..1 raw analog strength from pad axes (no dead zone yet: sticks get a radial
    /// dead zone in 2D by the intent builder).
    pub analog: [f32; Action::ALL.len()],
    /// A pad control drove something this frame (for glyph switching).
    pub pad_used: bool,
    pub kbm_used: bool,
}

impl Default for ActionFrame {
    fn default() -> Self {
        const N: usize = Action::ALL.len();
        Self { held: [false; N], pressed: [false; N], released: [false; N], pressed_pad: [false; N], digital: [0.0; N], analog: [0.0; N], pad_used: false, kbm_used: false }
    }
}

impl ActionFrame {
    pub fn held(&self, a: Action) -> bool {
        self.held[a.index()]
    }
    pub fn pressed(&self, a: Action) -> bool {
        self.pressed[a.index()]
    }
    pub fn released(&self, a: Action) -> bool {
        self.released[a.index()]
    }
    pub fn digital(&self, a: Action) -> f32 {
        self.digital[a.index()]
    }
    pub fn analog(&self, a: Action) -> f32 {
        self.analog[a.index()]
    }
}

fn k(key: Key) -> Option<Binding> {
    Some(Binding::key(key))
}
fn p(b: PadButton) -> Option<Binding> {
    Some(Binding::pad(b))
}
fn ax(a: PadAxis, pos: bool, t: f32) -> Option<Binding> {
    Some(Binding::axis(a, pos, t))
}

impl Bindings {
    /// Default preset. Physical positions are identical for both layouts (the WASD block
    /// IS the ZQSD block on AZERTY; Q/E lean = A/E; X prone = X; wave-1 defaults kept), so the
    /// layout only changes the labels. Kept as a function of the layout so a layout that
    /// needs letter-mnemonic moves (e.g. a map key on `M`) can diverge in one place.
    pub fn preset(layout: Layout) -> Bindings {
        use Action::*;
        use Key::*;
        use PadButton as B;
        let stick = 0.2;
        let trig = 0.35;
        let mk = |action: Action, a: Option<Binding>, b: Option<Binding>, pad: Option<Binding>| ActionBinds { action, kbm: [a, b], pad: [pad] };
        let mut v = vec![
            mk(MoveForward, k(KeyW), None, ax(PadAxis::LeftStickY, true, stick)),
            mk(MoveBack, k(KeyS), None, ax(PadAxis::LeftStickY, false, stick)),
            mk(MoveLeft, k(KeyA), None, ax(PadAxis::LeftStickX, false, stick)),
            mk(MoveRight, k(KeyD), None, ax(PadAxis::LeftStickX, true, stick)),
            mk(LookUp, k(ArrowUp), None, ax(PadAxis::RightStickY, true, stick)),
            mk(LookDown, k(ArrowDown), None, ax(PadAxis::RightStickY, false, stick)),
            mk(LookLeft, k(ArrowLeft), None, ax(PadAxis::RightStickX, false, stick)),
            mk(LookRight, k(ArrowRight), None, ax(PadAxis::RightStickX, true, stick)),
            mk(Fire, Some(Binding::mouse(MouseBtn::Left)), None, ax(PadAxis::RightTrigger2, true, trig)),
            mk(Aim, Some(Binding::mouse(MouseBtn::Right)), None, ax(PadAxis::LeftTrigger2, true, trig)),
            mk(Sprint, k(ShiftLeft), None, p(B::LeftThumb)),
            mk(Sneak, k(AltLeft), k(KeyV), p(B::Select)),
            mk(Crouch, k(KeyC), k(ControlLeft), p(B::East)),
            mk(Prone, k(KeyX), None, p(B::DPadDown)),
            mk(Jump, k(Space), None, p(B::South)),
            mk(Reload, k(KeyR), None, p(B::West)),
            mk(Interact, k(KeyF), None, p(B::DPadRight)),
            mk(Slot1, k(Digit1), None, None),
            mk(Slot2, k(Digit2), None, None),
            mk(Slot3, k(Digit3), None, None),
            mk(Slot4, k(Digit4), None, None),
            mk(Slot5, k(Digit5), None, None),
            mk(WeaponNext, Some(Binding::wheel(WheelDir::Down)), None, p(B::North)),
            mk(WeaponPrev, Some(Binding::wheel(WheelDir::Up)), None, None),
            mk(LeanLeft, k(KeyQ), None, p(B::LeftTrigger)),
            mk(LeanRight, k(KeyE), None, p(B::RightTrigger)),
            mk(Thermal, k(KeyT), None, p(B::DPadUp)),
            // Pad: the Thermal button cycles both goggles (`Intent::goggles_cycle`), which frees one button for STRIKE.
            mk(NightVision, k(KeyN), None, None),
            mk(ShoulderSwap, Some(Binding::mouse(MouseBtn::Middle)), k(KeyB), p(B::RightThumb)),
            // Pad: HOME is the only button no action uses.
            mk(Map, k(Tab), None, p(B::Mode)),
            mk(Kick, k(KeyG), None, p(B::DPadLeft)),
            mk(Pause, k(Escape), None, p(B::Start)),
            mk(Help, k(F1), None, None),
        ];
        match layout {
            Layout::Qwerty | Layout::Azerty => {}
        }
        v.sort_by_key(|b| b.action.index());
        Bindings { actions: v }
    }

    pub fn get(&self, a: Action) -> Option<&ActionBinds> {
        self.actions.iter().find(|b| b.action == a)
    }

    fn get_mut(&mut self, a: Action) -> &mut ActionBinds {
        if let Some(i) = self.actions.iter().position(|b| b.action == a) {
            return &mut self.actions[i];
        }
        self.actions.push(ActionBinds { action: a, kbm: [None; KBM_SLOTS], pad: [None; PAD_SLOTS] });
        self.actions.last_mut().unwrap()
    }

    pub fn slot(&self, a: Action, s: Slot) -> Option<Binding> {
        let b = self.get(a)?;
        match s {
            Slot::Kbm(i) => b.kbm.get(i).copied().flatten(),
            Slot::Pad(i) => b.pad.get(i).copied().flatten(),
        }
    }

    /// Every (action, slot, binding).
    pub fn iter(&self) -> impl Iterator<Item = (Action, Slot, Binding)> + '_ {
        self.actions.iter().flat_map(|ab| {
            let k = ab.kbm.iter().enumerate().filter_map(move |(i, b)| b.map(|b| (ab.action, Slot::Kbm(i), b)));
            let p = ab.pad.iter().enumerate().filter_map(move |(i, b)| b.map(|b| (ab.action, Slot::Pad(i), b)));
            k.chain(p)
        })
    }

    /// Pairs of slots that would fire from the same control + modifiers.
    pub fn conflicts(&self) -> Vec<Conflict> {
        let all: Vec<_> = self.iter().collect();
        let mut out = Vec::new();
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                if all[i].0 != all[j].0 && all[i].2.collides(&all[j].2) {
                    out.push(Conflict { binding: all[i].2, a: (all[i].0, all[i].1), b: (all[j].0, all[j].1) });
                }
            }
        }
        out
    }

    /// Bind `b` to (action, slot). Any other slot that holds the same control is cleared
    /// (the binding MOVES, so rebinding never creates a conflict); returns those slots so
    /// the UI can say "R moved from RELOAD". A pad control into a keyboard slot (or the
    /// reverse) is refused (returns Err).
    pub fn rebind(&mut self, action: Action, slot: Slot, b: Binding) -> Result<Vec<(Action, Slot)>, &'static str> {
        match (slot, b.input.is_pad()) {
            (Slot::Kbm(_), true) => return Err("pad control in a keyboard slot"),
            (Slot::Pad(_), false) => return Err("keyboard control in a pad slot"),
            _ => {}
        }
        let mut moved = Vec::new();
        for ab in self.actions.iter_mut() {
            for (i, s) in ab.kbm.iter_mut().enumerate() {
                if s.is_some_and(|x| x.collides(&b)) && !(ab.action == action && slot == Slot::Kbm(i)) {
                    *s = None;
                    moved.push((ab.action, Slot::Kbm(i)));
                }
            }
            for (i, s) in ab.pad.iter_mut().enumerate() {
                if s.is_some_and(|x| x.collides(&b)) && !(ab.action == action && slot == Slot::Pad(i)) {
                    *s = None;
                    moved.push((ab.action, Slot::Pad(i)));
                }
            }
        }
        let ab = self.get_mut(action);
        match slot {
            Slot::Kbm(i) if i < KBM_SLOTS => ab.kbm[i] = Some(b),
            Slot::Pad(i) if i < PAD_SLOTS => ab.pad[i] = Some(b),
            _ => return Err("slot out of range"),
        }
        Ok(moved)
    }

    pub fn clear(&mut self, action: Action, slot: Slot) {
        let ab = self.get_mut(action);
        match slot {
            Slot::Kbm(i) if i < KBM_SLOTS => ab.kbm[i] = None,
            Slot::Pad(i) if i < PAD_SLOTS => ab.pad[i] = None,
            _ => {}
        }
    }

    /// Add actions missing from an older settings file (from the preset), keep order.
    pub fn fill_missing(&mut self, layout: Layout) {
        let preset = Bindings::preset(layout);
        for a in Action::ALL {
            if self.get(a).is_none() {
                if let Some(pb) = preset.get(a) {
                    self.actions.push(pb.clone());
                }
            }
        }
        self.actions.sort_by_key(|b| b.action.index());
        self.actions.dedup_by_key(|b| b.action);
    }

    /// Settings saved before version 2 have night vision on D-pad left and no pad button for the kick. Untouched defaults
    /// move to the new scheme; a pad the player has rebound himself is left alone.
    pub fn migrate_v1(&mut self) {
        let left = Binding::pad(PadButton::DPadLeft);
        if self.slot(Action::NightVision, Slot::Pad(0)) == Some(left) && self.slot(Action::Kick, Slot::Pad(0)).is_none() {
            self.clear(Action::NightVision, Slot::Pad(0));
            self.get_mut(Action::Kick).pad[0] = Some(left);
        }
    }

    /// Settings saved before version 3 have the shoulder swap on TAB (and the middle mouse button) and no map. A slot that still holds
    /// its old default moves; a slot the player chose himself stays, and no control he uses elsewhere is taken from him.
    pub fn migrate_v2(&mut self) {
        let (tab, middle, b) = (Binding::key(Key::Tab), Binding::mouse(MouseBtn::Middle), Binding::key(Key::KeyB));
        if self.slot(Action::ShoulderSwap, Slot::Kbm(0)) == Some(tab) {
            self.clear(Action::ShoulderSwap, Slot::Kbm(0));
            if self.slot(Action::ShoulderSwap, Slot::Kbm(1)) == Some(middle) {
                self.clear(Action::ShoulderSwap, Slot::Kbm(1));
            }
            for (i, to) in [middle, b].into_iter().enumerate() {
                if self.slot(Action::ShoulderSwap, Slot::Kbm(i)).is_none() && self.is_free(&to) {
                    self.get_mut(Action::ShoulderSwap).kbm[i] = Some(to);
                }
            }
        }
        if self.get(Action::Map).is_none() {
            let key = [tab, Binding::key(Key::KeyM)].into_iter().find(|k| self.is_free(k));
            let pad = Some(Binding::pad(PadButton::Mode)).filter(|p| self.is_free(p));
            self.actions.push(ActionBinds { action: Action::Map, kbm: [key, None], pad: [pad] });
        }
    }

    fn is_free(&self, b: &Binding) -> bool {
        !self.iter().any(|(_, _, o)| o.collides(b))
    }

    /// Evaluate every action against the devices. `prev` is last frame's result (edge
    /// detection for axis-as-button bindings); quick taps that press AND release inside
    /// one frame still count as `pressed` (no lost inputs at low frame rates).
    pub fn evaluate(&self, src: &dyn InputSource, prev: &ActionFrame) -> ActionFrame {
        let mut f = ActionFrame::default();
        let held_mods = src.mods();
        let wheel = src.wheel();
        // Bindings with modifiers that are satisfied suppress plain bindings of the same
        // control (Ctrl+R beats R), but plain bindings ignore extra modifiers otherwise
        // (Shift-sprint + R still reloads).
        let all: Vec<_> = self.iter().collect();
        let shadowed = |b: &Binding| -> bool {
            b.mods.is_empty()
                && all.iter().any(|(_, _, o)| !o.mods.is_empty() && o.mods.satisfied_by(held_mods) && o.input.same_control(&b.input))
        };
        for (action, _slot, b) in all.iter().copied() {
            let i = action.index();
            if !b.mods.satisfied_by(held_mods) || shadowed(&b) {
                continue;
            }
            let (btn, analog, is_pad) = match b.input {
                Input::Key(key) => (src.key(key), 0.0, false),
                Input::Mouse(m) => (src.mouse(m), 0.0, false),
                Input::Wheel(WheelDir::Up) => (Btn { held: false, pressed: wheel > 0.0, released: false }, 0.0, false),
                Input::Wheel(WheelDir::Down) => (Btn { held: false, pressed: wheel < 0.0, released: false }, 0.0, false),
                Input::Pad(pb) => (src.pad_button(pb), 0.0, true),
                Input::PadAxis { axis, positive, threshold } => {
                    let v = src.pad_axis(axis);
                    let s = if positive { v.max(0.0) } else { (-v).max(0.0) };
                    let held = s > threshold;
                    // Edges for axis bindings come from last frame's action state.
                    (Btn { held, pressed: false, released: false }, s, true)
                }
            };
            if btn.held {
                f.held[i] = true;
                // Axis bindings feed `analog` (radial dead zone later), not `digital`.
                if !matches!(b.input, Input::PadAxis { .. }) {
                    f.digital[i] = 1.0;
                }
            }
            if btn.pressed {
                f.pressed[i] = true;
                f.pressed_pad[i] |= is_pad;
            }
            if btn.released {
                f.released[i] = true;
            }
            if analog > f.analog[i] {
                f.analog[i] = analog;
            }
            if btn.held || btn.pressed || analog > 0.05 {
                if is_pad {
                    f.pad_used = true;
                } else {
                    f.kbm_used = true;
                }
            }
        }
        for i in 0..Action::ALL.len() {
            if f.held[i] && !prev.held[i] {
                f.pressed[i] = true;
            }
            if !f.held[i] && prev.held[i] {
                f.released[i] = true;
            }
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_cover_every_action() {
        for layout in [Layout::Qwerty, Layout::Azerty] {
            let b = Bindings::preset(layout);
            assert_eq!(b.actions.len(), Action::ALL.len());
            for a in Action::ALL {
                let ab = b.get(a).unwrap_or_else(|| panic!("{a:?} missing"));
                assert!(ab.kbm[0].is_some(), "{layout:?} {a:?} has no keyboard/mouse binding");
                if a.pad_required() {
                    assert!(ab.pad[0].is_some(), "{layout:?} {a:?} has no pad binding");
                }
            }
        }
    }

    #[test]
    fn presets_have_no_conflicts() {
        for layout in [Layout::Qwerty, Layout::Azerty] {
            let c = Bindings::preset(layout).conflicts();
            assert!(c.is_empty(), "{layout:?}: {c:?}");
        }
    }

    #[test]
    fn azerty_and_qwerty_share_physical_positions() {
        assert_eq!(Bindings::preset(Layout::Qwerty), Bindings::preset(Layout::Azerty));
        let b = Bindings::preset(Layout::Azerty);
        assert_eq!(b.slot(Action::MoveForward, Slot::Kbm(0)), Some(Binding::key(Key::KeyW)));
    }

    #[test]
    fn conflict_detected_and_rebind_moves() {
        let mut b = Bindings::preset(Layout::Qwerty);
        // Force a conflict by hand: R on interact too.
        b.get_mut(Action::Interact).kbm[1] = Some(Binding::key(Key::KeyR));
        let c = b.conflicts();
        assert_eq!(c.len(), 1);
        assert!(matches!(c[0].a.0, Action::Reload | Action::Interact));
        // Rebinding moves instead of duplicating.
        let mut b = Bindings::preset(Layout::Qwerty);
        let moved = b.rebind(Action::Interact, Slot::Kbm(0), Binding::key(Key::KeyR)).unwrap();
        assert_eq!(moved, vec![(Action::Reload, Slot::Kbm(0))]);
        assert!(b.conflicts().is_empty());
        assert_eq!(b.slot(Action::Reload, Slot::Kbm(0)), None);
        // Modifiers make a different binding.
        let moved = b.rebind(Action::Reload, Slot::Kbm(0), Binding::key(Key::KeyR).with_mods(Mods { ctrl: true, ..Mods::NONE })).unwrap();
        assert!(moved.is_empty());
        assert!(b.conflicts().is_empty());
        // Device mismatch refused.
        assert!(b.rebind(Action::Jump, Slot::Kbm(0), Binding::pad(PadButton::South)).is_err());
        assert!(b.rebind(Action::Jump, Slot::Pad(0), Binding::key(Key::Space)).is_err());
    }

    #[test]
    fn trigger_button_and_axis_collide() {
        let mut b = Bindings::preset(Layout::Qwerty);
        let moved = b.rebind(Action::Reload, Slot::Pad(0), Binding::pad(PadButton::RightTrigger2)).unwrap();
        assert_eq!(moved, vec![(Action::Fire, Slot::Pad(0))]);
    }

    #[test]
    fn old_pad_scheme_migrates_but_custom_pads_stay() {
        let mut old = Bindings::preset(Layout::Qwerty);
        old.clear(Action::Kick, Slot::Pad(0));
        old.get_mut(Action::NightVision).pad[0] = Some(Binding::pad(PadButton::DPadLeft));
        old.migrate_v1();
        assert_eq!(old, Bindings::preset(Layout::Qwerty));
        let mut own = old.clone();
        own.clear(Action::Kick, Slot::Pad(0));
        own.get_mut(Action::Interact).pad[0] = Some(Binding::pad(PadButton::DPadLeft));
        let before = own.clone();
        own.migrate_v1();
        assert_eq!(own, before);
        assert!(Action::Kick.pad_required() && !Action::NightVision.pad_required());
    }

    /// The keys of a version 2 file: TAB and the middle button swap the shoulder, no action for the map.
    fn v2() -> Bindings {
        let mut old = Bindings::preset(Layout::Qwerty);
        old.actions.retain(|x| x.action != Action::Map);
        old.get_mut(Action::ShoulderSwap).kbm = [Some(Binding::key(Key::Tab)), Some(Binding::mouse(MouseBtn::Middle))];
        old
    }
    fn moved(mut b: Bindings) -> Bindings {
        b.migrate_v2();
        b.fill_missing(Layout::Qwerty);
        assert!(b.conflicts().is_empty(), "{:?}", b.conflicts());
        b
    }

    #[test]
    fn untouched_keys_give_tab_to_the_map() {
        assert_eq!(moved(v2()), Bindings::preset(Layout::Qwerty));
        assert_eq!(moved(moved(v2())), Bindings::preset(Layout::Qwerty), "a second run changes nothing");
    }

    #[test]
    fn keys_the_player_chose_stay_where_they_are() {
        let key = |k| Some(Binding::key(k));
        let mid = Some(Binding::mouse(MouseBtn::Middle));
        let swap = |b: &Bindings| b.get(Action::ShoulderSwap).unwrap().kbm;
        let map = |b: &Bindings| b.get(Action::Map).unwrap().clone();
        // His own second key stays; TAB was still the default and moves on.
        let mut b = v2();
        b.get_mut(Action::ShoulderSwap).kbm[1] = key(Key::KeyH);
        let b = moved(b);
        assert_eq!((swap(&b), map(&b).kbm[0]), ([mid, key(Key::KeyH)], key(Key::Tab)));
        // His own first key stays, and so does the middle button beside it.
        let mut b = v2();
        b.get_mut(Action::ShoulderSwap).kbm[0] = key(Key::KeyH);
        let b = moved(b);
        assert_eq!((swap(&b), map(&b).kbm[0]), ([key(Key::KeyH), mid], key(Key::Tab)));
        // B works for him elsewhere: it is not taken.
        let mut b = v2();
        b.get_mut(Action::Reload).kbm[1] = key(Key::KeyB);
        let b = moved(b);
        assert_eq!((swap(&b), b.slot(Action::Reload, Slot::Kbm(1))), ([mid, None], key(Key::KeyB)));
        // TAB and HOME work for him elsewhere: the map gets M and no pad button.
        let mut b = v2();
        b.get_mut(Action::ShoulderSwap).kbm[0] = None;
        b.get_mut(Action::Crouch).kbm[0] = key(Key::Tab);
        b.get_mut(Action::Jump).pad[0] = Some(Binding::pad(PadButton::Mode));
        let b = moved(b);
        assert_eq!((swap(&b), map(&b).kbm[0], map(&b).pad[0]), ([None, mid], key(Key::KeyM), None));
        assert_eq!(b.slot(Action::Crouch, Slot::Kbm(0)), key(Key::Tab));
    }

    #[test]
    fn fill_missing_restores_new_actions() {
        let mut b = Bindings::preset(Layout::Qwerty);
        b.actions.retain(|x| x.action != Action::Help);
        b.fill_missing(Layout::Qwerty);
        assert_eq!(b, Bindings::preset(Layout::Qwerty));
    }
}
