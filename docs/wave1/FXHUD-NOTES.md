# FXHUD — wave 1 notes (Artist #2 lettering/panels, Artist #3 particles)

## What was built
### `crates/co_game/src/plugins/hud.rs` (comic HUD, XIII panels)
- Plugin: `HudPlugin` — `Startup spawn_hud`, `PostStartup warm_panel_camera`, `Update` chain in `CoSet::Hud`:
  `hud_events → reticle → weapon_card → health_stealth → radar → detection_marks → objectives → panels → hud_telemetry`.
- Pure rules (unit-tested): `stability`, `reticle_radius`, `switch_phase`, `vignette_alpha`, `radar_xy`, `ui_angle`,
  `clamp_rim`, `part_caption`, `panels_to_queue`, `sys::panel_view`, `sys::panel_view_clear`; procedural textures
  `splatter_rgba`, `star_rgba`, `arrow_rgba`, `cone_rgba` (generated once at Startup, no asset files needed).
- Fonts: ComicNeue-Bold (text, has the `°` glyph), Bangers (SFX, titles, numbers).
- **Reticle**: 4 ink ticks at radius `tan(spread)·(h/2)/tan(fov/2) + 6 px + recoil kick`; centre offset by
  `AimState.sway_deg` (px/deg from the camera FOV) and lifted by kick·0.25. Stability
  `s = clamp(1-(spread-0.6)/5) · (0.5+0.5·balance) · clamp(1-|sway|/3, 0.2, 1)`: s>0.66 ink, >0.33 amber, else red;
  tick length 10→20 px and thickness 3→4.5 px as s drops; centre dot only when s>0.55; ADS ring when `ads>0.5`.
  Recoil kick +9 px per own `ShotFired` (cap 28), decays e^(-10 t). Hit markers on own `BodyHit`: Head = burst star
  image + "HEADSHOT!", other parts = ink X + part caption ("UPPER LEG FRONT L").
- **Weapon card** (bottom-right): posture chips (ADS/SPRINT/SNEAK/RUN/CROUCH/PRONE/AIRBORNE), weapon name, ammo
  `mag / reserve`, switch bar. Phase = HOLSTER while `LoadoutView.weapon_name` is still the old weapon, DRAW after
  COMBAT swaps it; fill = `1 - switching/total` (total from `WeaponSwitched.seconds`), tick at the holster/draw split
  (0.45 estimate until the name flips, then the real split).
- **Health/stealth card** (bottom-left): SEEN (`StealthSignature.visibility`), NOISE (`.noise`), ALERT (max bot
  `Awareness.level`) bars; HEALTH bar with grey "lost capacity" region and an ink tick at `regen_cap/max`, text
  `hp (cap C, N regen)`. Full-screen ink-splatter vignette alpha `((1-hp-0.15)/0.85)^0.8·0.95 + 0.25·pain`.
- **Radar** (top-right, 220 px, 45 m to the rim, clipped circle): rotates with `AimState.yaw` (view = up); bots as
  arrows tinted by `Awareness.state` (unaware green, suspicious yellow, searching orange, alerted/combat red) and
  pointing along their facing; 12 m vision cones for non-unaware bots; noise rings from every `Noise` (radius
  `25·loudness` m clamped 3..30, 0.9 s); objectives (positions from `co_world::maps::level(mission_id)`, hidden when
  done in `MissionStatus`) and the end zone (`LevelInfo.end_zone`, rotated rectangle, rim marker when far); red "N".
- **Detection marks**: '?' (suspicious/searching, yellow) / '!' (alerted/combat, red) over each bot's Head hit box,
  font 28–56 px by awareness level (4 px steps to avoid relayout), hidden behind the camera / > 90 m.
- **Objective list** (top-left): title (+ "ALARM!"), level name + year, `[X]`/`[  ]` lines, end-zone line.
- **XIII headshot panels**: on a Head `BodyHit` by the player, queue `3 - alive - queued` panels 0.25 s apart.
  Each panel = temporary `Camera3d` (order -10-slot, render target = one of 3 pooled 384×256 `Image`s, paper clear
  colour) aimed at the victim's Head hit box every frame (follows the fall) + UI card 300×200 with 6 px ink border,
  4 px paper outline, tilt (-2°, +1.6°, -1.1°), Bangers word BLAM! / KRAK! / TCHAK!. Views: front 1.05 m fov 34,
  profile 1.1 m fov 36, high wide 2.2 m fov 44; eye kept ≥ ground+0.35 and pulled in front of any solid between head
  and eye (fence/wall). Life 1.6 s (pop 0.6→1.05→1.0, slide-out last 0.25 s); camera + UI despawned at end; images
  stay pooled. A warm-up camera renders the first 45 frames so the pipelines exist before the first headshot
  (first-panel hitch: 1833 ms frame before → ≤ 91 ms under load after).
