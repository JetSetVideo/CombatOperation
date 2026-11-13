# INK2 — wave 2 notes (Ink artist, Artist #1) — F4

Files (owned): `crates/co_game/assets/shaders/render/ink_post.wgsl` (rewritten, live),
(no extra files under shaders/ink/: the first v2 staging copy was removed once it went live),
scenarios `ink2_pan.json`, `ink2_density.json`, tools `artifacts/ink2/{phase2.py, pan_test.sh, pairs.py, density.py,
frame_stats.py, wgsl_check.py}` (+ naga 24 CLI in `artifacts/ink2/tools/bin/naga`), shots `artifacts/shots/w2-ink2/`.
render.rs changes were made by RENDER2 on my request R1 (board-INK2): binding 5 = Bevy `View` uniform (same frame as the
render, no 1-frame lag), `InkPostSettings.f` = (world dir to the key light, sun share), `.g` = (spotted blacks, tone
strength, line weight, retina-lift gate).

## What the pass does now (ink_post.wgsl)
| Feature | Technique |
|---|---|
| Silhouettes | 2nd difference of RAW reverse-Z depth (affine in screen space on any plane => exactly 0 on floors/walls at any grazing angle; only depth breaks fire), relative to the centre depth, smoothstep(0.015, 0.05). |
| Creases | normal-prepass difference at the interior radius, smoothstep(0.35, 0.6) (90 deg box edge = full ink). |
| Material / object edges | colour step between taps that sit in the SAME cel band (alpha) => albedo change, not a light change; sky excluded; weight 0.7. |
| Line weight hierarchy | a wide depth probe (4 x base) finds the FRONT surface; silhouette radius = 1.7 x base x taper(front depth) x (1 + 0.6 (1 - front cel band)) => thicker on the shadow side; interior radius = round(0.5 x silhouette + 0.15) >= 1. taper = clamp(1.3 - 0.22 log2(z/3), 0.5, 1.3). Measured close-up (M0 brick house): silhouette 4-6 px vs interior 2-3 px @1800 rows. |
| Night rim | silhouette of a dark figure (front luma < 0.06-0.2) on a dark ground (< 0.025-0.08) is drawn as a light rim (paper, 20 % tint) instead of ink, x clamp(g.x). |
| World-anchored tones | world position from `view.world_from_clip`; coordinates = world position projected on the three axis planes, blended by |n|^6 (a box face uses exactly one plane; curved figures cross-fade instead of a chevron seam — v3->v4 close-up: vision 'left has seams at back/shoulders/hips, right fewer'); octave LOD by distance (cell = 0.01 m x 2^k, two octaves blended) so the screen cell stays ~6-13 px; AA and a mean-tone fallback from the pixel footprint (distance / focal / cos). Nothing slides on pans or strafes. Moving actors: the pattern is world-fixed, so it swims across a WALKING figure (known limit; object space would need per-object transforms). |
| Halftone | MID band only; coverage 0.14-0.48 grows toward the terminator from N.L (sun share), +0.12 on planes turning away from the eye; 0 in the lit band. Shadow band adds a light 0.22 screen under the hatching. Cell 1.3 x c.z. |
| Hatching | SHADOW band: one direction (ground: along the projected light = like the cast shadow; walls: 60 deg); DEEP band (and very dark night values): + a crossing direction at 70 deg. Strokes are broken (5-11 spacings long, gaps), tapered at both ends, width jittered per stroke, world-anchored. |
| Spotted blacks | g.x 0..1 fills the deep band with solid ink, 1..2 also the shadow band (RENDER2 drives g.x per night level; RENDER2's night silhouettes write alpha 0.2 => deep => solid ink + light rim). |
| Line value | ink_a = clamp(edge x pressure(0.8-1) x fade x 1.5): line cores are FULL ink (8-bit luma 14 on M0) — before, an 0.8 linear mix left a grey ~78-86 line on bright grounds, which reviewers read as 'faint top edge against the sky'. Fade starts at 90 m (0.6 at 300 m). |
| Paper | fibres shortened/weakened (long horizontal fibres read as streaks/"hatching" on sky and ground to jurors). |
| RENDER2 asks | night-sky block removed (RenderGrade paints sky first); scotopic x e.w; retina contrast lift x g.w; flash white page smoothstep(0.75, 0.95). |
| Debug | `CO_RENDER_THERMAL=1 CO_RENDER_NV=1` + `CO_RENDER_MODE` 0 edges (r sil, g crease, b mat) / 1 normals / 2 plane coords / 3 radius. |

## Closure tests (F4) — OBSERVED
- **Halftone phase shift on a static surface between two pan frames** (`ink2_pan`, M0 brick wall, camera yaw 2.5 deg about
  its own centre; `phase2.py` warps frame B onto A with the EXACT rotation homography K R_B^T R_A K^-1 computed from the
  scripted cameras — geometry check on low-passed frames 0.01-0.08 px — then phase-correlates the high-passed dot patch):
  V1 shader **5.50 px** (screen-fixed dots: anchored peak 0.012 vs screen-fixed peak 0.678) -> v3/v4/v5 0.01-0.02 px,
  v7 (final) **0.01 / 0.01 px** on two patches (anchored peak 0.25 / 0.38 vs screen-fixed 0.08 / 0.04). Closure < 2 px: PASS. (`artifacts/ink2/phase2.jsonl`)
- **Architecture edge density vs character** (`ink2_density` D1: player + crates + cover walls, ink = darker than the
  post-off frame by > 0.08, boxes projected from world AABBs): v3 0.78, v7 (final) env/char = **0.76** (crates 1.05-1.25, walls 0.54-0.89;
  V1 0.84 — V1 already inked M0 architecture by day; the hierarchy makes the character denser on purpose). PASS >= 0.70.
- Line hierarchy (full-res close-up, M0 house): silhouette 4-6 px, interior 2-3 px (vision INFERRED + radius debug:
  13-16 m front depth -> rs 2.3-3, ri 1-2).
- Before/after frames (vision INFERRED + frame_stats.py numbers, set changes by SETS lanes and RENDER2 grade included):
  M1_J9 night castle: V1 "not outlined, 2/5" -> v3 "walls/buildings inked, light rim on the black player, 4/5";
  luma<30 1.85 % -> 6.67 %, ink-line share (mid frame) 0.90 % -> 2.09 %.
  M7 jungle J4: V1 "no hatching/halftone, 2/5" -> v3 "foliage + wall outlined, one drawing language, 4/5";
  ink-line share 1.25 % -> 3.55 %. M0_J9: ink-line share 1.00 % -> 3.22 %.

## Cost
Texture fetches per pixel: V1 13 -> v2 23 (1 sample + depth 10 + normals 5 + colour 6 + bleed 1), + ALU: dots 2 octaves x
(1, rarely 2-3 planes), hatch 2 octaves x 1-2 directions x planes — all skipped by branch where the band has no tone. No GPU timestamp queries on this adapter; per-pass GPU cost must be measured at the gate on an idle machine
(`CO_RENDER_POST_REPEAT=11`, cost = delta p50 / 10, as in wave 1: V1 ~1.75 ms at 3200x1800). Frame times during the wave
are not evidence.

## Known gaps / open
- World-fixed tones swim on walking characters (no object space in a full-screen pass).
- Tones follow the CEL band: a daylight cast shadow that stays in the lit band gets no tone (QUESTION to RENDER2 on board).
- Material edges ink anything RenderGrade paints pre-ink with hard 1-px steps inside one band (snow flakes): asked
  RENDER2 to keep those soft or draw them post-ink.

## Before/after pairs (final shader = v7)
| Level/view | V1 (before) | wave 2 (after) | numbers (frame_stats.py: luma<30 %, ink-line % mid frame) |
|---|---|---|---|
| M0 J9 pan | `docs/jury/V1/inputs/full/M0_J9.png` | `artifacts/shots/w2-ink2/reel_m0_final/009_016.2s.png` | 2.16 / 1.00 -> 5.30 / 3.09 |
| M1 J9 night castle | `.../full/M1_J9.png` | `artifacts/shots/w2-ink2/reel_m1_final/009_016.2s.png` | 1.85 / 0.90 -> 8.04 / 2.84 |
| M7 J4 jungle | `.../full/M7_J4.png` | `artifacts/shots/w2-ink2/reel_m7_final/004_006.6s.png` | 7.51 / 1.25 -> 20.11 / 4.49 |
| pan test wall | `artifacts/shots/w2-ink2/pan_before/` | `artifacts/shots/w2-ink2/pan_v7/` | phase shift 5.50 -> 0.01 px |
| density D1/D2 | `artifacts/shots/w2-ink2/dens_v1{,_m1}/` | `artifacts/shots/w2-ink2/dens_v7{,_m1}/` | env/char 0.84 -> 0.76 (hierarchy thickens the figure) |
| character close-up | `artifacts/shots/w1-render/closeups_mode0/001` | `artifacts/shots/w2-ink2/closeups_v4/001` | vision: seams v3 -> fewer v4 |
(after-frames include the SETS/RENDER2/CHAR2 changes of the same wave; ink-only A/B is the pan/density pairs.)
