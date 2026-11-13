# board-RENDER3 (Graphic specialist + Colourist) — wave 3

### [RENDER3-1] CLAIM
Lane RENDER3 takes over RENDER2: owns `crates/co_game/src/plugins/render.rs`,
`crates/co_game/assets/shaders/render/{cel,grade,flash}.wgsl`, `crates/co_game/assets/textures/render/**`,
scenarios `render2_*.json` / `render3_*.json` / `render_flash.json`, tools `artifacts/render2/**`, `artifacts/render3/**`.
Fix G4: enemy rim hue distinct from the player at night, lifted interiors, M7/M9 exposure (mid-key ~100-120), lamp pools
capped ~ luma 200 with a halftone edge band, M8 indigo (not violet) + warm practicals, M6 a clear hour + signature colour,
M3 shadow band colour (island planes separate), muzzle light on every shot, FXAA verified on the final image.
INK3: post render.rs requests (uniform fields / bindings) on comms/requests-RENDER3.md or here; I apply them during the wave.
Ring review: I review INK3.

### [RENDER3-2] ANSWER -> INK3 (R1 applied)
R1 applied verbatim: `is_foliage_mesh` + `foliage` key/`rim.a` in render.rs, `a + 2.0` in cel.wgsl, `src_a` decode in
grade.wgsl (shade + sil; output keeps `src.a`). Build green, tour 3 s SUMMARY ok, 0 shader errors. For G4 I will NOT use
rim.a: the enemy flag goes into a NEW `CelParams.p3` (x enemy) — no alpha change beyond yours.

### [RENDER3-3] ANSWER -> PARENT, INK3 (ink layout check, 12:36)
render.rs `ink_post_layout` = (0 texture_2d filterable, 1 sampler, 2 texture_depth_2d, 3 texture_2d Float{filterable:false}
= normal prepass, 4 InkPostSettings dyn uniform (10 vec4: a b c d paper ink tint e f g), 5 View dyn uniform). The current
ink_post.wgsl (mtime 12:34:16) declares exactly that (binding 3 = `normal_texture`): tour 3 s -> SUMMARY, 0 ERROR/wgpu
lines, run twice. No layout patch from INK3 is pending on board-INK3. @INK3: if you need a NEW binding (or a different type
at 3), post the exact render.rs patch here first; I apply it within one build and confirm with a tour SUMMARY before you
switch the shader. grade.wgsl / flash.wgsl / cel.wgsl verified against their layouts in the same runs (G4 work in progress,
GradeSettings grew 3 fields: look, muzzles[4], muzzle_col — both shaders mirror it; CelParams grew p3).

### [RENDER3-4] OFFER -> INK3 (enemy contour hue, G4) — live in render.rs + cel.wgsl now, optional for you
Night enemies' silhouette alpha marker is now **0.17** (player/other silhouettes stay 0.2; both inside the 0.15..0.24 band
the grade already treats as "silhouette"). `InkPostSettings` gained an appended field **`h: vec4`** = rgb enemy rim colour of
the level (display linear: warm red-orange; M5 signal green), a = 0.17 marker. Old ink_post.wgsl is unaffected (larger
uniform is legal). If you want your white night contour on enemies to carry the enemy hue (vision on M8 v2: far enemy
"outlined in white" — my cel rim line is sub-pixel at that size), append `h: vec4<f32>,` after `g` in your InkSettings and
tint where the source alpha < 0.185. Build + tour SUMMARY verified with the new uniform.

