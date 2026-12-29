//! Persisted settings (`settings.json`): bindings, layout, mouse, pad curves, hold vs
//! toggle, video placeholders. Every field has a serde default so old files load.
use crate::bindings::Bindings;
use crate::binding::Layout;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SETTINGS_VERSION: u32 = 3;
/// Radians of look per mouse count at sensitivity 1.0.
pub const MOUSE_BASE_RAD_PER_COUNT: f32 = 0.0022;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PressMode {
    #[default]
    Hold,
    Toggle,
}

impl PressMode {
    pub fn name(self) -> &'static str {
        match self {
            PressMode::Hold => "HOLD",
            PressMode::Toggle => "TOGGLE",
        }
    }
    pub fn flip(self) -> Self {
        match self {
            PressMode::Hold => PressMode::Toggle,
            PressMode::Toggle => PressMode::Hold,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Curve {
    Linear,
    /// 0.4 n + 0.6 n^3: precise near the centre, fast at the edge (default).
    #[default]
    Classic,
    /// n^exponent.
    Exponential,
}

impl Curve {
    pub fn name(self) -> &'static str {
        match self {
            Curve::Linear => "LINEAR",
            Curve::Classic => "CLASSIC",
            Curve::Exponential => "EXPONENTIAL",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Curve::Linear => Curve::Classic,
            Curve::Classic => Curve::Exponential,
            Curve::Exponential => Curve::Linear,
        }
    }
    pub fn apply(self, n: f32, exponent: f32) -> f32 {
        let n = n.clamp(0.0, 1.0);
        match self {
            Curve::Linear => n,
            Curve::Classic => 0.4 * n + 0.6 * n * n * n,
            Curve::Exponential => n.powf(exponent.max(1.0)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MouseSettings {
    /// Multiplier on `MOUSE_BASE_RAD_PER_COUNT`.
    pub sensitivity: f32,
    /// Extra multiplier while aiming down sights.
    pub ads_multiplier: f32,
    pub invert_y: bool,
}

impl Default for MouseSettings {
    fn default() -> Self {
        Self { sensitivity: 1.0, ads_multiplier: 0.7, invert_y: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PadSettings {
    /// Look speed at full deflection, degrees per second.
    pub look_speed_deg: f32,
    pub ads_multiplier: f32,
    pub invert_y: bool,
    /// Radial dead zone of the look stick (0..1 of travel).
    pub look_deadzone: f32,
    /// Radial dead zone of the move stick.
    pub move_deadzone: f32,
    /// Deflection treated as full (worn sticks rarely reach 1.0).
    pub outer_deadzone: f32,
    pub curve: Curve,
    pub curve_exponent: f32,
    /// Analog trigger travel that counts as pressed (fire/aim).
    pub trigger_threshold: f32,
    /// Placeholder, OFF by default (no lane implements assist yet; see INPUT-NOTES).
    pub aim_assist: bool,
}

impl Default for PadSettings {
    fn default() -> Self {
        Self {
            look_speed_deg: 185.0,
            ads_multiplier: 0.6,
            invert_y: false,
            look_deadzone: 0.12,
            move_deadzone: 0.15,
            outer_deadzone: 0.95,
            curve: Curve::Classic,
            curve_exponent: 2.0,
            trigger_threshold: 0.35,
            aim_assist: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PressModes {
    pub crouch: PressMode,
    pub aim: PressMode,
    pub sprint: PressMode,
    pub sneak: PressMode,
}

impl Default for PressModes {
    fn default() -> Self {
        Self { crouch: PressMode::Toggle, aim: PressMode::Hold, sprint: PressMode::Hold, sneak: PressMode::Hold }
    }
}

/// Placeholders other lanes may read later (published through a PARENT request).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoSettings {
    pub fullscreen: bool,
    pub vsync: bool,
    pub fov_deg: f32,
    /// 0..1 multiplier on camera shake/trauma.
    pub camera_shake: f32,
    pub hud_scale: f32,
    pub comic_panels: bool,
    pub onomatopoeia: bool,
    pub ink_outlines: bool,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self { fullscreen: false, vsync: false, fov_deg: 70.0, camera_shake: 1.0, hud_scale: 1.0, comic_panels: true, onomatopoeia: true, ink_outlines: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub layout: Layout,
    /// Follow the OS keyboard layout hint (labels only) until the player picks one.
    pub layout_auto: bool,
    pub bindings: Bindings,
    pub mouse: MouseSettings,
    pub pad: PadSettings,
    pub modes: PressModes,
    pub video: VideoSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            layout: Layout::Qwerty,
            layout_auto: true,
            bindings: Bindings::preset(Layout::Qwerty),
            mouse: MouseSettings::default(),
            pad: PadSettings::default(),
            modes: PressModes::default(),
            video: VideoSettings::default(),
        }
    }
}

#[derive(Debug)]
pub enum LoadError {
    Missing,
    Io(std::io::Error),
    Parse(serde_json::Error),
}

impl Settings {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings serialise")
    }

    /// Parse + repair: missing actions come back from the preset, numbers are clamped.
    pub fn from_json(s: &str) -> Result<Settings, serde_json::Error> {
        let mut st: Settings = serde_json::from_str(s)?;
        if st.version < 2 {
            st.bindings.migrate_v1();
        }
        if st.version < 3 {
            st.bindings.migrate_v2();
        }
        st.sanitize();
        Ok(st)
    }

    pub fn sanitize(&mut self) {
        self.bindings.fill_missing(self.layout);
        let c = |v: &mut f32, lo: f32, hi: f32, d: f32| {
            *v = if v.is_finite() { v.clamp(lo, hi) } else { d };
        };
        c(&mut self.mouse.sensitivity, 0.05, 10.0, 1.0);
        c(&mut self.mouse.ads_multiplier, 0.1, 2.0, 0.7);
        c(&mut self.pad.look_speed_deg, 20.0, 720.0, 185.0);
        c(&mut self.pad.ads_multiplier, 0.1, 2.0, 0.6);
        c(&mut self.pad.look_deadzone, 0.0, 0.6, 0.12);
        c(&mut self.pad.move_deadzone, 0.0, 0.6, 0.15);
        c(&mut self.pad.outer_deadzone, 0.6, 1.0, 0.95);
        c(&mut self.pad.curve_exponent, 1.0, 4.0, 2.0);
        c(&mut self.pad.trigger_threshold, 0.05, 0.95, 0.35);
        c(&mut self.video.fov_deg, 50.0, 110.0, 70.0);
        c(&mut self.video.camera_shake, 0.0, 1.0, 1.0);
        c(&mut self.video.hud_scale, 0.5, 2.0, 1.0);
        self.version = SETTINGS_VERSION;
    }

    pub fn load(path: &Path) -> Result<Settings, LoadError> {
        let s = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(LoadError::Missing),
            Err(e) => return Err(LoadError::Io(e)),
        };
        Settings::from_json(&s).map_err(LoadError::Parse)
    }

    /// Atomic write (tmp + rename) so a crash never leaves a half file.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json())?;
        std::fs::rename(&tmp, path)
    }
}

/// `~/Library/Application Support/CombatOperation/settings.json` (macOS; XDG-ish
/// `~/.config/CombatOperation` elsewhere), else `settings.json` next to the binary.
pub fn settings_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            let base = if cfg!(target_os = "macos") {
                PathBuf::from(&home).join("Library/Application Support/CombatOperation")
            } else {
                PathBuf::from(&home).join(".config/CombatOperation")
            };
            v.push(base.join("settings.json"));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            v.push(d.join("settings.json"));
        }
    }
    v
}

/// First existing settings file, else the first writable candidate.
pub fn pick_settings_path() -> Option<PathBuf> {
    let c = settings_paths();
    if let Some(p) = c.iter().find(|p| p.exists()) {
        return Some(p.clone());
    }
    c.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::binding::*;
    use crate::bindings::Slot;

    #[test]
    fn round_trip_json() {
        let mut s = Settings::default();
        s.layout = Layout::Azerty;
        s.mouse.sensitivity = 1.7;
        s.pad.curve = Curve::Exponential;
        s.modes.aim = PressMode::Toggle;
        s.bindings.rebind(Action::Reload, Slot::Kbm(1), Binding::key(Key::KeyG).with_mods(Mods { shift: true, ..Mods::NONE })).unwrap();
        s.bindings.rebind(Action::Jump, Slot::Pad(0), Binding::axis(PadAxis::RightStickY, false, 0.8)).unwrap();
        let j = s.to_json();
        let back = Settings::from_json(&j).unwrap();
        assert_eq!(back, s);
        assert!(j.contains("\"KeyG\""), "physical code names in the file: {j}");
    }

    #[test]
    fn old_file_without_fields_loads_with_defaults() {
        let back = Settings::from_json("{\"layout\":\"Azerty\",\"bindings\":{\"actions\":[]}}").unwrap();
        assert_eq!(back.layout, Layout::Azerty);
        assert_eq!(back.bindings, Bindings::preset(Layout::Azerty));
        assert!(!back.pad.aim_assist, "aim assist must default OFF");
    }

    /// A whole file as version 2 wrote it, then saved and read again.
    #[test]
    fn a_version_2_file_opens_with_the_map_on_tab() {
        let mut v: serde_json::Value = serde_json::from_str(&Settings::default().to_json()).unwrap();
        v["version"] = 2.into();
        let acts = v["bindings"]["actions"].as_array_mut().unwrap();
        acts.retain(|a| a["action"] != "Map");
        let (tab, mid) = (serde_json::to_value(Binding::key(Key::Tab)).unwrap(), serde_json::to_value(Binding::mouse(MouseBtn::Middle)).unwrap());
        acts.iter_mut().find(|a| a["action"] == "ShoulderSwap").unwrap()["kbm"] = serde_json::json!([tab, mid]);
        let new = Settings::from_json(&v.to_string()).unwrap();
        assert_eq!(new, Settings::default());
        // Version 3 is never migrated: who puts the swap back on TAB keeps it.
        let mut own = new.clone();
        own.bindings.rebind(Action::ShoulderSwap, Slot::Kbm(0), Binding::key(Key::Tab)).unwrap();
        assert_eq!(Settings::from_json(&own.to_json()).unwrap(), own);
    }

    #[test]
    fn sanitize_clamps_garbage() {
        let back = Settings::from_json("{\"mouse\":{\"sensitivity\":1e9},\"pad\":{\"look_deadzone\":-3}}").unwrap();
        assert_eq!(back.mouse.sensitivity, 10.0);
        assert_eq!(back.pad.look_deadzone, 0.0);
    }

    #[test]
    fn save_load_file() {
        let dir = std::env::temp_dir().join(format!("co_input_test_{}", std::process::id()));
        let p = dir.join("settings.json");
        let mut s = Settings::default();
        s.mouse.invert_y = true;
        s.save(&p).unwrap();
        let back = Settings::load(&p).unwrap();
        assert_eq!(back, s);
        assert!(matches!(Settings::load(&dir.join("nope.json")), Err(LoadError::Missing)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn curves_monotonic_and_bounded() {
        for c in [Curve::Linear, Curve::Classic, Curve::Exponential] {
            let mut last = -1.0;
            for i in 0..=20 {
                let v = c.apply(i as f32 / 20.0, 2.0);
                assert!(v >= last && (0.0..=1.0).contains(&v));
                last = v;
            }
            assert_eq!(c.apply(0.0, 2.0), 0.0);
            assert!((c.apply(1.0, 2.0) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn paths_prefer_application_support() {
        let p = settings_paths();
        assert!(!p.is_empty());
        if cfg!(target_os = "macos") && std::env::var("HOME").is_ok() {
            assert!(p[0].to_string_lossy().contains("Library/Application Support/CombatOperation/settings.json"));
        }
    }
}
