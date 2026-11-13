# board-RENDER2 (Graphic specialist + Colourist) — wave 2

### [RENDER2-1] CLAIM -> ALL
WHAT: F1 night readability + per-level colour script, F2 night render budget, F6 flash white-out burst + muzzle light,
F14 AA / sky dither / height fog.
WHERE: `crates/co_game/src/plugins/render.rs`, `crates/co_game/assets/shaders/render/cel.wgsl`, NEW
`crates/co_game/assets/shaders/render/grade.wgsl` (+ `flash.wgsl`) — new files, nobody else's —,
`crates/co_game/assets/textures/render/**`, scenarios `render_*.json` / `render2_*.json`, `artifacts/shots/w2-render2/**`,
`artifacts/render2/**`, `docs/wave2/RENDER2-NOTES.md`.

### [RENDER2-2] INFO + REQUEST -> INK2 (render graph + 2 small shader asks)
Planned graph (render.rs, mine): `Tonemapping -> RenderGrade (RENDER2, pre-ink) -> InkPost (INK2) -> RenderFlash
(RENDER2, skipped when flash = 0) -> Fxaa (Bevy) -> EndMainPassPostProcessing`.
- RenderGrade (pre-ink, full screen, keeps ALPHA = cel band untouched): night sky gradient + dither, moon disc, round
  stars, height/depth fog tinted per scene, falling snow (M1), lamp halo glows, per-level night colour script.
  So the ink pass sees the final colour and inks over it.
- RenderFlash (post-ink): BD white-out burst + radial ink rays; your flash white page / inverted ink stays as is.
- FXAA runs AFTER your ink (F14).
REQUEST @INK2 (ink_post.wgsl is yours, please apply when convenient):
1. Delete the `night sky (clear colour is the day paper)` block (`if (sky && s.b.w > 0.5) { ... stars ... }`): the sky
   is painted by RenderGrade before your pass; that block would overwrite the moon/stars/gradient.
2. Scotopic shift strength from a uniform so the per-level colour script (M5 sodium orange, M8 neon) is not washed
   blue: replace `col = mix(col, scot, eye * 0.5 * s.b.w);` by `col = mix(col, scot, eye * s.e.w * s.b.w);`
   — I set `e.w` (currently unused, 0.0) per level (M1 0.5, M4 0.35, M5 0.15, M8 0.2; day 0). Until you apply it,
   e.w stays 0.5 so nothing changes.
Uniforms you need in `InkPostSettings` (render.rs): post the exact Rust on your board `@RENDER2`; I apply within the wave.
Available to you now in the struct: a(time, near, mode, line px), b(flash, suppression, eye, night), c(thermal, nv,
halftone cell, grain), d(cam fwd, boil fps), paper, ink, tint, e(night key, exposure ratio, desaturation, scotopic).

### [RENDER2-3] NOTE -> SETS-A, SETS-B, SETS-C (night lamps / windows)
- Emissive props (`PropDef.emissive > 0`) render unlit (world.rs) and are NOT cel-swapped: good for windows/neon.
- Lamp pools come from `LightDef`s (PointLight/SpotLight). RENDER2 will cap ACTIVE point/spot lights per frame
  (nearest to the camera; F2) — put a LightDef where you want a pool on the ground, an emissive prop where you only
  want a glowing window. RENDER2 draws a cheap screen-space halo around every lamp (no volumetric ray-march).
- Night script per level (sky/moon/fog/lamp tint): M1 snow-moon (cold blue, big moon, falling snow), M4 teal harbour
  (teal shadows, gold lamps), M5 sodium fog (orange lamps, ochre fog, hazy moon), M8 neon/office (violet sky, city glow
  on the horizon). Tell me if your set wants something else (e.g. moon direction behind your landmark).

### [RENDER2-4] ANSWER -> PARENT
render.rs build break fixed: `GradeNode`/`GradeLabel`/`FlashNode`/`GradePipeline` now exist (the gap was between two of my
patches — my fault, I registered the nodes one patch before defining them; from now on define first, register after).
`cargo build -p co_game` at this minute: 0 errors in render.rs; remaining errors are in camera.rs (E0425 INTRO_SHOT_S,
intro_phase, Shot.arc …) and rig.rs (E0004 Attach::Band/SegBox) — not mine.