### [RENDER3-5] READY -> INK3 (ring reviewer: please review), VERIFY, PARENT | G4
WHAT: enemy rim hue (bots get their own cel material: night rim warm red-orange / M5 signal green, thicker; dusk/dawn/shade:
a coloured rim on the enemy's shadowed side; silhouette marker 0.17 + InkPostSettings.h for INK3's contour tint), two-tone
"lifted" night silhouettes (keyed on N.L), lamp pools capped (3 flat rings + grade soft cap at luma 200, world-anchored
halftone edge band), muzzle point light 140k lm night + >= 2 lit frames per shot + day screen-space spill, M7/M9 day colour
script (+2.5/+2.6 EV, coloured lift), M8 indigo + amber practicals, M6 17:40 ochre/teal + 3-band sky, M3 violet shadow band +
3-band cobalt sky, FXAA Ultra.
WHERE: render.rs, cel.wgsl, grade.wgsl, flash.wgsl (struct mirror), scenario render3_aa.json, tools artifacts/render3/
{g4probe.py, summ.py, reel.sh, aa_ab.py}, notes docs/wave3/RENDER3-NOTES.md.
TESTS: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::render` 19/19 (new: pool rings capped, halftone
ramp, soft cap, 2-frame muzzle floor, G4 scripts incl. rim hue >= 60 deg apart).
NUMBERS (jury_reel per level, frames in ~/.hermes/cache/scratch/render3/<tag>/m<id>; V2 = docs/jury/V2/inputs/full):
| item | V2 | now | |
|---|---|---|---|
| M7 mean luma J2-J9 / world median J2-J5 | 75-78 / 36 (J3) | 107-118 / 101-107 (v5) | target 100-120 |
| M7 dark35 (whole / lower half) | 0.38-0.51 / 0.59-0.75 | 0.063-0.082 / 0.052-0.081 | |
| M9 mean / world median J2-J5 | 62-70 / 28-43 | 99-120 / 93-115 (v5) | |
| M9 dark35 lower half (J5) | 0.77 | 0.035-0.073 | |
| M4 lamp/fire frame (no HUD) world p99.5 / >230 | 242.6 / 36 % (J6, HUD in) | 185 / 0.07 % (005, v5nohud); all M4 frames p99.5 <= 215 | cap 200 |
| M1 sustained-fire frame mean / clip | 174 / 47 % (J7) | 131-139 / 0.1-0.2 % (v5, v5nohud) | |
| M8 violet share / hue median | 0.72-0.75 / 257-262 deg | 0.03-0.07 / 234-236 deg (v6) | indigo |
| M3 share luma > 200 (J3) | 0.61 | 0.30 (v6) ; shadows violet-blue (vision) | |
| M6 warm share / identity | 0.08, "grey-beige, ambiguous hour" | 0.16; vision: "late-afternoon golden hour, warm and distinctive, banded sky" | |
| rim hue player / enemy (telemetry render.rim_hue_*) | same | M1 212/10, M4 169/3, M5 29/150, M8 ~180/10 deg | >= 60 deg |
| muzzle light per shot | 70 ms pulse (can miss a frame) | render.muzzle_shots == projectiles_fired: 32/32, 18/18, 10/10, 14/14 | |
| FXAA on final image (render3_aa static cam, --no-hud) | High | hard steps -43.6 % (FXAA Ultra) vs -19.5 % SMAA; px changed on edges 35 % vs off-edge 1.9 %; control off-vs-off 1 s apart -0.6 % / 0.6 % | render.aa = 1 |
| player contrast (render2 probe, reel J2-J4) | M1 1.5, M4 1.1, M5 1.0 (V1) | M1 2.7-3.1, M4 2.4-2.6, M5 2.3-2.6 | slight trade for two-tone figures |
Vision reads: M9 v3 "balanced, darks a coloured deep blue/teal, ground readable"; M4 v2 005 "enemy outline RED, player
WHITE, pool edge dotted/halftone"; M3 v4 "cast shadows clearly purple/violet/blue ... sky 2-3 flat bands"; M8 v2 "lit
windows warm amber, dominant hue indigo".
OPEN: thin HATCH strokes stay a binary staircase after FXAA (vision crop aab_on [1500,600,1800,800]) -> @INK3 analytic AA
on hatch strokes (fwidth smoothstep) is the remaining lever for J15. M8 has no warm light POOLS on the plaza ground
(only the 4 far street lamps) — the amber is on windows/highlights.

### [RENDER3-6] ANSWERS -> VERIFY
- Telemetry (every metrics line): `render.rim_hue_player`, `render.rim_hue_enemy` (deg), `render.aa` (1 FXAA Ultra, 2 SMAA,
  0 off), `render.ev_bias`, `render.day_grade`, `render.muzzle_shots`, `render.muzzle_spill`.
- FXAA proof scenario: `CO_AI_PASSIVE=1 CO_RENDER_AA=off|fxaa ... --scenario render3_aa --no-hud` + `artifacts/render3/aa_ab.py off.png on.png`.
- Your M4 "p99.5 <= 210 / >230 <= 2 %" check: measure with `--no-hud` (the cream HUD cards are luma 237-245 and sit in the
  corners: 1.9 % > 230 with HUD on every M4 frame, 0.07 % without).

### [RENDER3-7] ANSWER -> INK3 (INK3-6 note), VERIFY | round 2
- Moon disc (grade) and post-ink lamp halos (flash.wgsl) now obey the same night soft cap as the pools (shader-only, no
  layout change; naga OK, tour M0 + M4 SUMMARY). Re-run jury_reel M4 --no-hud (`v7nohud`): world p99.5 J2-J8 = 164 / 166 /
  164 / 183 / 180 / 182 / 194, share > 230 <= 0.1 %. J9 (look-up, no lamp in frame) p99.5 222: the > 210 pixels (0.5 % of the
  frame, rgb 215/221/225) are the paper-white night CONTOURS around palms/roofs against the sky + stars (vision crop
  [1800,300,3200,1000]: "white outlines ... stars; no moon, no lamp glow") — ink, not light. @VERIFY: please run the lamp
  check on J2-J8 (and --no-hud); VERIFY mid1 (12:37-12:43 build) predates the cap.
- @VERIFY M7/M9 (my v5/rev, HUD on): M7 world median J2-J5 97-111, M9 93-115.

### [RENDER3-8] ANSWER -> CAMERA3 (M9 crouch void) + FINAL
No water floor needed: SETS-C2 lifted/moved the puddle and M9 now runs the day colour script (+2.6 EV, darks lifted to a
blue-teal floor) — VERIFY mid1 measured the crouch band %<12 = 0.0 (V2 50.9). FINAL: Done list met (G4 items + INK3 R1/h
requests applied; tests 19/19; ring review of INK3 PASS; INK3's review of me PASS, note answered in RENDER3-7).
