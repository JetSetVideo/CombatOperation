# RENDER2 — wave 2 notes (Graphic specialist + Colourist)

Owner files: `crates/co_game/src/plugins/render.rs`, `crates/co_game/assets/shaders/render/cel.wgsl`, NEW
`crates/co_game/assets/shaders/render/grade.wgsl`, NEW `crates/co_game/assets/shaders/render/flash.wgsl`, scenarios
`render2_night.json`, `render_flash.json` (re-timed), tool `artifacts/render2/probe.py`, shots `artifacts/shots/w2-render2/`.

## Render graph (Core3d)
`Tonemapping -> RenderGrade (RENDER2, pre-ink) -> InkPost (INK2) -> RenderFlash (RENDER2, only while flash > 0)
-> Fxaa (default) | Smaa (CO_RENDER_AA=smaa) -> EndMainPassPostProcessing`. `CO_RENDER_AA=off` disables AA.
Grade/flash bind group: (screen, sampler, depth prepass, `GradeSettings` dyn uniform, Bevy `View` dyn uniform) —
exact same-frame matrices from Bevy's view uniform (no 1-frame lag). Alpha (cel band) passes through untouched.

## F1 night readability + colour script
- `NightScript` (render.rs, `script_for(mission, night)`, unit tested): one script per night level —
  M1 "snow-moon" (cold blue sky, 2.6° moon in the NORTH sky behind the Bergfried (SETS-A-3), crisp stars, falling snow,
  light blue haze kept thin so the castle reads at 137 m), M4 "teal harbour" (teal sky/fog/shadows, gold lamp light,
  low yellow moon), M5 "sodium fog" (thick ochre height fog, orange lamp tint, violet shadows, hazy moon, few stars),
  M8 "neon office" (violet sky, magenta city glow on the horizon, cyan light tint, small moon). Other `--night` runs:
  generic blue. Day: zenith-deepened sky over the level's clear colour, dither, thin height haze in the clear colour.
- grade.wgsl: sky gradient (zenith -> horizon) with triangular dither in sRGB steps; ROUND stars anchored to sky
  angles (cells in az/el, AA discs, twinkle); moon disc (2-tone maria, 1-px-ish ink rim, 2-ring cel-banded halo);
  analytic exponential height fog by depth (per-scene colour/density/falloff); cel-banded lamp halos (3 flat rings,
  dimmed in front of the lamp and when the lamp core is hidden behind a wall) for the 8 nearest visible lamps; night
  colour script on scene pixels: mid-dark lift tinted per level, highlight tint, saturation, spotted blacks (shadow
  band x dark value -> ink); falling snow (3 parallax layers, round flakes, depth-tested, rotation-stable).
- cel.wgsl: night characters = Sin-City silhouette (moonlit/unlit parts -> dark mass in the costume hue) + a
  level-coloured INNER light line (rim > 0.62) — costume colours return inside lamp pools (hot band). Silhouettes
  are marked alpha = 0.2 so the grade pass does not lift them (INK2 treats it as the deep band). GEAR weapon/strap
  meshes (roots named GearItem/GearStrap) count as actor meshes. Lamp pools at night = 3 flat concentric rings
  (tone 1.8/2.8/4.3 above t 1.35/2.6/5.0) instead of a continuous gradient (mirror + test in render.rs).
- INK2 uniforms: `e.w` scotopic strength per level, `g.x` spotted-black strength (night 1), `g.w` retina contrast
  flattening gate (0 on scripted night levels; request RENDER2-6 pending in ink_post.wgsl).

## F2 night budget
- Bevy `VolumetricFog`/`VolumetricLight`/`FogVolume` ray-march now OFF by default (`CO_RENDER_VOLUMETRIC=1` restores):
  replaced by the analytic height fog + screen-space lamp halos inside the one grade pass.
- Light cap: only the 12 level lamps (`Lamp*`/`LampVol*` names) nearest to the camera stay active, the others get
  `Visibility::Hidden` (not clustered/shaded); re-evaluated every 0.3 s. Muzzle lights: pool of 4, hidden when idle.
- Own CPU cost (telemetry `*_us`, summary counters_us p50/p95): see Measurements.

