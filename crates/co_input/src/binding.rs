//! Physical inputs a binding can point at, and their labels per keyboard layout.
//!
//! Keyboard keys are PHYSICAL positions named like Bevy's `KeyCode` (the USB/W3C
//! "code" names): `KeyW` is the key right of Tab, labelled W on QWERTY and Z on
//! AZERTY. Bindings never change when the layout changes; only labels do.
use serde::{Deserialize, Serialize};

/// Calls `$m!(KeyA, KeyB, ...)` with every physical key this crate knows. The client
/// uses it to generate the `Key <-> bevy KeyCode` match without repeating the list.
#[macro_export]
macro_rules! with_keys {
    ($m:ident) => {
        $m! {
            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS,
            KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8,
            Digit9, F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, Space, Tab, Enter, Escape, Backspace, ShiftLeft,
            ShiftRight, ControlLeft, ControlRight, AltLeft, AltRight, SuperLeft, SuperRight, CapsLock, ArrowUp, ArrowDown,
            ArrowLeft, ArrowRight, Minus, Equal, BracketLeft, BracketRight, Backslash, Semicolon, Quote, Backquote, Comma,
            Period, Slash, IntlBackslash, Insert, Delete, Home, End, PageUp, PageDown, Numpad0, Numpad1, Numpad2, Numpad3,
            Numpad4, Numpad5, Numpad6, Numpad7, Numpad8, Numpad9, NumpadAdd, NumpadSubtract, NumpadMultiply, NumpadDivide,
            NumpadDecimal, NumpadEnter
        }
    };
}

macro_rules! def_keys {
    ($($k:ident),* $(,)?) => {
        /// Physical keyboard key (position, not printed letter).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum Key { $($k),* }
        impl Key {
            pub const ALL: &'static [Key] = &[$(Key::$k),*];
            /// Code name, identical to Bevy `KeyCode` variant names.
            pub fn code(self) -> &'static str { match self { $(Key::$k => stringify!($k)),* } }
        }
    };
}
with_keys!(def_keys);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MouseBtn {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WheelDir {
    Up,
    Down,
}

/// Gamepad buttons, Bevy names (South = A / Cross).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftTrigger,
    RightTrigger,
    LeftTrigger2,
    RightTrigger2,
    Select,
    Start,
    Mode,
    LeftThumb,
    RightThumb,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

impl PadButton {
    pub const ALL: [PadButton; 17] = [
        PadButton::South,
        PadButton::East,
        PadButton::West,
        PadButton::North,
        PadButton::LeftTrigger,
        PadButton::RightTrigger,
        PadButton::LeftTrigger2,
        PadButton::RightTrigger2,
        PadButton::Select,
        PadButton::Start,
        PadButton::Mode,
        PadButton::LeftThumb,
        PadButton::RightThumb,
        PadButton::DPadUp,
        PadButton::DPadDown,
        PadButton::DPadLeft,
        PadButton::DPadRight,
    ];
}

/// Analog gamepad sources. Triggers are analog buttons in Bevy (0..1); they are listed
/// here so fire/aim can use a low, configurable threshold instead of the 0.75 press point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PadAxis {
    LeftStickX,
    LeftStickY,
    RightStickX,
    RightStickY,
    LeftTrigger2,
    RightTrigger2,
}

