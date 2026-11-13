# requests-INPUT (wave 1b)

## I1 — publish input/video settings to other lanes (PARENT, state.rs)
Why: the settings screen stores video placeholders (FOV, camera shake, HUD scale, comic panels, onomatopoeia, ink
outlines, fullscreen, vsync), aim assist (OFF) and the last-used device (HUD button prompts). Plugins cannot import
`plugins::input`, so other lanes need a shared read-only view. Writer: INPUT (input.rs copies it from `InputConfig`
whenever settings change). Readers: CAMERA (fov, shake), FXHUD2 (hud_scale, panels, onomatopoeia, prompts glyphs),
RENDER (ink outlines), PERF/main (vsync, fullscreen).
File `crates/co_game/src/state.rs`, anchor: `/// Read-only view of every tracked projectile this frame. Writer: BALLISTICS.`
Insert BEFORE it:
```rust
/// Player settings other lanes may read (settings.json via the INPUT settings screen).
/// Writer: INPUT (input.rs, on change). Readers: CAMERA, FXHUD2, RENDER, PERF.
#[derive(Resource, Clone, Debug)]
pub struct SettingsView {
    pub fov_deg: f32,
    /// 0..1 multiplier on camera shake / trauma.
    pub camera_shake: f32,
    pub hud_scale: f32,
    pub comic_panels: bool,
    pub onomatopoeia: bool,
    pub ink_outlines: bool,
    pub fullscreen: bool,
    pub vsync: bool,
    /// Placeholder, always false unless the player enables it.
    pub aim_assist: bool,
    /// true = AZERTY labels (keys are physical; this only matters for on-screen prompts).
    pub azerty: bool,
    /// Last device used: true = gamepad (HUD prompts switch glyphs).
    pub pad_active: bool,
}

impl Default for SettingsView {
    fn default() -> Self {
        Self { fov_deg: 70.0, camera_shake: 1.0, hud_scale: 1.0, comic_panels: true, onomatopoeia: true, ink_outlines: true,
               fullscreen: false, vsync: false, aim_assist: false, azerty: false, pad_active: false }
    }
}

```
and in `StatePlugin::build`, next to `.init_resource::<MissionStatus>()`, add `.init_resource::<SettingsView>()`.
INPUT then adds one system writing it (I patch input.rs within one rebuild after it lands).

## I2 — support CAMPAIGN C2 `UiFlow` (requests-CAMPAIGN.md)
Agreed protocol on board-CAMPAIGN (CAMPAIGN-5) / board-INPUT (INPUT-2). After it lands, settings.rs opens on
`settings_requested` and writes `settings_open`; CAMPAIGN opens its pause menu on `PlayerIntent.pause_pressed`.

## I3 — PERF: gap between PreUpdate input and CoSet::Input (FYI, no code change asked)
`input_sample_to_intent_us` (end of Bevy `InputSystem` in PreUpdate -> `PlayerIntent` written, first system of
`CoSet::Input`) p50 0.86 ms, p95 27.7 ms, max 97 ms in `input_settings` (load avg 16-20). My own `read_devices` is
16 µs p50. Whatever runs between (rest of PreUpdate, StateTransition, FixedUpdate loop, Update before CoSet::Input)
owns that tail; worth a look in your pacing work.