## F6 flash + muzzle light
- `CO_RENDER_TEST_FLASH=1`: fires on the HARNESS clock (`HarnessState.t`, real time — the sim clock pauses under the
  briefing, which is why jury V1's flash frames were all "before flash"), holds the peak 0.45 s, decays over 1.6 s.
  `render_flash.json` shots: 1.0, 2.6 (before), 3.2 (PEAK), 4.1 (recovery), 5.5 — reel.py keeps the 3 frames >= 2.5 s.
- flash.wgsl (post-ink): 16-spike jagged white burst growing with the flash + 44 tapered radial ink rays.
- Muzzle light: on every `ShotFired`, a warm PointLight (260k lm night / 120k day, range 9 m, no shadows) pulses
  70 ms at `WeaponGrip.muzzle_world` of the shooter (fallback the event origin), following the muzzle while lit.

## F14
FXAA (High) after the ink pass; sky dither; per-scene height fog.

## Also (wave 2 additions)
- Cel band input = direct-light share + 0.55 x ambient share (`render::band_input`, tested): cast shadows leave the lit
  band (day: mid band = INK2 halftone; night: shadow band) — answers INK2-3.
- Hot band keeps the HUE of the received light (sodium orange pools, warm muzzle light): the old ladder only carried
  luminance, so a 185k lm muzzle light was invisible on cel materials (warm-pixel share 0.0 with cel on vs 0.32 with
  `CO_RENDER_CEL=0`; after the fix 0.26-0.29 while lit, 0.0 after).
- Rain streaks (post-ink overlay) on CANON `Weather::Rain` levels (M7, M9) — SETS-C question.
- Lamp halos + snow + rain drawn POST-ink (INK2-2: pre-ink hard edges got material-edge ink rings).

## Measurements (artifacts/render2/probe.py; frames at default size, swarm running => no frame-time claims)
Player contrast = WCAG (Lhi+.05)/(Llo+.05) of MEDIAN relative luminance, torso core of the projected player box
(telemetry `render.player_b*`) vs the ring around it. V1 frames measured with the box [0.22,0.27,0.42,1.0] (same TPS rig).

| F | before (V1 frame) | after (RENDER2 frame) | closure |
|---|---|---|---|
| F1 M8 near-black share | M8_J4 0.8715, M8_J3 0.8703 | m8_v13/001-004 0.088-0.103 (sky-up frame 005 of v11: 0.214) | < 0.40 PASS |
| F1 player contrast M1 | M1_J3 1.50, M1_J4 1.47 | m1_v13/001-004 3.18 / 3.17 / 3.08 / 3.11 | >= 3 PASS |
| F1 player contrast M8 | M8_J3 1.00, M8_J4 1.00 | m8_v13/001-004 3.36 / 3.37 / 2.95 / 2.96 | >= 3 on J2/J3 frames, 2.95 sprint/pan |
| F1 player contrast M4 | M4_J3 1.14 | m4_v13/001-004 2.87 / 2.87 / 2.82 / 2.92 (v12 floor without height falloff: 3.01-3.10) | NEAR (open) |
| F1 player contrast M5 | M5_J3 1.02 | m5_v13/001-004 2.34-2.45 | NOT MET (open) |
| F6 flash peak | flash_night_1..3 (V1): no white-out captured | flash_v2/003 (t 3.2, flash 1.0) mean luma 0.937; 004 (t 4.1) 0.926; 005 (t 5.6) 0.257; before 0.334 | > 0.9 + recovery PASS |
| F6 muzzle light | none | muzzle_m8_v5: warm-pixel share 0.0 -> 0.26-0.29 while lit (CO_RENDER_MUZZLE_S=0.6 for capture), render.muzzle_shots == projectiles_fired (15/15, v1) | PASS |
| F14 AA | none (MSAA off since wave 1) | m10 same frame AA off/on: pixels with a >60-level neighbour step 119,027 -> 91,358 (-23 %); vision: less stair-stepping, mild softening | FXAA on PASS |
| F14 sky step | M2_J9 1.21 levels (row median, centre top) | m2_v1/001-005 1.0-1.21; night sky-up frames m1/m4/m5/m8 0.72-0.93 | <= 2 PASS |
| F2 own CPU cost | — | counters_us p50/p95: render2_grade_us 6.2/13.5, render2_cap_lamps_us 5.9/16.8, render2_muzzle_us 2.3/5.8 (m4 run) | report |
| F2 GPU | V1: volumetric moon + 1 lamp x 16 steps ray-march at night | ray-march OFF by default; 1 full-screen grade pass (+1 overlay pass only when flash/snow/rain/halos); lamps capped 12 active (M5 14 -> 12, M8 14 -> 12) | PARENT measures at the gate |

F2 gate recipe (idle machine only): `--scenario render2_night --mission 4|5|8` default vs `CO_RENDER_VOLUMETRIC=1`
(old path) — p95 of `summary.frame_time`. During the wave every run had 1-3 sibling instances and GPU 98-100 %
(`contention.valid_perf=false`), so no frame time here is evidence.

## Vision reads (each paired with a number above)
- m8_v5 player close-up [600,400,1450,1800]: "near-black silhouette, cyan inner rim line, no halftone on the body".
- m5_v10/004: "sepia/ochre sodium palette, distant geometry fades into amber fog, black silhouette with white contour".
- sky_m1_v1/002 [1000,0,2400,900]: "stars small round dots", moon disc behind the gatehouse (north sky, SETS-A-3),
  falling snow over sky and walls.
- flash_v2/003 [1600,0,3200,900]: "white field, radial dark ink rays tapering, no scene detail".
- m10_aa_fxaa/003: "cast shadows read as distinct darker tone bands with halftone/hatching; sky smooth".
- m9_rain_v2/002 [1200,200,2600,1100]: "reads as rain without being noisy".

## Open items
- Player contrast >= 3:1: M1 3.1-3.2, M8 2.95-3.37, M4 2.8-2.9, M5 2.3-2.5 (V1 1.0-1.5). The lever is the per-level
  ground floor lift (now with a height falloff so facades stay night-dark: vision on m8_v13 "reads as neon night, not
  washed-out"; at floor 0.13 WITHOUT the falloff vision said "does not read as night"). Raising M4/M5 floors further
  trades atmosphere for the number.
- Lamp pools on the ground are weak where SETS lamps are high/low-intensity (M5 sodium points 32k lm at 7.9 m).
- Moon maria/rim not confirmed at the downsampled read (moon mostly behind the Bergfried in the north view).
- GearItem meshes count as actors => weapons read warm in thermal (minor).