impl PadAxis {
    pub const ALL: [PadAxis; 6] =
        [PadAxis::LeftStickX, PadAxis::LeftStickY, PadAxis::RightStickX, PadAxis::RightStickY, PadAxis::LeftTrigger2, PadAxis::RightTrigger2];
    pub fn is_trigger(self) -> bool {
        matches!(self, PadAxis::LeftTrigger2 | PadAxis::RightTrigger2)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Mods {
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    /// Cmd on macOS.
    #[serde(default)]
    pub meta: bool,
}

impl Mods {
    pub const NONE: Mods = Mods { shift: false, ctrl: false, alt: false, meta: false };
    pub fn is_empty(&self) -> bool {
        *self == Mods::NONE
    }
    /// Every modifier required by `self` is in `held`.
    pub fn satisfied_by(self, held: Mods) -> bool {
        (!self.shift || held.shift) && (!self.ctrl || held.ctrl) && (!self.alt || held.alt) && (!self.meta || held.meta)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Input {
    Key(Key),
    Mouse(MouseBtn),
    Wheel(WheelDir),
    Pad(PadButton),
    /// Axis direction, `positive` picks the half; digital use requires |v| > threshold.
    PadAxis { axis: PadAxis, positive: bool, threshold: f32 },
}



impl Input {
    pub fn is_pad(&self) -> bool {
        matches!(self, Input::Pad(_) | Input::PadAxis { .. })
    }
    /// Same physical control (axis bindings compare axis + direction, not threshold).
    pub fn same_control(&self, o: &Input) -> bool {
        match (self, o) {
            (Input::PadAxis { axis: a, positive: p, .. }, Input::PadAxis { axis: b, positive: q, .. }) => a == b && p == q,
            // A trigger bound as a button and as an axis is the same control.
            (Input::Pad(PadButton::LeftTrigger2), Input::PadAxis { axis: PadAxis::LeftTrigger2, .. })
            | (Input::PadAxis { axis: PadAxis::LeftTrigger2, .. }, Input::Pad(PadButton::LeftTrigger2))
            | (Input::Pad(PadButton::RightTrigger2), Input::PadAxis { axis: PadAxis::RightTrigger2, .. })
            | (Input::PadAxis { axis: PadAxis::RightTrigger2, .. }, Input::Pad(PadButton::RightTrigger2)) => true,
            _ => self == o,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Binding {
    pub input: Input,
    #[serde(default, skip_serializing_if = "Mods::is_empty")]
    pub mods: Mods,
}

impl Binding {
    pub fn key(k: Key) -> Self {
        Binding { input: Input::Key(k), mods: Mods::NONE }
    }
    pub fn mouse(b: MouseBtn) -> Self {
        Binding { input: Input::Mouse(b), mods: Mods::NONE }
    }
    pub fn wheel(d: WheelDir) -> Self {
        Binding { input: Input::Wheel(d), mods: Mods::NONE }
    }
    pub fn pad(b: PadButton) -> Self {
        Binding { input: Input::Pad(b), mods: Mods::NONE }
    }
    pub fn axis(axis: PadAxis, positive: bool, threshold: f32) -> Self {
        Binding { input: Input::PadAxis { axis, positive, threshold }, mods: Mods::NONE }
    }
    pub fn with_mods(mut self, m: Mods) -> Self {
        self.mods = m;
        self
    }
    /// Same control and same modifiers = the two bindings fire together (a conflict).
    pub fn collides(&self, o: &Binding) -> bool {
        self.mods == o.mods && self.input.same_control(&o.input)
    }

    /// Player-facing label, e.g. "SHIFT+Z" on AZERTY for `KeyW` with shift.
    pub fn label(&self, layout: Layout, pad: PadStyle) -> String {
        let mut s = String::new();
        if self.mods.ctrl {
            s.push_str("CTRL+");
        }
        if self.mods.alt {
            s.push_str("ALT+");
        }
        if self.mods.shift {
            s.push_str("SHIFT+");
        }
        if self.mods.meta {
            s.push_str("CMD+");
        }
        s.push_str(&input_label(&self.input, layout, pad));
        s
    }
}

/// Printed legends. Bindings are physical; only labels depend on the layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Layout {
    #[default]
    Qwerty,
    Azerty,
}

impl Layout {
    pub fn name(self) -> &'static str {
        match self {
            Layout::Qwerty => "QWERTY",
            Layout::Azerty => "AZERTY",
        }
    }
    pub fn other(self) -> Layout {
        match self {
            Layout::Qwerty => Layout::Azerty,
            Layout::Azerty => Layout::Qwerty,
        }
    }

    /// macOS input source id (e.g. from `defaults read com.apple.HIToolbox
    /// AppleCurrentKeyboardLayoutInputSourceID`) -> layout. None = unknown/other.
    pub fn from_macos_source_id(id: &str) -> Option<Layout> {
        let l = id.to_ascii_lowercase();
        if l.contains("french") || l.contains("belgian") || l.contains("azerty") {
            Some(Layout::Azerty)
        } else if l.contains(".us") || l.contains("abc") || l.contains("british") || l.contains("qwerty") || l.contains("australian") || l.contains("canadian") || l.contains("irish") || l.contains("dvorak") {
            // Dvorak/Colemak are neither; QWERTY labels are the closest the menu offers.
            Some(Layout::Qwerty)
        } else {
            None
        }
    }

    /// Runtime hint from one key event: physical key + the character the OS produced.
    /// Pressing the key right of Tab (`KeyQ`) gives 'a' on AZERTY and 'q' on QWERTY.
    pub fn from_key_char(key: Key, ch: char) -> Option<Layout> {
        let c = ch.to_ascii_lowercase();
        match (key, c) {
            (Key::KeyQ, 'a') | (Key::KeyW, 'z') | (Key::KeyA, 'q') | (Key::KeyZ, 'w') | (Key::Semicolon, 'm') => Some(Layout::Azerty),
            (Key::KeyQ, 'q') | (Key::KeyW, 'w') | (Key::KeyA, 'a') | (Key::KeyZ, 'z') => Some(Layout::Qwerty),
            _ => None,
        }
    }
}

/// Gamepad glyph family, from the pad's name / vendor id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PadStyle {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
}

impl PadStyle {
    /// Sony = 0x054C, Nintendo = 0x057E; everything else gets Xbox legends.
    pub fn from_vendor_or_name(vendor: Option<u16>, name: &str) -> PadStyle {
        let n = name.to_ascii_lowercase();
        if vendor == Some(0x054C) || n.contains("dualsense") || n.contains("dualshock") || n.contains("playstation") || n.contains("ps4") || n.contains("ps5") {
            PadStyle::PlayStation
        } else if vendor == Some(0x057E) || n.contains("nintendo") || n.contains("pro controller") || n.contains("joy-con") {
            PadStyle::Nintendo
        } else {
            PadStyle::Xbox
        }
    }
}

/// Printed legend of a physical key for a layout (Apple French AZERTY for `Azerty`).
pub fn key_label(k: Key, layout: Layout) -> String {
    if layout == Layout::Azerty {
        let az = match k {
            Key::KeyQ => Some("A"),
            Key::KeyW => Some("Z"),
            Key::KeyA => Some("Q"),
            Key::KeyZ => Some("W"),
            Key::KeyM => Some(","),
            Key::Semicolon => Some("M"),
            Key::Comma => Some(";"),
            Key::Period => Some(":"),
            Key::Slash => Some("="),
            Key::Minus => Some(")"),
            Key::Equal => Some("-"),
            Key::BracketLeft => Some("^"),
            Key::BracketRight => Some("$"),
            Key::Quote => Some("U-GRAVE"),
            Key::Backslash => Some("`"),
            Key::Backquote => Some("<"),
            Key::IntlBackslash => Some("@"),
            // Digit row prints symbols unshifted on AZERTY; the digit is the shifted legend.
            Key::Digit1 => Some("1 (&)"),
            Key::Digit2 => Some("2 (E-ACUTE)"),
            Key::Digit3 => Some("3 (\")"),
            Key::Digit4 => Some("4 (')"),
            Key::Digit5 => Some("5 (()"),
            Key::Digit6 => Some("6"),
            Key::Digit7 => Some("7"),
            Key::Digit8 => Some("8 (!)"),
            Key::Digit9 => Some("9"),
            Key::Digit0 => Some("0"),
            _ => None,
        };
        if let Some(s) = az {
            return s.to_string();
        }
    }
    let code = k.code();
    let s = match k {
        Key::Space => "SPACE",
        Key::Tab => "TAB",
        Key::Enter => "ENTER",
        Key::Escape => "ESC",
        Key::Backspace => "BACKSPACE",
        Key::ShiftLeft => "L-SHIFT",
        Key::ShiftRight => "R-SHIFT",
        Key::ControlLeft => "L-CTRL",
        Key::ControlRight => "R-CTRL",
        Key::AltLeft => "L-ALT",
        Key::AltRight => "R-ALT",
        Key::SuperLeft => "L-CMD",
        Key::SuperRight => "R-CMD",
        Key::CapsLock => "CAPS",
        Key::ArrowUp => "UP",
        Key::ArrowDown => "DOWN",
        Key::ArrowLeft => "LEFT",
        Key::ArrowRight => "RIGHT",
        Key::Minus => "-",
        Key::Equal => "=",
        Key::BracketLeft => "[",
        Key::BracketRight => "]",
        Key::Backslash => "\\",
        Key::Semicolon => ";",
        Key::Quote => "'",
        Key::Backquote => "`",
        Key::Comma => ",",
        Key::Period => ".",
        Key::Slash => "/",
        Key::IntlBackslash => "INTL \\",
        Key::Insert => "INS",
        Key::Delete => "DEL",
        Key::Home => "HOME",
        Key::End => "END",
        Key::PageUp => "PG UP",
        Key::PageDown => "PG DN",
        Key::NumpadAdd => "NUM +",
        Key::NumpadSubtract => "NUM -",
        Key::NumpadMultiply => "NUM *",
        Key::NumpadDivide => "NUM /",
        Key::NumpadDecimal => "NUM .",
        Key::NumpadEnter => "NUM ENTER",
        _ => "",
    };
    if !s.is_empty() {
        return s.to_string();
    }
    if let Some(l) = code.strip_prefix("Key") {
        return l.to_string();
    }
    if let Some(d) = code.strip_prefix("Digit") {
        return d.to_string();
    }
    if let Some(d) = code.strip_prefix("Numpad") {
        return format!("NUM {d}");
    }
    code.to_string()
}

pub fn pad_button_label(b: PadButton, style: PadStyle) -> &'static str {
    use PadButton::*;
    match (style, b) {
        (PadStyle::PlayStation, South) => "CROSS",
        (PadStyle::PlayStation, East) => "CIRCLE",
        (PadStyle::PlayStation, West) => "SQUARE",
        (PadStyle::PlayStation, North) => "TRIANGLE",
        (PadStyle::PlayStation, LeftTrigger) => "L1",
        (PadStyle::PlayStation, RightTrigger) => "R1",
        (PadStyle::PlayStation, LeftTrigger2) => "L2",
        (PadStyle::PlayStation, RightTrigger2) => "R2",
        (PadStyle::PlayStation, Select) => "CREATE",
        (PadStyle::PlayStation, Start) => "OPTIONS",
        (PadStyle::Nintendo, South) => "B",
        (PadStyle::Nintendo, East) => "A",
        (PadStyle::Nintendo, West) => "Y",
        (PadStyle::Nintendo, North) => "X",
        (PadStyle::Nintendo, LeftTrigger) => "L",
        (PadStyle::Nintendo, RightTrigger) => "R",
        (PadStyle::Nintendo, LeftTrigger2) => "ZL",
        (PadStyle::Nintendo, RightTrigger2) => "ZR",
        (PadStyle::Nintendo, Select) => "MINUS",
        (PadStyle::Nintendo, Start) => "PLUS",
        (_, South) => "A",
        (_, East) => "B",
        (_, West) => "X",
        (_, North) => "Y",
        (_, LeftTrigger) => "LB",
        (_, RightTrigger) => "RB",
        (_, LeftTrigger2) => "LT",
        (_, RightTrigger2) => "RT",
        (_, Select) => "VIEW",
        (_, Start) => "MENU",
        (_, Mode) => "HOME",
        (_, LeftThumb) => "L3",
        (_, RightThumb) => "R3",
        (_, DPadUp) => "D-UP",
        (_, DPadDown) => "D-DOWN",
        (_, DPadLeft) => "D-LEFT",
        (_, DPadRight) => "D-RIGHT",
    }
}

pub fn input_label(i: &Input, layout: Layout, pad: PadStyle) -> String {
    match i {
        Input::Key(k) => key_label(*k, layout),
        Input::Mouse(MouseBtn::Left) => "MOUSE L".into(),
        Input::Mouse(MouseBtn::Right) => "MOUSE R".into(),
        Input::Mouse(MouseBtn::Middle) => "MOUSE MID".into(),
        Input::Mouse(MouseBtn::Back) => "MOUSE 4".into(),
        Input::Mouse(MouseBtn::Forward) => "MOUSE 5".into(),
        Input::Wheel(WheelDir::Up) => "WHEEL UP".into(),
        Input::Wheel(WheelDir::Down) => "WHEEL DOWN".into(),
        Input::Pad(b) => pad_button_label(*b, pad).into(),
        Input::PadAxis { axis, positive, .. } => {
            let s = match (axis, positive) {
                (PadAxis::LeftStickX, true) => "L-STICK RIGHT",
                (PadAxis::LeftStickX, false) => "L-STICK LEFT",
                (PadAxis::LeftStickY, true) => "L-STICK UP",
                (PadAxis::LeftStickY, false) => "L-STICK DOWN",
                (PadAxis::RightStickX, true) => "R-STICK RIGHT",
                (PadAxis::RightStickX, false) => "R-STICK LEFT",
                (PadAxis::RightStickY, true) => "R-STICK UP",
                (PadAxis::RightStickY, false) => "R-STICK DOWN",
                (PadAxis::LeftTrigger2, _) => return pad_button_label(PadButton::LeftTrigger2, pad).into(),
                (PadAxis::RightTrigger2, _) => return pad_button_label(PadButton::RightTrigger2, pad).into(),
            };
            s.into()
        }
    }
}
