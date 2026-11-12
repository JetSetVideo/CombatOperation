# RENDER — wave 1 notes (Graphic specialist + Artist #1, inks & tones)

Files: `crates/co_game/src/plugins/render.rs` (~830 lines), `crates/co_game/assets/shaders/render/cel.wgsl`,
`crates/co_game/assets/shaders/render/ink_post.wgsl`, scenarios `render_{day,night,thermal,flash,closeups}.json`,
tools `artifacts/render/pixstat.py` (pixel stats), `artifacts/render/perf_ab.sh` (perf A/B).

## What is built (file:line)
| Feature | Where | Technique (honest) |
|---|---|---|
| Cel shading on every lit mesh | render.rs:353 `swap_materials` + cel.wgsl | `ExtendedMaterial<StandardMaterial, CelExt>` swapped on `Added<MeshMaterial3d<StandardMaterial>>` (unlit FX skipped; one cel material per (std material, heat) — cached, no per-frame creation). Bevy lighting + shadow maps run unchanged (`apply_pbr_lighting`), then the received light ratio is re-quantised. Forward shading, rasterised. |
| Mirror later edits | render.rs `mirror_material_edits` | `AssetEvent::<StandardMaterial>::Modified` → copy base into the cel copies. |
| Ink outlines | ink_post.wgsl "ink outlines" | Screen-space: 4-tap cross Sobel (1st + 2nd difference) on linear depth and on prepass normals, radius 2 px @1800 rows × (1.6 − z/40) clamped 0.55..1.6, brush wobble (value noise, re-drawn at 6 fps "line boil"), pressure 0.6..1, fade with distance, thicker under suppression. |
| Halftone | ink_post.wgsl "45-degree dot screen" | Screen-space dot screen, 9 px cell @1800 rows, only on the MID cel band. |
| Cross-hatching | ink_post.wgsl "cross-hatching" | Screen-space 45°/−45° lines, 7 px spacing; one direction on the shadow band, both on the deep band or very dark values (night). |
| Band → post handoff | cel.wgsl "carry their cel band in alpha" | Opaque cel surfaces write `0.25 + 0.75·tone` into HDR alpha (bloom, volumetric fog and tonemapping keep alpha; verified in bevy 0.16.1 sources). Lets the post put tones on SHADOW, not on dark albedo. |
| Paper grain + colour bleed + palette tint | ink_post.wgsl `do_paper` | Fibre noise ×1.2 + tooth ×0.7 at strength 0.12; 35 % mix with a 3 px noise-offset resample; shadows lean to `Palette.accents[2]`, lights to `Palette.paper`. |
| Retina adaptation | render.rs:490 `eye_adaptation` (+ pure fns :176-250) | CPU ray-cast: sky (WorldLights.sky, else day 1 / night 0.05), ×0.3 under a roof (ray up vs `WorldSolids`); + each lamp `i·(1−d/r)²`, ×0.15 if the camera→lamp ray hits a solid (`WorldLights.lights`, else live `PointLight`s, lumens/120 000); + 3·flash. `eye_target = clamp((log2 0.6 − log2 L)/(log2 0.6 − log2 0.03))`. Integration `e += (t−e)(1−exp(−dt/τ))`, τ_dark = 2.6 s (going darker), τ_light = 0.9 s. Drives camera `Exposure.ev100 = 10.2 − 5·eye` (game-tuned, real eyes: ~20 EV over minutes) + scotopic blue shift/desaturation and −18 % contrast in the post (× night). |
| Night fog re-lit | cel.wgsl `#ifdef DISTANCE_FOG` | Bevy's `DistanceFog` colour is not exposure-scaled, so at night the cel shader applies the fog itself with colour = hue × 0.25 × key (in-scattered ambient/moon light) — the fog now follows the retina. |
| Night sky + stars | ink_post.wgsl "night sky" | Sky pixels (depth = far) at night: navy × 0.25 key, Reinhard; ink-dot stars × eye adaptation. |
| Volumetrics | render.rs:259 `fog_box`, :274, :312 | Bevy `VolumetricFog` (ray-marched, 16 steps) on the camera at night, `VolumetricLight` on the moon + up to 2 lamps/spots (MAPS' `LampVol#` lights first), one `FogVolume` sized from the union of `WorldSolids` (+10 m margin, height = tallest + 6 m; e.g. mission 4: 140×200 m). Shafts = shadow-mapped in-scattering (through door gaps / around walls). |
| Water | cel.wgsl "stylised water" | Two-sine wave field → 3 flat colour bands + ink ripple line; foam rim (0.12 m, wobbling) and broken crest foam on the TOP face only; sides deep colour darkening with depth. Detected via `WorldSolids` entity with `MaterialId::Water` (level 0 trough) or `InteractiveC{kind: Water}` sheets (MAPS levels; box from mesh AABB × scale). Wave scale 4/extent clamped 0.25..1 (longer waves on a harbour). |
| Suppression | ink_post.wgsl "suppression" | Tunnel vignette to ink + desaturation `max(0.65·suppression, Telemetry fx_desaturation)`. |
| Flash | ink_post.wgsl "flash" | 0.08–0.4: photo-negative afterimage with white ink; 0.3–0.8: white page with bold line art only; retina is pushed to light-adapted, so after the flash the night scene goes black (hatched) and recovers at τ_dark. |
| Thermal | cel.wgsl thermal branch + `heat_ramp` | APPROXIMATION, not physics: each cel material carries a heat id (actors: 0.72 + 0.26·√albedo-lum — skin hotter than boots; everything else 0.16 + 0.10·albedo + 0.16·sun-facing in daytime), × cooling with distance (0.55..1, 90 m). Output grey → post maps through an iron-bow ramp (black-violet → red → orange → yellow → white), sky cold, grain 5 %, faint outlines. Toggle flips one uniform on every cel material (rare event). |
| Night vision | ink_post.wgsl "night vision" | Green phosphor `√lum ×2.6`, 2 px grain at 24 fps, tube mask, scanlines. |
| Debug | render.rs `debug_keys` | F5 thermal, F6 night vision (mutually exclusive), F7 cycles post mode full → outline → halftone → hatching. Also toggled from `PlayerIntent.thermal_toggle/night_vision_toggle` (T/N, D-pad up). Env: `CO_RENDER_TEST_FLASH=1` (flash at harness t = 3 s), `CO_RENDER_MODE=0..4` (4 = post off), `CO_RENDER_THERMAL=1`, `CO_RENDER_NV=1`, `CO_RENDER_CEL=0`, `CO_RENDER_VOLUMETRIC=0`; perf only: `CO_RENDER_PREPASS=0`, `CO_RENDER_POST_REPEAT=N`, `CO_RENDER_VOL_STEPS`, `CO_RENDER_VOL_LIGHTS`. |

No hardware ray tracing on M1: everything above is raster + screen-space, except volumetrics (ray-marched in screen
space against shadow maps, Bevy built-in) and the retina's light-at-eye (CPU ray-cast against the AABB `WorldSolids`).

## Cel tone ladder (cel.wgsl `cel_tone`, mirrored + tested in render.rs:176)
`t = lum(lit) / lum(albedo) / key`, `key = exposure · (lum(ambient) + lum(sun)/π)`.
tone = 0.08 + 0.22·[t≥0.05] + 0.25·[t≥0.30] + 0.45·[t≥0.62] (deep 0.08 / shadow 0.30 / mid 0.55 / lit 1.0), edges AA'd
with `fwidth`; 4th "hot" band (keeps real intensity when t ≥ 1.35) at night only (lamp pools). Specular stamp: hard
step of `pow(N·H, 10..90)` > 0.55 on lit areas (×0.6 on actors), rim line `1−N·V > 0.74` on the lit side.

## Measured (OBSERVED, harness metrics; machine shared with up to 4 sibling games, load avg 9-27)
- Tests: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::render` → 8 passed.
- Ink pass GPU cost (no timestamp queries on this Metal adapter, so: `CO_RENDER_POST_REPEAT=11`, cost = Δp50/10, tour):
  3×3 Sobel version 3.0 / 4.4 ms → 4-tap version 1.6 / 0.9 / 1.9 / 2.6 ms (4 rounds, median ≈ 1.75 ms) at 3200×1800.
  Budget 2 ms: met on the median, not on every round. Floor: one Rgba16F read+write of 5.76 Mpx ≈ 92 MB.
- tour p50 RENDER off (`CO_RENDER_CEL=0 CO_RENDER_PREPASS=0`) vs on: 18.34 / 18.67 / 18.38 / 18.47 ms vs 18.55 / 17.16 /
  26.52 (outlier, load) / 18.34 ms — frame is CPU-bound, no measurable p50 delta (< 0.5 ms rule met within noise).
- Night volumetrics (render_night): 4 lamps × 40 steps p50 43.2 ms vs off 17.4 ms → capped to moon + 1 lamp × 16 steps.
- Retina (render_night, CameraOverride jumps): dark field L 0.05 → eye 0.829 (EV 6.05); into lamp pool L 0.77:
  eye 0.462 → 0.247 → 0.105 → 0.031 at +0.6/+1.2/+1.9/+3.0 s (fast); back to dark: 0.138 → 0.288 → 0.428 → 0.567 at
  +0.5/+1.1/+1.9/+3.0 s (slow). Unit test: t90 dark = 5.0-7.0 s, > 2× t90 light.
- Flash (render_flash, `CO_RENDER_TEST_FLASH=1 --night`): mean luma 0.202 before → 0.979 white page (ink 1.5 % of pixels)
  → 0.83-0.89 negative → 0.108 (eye 0.27, light-adapted: night goes black/hatched) → 0.162 at +4.5 s recovering.
- Thermal: shots 2-5 `fx.thermal = true`, actors read hot yellow on cold violet (vision, INFERRED).

## Screenshots
`artifacts/shots/w1-render/{day_v7,night_v3,night_v4,thermal_v1,flash_v2,nightvision_v1,closeups_mode{0,1,2,3},closeups_mode2_v2,canon_m4_v2,canon_m5_v2}/` (+ `small/`).
Canon night maps (`--scenario maps_overview_N --mission N`): m4 p50 18.6-18.7 ms, m5 18.4-22.5 ms with volumetrics on.
- Volumetric shafts are faint at density 0.035 (vision: m4 "lamp cones create local glow in the air", m5 "no visible cones"); MAPS disabled point-light shadow maps by default, so point lamps scatter without shafts.

## Known gaps / requests
- Screen-space hatching/halftone swim with the camera (not world-anchored).
- Bevy `ClearColor` (paper) is the day sky; RENDER paints the night sky in post.
- `DistanceFog` (CAMERA) is re-lit only at night by RENDER; day fog untouched.
- Thermal heat is a per-material id, not a simulation; DESTRUCTION fire/heat could feed it later (request: a `HeatC(f32)`
  component on burning entities; RENDER would read it in `swap_materials`).
- REQUEST PARENT: none blocking. Optional: `CameraFx.desaturation` (COMBAT R1) — RENDER already reads the Telemetry stand-in.
- Ink pass at ~1.75 ms median is close to the 2 ms budget; a half-res tone pass is the next lever if needed.
