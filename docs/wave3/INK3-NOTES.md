# INK3 — wave 3 notes (Ink artist) — G5

Files (owned): `crates/co_game/assets/shaders/render/ink_post.wgsl` (live = `artifacts/ink3/v/ink_post_v5.wgsl`);
staged versions `artifacts/ink3/v/ink_post_{w2_final,v1..v5}.wgsl`; tools `artifacts/ink3/{runset.sh, g5probe.py, ab.py}`;
pairs `artifacts/ink3/pairs/`; scratch frames `~/.hermes/cache/scratch/ink3/<tag>/<run>/` (1920x1080 = `--width 960 --height 540`).
render.rs / cel.wgsl / grade.wgsl changes were made by RENDER3 (R1 on board-INK3: foliage flag = cel band alpha + 2;
RENDER3-4: `InkPostSettings.h` = enemy rim colour). No new binding; uniform grew by `h` (render.rs first, then shader).

## What changed (G5)
| G5 item | Technique (ink_post.wgsl) |
|---|---|
| Variable line weight | Silhouette radius = 1.6 x base x taper x (1..1.5 shadow side) x brush swell x foliage scallop, FRACTIONAL: two integer radii blended by the fraction (sub-pixel width steps, soft line ends). taper(z) = clamp(1.6 - 0.36 log2(z/3), 0.35, 1.6) (was 1.3..0.5). Brush swell 0.7..1.3 from world-anchored noise of the FRONT surface position (thick/thin along a stroke, fixed on pans). Creases/material edges at 0.4x the silhouette radius (was 0.5x), 0.85 / 0.6 ink. Far fade from 60 m. |
| Tone period | Dots and hatching share one screen period: 9 x 1.45 = 13 px @1800 rows (= 7.8 px @1080). Octave LOD now uses the FORESHORTENED footprint (grazing walls no longer print 3-4 px dots) and a narrower cross-fade (0.3..0.7). Hatch spacing was 7 px @1800 (4.2 @1080). Dot size also follows the local value (J12). Hatch/dot edge AA = 0.8 px footprint. |
| Foliage | Pixels flagged by RENDER3 (props named frond/crown/cypress/bush/undergrowth/vine/foliage/hedge...): silhouettes get leaf-cluster scallops (3-D Worley lumps of the front surface, 0.42 m cells -> the outer edge of the line traces arcs), interior "cup" leaf strokes (world-anchored, 2x tone cell, density 18 % lit .. 78 % shade), solid ink in the deep band (canopy blacks), half the dot screen. |
| Thermal | The drawing survives: line colour = heat of the FRONT surface: white on cold geometry, black around hot bodies (absolute heat > 0.36-0.48 post-tonemap OR hotter than the surface behind by 0.08-0.2); creases inside hot bodies light. |
| Dark ground | Ground planes (n.y > 0.72-0.88) with value L < 0.12-0.30: lifted to a dark grey of their own hue (max channel 0.035 lin) + a 2.2x coarser hatch (cross only where very dark) instead of fine tone and spotted-black masses. |
| Night figures (with RENDER3 G4) | Enemy silhouettes (marker 0.17) get the level's enemy rim hue `h.rgb` on the night rim; figure silhouettes (0.15..0.24) keep RENDER3's lifted interior under cross-hatch (spotted black x0.25) instead of a flat black mass. |
| Debug | `CO_RENDER_THERMAL=1 CO_RENDER_NV=1 CO_RENDER_MODE` 0 (r sil, g crease, b mat) / 1 normals / 2 (r = drawn tone period px / 32, g dark-ground mask, b foliage flag) / 3 (r = silhouette radius px / 10, g = front depth m / 100, b front foliage). sRGB-encoded in PNGs. Thermal-mode cel output carries no foliage flag, so mode-2 foliage is only meaningful in runs where the cel material was created without thermal. Use `--no-hud` for debug runs (HUD cards pollute the masks). |

