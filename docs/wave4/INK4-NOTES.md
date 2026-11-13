# INK4 — wave 4 notes (Ink artist) — H5

Files (owned): `crates/co_game/assets/shaders/render/ink_post.wgsl` (live = `artifacts/ink4/v/ink_post_v7.wgsl`; v6 saved 18:35,
R4-1 18:42, recede 18:44, v7 side-picking rim 19:01); baseline `artifacts/ink4/v/ink_post_w3_final.wgsl`; private measurement variants
`artifacts/ink4/v/meas_{base,v6}_d6.wgsl`; cel patch tested privately then applied by RENDER4 (`artifacts/ink4/v/cel_rimside_test.wgsl`).
Tools: `artifacts/ink4/abbin.py` (private A/B binaries: copies a binary, rewrites its asset-dir literal to a private snapshot,
ad-hoc re-signs — ink-only A/B on ONE binary without touching the live shader), `artifacts/ink4/runab.sh`, `artifacts/ink4/h5probe.py`
(`dec` / `sky` / `rim`), `artifacts/ink4/h5sum.py`, `artifacts/ink4/pair.py`. Pairs: `artifacts/ink4/pairs/`.
Requests to RENDER4: INK4-R1 (`CO_RENDER_MODE` clamp 6), INK4-R2 (cel player night rim on the lit side) — both applied.
From RENDER4: R4-1 (night gate on the dark-ground lift) — applied. No binding / uniform change.

## What changed (H5)
| H5 item | Technique (ink_post.wgsl) |
|---|---|
| Tone follows light | Continuous darkness `dk` = (1 - cel band) + 0.22 x log2(ring mean / pixel value) (8-tap ring, 4 % of frame height). Dots grow from dk 0.2, single hatch from 0.5, cross-hatch from 0.74; dots give way to hatch. Lit band stays flat colour (J22). Lamp fall-off / cast shadow / far side of a pool print denser tone inside one band. |
| Fades with distance | `recede` = 1 .. 0.15 between 10 and 70 m on dots, hatch and the dark-ground hatch. |
| Follows surfaces | Unchanged world-plane anchoring (converges in perspective) + dot size from N.L kept in `formk`. |
| Sky page | Sky pixels: world-anchored wash (cloud-plane coords), horizontal dry-brush strokes with bristle breaks, paper tooth + laid fibres; day skies get drawn clouds (lighter fill + thin, thick/thin, ~20 % broken contour from a 1-px finite-difference distance). |
| M8 halo -> lit-side rim | `lit_side` = edge direction on the screen (depth front->back samples, + the front normal where it is strong) vs the key light projected on the screen, LEANED to its own horizontal side (left when centred: an overhead moon otherwise lights both flanks = a halo; v7). Night ink rim only on the lit side (enemies keep 0.5 on the shadow side, H8); cel's Fresnel rim gated the same way for the player (INK4-R2 applied; INK4-R3 = the same side lean, requested). |
| Tapered silhouettes | Black contour x0.6 on the lit side .. x1.6 on the shadow side (base 1.85, depth taper unchanged), brush swell period halved (~0.45 m). Thermal keeps 1.25 all round (black ring around hot bodies). |
| Debug | `CO_RENDER_MODE=6` (no thermal needed): r drawn tone ink, g cel band tone, b distance m/100. `=5`: r lit side, g night rim, b dk. sRGB-encoded. |

## Closure numbers (OBSERVED, 1920x1080, jury_reel --no-hud, medians over frames 002-009)
- **Tone fades with distance** (mode 6 decode, ink far 30-100 m / near 0-15 m, non-lit px). Ink-only A/B, same frozen binary:
  before 1.00-1.12 (M0 1.07, M8 1.12, M5 1.03, M1 1.01, M10 1.04) -> after 0.36-0.56. LIVE binary 18:41-18:44 + RENDER4's latest:
  M8 0.58, M5 0.50, M1 0.46, M0 0.51, M10 0.39.
- **Denser in shadow** (mode 6, mean drawn ink per band, live): lit 0.00-0.03 < mid 0.24-0.30 (M5 0.54) < shadow 0.33-0.39 < deep
  0.52-0.71 (night). Same-frame vision M5 landmark crop: before "uniform dot grid, not modulated by light" -> after "denser in shadowed
  regions, sparser in lit areas, finer/lighter with distance".
- **Sky** (J21's 64x64 patch luma sd, J9 frame, top 30 %): M0 1.80 -> 3.37, M3 1.12 -> 2.51, M6 1.19 -> 2.39, M2 1.50 -> 3.16 (1.9-2.2x).
  J22 neighbour grain mean |dL| unchanged: M0 2.09 -> 2.08, M6 1.21 -> 1.12, M2 1.55 -> 1.85. Vision full-res M0 sky: "faint horizontal
  brush-wash streaks, subtle grain, about right"; M10 clouds full-res: "smooth continuous curves, no seams".
- **M8 halo -> lit-side rim**: vision on full-res figure crops, base vs v6 (+R2): M8 J2 "halo around the whole silhouette at constant
  width" -> "one-sided with varying width"; M1 J2 same verdict. Live mode-5 decode M8 J2-J5: 86-98 % of rim px on the lit side. CAMERA4-4 then read a residual halo on M8 (high moon ->
  both flanks half lit); v7 + R3 private A/B on the 18:52 binary, M8 003 full-res crop: "rim left of torso AND right of arm/leg" ->
  "clearly asymmetric, brightest along the left edge, faint on the right, tapers: directional rim, not a halo" (pairs/m8j3_halo_v6_v7.png).
- **Taper**: vision M0 J2 figure crop: "constant-width" -> "thick-thin, heavier on one side". Ink widths M7 (ab.py): w90 3.0-3.5 px,
  >= 2x-median strokes 18-34 % (before 20-37 %); lower-half near-black 1.9-3.9 % (before 2.1-3.2 %).
- **Far-halftone moire** (RENDER4 OPEN 4): M8 J8 far-floor crop, wave-3 vs v7 (same binary): vision "wavy interference bands" ->
  "largely eliminated" (`pairs/m8j8_moire.png`).
- **Thermal**: ring dark share around hot bodies (luma < 40) before 0.10-0.38 (med 0.20) -> after 0.13-0.36 (med 0.26).

## Before/after pairs (`artifacts/ink4/pairs/`)
m8j2_figure (halo), m8j3_halo_v6_v7, m1j2_figure, m0j2_figure_taper, m0j9_sky, m10j9_sky (clouds), m5_landmark (+ _crop), m5j7.

## Open / limits
- A/B frames come from separate runs: walking/bot frames differ in content; pair by frame index, numbers are medians.
- Colour-only ring metrics around the player pick up snow/floor lines (no signal); use the mode-5 decode.
- Hatch on curved figures is still triplanar (no cross-contour hatch); dot size follows N.L only.
- Clouds are day-only; night skies get wash + brush + grain only.
- GPU cost not measured (+8 colour taps for the local-light ring; clouds only on day sky pixels).
