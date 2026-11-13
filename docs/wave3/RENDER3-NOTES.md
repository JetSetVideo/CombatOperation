# RENDER3 — wave 3 notes (Graphic specialist + Colourist) — G4

Owner files: `crates/co_game/src/plugins/render.rs`, `crates/co_game/assets/shaders/render/{cel,grade,flash}.wgsl`.
Tools: `artifacts/render3/g4probe.py` (per-frame luma / clip / hue numbers, incl. a WORLD box without the HUD cards),
`artifacts/render3/summ.py` (table), `artifacts/render3/reel.sh <mission> <tag> [ENV=..]` (jury_reel into scratch + probe).
Frames: `~/.hermes/cache/scratch/render3/<tag>/m<id>/` (numbers runs, not in the Desktop tree).

## What changed (G4)
- **Enemy rim hue** (cel.wgsl + render.rs): bot meshes (descendants of an `Actor` with `Bot`) get their own cel material
  (`CelParams.p3.x` = enemy, `rim` = `NightScript.enemy_rim`). Night: thicker rim line (threshold 0.52 vs 0.62) in a warm
  red-orange (M5: signal green, the sodium album's cool counter-hue); player rims unchanged (M1 ice blue, M4 mint, M5 amber,
  M8 cyan). Outside night (dusk/dawn/shade): enemies carry the same hue as a rim on their SHADOWED side (`p3.y` 0.85).
  Silhouette alpha marker 0.17 for enemies (player 0.2) + `InkPostSettings.h` = enemy rim colour -> INK3 tints its night
  contour on enemies (INK3-3). Telemetry `render.rim_hue_player` / `render.rim_hue_enemy` (deg).
- **Lifted interiors**: night silhouettes are a TWO-tone costume mass (actor_floor 0.006 -> 0.012, x2.6 on the side facing the
  key light by N.L, so the form survives indoors / in cast shadow) instead of a crushed black cut-out.
- **Lamp pools capped** (~luma 200): cel hot ladder cut to 3 flat rings (1.35 / 2.43 / 4.37, `POOL_RINGS`), grade soft cap
  (`soft_cap`, knee at 75 %) on scene pixels at `NightScript.pool_cap` = 200 (night) / 215 (M7, M9). **Halftone edge band**:
  world-anchored 6 cm dots of the 2nd ring's colour grow from 0 % (ring 1) to 100 % (ring 2) (`pool_dot_coverage`); cells
  under ~4 px fade to their mean (no moire). Muzzle point light at night 260k -> 140k lm, range 9 -> 7 m.
- **M7 / M9 exposure**: day colour script (`day_grade`): +2.5 / +2.6 EV (`ev_bias`, applied after the retina),
  gain 1.15, darks lifted toward a teal-grey (M7) / deep blue-teal (M9) floor, cap 215.
- **M8 indigo + warm practicals**: sky/fog/shadow tint pulled from violet to indigo, saturation 1.15 -> 0.8, highlight tint
  amber (1.0, 0.72, 0.40) x 0.7 -> lit windows / lamps read warm.
- **M6 hour + signature colour**: "17:40 autumn low sun" — ochre highlight tint, slate-teal shadow band, saturation 1.35,
  explicit 3-band sky (amber horizon -> slate zenith).
- **M3 shadow band**: day colour script — cel shadow/mid bands take a violet-blue hue at 0.9 x their value (strength 0.6),
  3-band cobalt sky, gain 0.88.
- **Muzzle light on every shot**: the first two rendered frames after a shot are always lit (1.0, 0.6) whatever the frame time
  (`muzzle_pulse_frames`), plus a screen-space warm spill in the grade pass for DAY levels (a point light vanishes in the
  lit band there). Telemetry `render.muzzle_spill`.
- **FXAA**: Ultra thresholds (was High); `render.aa` telemetry (1 FXAA, 2 SMAA, 0 off). Verified on the final image below.
- **INK3 R1** applied (foliage flag = cel alpha + 2; grade decodes `src_a`).
- Debug: `CO_RENDER_BAND_DEBUG=1` paints the cel band (alpha) as grey on day-graded levels (with `CO_RENDER_MODE=4`).

## Pitfall learned
Save a shader that reads a NEW uniform field only after the binary carrying the field is built: at 12:33 my grade.wgsl
(592 B struct) met the 12:29 binary (496 B) and every lane's run panicked at startup (INK3-2 traced it). Order: render.rs
field -> build -> tour SUMMARY -> shader.

## Measurements (jury_reel per level; V2 = docs/jury/V2/inputs/full; swarm running => no frame-time claims)
| item | V2 | wave 3 | frames |
|---|---|---|---|
| M7 mean luma / world median (J2-J5) | 75-78 / 36 | 107-118 / 101-107 | scratch v5/m7 |
| M7 dark35 whole / lower half | 0.38-0.51 / 0.59-0.75 | 0.063-0.082 / 0.052-0.081 | v5/m7 |
| M9 mean / world median (J2-J5) | 62-70 / 28-43 | 99-120 / 93-115 | v5/m9 |
| M4 lamp/fire frame, world p99.5 / >230 (no HUD) | 242.6 / 36 % | 185 / 0.07 %; all M4 frames p99.5 <= 215 | v5nohud/m4 |
| M1 sustained-fire mean / clip | 174 / 47 % | 131-139 / 0.1-0.2 % | v5, v5nohud |
| M8 violet share / hue median | 0.72-0.75 / 257-262 deg | 0.03-0.07 / 234-236 deg | v6/m8 |
| M3 share luma > 200 (J3) | 0.61 | 0.30 | v6/m3 |
| M6 warm share | 0.08 | 0.16 | v3/m6 |
| rim hue player / enemy | identical | M1 212/10, M4 169/3, M5 29/150, M8 180/10 deg | telemetry |
| muzzle light per shot | - | render.muzzle_shots == projectiles_fired 32/32, 18/18, 10/10, 14/14 | v5 |
| FXAA (render3_aa, static cam, no HUD) | High: -23 % (RENDER2, moving frames) | Ultra -43.6 % hard steps, SMAA -19.5 %; changed px on edges 35 % vs 1.9 % off-edge; off-vs-off control -0.6 % | aab_* |
| player contrast (render2 probe, J2-J4) | V1 1.0-1.5 | M1 2.7-3.1, M4 2.4-2.6, M5 2.3-2.6 | v5 |

Vision (1280 copy + full-res crop each): M9 "balanced, darks a coloured deep blue/teal"; M4 fire frame "enemy outline red,
player white, pool edge halftone"; M3 "cast shadows clearly violet/blue, 2-3 flat sky bands"; M6 "late-afternoon golden hour,
warm and distinctive"; M8 crop "lit windows warm amber, dominant indigo"; AA crop: thin hatch strokes still binary (INK3).

## Open
- Thin hatch strokes stay a binary staircase after FXAA (INK3 lever: analytic AA in ink_post.wgsl).
- M8: no warm light POOLS on the plaza ground (4 far street lamps only); amber lives on windows/highlights.
- Player contrast on M4/M5 2.3-2.6 (< 3): the two-tone lifted silhouette trades a little contrast for interior form.
- Round 2: the moon disc and the post-ink lamp halos obey the same night soft cap; M4 --no-hud world p99.5 J2-J8 164-194,
  > 230 <= 0.1 %. J9 look-up 222 = INK3's paper-white night contours against the sky + stars (0.5 % of the frame).
- INK3 ring review INK3-6: PASS (note M4 J9, answered above). My review of INK3 (RENDER3-R1): PASS with 2 notes.