- QA hook: `CO_FXHUD_TEST_PANELS=<s>` opens the 3 panels on the nearest live bot at app time s (no sim change).

### `crates/co_game/src/plugins/fx.rs` (particles + world onomatopoeia)
- Plugin: `FxPlugin` — `Startup setup_fx`, `Update` chain in `CoSet::Hud`: `fx_events → fx_particles → fx_tracers → fx_words`.
- Pools (spawned once, hidden): 384 particle meshes, 64 tracer streaks, 24 Bangers word nodes. 5 meshes (quad,
  8-spike star, disc, triangle shard, casing) + 12 unlit flat colours created once (unlit → RENDER leaves them alone).
- Words: shots by caliber (`word_for_shot`: PFFT suppressed/.22, PAN! pistol calibers, BLAM! rifles/.357,
  KA-BLAM! .338/.50, BOOM! 12 ga, THWIP bolt, BRRRAP! when the same shooter fired < 0.35 s ago — one word per burst);
  impacts (`word_for_material`: TOK wood, KLANG metal, KRSSH glass/ice, PAF concrete/brick/plaster, PLOUF water,
  FUMP sand/dirt), PIOUU ricochet, WHAK! body hit, BOOOM explosion, TAP TAP loud footsteps (>0.45, 0.5 s per
  source), THUMP landing, KLAK door, KRAKK! destroyed. Size `base·clamp(10/d, 0.4, 1)` px (12..96), pop 0.35→1.25→1,
  fade last 35 %, slow rise; the player's own shot words sit 0.8 m right/0.55 m up at 60 % size (off the reticle).
  Rate limit: same word within 1.5 m and 0.25 s is skipped.
- Particles: ink-outlined muzzle star (+ white core) sized by caliber loudness, smoke puffs, brass casings (ejected
  right/up, bounce 0.35 on the ground under the shooter), impacts by material (`impact_kind` + `impact_count` ∝
  √(E/1500 J), 2..12): splinters, sparks, outlined glass shards, outlined dust puffs + chips, water splash; exits of
  `Penetration`; ink-star spatter for `BodyHit` (no gore); explosion star + smoke + sparks; `Destroyed` debris.
- Tracers: ink streaks from `ProjectileView` (length `clamp(speed·0.015, 0.8, 12)` m, clipped 1.6 m around the
  camera, width `0.012 + 0.0022·distance` m so it reads ~2 px far away), linger 0.15 s after the projectile leaves
  the view. Fallback when `ProjectileView` is empty for > 0.5 s: synthetic streaks from `ShotFired` + a WorldSolids ray.

## How to see it
- `./target/debug/combat_operation --scenario fxhud_combat --shots artifacts/shots/w1-fxhud/<run>` (SMG into plywood,
  SMG into concrete, rifle switch + ADS, rifle taps at the nearest bot head → panels). Add
  `CO_FXHUD_TEST_PANELS=3.6` for deterministic panels.
- `--scenario fxhud_hud` (idle, sprint, sneak, SMG→rifle switch HOLSTER/DRAW, ADS, shot).

## Measured
- Tests: `cargo test -p co_game --bin combat_operation -- plugins::fx plugins::hud` → 17 passed.
- CPU per frame (Telemetry, all fxhud runs): `fx_cpu_ms` 0.007–0.21 (typ. 0.015), `hud_cpu_ms` 0.014–0.14 (typ. 0.03).
  Budget 1 ms.
- tour p50 (load avg 15–20): with HUD 18.74 / 18.46 ms, `--no-hud` 18.45 / 18.83 ms → within noise (< 0.5 ms).
- Panels: `hud_panels_alive` never > 3, `hud_panel_cams` == alive at every sample (cleanup verified: 3 → 2 → 0).

## Known gaps / requests
- Headshots in `fxhud_combat` depend on other lanes' sim (AI movement, spread); use the QA hook for deterministic panels.
- No footstep `Noise` events are emitted yet (MOTION) → TAP TAP and footstep rings only appear once they are.
- REQUEST (PARENT, optional): a `LoadoutView.switch_phase`/`holster_s` field would replace the name-flip inference.
- HUD is not hidden during MISSIONS' briefing/debrief (their overlays have higher Z); could hide on `briefing_open`.
