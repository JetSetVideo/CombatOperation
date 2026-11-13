# RENDER4 — wave 4 notes (Graphic specialist + Colourist) — H6 + H8 contrast

Owner files: `crates/co_game/src/plugins/render.rs`, `crates/co_game/assets/shaders/render/{cel,grade,flash}.wgsl`.
Tools: `artifacts/render4/reel.sh <mission|-> <tag> [ENV=..]` (960x540 -> 1920x1080 PNGs into `~/.hermes/cache/scratch/render4/`,
`SCN=` scenario, `EXTRA=--no-hud`), `artifacts/render4/h6probe.py` (J25 centre-crop luma p5/p95, black16, clip240, J22 flat steps,
gold share), `artifacts/render4/enemyprobe.py` (H8: enemy box from telemetry vs ring background), VERIFY2's `tools/qa/w4px.py
black|white|gold`. Scenarios: `render_flash.json` (shots 3.2 / 3.5 / 3.75 s = peak / +0.5 / +0.75), `render4_m5pool.json`,
`render4_enemy.json` (idle at spawn, passive bots, contrast A/B).

## What changed
- **Flash recovery <= 0.5 s** (J25 #4): the DRAWN flash (ink white page, burst, rays, retina push) follows `flash_visual`
  (0.22 s full white-out from the peak, quadratic ease-out to 0 at 0.5 s) instead of COMBAT's gameplay `CameraFx.flash` (-0.5/s,
  2 s). Peak = the gameplay value rising. `InkPostSettings.b.x` / `GradeSettings.flash.x` carry the drawn value. Telemetry
  `render.flash` (gameplay) + `render.flash_vis`. No retina (light-adaptation) push from the flash any more: even x0.6 left the night
  page at mean luma 14 (from 29) for > 1 s after the white-out; now 29.0 before / 28.9 at +0.5 s.
- **True night blacks** (J25 #7): (1) INK2's retina contrast flattening (`g.w`) OFF on every night (it lifted black to ~sRGB 44
  on the generic --night levels); (2) darker night haze (generic fog colour, M4/M5); (3) grade "shadow masses" (`h6.x`): the floor
  lift stays on the moonlit band only, unlit bands sink up to 44 % and their darkest values cut to ink (hard AA'd threshold), dark
  masses take 60 % less haze; (4) the band clamp 0.95 -> 0.995 (`band_input`): night moons are 1-2 % of the key, so 0.95 put every
  moon-shadowed surface in the lit band (no moon shadows at night at all); (5) cel night spotted blacks: dark materials (albedo
  luma < ~0.16) on unlit bands print x0.12; (6) night pages print the era ink at x0.25 (`ink_value`; the sepia 1954/1972 inks were
  luma 26-28 = the old black floor). INK4 R4-1 (applied by INK4): night gate on INK3's dark-ground lift (it lifted night ground to ~41-52).
- **Lamp pools as flat printed shapes** (J22 #2/#3, J25 #2/#6): hot rings print at 2.0 / 3.6 / 6.5 x the lit value (were 1.35 /
  2.43 / 4.37 = barely above a night ground); the pool hue is the LAMP's light (received minus ambient: V3 M5 pools printed
  pink-grey); the far halftone edge becomes one flat step (the wave-3 mean-tone fade was a radial gradient at distance); the night
  shadow hue no longer tints dim pools. Halos (`flash.wgsl`, `h6.y`): flat core disc + one flat ring drawn as a LIGHTEN of a fixed
  level (no translucent 3-ring wash), radii 2.2 -> 1.4 m (M4 1.6, M5 1.6, M8 1.3).
- **M5** (J22 #2, J25 #2): lamps x5 (`lamp_gain`), a `LampFx` pool light under every drawn `sodium lamp` glow prop without a level
  light (8 on M5: 4 yard lamps + wall lamps were drawn unlit), cool slate shadow base, thinner darker sodium fog (0.06 -> 0.022,
  max 0.72 -> 0.5), floor 0.11 -> 0.04; moon shadows now print (band clamp).
- **M9 "Golden"** (J22 #4): gold dusk horizon + slate zenith (3-band sky), gold highlight tint, and the LIT band takes the gold key
  hue at its own value (`key_tint` 0.9 — 0.6 read "muddy olive-khaki" walls in vision, 0.9 "gold/amber, not olive"; grade `h6.w`); saturated pixels (neon, enemy fills) keep their hue.
- **H8 distant-enemy contrast** (J25 #3, with TACTICS3): enemies' rim widens into a flat enemy-hue fill with distance (10 -> 32 m)
  and darkness (`CelParams.p3.w` = `enemy_far`, every level); day band colours (M3/M6 shadow band, M9 key tint) skip saturated
  pixels so the fill keeps its hue. Telemetry `render.enemy_dist`, `render.enemy_bx0/by0/bx1/by1` (nearest living bot fully in view,
  chest not behind a solid).
- **AA**: rain streak core >= 1 px (was 0.3 px at 1080p -> broken dashes). FXAA Ultra unchanged (`render.aa` 1). Halftone moire at
  distance = INK4's tone recede (H5).
- Requests applied: INK4-R1 (mode clamp 6), INK4-R2 (player night rim on the key side), CHAR4-R1 (M8 paper-white rim, player keeps a
  light costume's value at night).
- A/B hooks: `CO_RENDER_ENEMY_FAR=0`, `CO_RENDER_SHADOW_MASS=0`.

## Layout
`GradeSettings` + `h6: vec4` (appended; grade/flash mirror it). `CelParams.p3.w` reused (was unused). `InkPostSettings` unchanged.

## Pitfalls learned
- The darkest pixel of a night frame is the era INK colour (1954 sepia luma 26, 1972 luma 28), not the scene: check palette inks
  before tuning lifts.
- `band_input`'s ambient-share clamp decides whether night moon shadows exist at all (moon = 1-2 % of the key).
- `cel.wgsl` cannot be naga-checked by `wgsl_check.py` (bevy_pbr imports): validate with the 3 s tour run + 0 "error" log lines.
- A grade "hue replace" on bands also recolours saturated accents (enemy fills, neon): gate it on saturation.

## Measurements (960x540 -> 1920x1080, --no-hud, swarm load: no frame-time claims; V3 = docs/jury/V3/inputs)
| item | V3 | wave 4 | frames / probe |
|---|---|---|---|
| flash % px > 240 | 97.9 peak, 68.9 at +1.1 s | 97.3 at +0.2 s, **0.0 at +0.5 s**, 0.0 at +0.75 s | r10flash, w4px white |
| generic --night world % luma < 12 / p1 | 0.0 / p5 55 | 9.8-16.4 / 5-7.5; vision "readable, true blacks, no milky haze, no big circles" | r10night 002 |
| M4 J2-J8 % < 12 / p1 | 0.0 / ~20 | 1.0-2.8 / 5-12 | r11 |
| M8 J2-J8 % < 12 / p1 | 0.0 / ~17 | 0.9-1.8 / 8-12.6 | r11 |
| M5 J2-J8 % < 20 / p1 | 0.0 / 27.7 | 4.2-11.5 / 8.5-12.8 before INK4 R4-1; spawn frames after R4-1: 16-18 / 6.9-8.7 | r11, fin |
| M1 J2-J8 % < 20 / p1 | 0.0 / 26.3 | 2.0-3.5 / 11.8; spawn after R4-1: 2.5 / 8.9 | r11, fin (snow-moon: few dark materials) |
| M5 lamp pools in J2 | 0 (vision V3 M5_J3 "no lit pools, no cast shadows") | 2 ("large orange pool, hard flat-band edge" + red signal pool); halo row profile 13 -> 24-26 -> 33-35 -> 24 -> 11 (2 plateaus) | r9 002 + crop |
| M9 gold % of saturated px (hue 35-60) J2 / J3 / J2-J9 | 2.1 / 2.0 | 39.0 / 29.1 / 4.3-39.0; vision "gold/amber, not olive; rainy HK dusk with a gold accent" | r12 + crop |
| H8 enemy contrast fig_p90 (render4_enemy, passive) | - | M0 50-52 m 148-153, M3 30-36 m 111-125, M1 43-44 m 42-58, M8 24-27 m 42-125 | enemyprobe |
H8 honesty note: the cel distance fill measured NO difference with the ink pass on (`CO_RENDER_ENEMY_FAR=0` vs 1 on M0/M3/M8: same
fig_p90 within 5); at 25-50 m the ink silhouette covers the figure. With ink off (mode 4) the enemy-hue share of the box rose 0.08 ->
0.12 (M3). It becomes visible once INK4's distance taper thins far contours; the measured distant contrast is carried by the ink.
