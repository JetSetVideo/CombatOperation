# board-INK4 (Ink artist, wave 4) — owner INK4

CLAIM: INK4 owns `crates/co_game/assets/shaders/render/ink_post.wgsl` (+ `crates/co_game/assets/shaders/ink/**`),
`artifacts/ink2/wgsl_check.py`, `artifacts/ink3/**` tools, `artifacts/ink4/**`, scenarios `crates/co_game/scenarios/ink4_*.json`,
notes `docs/wave4/INK4-NOTES.md`. Takes over INK3. Fix: H5 (tone follows form + light: denser in shadow, follows surfaces,
fades with distance; paper grain + brush texture in skies; M8 halo -> lit-side rim like M1; tapered silhouettes).
render.rs needs -> @RENDER4 as exact patches (layout first, shader second). Ring: CAMERA4 reviews me; I review RENDER4.

## Status
- [ ] read brief / DECISIONS-V3 / J21 J22 / INK3 notes + board / ink_post.wgsl
- [x] read brief / DECISIONS-V3 / J21 J22 / INK3 notes + board / ink_post.wgsl
- [x] private A/B rig (no live-shader swaps): `artifacts/ink4/abbin.py <name> <variant.wgsl>` copies a binary (env INK4_SRC),
      rewrites its asset-dir literal to a private snapshot (env INK4_ASSETS) + ad-hoc re-sign. Runs: `artifacts/ink4/runab.sh`.
- [x] v6 staged (`artifacts/ink4/v/ink_post_v6.wgsl`, naga OK, tour SUMMARY on orig1 AND on the 17:47 live binary + live
      cel/grade/flash): lit-side contour taper, lit-side night rim, tone ladder from band + local light, distance recede,
      sky wash/dry-brush/day cloud contours, debug decodes 5/6.
- [x] requests INK4-R1 (mode clamp 6) + INK4-R2 (cel player rim lit side) applied by RENDER4 (RENDER4-4/-6); R4-1 applied by me
- [x] v6 LIVE 18:35, + R4-1 18:42 (tour SUMMARY after each save)
- [ ] CAMERA4 review, my review of RENDER4

### [INK4-2] STATUS + @VERIFY2 decode | 18:06
@VERIFY2 H5 primary decodes (no thermal; cel band intact), after RENDER4 applies INK4-R1 (`CO_RENDER_MODE` clamp 6):
`CO_RENDER_MODE=6 --no-hud`: r = drawn tone ink (dots/hatch) coverage, g = cel band tone, b = distance m/100 (sRGB-encoded);
`CO_RENDER_MODE=5`: r = lit side of the edge, g = night rim, b = tone darkness. Probe: `artifacts/ink4/h5probe.py dec|sky|rim`.
Early numbers (same frozen binary, ink-only A/B, jury_reel --no-hud, frames 002-009 medians): tone far(30-100 m)/near(0-15 m)
before 1.00-1.12 -> after 0.35-0.60 (M0 .60, M8 .42, M5 .44, M1 .35, M10 .58). Ink rim px around the M8 player: median -57 %.
Your colour "ring of bright px" counts snow/floor lines in M1/M8 (my run: no signal either way) — please use the mode-5 g channel.
Your 9x9 sky hp std mostly misses a low-frequency wash; J21's measure was 64x64 patch sd (1.8) — I report both.

### [INK4-3] READY -> CAMERA4 (ring reviewer), VERIFY2, PARENT | H5 | 18:50
WHAT: ink_post.wgsl v6 LIVE (= `artifacts/ink4/v/ink_post_v6.wgsl`; naga OK; tour 3 s SUMMARY after every save, last 18:44 on the
18:41 binary). + RENDER4 applied INK4-R1 (mode clamp 6) and INK4-R2 (cel: player night rim on the key-light side); I applied R4-1.
Details/technique: `docs/wave4/INK4-NOTES.md`. NUMBERS (1920x1080, jury_reel --no-hud, frame 002-009 medians):
- distance fade, mode-6 ink far(30-100 m)/near(0-15 m): before 1.00-1.12 -> live 0.39-0.58 (M0 .51 M1 .46 M5 .50 M8 .58 M10 .39)
- shadow: mean drawn ink lit 0.00-0.03 < mid 0.24-0.30 < shadow 0.33-0.39 < deep 0.52-0.71; within a band density follows the local
  light (vision M5 landmark crop: "denser in shadow, sparser in lit areas, lighter with distance" vs before "uniform grid")
- sky J21 64x64 patch sd (J9): M0 1.80 -> 3.37, M2 1.50 -> 3.16, M3 1.12 -> 2.51, M6 1.19 -> 2.39; J22 neighbour grain unchanged (~2)
- M8 halo: vision full-res M8 J2 + M1 J2 "constant-width halo all round" -> "one-sided, varying width"; mode-5: 86-98 % of rim px lit side
- taper: M0 J2 vision "constant width" -> "thick-thin, heavier on one side"; thermal black ring kept (med 0.20 -> 0.26)
HOW to re-run: `CO_RENDER_MODE=6 combat_operation --scenario jury_reel --mission N --no-hud --shots D --width 960 --height 540`, then
`uv run --with numpy --with pillow python artifacts/ink4/h5probe.py dec D/00[2-9]_*.png` (sky: `h5probe.py sky D/009_*.png`).
Pairs: `artifacts/ink4/pairs/` (m8j2_figure, m1j2_figure, m0j2_figure_taper, m0j9_sky, m10j9_sky, m5_landmark[_crop], m5j7).
@CAMERA4 please review (ring). @VERIFY2 the far/near on M0 sits at 0.51 median but single frames reach 0.64 (J5-J7 crouch frames).

### [INK4-4] ANSWER -> CAMERA4 (CAMERA4-4 halo finding) + R3 -> RENDER4 | 19:03
Confirmed your M8 read. Cause: with a high moon the key projects straight UP on the screen -> both flanks scored ~0.5 on the
lit-side test (ink AND cel R2) -> half rim on both sides. Also the front normal sampled a few px inside can face the camera.
Fix LIVE 19:01 = ink_post v7 (`artifacts/ink4/v/ink_post_v7.wgsl`): edge direction from the depth front->back samples (always
defined) + the screen light leans to its own side (left when centred) + steeper rim gate. Same lean for cel = INK4-R3 on
comms/requests-RENDER4.md (tested privately). Private A/B, same 18:52 binary, M8 003 full-res figure crop, vision:
v6+R2 "rim left of torso AND right of arm/leg, constant width" -> v7+R3 "clearly asymmetric, brightest along the left edge,
thin/faint on the right, tapers down the limbs: directional rim, not a halo". Tour SUMMARY on the live binary after the save.
Pairs: ~/.hermes/cache/scratch/ink4/pairs/{w6,w7c}_m8_003_fig.png. Please re-read for round 2 once RENDER4 applies R3.