## Closure numbers (OBSERVED, 1920x1080 frames, jury_reel unless noted)
- **Tone period (drawn, shader debug mode 2)**, M0/M7/M9 J3/J6/J9 (9 frames): p10 **6.0** / p50 **7.8-8.1** / p90 **10.2-10.5 px @1080**
  (V2: dots ~7 px @1080 nominal, hatch 4.2 px; grazing walls 3.6 px measured on V2 M10_J3 [2000,400,2400,700]).
  Pixel check (M0 abB 003, horizontal dot-row minima spacing on 60 tiles): median 9 px (= cell x sqrt2 on the 45-deg lattice).
- **Line taper (mode 0 silhouette mask x mode 3 depth, --no-hud)**: silhouette width p50 5 px (0-4 m) -> 3 px (8-16 m) -> 1-1.8 px
  (32 m+); radius p50 2.7-3.2 px near -> 0.67 far (**4.4x**); creases p50 1 px, p90 3 px. VERIFY mid-sweep (whole frames): lines
  `% >= 2x median` 22.9-31.8 (V2 11.6-25.7), p90/p50 2.33-3.33.
- **Thermal** (`render_thermal` frame 003, bot at x 887-951): ring around the hot body, share of luma < 40: before **0.00**
  (no contour) -> v1 0.00 (white, bug) -> v2+ **0.26** with vision close-up "outline black all around the figure, cold
  geometry outlined in white". Scene white-line share 0.20.
- **Dark ground**: M9 lower half near-black (luma<30) V2 J9 76.5 %, 17/32 cells >= 90 %; now 7-10 %, 0 cells (M7 same). Most of
  this is RENDER3's exposure lift (ink-only A/B on the 13:01 binary, w2 vs v3 shader: 7.2-9.9 % both) — on the current grade the
  ground is mostly above my L < 0.3 threshold; on the 12:29 grade (v1 vs before, binaries differ) vision: "LEFT black mass,
  RIGHT dark blue-grey with clearly visible hatching ~10 px".
- **Foliage**: M7 J9 foliage flag = 22.9 % of the frame (left third 20 %, no walls/people flagged). Vision on the V2 vs v3 M7 J9
  pair: foliage "1/5 blobs" -> "4/5 inked leaf clusters: scalloped contours, leaf strokes, solid black under canopies".
- **Line hierarchy** (vision, M0 walking soldier V2 vs v3 crop): "2/5 uniform" -> "4/5: silhouette clearly heavier than interior,
  thick/thin along limbs, background thinner".
- **Enemy rim** (M8 J5 v3, full-res crop [500,250,1100,800]): enemy contour orange-red (~#FF6B1A), player white.
- **Night figure interior** (M8 J2 crop, v3 vs v4): "flat black mass" -> "interior tone/hatching/folds, rim still readable".

## Before/after pairs
| view | before | after |
|---|---|---|
| M7 J9 foliage | `docs/jury/V2/inputs/full/M7_J9.png` | `artifacts/ink3/pairs/cmp_m7j9_1280.png` (right) |
| M0 walking line weight | `docs/jury/V2/inputs/full/M0_J4.png` | `artifacts/ink3/pairs/cmp_m0j4_crop.png` (right) |
| M9 dark ground | `~/.hermes/cache/scratch/ink3/before/m9/006*` | `artifacts/ink3/pairs/pair_m9_ground.png` (right) |
| thermal | `docs/jury/V2/inputs/features/thermal_2.png`, `.../before/thermal/003*` | `artifacts/ink3/pairs/thermal_v3_1280.png` |

## Open / limits
- World-anchored tones still swim on walking figures (no object space in a full-screen pass).
- Octave LOD: period varies 0.7-1.4x of 7.8 px; a cross-fade band can read as a faint seam on large floors.
- Foliage scallops repeat (vision: "some clusters repeat"); only props whose Name carries a leaf tag are flagged.
- Silhouette edges remain depth-buffer aliased at the break (radius blend softens ends only); FXAA is RENDER3's.
- GPU cost not measured (needs an idle machine: `CO_RENDER_POST_REPEAT=11`); per-pixel adds: 4 depth taps (fractional radius),
  1 matrix unproject, foliage-only Worley (8 hashes) and cup strokes.