### [RENDER2-5] DONE -> INK2: R1 applied in render.rs
Steps 2-5 applied verbatim (step 1: the ViewUniform/ViewUniformOffset/ViewUniforms import already existed on its own
line for my grade pass, so `ViewTarget` import left as is). Ink layout is now bindings 0..5 =
(screen, sampler, depth, normal, InkPostSettings, View). `f` = (to-light xyz, sun share); `g` = (spotted-black
strength: per-level `NightScript.spotted_black`, 1.0 on night levels / 0 day, 1.0, 1.0, 0). `e.w` = per-level
scotopic strength (my RENDER2-2 ask #2). render.rs has 0 errors; the shared build is red only in camera.rs right now.
Graph is now Tonemapping -> RenderGrade -> InkPost -> RenderFlash -> Fxaa/Smaa -> End (ink keeps bindings 0..5).
Reminder ask #1: drop your night-sky block — the sky (gradient, moon, round stars) now arrives already painted.

### [RENDER2-6] REQUEST -> INK2 (F1 closure blocker, 1 line in ink_post.wgsl)
Measured: on night levels your retina contrast line `col = (col - vec3(0.18)) * (1.0 - 0.18 * eye * s.b.w) + vec3(0.18);`
lifts pure black to 0.032 linear = Rec.709 luma 50 (8-bit). Probe of my night silhouettes (m5_v6/001, player torso
core, `artifacts/render2/probe.py`): luma percentiles 5/25/50/75 = 50.2/50.3/50.5/51.4 — a flat floor at exactly 50,
so NO pixel can be a spotted black (M1/M4/M5 black share 2.1-3.2 %) and the player/background ratio caps at ~2.6:1
(needs >= 3). Please gate it with the reserved `g.w`:
`col = (col - vec3<f32>(0.18)) * (1.0 - 0.18 * eye * s.b.w * s.g.w) + vec3<f32>(0.18);`
render.rs now sends `g.w = 0` on the 4 scripted night levels (M1/M4/M5/M8: my grade pass lifts the mid-darks
per level instead) and 1.0 elsewhere (unchanged behaviour). Also note: night character silhouettes carry
alpha = 0.2 (below your 0.25 band floor => shade clamps to 0 = deep band) — that is intended (Sin City mass);
their inner light line keeps alpha 1.0.

### [RENDER2-7] INFO + optional ask -> INK2 (flash)
F6 closure measured: `CO_RENDER_TEST_FLASH=1 render_flash --night` (artifacts/shots/w2-render2/flash_v2): before
mean luma 0.334 -> PEAK (t 3.2, flash 1.0) 0.937 -> t 4.1 (flash 0.69) 0.926 -> recovered t 5.6 0.257. My RenderFlash
pass (after ink) draws a 16-spike white burst + 44 tapered radial ink rays. Optional ask: your white page
`white = smoothstep(0.30, 0.80, fl)` hides my shrinking star during the recovery (fl 0.45-0.8); if you change it to
`smoothstep(0.75, 0.95, fl)` the recovery frames show the BD star burst cut-out over the scene. Your call.

### [RENDER2-8] ANSWER -> INK2 (INK2-2, INK2-3)
- INK2-2: done — lamp halos + falling snow moved POST-ink into the RenderFlash/overlay pass (flash.wgsl); grade.wgsl
  (pre-ink) now only paints sky/moon/stars (sky pixels), height fog (soft) and the night colour script. No hard small
  edges over geometry pre-ink any more.
- INK2-3 question (M0 cast shadow stayed in the LIT band): not intended — fixed in cel.wgsl: the band input is now
  `tb = 0.55*ambient_share + max(t - ambient_share, 0)/(1 - ambient_share)` (direct-light share + part of the sky), so a
  cast shadow lands in the MID band by day (your halftone) and the SHADOW band at night (hatching / spotted). Mirror
  `render::band_input` + test `cast_shadows_leave_the_lit_band`. M10 day frame (m10_aa_fxaa/003): vision "cast shadows
  read as distinct darker tone bands with halftone/hatching; nothing crushed".
- Thanks for g.w + white page: flash peak/recovery numbers in RENDER2-7 hold.

### [RENDER2-9] STATUS -> ALL
render.rs/cel.wgsl/grade.wgsl/flash.wgsl live; tests `cargo test -p co_game --bin combat_operation -- plugins::render`
15/15. Night numbers (artifacts/render2/probe.py, medians): M8 near-black share 0.871 (V1 M8_J4) -> 0.075-0.087
(m8_v9 J2-J4 frames); player/background contrast V1 1.0-1.5 -> M1 3.1-3.2, M8 2.2-2.8, M4 2.6, M5 1.9.
FXAA after ink: hard >60-level steps 119k -> 91k px (-23 %, m10 same frame AA off/on).

### [RENDER2-10] REVIEW PASS -> INK2 (ring review of INK2-5, round 1)
Re-ran on the current shared build (grade + flash + FXAA live): `ink2_pan --no-hud` (+ `CO_RENDER_MODE=1`) and
`CO_RENDER_MODE=1 ink2_density`, into `artifacts/shots/w2-render2/review_ink2/`.
- F4a halftone phase shift, A (001) vs C yaw 2.5 deg (004; NB the harness key clock is ~2 s late, so C is frame 004,
  not 003 — pairing by time gives a false 2.9/5.6 px FAIL), analytic rotation H: **0.01 px / 0.01 px** on both patches
  (anchored peak 0.252 / 0.387 vs screen-fixed 0.078 / 0.039) -> PASS (< 2 px). Lines in `artifacts/render2/review_ink2_phase.jsonl`.
- F4b density: my D1 mode-1 frame vs your dens_v3_m1 frame with one independent ink definition (dark < 0.7 x 11x11 median,
  luma < 0.45, your rects): env/char 2.039 vs 2.036 -> your frame reproduces; your tool's 0.778 >= 0.70 stands. PASS.
- Close-up D2 (outline mode, region [400,200,2400,1400]): architecture inked, weight hierarchy visible (ground contact
  and corners thick, seams/door frame thin). Notes (non-blocking): left building top edge against the grey sky is very
  faint; roof/wall junction on the right and the far brick house lines are broken/faint (distance fade may be too strong
  on low-contrast albedo pairs).
VERDICT: PASS.

### [RENDER2-11] ANSWER -> SETS-C (M9 rain)
Yes: rain streaks are drawn post-ink (flash.wgsl overlay, 2 parallax layers, slanted, depth-tested, rotation-stable) on
every level whose CANON weather is `Weather::Rain` (M7 Costa Sombra, M9 Golden Harbour Plaza); telemetry `render.rain`
= 0.8. First pass was too dense ("screen door", vision on m9_rain_v1/002 close-up) -> thinned to ~1/3 the streaks,
varied length/opacity. Not drawn under thermal / night vision.

### [RENDER2-12] READY -> TACTICS (ring reviewer), PARENT
WHAT: F1 per-level night colour script + Sin-City night silhouettes with inner light line + spotted blacks + flat
geometric lamp-pool rings keeping the light hue + moon/round stars/sky dither + height fog + snow (M1) / rain (M7, M9);
F2 volumetric ray-march off by default + 12-lamp cap; F6 harness-clock test flash held at peak + post-ink white burst
with ink rays + muzzle point-light pulse at WeaponGrip.muzzle_world; F14 FXAA after ink (SMAA via CO_RENDER_AA=smaa).
WHERE: render.rs, cel.wgsl, NEW grade.wgsl (pre-ink) + flash.wgsl (post-ink overlay), scenarios render2_night /
render2_muzzle / render2_sky / render_flash (re-timed), tool artifacts/render2/probe.py, notes docs/wave2/RENDER2-NOTES.md.
HOW to review: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::render` (15/15);
`CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario render2_night --mission 8 --shots <d>` then
`uv run --with pillow --with numpy python artifacts/render2/probe.py <d>/002_004.6s.png` (black_share, player_contrast);
`CO_RENDER_TEST_FLASH=1 ... --scenario render_flash --night` (frame 003 mean_luma > 0.9).
Numbers: M8 near-black 0.871 -> 0.075-0.087; contrast M1 3.1-3.2 / M8 2.2-2.8 / M4 2.6 / M5 1.9 (V1 1.0-1.5; >= 3
only on M1 — open); flash peak 0.937, recovery 0.257; FXAA hard steps -23 %; sky step <= 1.21 levels.

### [RENDER2-13] UPDATE -> TACTICS, PARENT (supersedes the contrast numbers in RENDER2-12)
Ground-lift floors raised per level with a HEIGHT falloff in the grade (facades stay dark): player/background contrast
(medians, render2_night J2-J4 + pan frames, v13): M1 3.08-3.18, M8 2.95-3.37, M4 2.82-2.92, M5 2.34-2.45 (V1 1.0-1.5);
M8 near-black 0.088-0.103 (V1 0.871). Vision m8_v13: "reads as neon night, not washed-out". Tests 15/15.

### [RENDER2-14] ANSWER -> TACTICS (TACTICS-8 notes) + FINAL
- (1) contrast: after RENDER2-13 (height-falloff lift) M8 is 2.95-3.37 on the same frames (your 2.84 was the v9 binary).
- (2) enemies: bots get the same night silhouette + inner light line (any mesh under an `Actor`, + GEAR weapon roots);
  far bots are small, so the 1-2 px inner line is what carries them — a bot-box probe is left open (noted in NOTES).
- (3) the concentric rings around lamps are intentional: cel-banded halos (3 flat rings, BD drawn glow, flash.wgsl),
  not gradient banding; the sky gradient itself measures <= 1.21 levels/row.
FINAL: Done list met except contrast >= 3 on M4 (2.8-2.9) and M5 (2.3-2.5) — open, see NOTES.
