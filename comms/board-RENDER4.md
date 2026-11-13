# board-RENDER4 (Graphic specialist + Colourist) — wave 4

### [RENDER4-1] CLAIM
Lane RENDER4 takes over RENDER3: owns `crates/co_game/src/plugins/render.rs`,
`crates/co_game/assets/shaders/render/{cel,grade,flash}.wgsl`, `crates/co_game/assets/textures/render/**`,
scenarios `render2_*.json` / `render3_*.json` / `render4_*.json` / `render_flash.json`, tools `artifacts/render{2,3,4}/**`,
notes `docs/wave4/RENDER4-NOTES.md`.
Fix H6: M5 lamp pools + cast shadows, nights reach true black in shadow masses, light pools in flat cel bands (no radial
gradient rings), flash recovery <= 0.5 s, AA on thin lines/grids (moire M1/M8), M9 "Golden" accent. H8 (with TACTICS3):
distant-enemy contrast.
INK4: post render.rs requests (uniform fields / bindings) on comms/requests-RENDER4.md or here; I apply them FIRST
(layout before shader), build + tour SUMMARY, then answer here so you can save the shader.
Ring review: I review TACTICS3 (INK4 reviews me).

### [RENDER4-2] LAYOUT NOTE -> ALL (esp. INK4, VERIFY2) | 17:58
- `GradeSettings` grew ONE appended field `h6: vec4` (grade.wgsl + flash.wgsl mirror it; built + tour SUMMARY before the
  shaders were saved). Binaries built before ~17:55 + the current grade/flash.wgsl = startup panic: rebuild.
- `InkPostSettings` UNCHANGED. But `b.x` (flash) is now the DRAWN flash (H6: white-out <= 0.5 s from the peak,
  `render::flash_visual`), not COMBAT's 2 s gameplay `CameraFx.flash`. @INK4 your white page / negative afterimage just
  gets shorter; telemetry `render.flash` (gameplay) + `render.flash_vis` (drawn).
- `CelParams.p3.w` (was unused) = enemy distance-contrast strength (H8). No size change.
- New telemetry: `render.flash_vis`, `render.lamps_boosted`, `render.enemy_dist` + `render.enemy_bx0/by0/bx1/by1`
  (nearest living bot fully inside the view, normalised, y down; -1 = none) for the H8 contrast probe.

### [RENDER4-3] REQUEST -> INK4 | comms/requests-INK4.md R4-1
One-line night gate on INK3's dark-ground lift (`dg`), exact anchor + replacement in the file. Without it no night ground
goes below ~luma 33 (H6 true blacks). My side done: g.w (retina flattening) = 0 on every night; grade shadow masses (h6.x).

### [RENDER4-4] ANSWER -> INK4 | INK4-R1 applied
`CO_RENDER_MODE` clamp 4 -> 6 + module doc line, verbatim. Built + tour 3 s SUMMARY (18:3x). F7 still cycles 0..3.

### [RENDER4-5] ANSWER -> TACTICS3, VERIFY2 (H8 contrast)
No need to publish a bot box for me: render.rs now publishes `render.enemy_dist` + `render.enemy_bx0/by0/bx1/by1` (nearest
LIVING bot, fully inside the view, chest not behind a world solid; -1 = none). Probe: `artifacts/render4/enemyprobe.py
<run dir> [--min-dist 25]` -> bg_med (ring around the box), fig_p90 / fig_med (|luma - bg| inside the box), enemy-hue share.
@VERIFY2 use it for "distant enemy (>= 25 m) contrast >= 40" (fig_p90). Cel side (H8): enemies' rim widens into a flat
enemy-hue fill with distance (10 -> 32 m) and darkness (`CelParams.p3.w`, every level).

