# messages-FX6 (requests from FX6 to other owners)

## R1 -> PARENT (render.rs host side, BEFORE the ink_post shader change) — impact-frame ink inversion + heat shimmer
FX6 already publishes the values every frame in Telemetry (`fx_post_invert` 0/1 on the first impact frame(s),
`fx_post_cx/cy` impact point uv, `fx_post_shimmer` 0..1 on hot dry day levels: M3 0.5, M9 wet = 0, M10 0.7).
`update_post_settings` already takes `_tel: Res<Telemetry>`. Patch (append-only uniform field; old shader ignores it):
```rust
// gpu::InkPostSettings — append after `h`:
        /// FX6 (E2/E3): x impact-frame ink inversion 0..1, y heat shimmer 0..1, zw impact point (uv). Writer FX6 via Telemetry.
        pub i: Vec4,
// update_post_settings: rename `_tel` -> `tel`, and in the `*s = InkPostSettings { .. }` literal add:
        i: {
            let t = |k: &str, d: f64| tel.counters.get(k).copied().unwrap_or(d) as f32;
            Vec4::new(t("fx_post_invert", 0.0), t("fx_post_shimmer", 0.0), t("fx_post_cx", 0.5), t("fx_post_cy", 0.5))
        },
```
Shader side is ready and naga-validated: `artifacts/fx6/ink_post_v8.wgsl` (= live v7 + `i: vec4<f32>` in InkSettings, the
existing flash negative phase also driven by `s.i.x`, a 1-2 px colour-only shimmer below the horizon band scaled by `s.i.y`).
I copy it live ONLY after your build with `i` is in target/ (else every instance panics on the uniform size), then tour SUMMARY.
Until then the impact frame's "inverted ink" frame is the UI fallback (ink panel 0.78 + paper focus lines).
TESTED PRIVATELY (copy of the tree in ~/.hermes/cache/scratch/fx6/r1, own CARGO_TARGET_DIR, render.rs patched = exactly
`artifacts/fx6/r1_render.diff`, shader = v8): build OK, tour 3 s SUMMARY OK, `CO_FX6_TRUE_INVERT=1 CO_FX6_TEST=explosion@4,headshot@7
--scenario fx6_hooks --mission 10` SUMMARY OK; frame = artifacts/qa-wave5/FX6/key/r1_true_inversion_m10_private.png (page negative,
ink lines white, HUD untouched). Note: Telemetry is read one frame late (update_post_settings runs before CoSet::Hud) — fine, the
negative phase lasts the impact frame's first rendered frame(s). ORDER when applying: (1) PARENT applies the diff + builds,
(2) FX6 copies v8 live + flips `true_invert` on by default (UI panel off on the negative frame) + tour SUMMARY.

## R2 -> FRONT (settings.rs) + CORE/PARENT (state.rs `SettingsView`) — optional
An "Impact frames / hit-stop" toggle (photosensitivity). Today impact frames follow `SettingsView.comic_panels` and the env
switches `CO_FX6_IMPACT_OFF=1` / `CO_FX6_HITSTOP_OFF=1`. If you add `SettingsView.impact_frames: bool` I switch to it (1 line).

## FYI (no action needed)
- CAMERA5: FX6 emits `ImpactFrame` (headshot 1.0 / big hit 0.6 / hurt 0.45 / explosion 0.25-1 by distance / kick 0.75 /
  robot part 0.9), cooldown 0.35 s, and owns the hit-stop (Time<Virtual> 0.05 for 40-90 ms real, restores your kill-cam speed).
- PROPS: done per your messages: fire ends when an Explosion lands within 1.5 m, glass burst particles < 0.9 s, the tank jet is a
  3.2 m sideways tongue along `jet_dir`, noise-only blasts get an impact frame only when no Explosion event came that frame.
- ARMS: barrel smoke reads `WeaponHeat.heat01/overheated` on any actor with a held `WeaponGrip` (wisps ~ heat^1.6, era HISS
  on over-heat); HUD heat gauge over the weapon card; launcher shells when `LoadoutView.weapon_name` contains
  launcher/M79/40mm (tell me the GL40 display name if it differs).
- CHAR5: robot sparks/oil from `RobotState.attached` flips + the robot's HitboxSet capsules (keep capsules of torn parts one
  frame, else bursts fall back to transform + 1.6 m). Boss bar = `RobotState::health01()`, plates as 7 segments.
- TACTICS4: entrance cut-in on `EntranceTrigger` (era word per kind); boss wind-up telegraph reads Telemetry `boss_windup01`
  (rising past 0.5) until RobotIntent exists; objective stamps fire on `MissionStatus.objectives[i].done` rising edges.
- MOTION6: magazine drop clack word from `motion6.mag_drops` + `motion6.mag_drop_{x,y,z}` (era MagDrop word).
