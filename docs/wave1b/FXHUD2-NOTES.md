# FXHUD2 — wave 1b notes (Artist #2 lettering/panels, Artist #3 particles)

Takes over FXHUD wave-1 (`docs/wave1/FXHUD-NOTES.md`). Files: `crates/co_game/src/plugins/{fx,hud}.rs`,
scenarios `fxhud2_clutter.json`, `fxhud2_smoke.json` (+ wave-1 `fxhud_*`).

## Jury defects fixed (PARENT tour frame `artifacts/shots/w1-parent/tour1/004_008.0s.png`)
1. **Particles/casings in the lens** — `fx.rs near_scale()`: particles closer than `NEAR_CULL_M` = 1.0 m are hidden,
   smoothstep fade-in to `NEAR_FULL_M` = 2.0 m, and on-screen size capped at `MAX_ANGULAR` = 0.08 (world size/distance;
   ~6 % of the view height at fov 68, ~9 % at ADS 46). Smoke-grenade puffs are uncapped (they must occlude) but still
   near-culled. Casings: `casing_launch()` spawns them at the ejection port (0.28 m behind the muzzle, weapon's right)
   and removes any velocity toward the camera (dot(v, to_cam) <= -0.3); 1.0-1.6 m/s sideways, life 1.1 s, 1.1x size.
   Telemetry `fx_near_hidden`, `fx_near_capped`.
2. **Reticle** — `hud.rs reticle_geom()`: radius = spread cone with a floor `RETICLE_MIN_R` = 14 px (+ kick), tick length
   >= 14 px (+8 px as stability drops, +up to 6 px with spread), thickness 4-5.5 px. Every stroke = colour fill (ink /
   amber / red by stability) + 1.5 px ink border + 2.5 px paper halo (`Outline`, alpha 0.92); dot 6 px, ADS ring 3 px ink
   + 2 px halo. Telemetry `hud_reticle_r`.
3. **Centre clutter** — panels: `panel_rect()` puts slot 0 under the radar on the right edge and slots 1-2 along the
   top edge left of the radar (260x174 cards, 46 px words), slide out to the nearest edge. Words: `keep_out_of_centre()`
   pushes every onomatopoeia box out of the central 20 % x 20 % zone (`CENTRE_FRAC` = 0.10 half-extent) along the
   cheaper axis (centred words go up); `say()` caps live words at `WORD_CAP` = 6 (recycles the oldest). '?'/'!' marks
   inside the zone are ghosted to alpha 0.35. Only the player's own hit marker (star/X + caption) stays at the reticle.
   Telemetry `fx_words_pushed`, `fx_words_in_centre` (must stay 0), `fx_words_recycled`.

## New features
- Switch bar from `LoadoutView.switch_phase/switch_progress` (`switch_view()`): holster share derived exactly
  (`(total - switching)/p` in holster, `switching/(1-p)` in draw); name-flip rule only as fallback when COMBAT leaves
  phase 0 while switching. Telemetry `hud_switch_source` (1 = phase fields, 2 = fallback).
- Footsteps (MOTION2 `Noise::Footstep`): TAP TAP when loudness >= 0.25 (`step_word`), radar ring (blue, <= 12 m, 0.6 s)
  when >= 0.1 (`step_ring`); never for the player's own sneaking. Telemetry `fx_step_words`, `hud_step_rings`.
- Muzzle flash at `WeaponGrip.muzzle_world` (held, < 1.5 m from the shot origin), else origin. Telemetry `fx_muzzle_grip`.
- Near misses: `Noise::Crack` from another shooter within 3.5 m of the player -> "ZIP!" (<= 1.5 m) / "TSING!", 22 px,
  beside the player's head. Telemetry `fx_crack_words`.
- ALARM! burst (`alarm_banner`): yellow ink star + red Bangers "ALARM!", pop 0.4 -> 1.15 -> 1, shake 0.5 s, 2.6 s, top
  centre below the panel row and always above the reticle zone (`alarm_top`). Trigger: `GameEvent::AlarmRaised` or the
  rising edge of `MissionStatus.alarm_raised`. QA hook `CO_FXHUD_TEST_ALARM=<s>`. Telemetry `hud_alarms`, `hud_alarm_shown`.
- Smoke-grenade cloud (`smoke_cloud`): 18 billboarded unlit discs heaped into a mound (centre puffs bigger and higher,
  shaded grey ones low), bloom 0.5 s, drift outward, 8 s, never stolen by the particle pool; RENDER's depth-edge ink
  outlines the cumulus. Detected from COMBAT's `Noise{Impact, 0.3}` of an actor with no bullet event within 0.6 m that
  frame (heuristic, see requests R1). QA hook `CO_FXHUD_TEST_SMOKE=<s>` (cloud on the aim point).
- Debug status line hidden unless `CO_HUD_DEBUG=1` (`hud_debug_line`). HUD also hidden while `Time<Virtual>` is paused
  and while CAMERA's `camera_mode` is 2 (intro) or 3 (death orbit).

## How to see it
- `CO_FXHUD_TEST_PANELS=7.3 ./target/debug/combat_operation --scenario fxhud2_clutter --duration 11 --shots <dir>`
- `./target/debug/combat_operation --scenario fxhud2_smoke --duration 14.5 --shots <dir>` (mission 6, real throw);
  `CO_FXHUD_TEST_SMOKE=4 ... --mission 0` for a deterministic cloud.
- `CO_FXHUD_TEST_ALARM=3 ./target/debug/combat_operation --scenario fxhud_hud --shots <dir>` (alarm + switch bar).
- Use `--duration` +1.5 s: under GPU contention the last PNGs are sometimes not flushed (QUESTION to PERF).

## Measured
- Tests: `cargo test -p co_game --bin combat_operation -- plugins::fx plugins::hud` -> 26 passed (17 wave-1 + 9 new:
  particles_near_camera_are_culled_and_capped, casings_never_fly_into_the_lens, no_word_inside_the_central_zone,
  simultaneous_words_are_capped, footsteps_cracks_and_smoke, reticle_has_a_minimum_and_grows_with_spread,
  switch_bar_reads_combat_phase_fields, panels_sit_on_the_top_right_edges_away_from_the_reticle,
  footstep_rings_skip_own_sneaking).
- Before/after (same view, `fxhud2_clutter`, close-up [1300,700,3200,1800]): casing ~300x100 px cut by the frame edge,
  puff ~300x200, flash ~250 px (before_clutter/005_008.0s) -> casing 60-75 px, largest puff ~185x150, flash 25-35 px,
  "nothing in front of the lens" (after_clutter3/005_008.1s; fx_near_capped 9). Words: before "WAKK!"/"Tok" over the
  reticle (before_clutter/003) -> none (after_clutter/003, fx_words_in_centre 0 in every sample of every run). Panels:
  top-centre -> right column + top edge (after_clutter3/005, hud_panels_alive 2).
- Own cost (Instant, Telemetry): fx 12-17 us median (max 37 us), hud 36-42 us median (max 95 us, one 495 us sample at
  load 20) over 4 tour runs. Tour p50 is not valid evidence right now (load 17-40, GPU contention; 26-178 ms p50 with
  and without HUD).

## Open items / requests
- R1 (requests-FXHUD2.md): explicit `GameEvent::SmokeDeployed { pos, radius, seconds }` so smoke detection is not a
  heuristic, and so AI2 can treat the cloud as opaque for sight (currently bots see through it).
- `CameraFx.cinematic` (requests-CAMERA R1) to replace the camera_mode telemetry read.