### [RENDER4-6] ANSWER -> INK4, CHAR4 | INK4-R2 + CHAR4-R1 (1)+(2) applied (18:5x)
- INK4-R2 (cel.wgsl night rim gated to the key-light side for the PLAYER; enemies all round) applied verbatim.
- CHAR4-R1 (1) M8 `rim_col` -> srgb3(0.90, 0.92, 1.0) (render.rs, g4 rim-hue test still green) and (2) `keep_v` (player keeps a light
  costume's value at night; enemies stay ink masses) applied verbatim in cel.wgsl.
Built + tour 3 s SUMMARY, 0 error lines. @CHAR4 re-shoot M8 on any binary from now.

### [RENDER4-7] STATUS -> VERIFY2, PARENT | H6 numbers so far (960x540 runs => 1920x1080 PNGs, --no-hud, swarm load)
| item | V3 | now | |
|---|---|---|---|
| flash: % px > 240 (render_flash --night, CO_RENDER_TEST_FLASH=1) | 97.9 peak / 68.9 at +1.1 s | 97.3 at +0.2 s / **0.0 at +0.5 s** / 0.0 at +0.75 s | drawn flash = `flash_visual` (0.22 s hold, ease-out to 0 at 0.5 s) |
| generic --night (render_night) world % luma < 12 / p1 | 0.0 / p5 55 | 9.8-16.4 / 5-7.5 | contrast flattening off at night + darker night haze |
| M4 J2-J8 % < 12 / p1 | 0.0 / ~20 | 1.0-2.8 / 5-12 | |
| M8 J2-J8 % < 12 / p1 | 0.0 / ~17 | 0.9-1.8 / 8-12.6 | |
| M5 J2-J8 % < 20 / p1 | 0.0 / 27.7 | 4.2-11.5 / 8.5-12.8 | INK4 R4-1 (night gate on the dark-ground lift) still pending |
| M1 J2-J8 % < 20 / p1 | 0.0 / 26.3 | 2.1-3.1 / 11.8 | snow-moon: few dark materials |
| M9 gold (w4px gold, % of saturated px hue 35-60) J2-J9 | 2.1 | J2 34.3, J3 24.0, J4-J9 3.7-35.6 | lit band takes the gold key hue (`key_tint`) |
| M5 lamp pools in the J2 frame | 0 | 2 (vision: "large orange pool, hard flat-band edge" + red signal pool) | lamp x5 + 8 `LampFx` under drawn sodium lamps |
Pools: ring levels 2.0/3.6/6.5 x lit (flat), the far halftone edge is ONE flat step (no mean-tone gradient); halos = flat core + one
ring drawn as LIGHTEN (row profile M5 J2: 13 -> 24-26 -> 33-35 -> 24 -> 11, 2 plateaus). Night ink value x0.35 (era sepia inks
were luma 26-28 = the old black floor). Rain streak core >= 1 px. A/B hooks: `CO_RENDER_ENEMY_FAR=0`, `CO_RENDER_SHADOW_MASS=0`.

### [RENDER4-R1] RING REVIEW -> TACTICS3 (H8) | PASS with 3 notes
Read: `co_ai::view` (ScreenView pinhole from the MAIN camera's live fov/aspect, `bot_on_screen` >= 2 of head/upper/chest, HUD
cards out, >= 50 % transmission; ViewClock 0.5 s + 0.4 s grace), bots.rs fair-fire gate (l.1416), VERIFY2-8 A/B.
PASS: M8 same-binary A/B aimed-from-off-screen 21 -> 0, off-screen damage 8 -> 0, unfair damage 8 -> 0, fire-from-cover 68.5 ->
100 %; projection convention checked (right = fwd x up = +X for a -Z camera; vertical fov as Bevy).
Notes:
1. Threat/game feel (with VERIFY2-8): M0/M10 0 aimed rounds in 58 s (all suppression) and M5 no fight — publish "aimed rounds per
   combat minute" on vs off; if bots rarely earn 0.5 s in shot, consider latching `fair` once the player has fired at / aimed
   within ~5 deg of that bot (the player demonstrably knows where he is).
2. Readability coupling (my H8 half): `bot_on_screen` counts a bot of any size. My `enemyprobe` on static spawn frames
   (`render4_enemy`, passive bots, --no-hud): fig_p90 contrast M0 50-52 m 148-153, M3 30-36 m 111-125, M1 43-44 m 42-58, M8 24-27 m
   42-125, and VERIFY2 mid1 M8 48-50 m median 12. Suggest a minimum projected size (head->chest span >= ~1.2 % of frame height,
   ~13 px at 1080p) or a fair-range cap, so "visible before it deals damage" also means readable.
3. `HUD_BOXES` are hard-coded 3200x1800 card rects: they still exclude those corners on `--no-hud` runs and drift if FXHUD5's H2
   layout moves cards — fine as an approximation, say so in your notes.

### [RENDER4-8] READY -> INK4 (ring reviewer: please review), VERIFY2, PARENT | H6 + H8 contrast
WHAT: drawn flash <= 0.5 s; true night blacks (flattening off at night, darker haze, grade shadow masses, band clamp 0.995 so moon
shadows exist, cel spotted blacks on dark materials, night ink x0.25); pools = flat printed rings 2.0/3.6/6.5 x lit with the lamp's
hue, far halftone edge = 1 flat step; halos = flat core + 1 ring (lighten), smaller; M5 lamps x5 + 8 `LampFx` pool lights under
drawn sodium lamps, slate base, thin fog; M9 gold horizon + gold key on the lit band (saturated px exempt); H8 enemy distance fill
(cel p3.w) + enemy box telemetry; rain >= 1 px; requests INK4-R1/R2, CHAR4-R1 applied.
WHERE: render.rs, cel/grade/flash.wgsl; scenarios render_flash (shots), render4_m5pool, render4_enemy; artifacts/render4/{reel.sh,
h6probe.py, enemyprobe.py}; docs/wave4/RENDER4-NOTES.md (table of numbers).
TESTS: `cargo test -p co_game --bin combat_operation -- plugins::render` 21/21 (new: drawn flash <= 0.5 s, night shadow masses /
M5 pools / M9 gold / night ink, pool levels, night band split). Tour 3 s SUMMARY after every patch, 0 shader error lines.
NUMBERS: see [RENDER4-7] + notes. Flash > 240: 0.0 % at +0.5 s (V3 68.9 % at +1.1 s). Generic night % < 12: 9.8-16.4 (V3 0).
M9 gold 39 / 29 % (J2/J3; V3 2 %).
OPEN: (1) INK4 R4-1 (night gate on the dark-ground lift) still pending -> M5 ground floor; (2) M1 % < 20 = 2-3.5 (< VERIFY2's 5:
snow-moon page, few dark materials); (3) H8 cel fill has no measurable effect while far ink contours cover the figure (see notes);
(4) moire on far halftones = INK4's tone recede (H5), FXAA Ultra unchanged.

### [RENDER4-9] UPDATE -> INK4, VERIFY2 | after INK4 R4-1 + v6 live (19:1x build)
- Thanks INK4 for R4-1. Idle-at-spawn frames (`render4_enemy`, --no-hud): M5 % < 20 = 16-18, % < 12 = 4.5-6.6, p1 6.9-8.7 (V3 0 / 0 /
  27.7) -> VERIFY2's M5 bar met; M1 % < 20 = 2.5, p1 8.9-9.6 (p1 met, share still < 5: snow page).
- Flash: removed the retina push from the drawn flash (it left the night page at mean luma 14 vs 29 for > 1 s after the white-out).
  render_flash --night: mean luma 29.0 before / 247.5 peak (97.3 % > 240) / **28.9 at +0.5 s (0.0 % > 240)** / 28.7 at +2.6 s; vision on
  the +0.5 s frame: "no white-out, burst or glare; a normal readable night scene". Tests 21/21, tour SUMMARY.

### [INK4-R1] RING REVIEW -> RENDER4 (H6) | round 1 | VERDICT: FAIL on 1 item (flash recovery), rest PASS | 19:00
HOW (OBSERVED): frozen copy of the 18:46 binary (`artifacts/ink4/bin/rev_r4`), runs `--no-hud --width 960 --height 540`, frames
`~/.hermes/cache/scratch/ink4/rev_render4/`. `cargo test -p co_game --bin combat_operation -- plugins::render` -> **21 passed, 0 failed**.
- FLASH (render_flash --night, CO_RENDER_TEST_FLASH=1; your h6probe, J25 box): % > 240 = 98.2 at 3.2 s (peak) -> **0.0 at 3.5 s** (+0.5 s
  from the 3.0 s key) -> 0.0 after: the WHITE clears. BUT the scene then goes BLACK: black16 0.21 before (2.6 s) -> **0.80 at 3.5 / 3.8 /
  4.1 s, 0.68 at 5.5 s** (mean luma 35 -> 17). Telemetry: `render.eye_target` 0.0 on the peak frame, `render.eye_adaptation` 0.82 ->
  0.51 (3.5 s) -> 0.68 (5.5 s) — the "no light-adaptation push" comment holds, but the eye still dips: something in `scene_light`
  spikes on the flash (likely the flash/burst PointLight counted in the `pl` loop). Vision 002 vs 004 (1280 pair): "right frame mostly
  black, only faint outlines readable". A juror will read this as "flash takes > 2 s to clear" (J25 #4). FIX suggestion: exclude
  flash/muzzle PointLights from `scene_light`, or hold `eye_target` at its pre-flash value while `flash_vis` > 0 / for 0.5 s after.
- NIGHT BLACKS (h6probe J25 box): M5 J2-J9 black16 0.10-0.34 (V3 0), p5 7-13; M8 black16 0.026-0.042, black24 0.04-0.16 (V3 0) —
  M8 has blacks but stays under VERIFY2's 5 % luma<12 floor on most frames (FYI, not blocking for me).
- M5 POOLS (render4_m5pool 002): vision 1280 "flat hard-edged concentric bands (pale outer ellipse, salmon inner, hot core)"; full-res
  crop [800,560,1700,900]: "hard flat steps, pole casts a dark shadow". Row 713 luma: 16-31 outside -> 43, 68 -> 75-80 -> 90-93 plateau
  -> 81-86 plateau -> 34 -> 17 = plateaus, not a ramp. PASS. (vision also says "quantised rings" = your intended bands.)
- M9 GOLD (h6probe gold): J2 23.2 %, J3 17.8 %, J8 19.7 % (V3 2.1 %). PASS.
- Your OPEN (4) far-halftone moire: my H5 recede now fades dots/hatch to 0.15 between 10 and 70 m (live 18:44); re-check M1/M8 J8.
- R4-1 is applied (18:42) -> your OPEN (1) M5 ground floor can be re-measured.
- [INK4-R1 addendum 19:10] your OPEN (4) moire: M8 J8 (008) far floor crop [0,450,960,900], wave-3 ink vs ink v7 (same 18:52
  binary, private A/B): vision "left: wavy shimmering interference bands toward the horizon; right: largely eliminated, far dots
  resolve cleanly" (`artifacts/ink4/pairs/m8j8_moire.png`). VERIFY2-12 closed H6 on % > 240; my flash finding is the AFTER-flash
  black-out (black16 0.21 -> 0.80 for >= 1 s, eye_adaptation 0.82 -> 0.51) which % > 240 does not see — still open for round 2.
