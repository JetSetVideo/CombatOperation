//! co_input — actions, physical bindings, QWERTY/AZERTY labels, rebinding with
//! conflict detection, gamepad curves, hold/toggle, persisted settings, and the pure
//! devices -> intent decoder. Owner: lane INPUT (docs/wave1b/BRIEF.md).
//!
//! No Bevy here: the client implements `InputSource` over Bevy's input resources
//! (`crates/co_game/src/plugins/input.rs`) and copies `Intent` into `PlayerIntent`.
pub mod action;
pub mod binding;
pub mod bindings;
pub mod context;
pub mod intent;
pub mod settings;

pub use action::{Action, Category};
pub use binding::*;
pub use bindings::{ActionBinds, ActionFrame, Bindings, Btn, Conflict, InputSource, Slot, KBM_SLOTS, PAD_SLOTS};
pub use intent::{stick_response, Device, Intent, IntentBuilder};
pub use settings::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn azerty_label_mapping() {
        let az = Layout::Azerty;
        assert_eq!(key_label(Key::KeyW, az), "Z");
        assert_eq!(key_label(Key::KeyA, az), "Q");
        assert_eq!(key_label(Key::KeyQ, az), "A");
        assert_eq!(key_label(Key::KeyZ, az), "W");
        assert_eq!(key_label(Key::KeyS, az), "S");
        assert_eq!(key_label(Key::KeyD, az), "D");
        assert_eq!(key_label(Key::KeyE, az), "E");
        assert_eq!(key_label(Key::KeyX, az), "X");
        assert_eq!(key_label(Key::Semicolon, az), "M");
        assert!(key_label(Key::Digit1, az).contains('&'));
        let q = Layout::Qwerty;
        assert_eq!(key_label(Key::KeyW, q), "W");
        assert_eq!(key_label(Key::Digit1, q), "1");
        assert_eq!(key_label(Key::ShiftLeft, q), "L-SHIFT");
        // Movement labels of the default preset: ZQSD on AZERTY.
        let b = Bindings::preset(az);
        let lbl = |a: Action| b.slot(a, Slot::Kbm(0)).unwrap().label(az, PadStyle::Xbox);
        assert_eq!(
            [lbl(Action::MoveForward), lbl(Action::MoveLeft), lbl(Action::MoveBack), lbl(Action::MoveRight)],
            ["Z", "Q", "S", "D"].map(String::from)
        );
        assert_eq!([lbl(Action::LeanLeft), lbl(Action::LeanRight)], ["A", "E"].map(String::from));
        assert_eq!([lbl(Action::Prone), lbl(Action::Map), lbl(Action::ShoulderSwap)], ["X", "TAB", "MOUSE MID"].map(String::from));
        let shift_w = Binding::key(Key::KeyW).with_mods(Mods { shift: true, ..Mods::NONE });
        assert_eq!(shift_w.label(az, PadStyle::Xbox), "SHIFT+Z");
    }

    #[test]
    fn layout_detection_hints() {
        assert_eq!(Layout::from_macos_source_id("com.apple.keylayout.French"), Some(Layout::Azerty));
        assert_eq!(Layout::from_macos_source_id("com.apple.keylayout.French-PC"), Some(Layout::Azerty));
        assert_eq!(Layout::from_macos_source_id("com.apple.keylayout.Belgian"), Some(Layout::Azerty));
        assert_eq!(Layout::from_macos_source_id("com.apple.keylayout.US"), Some(Layout::Qwerty));
        assert_eq!(Layout::from_macos_source_id("com.apple.keylayout.ABC"), Some(Layout::Qwerty));
        assert_eq!(Layout::from_macos_source_id("com.apple.keylayout.German"), None);
        assert_eq!(Layout::from_key_char(Key::KeyQ, 'a'), Some(Layout::Azerty));
        assert_eq!(Layout::from_key_char(Key::KeyQ, 'Q'), Some(Layout::Qwerty));
        assert_eq!(Layout::from_key_char(Key::KeyR, 'r'), None);
    }

    #[test]
    fn pad_styles() {
        assert_eq!(PadStyle::from_vendor_or_name(Some(0x054C), ""), PadStyle::PlayStation);
        assert_eq!(PadStyle::from_vendor_or_name(None, "DualSense Wireless Controller"), PadStyle::PlayStation);
        assert_eq!(PadStyle::from_vendor_or_name(None, "Xbox Wireless Controller"), PadStyle::Xbox);
        assert_eq!(pad_button_label(PadButton::South, PadStyle::PlayStation), "CROSS");
        assert_eq!(pad_button_label(PadButton::South, PadStyle::Xbox), "A");
        assert_eq!(pad_button_label(PadButton::South, PadStyle::Nintendo), "B");
    }

    #[test]
    fn every_key_has_a_label() {
        for k in Key::ALL {
            for l in [Layout::Qwerty, Layout::Azerty] {
                let s = key_label(*k, l);
                assert!(!s.is_empty() && s.is_ascii(), "{k:?} {l:?} -> {s:?} (fonts lack non-ASCII glyphs)");
            }
        }
    }
}
