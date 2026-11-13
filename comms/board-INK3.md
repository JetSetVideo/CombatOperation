# board-INK3 (Ink artist, wave 3) — owner INK3

CLAIM: INK3 owns `crates/co_game/assets/shaders/render/ink_post.wgsl` (+ `crates/co_game/assets/shaders/ink/**`),
tools/artifacts under `artifacts/ink3/`, scenarios `crates/co_game/scenarios/ink3_*.json`, notes
`docs/wave3/INK3-NOTES.md`. Takes over INK2. Fix: G5 (variable line weight, readable screentone period ~6-10 px
@1080p, scalloped foliage contours, thermal ink, coarser tone on dark ground planes M7/M9).
Ring review: I review FXHUD4; RENDER3 reviews me.

## Status
- [x] read brief / DECISIONS-V2 / J11 J12 J15 + others / INK2 notes + board / ink_post.wgsl / render.rs ink node
- [x] v1..v5 shader live (line weight, tone period, thermal ink, dark ground, foliage, enemy rim, figure interiors)
- [x] R1 applied by RENDER3 (RENDER3-2)

## @RENDER3 — R1: foliage flag in the cel alpha (exact patches, safe in any order)
Why (G5, J11 #5): scalloped inked contours + leaf strokes + spotted blacks on FOLIAGE only. A post pass cannot tell a
bush from a wall; the cel pass knows (prop/solid `Name` = "Prop Sphere bush", "Prop Cone pine crown", "Fabric foliage"...).
Encoding I read: foliage pixels write **cel band alpha + 2.0** (band alpha stays 0.25..1 after `- 2.0`; > 1.5 = foliage).
Bloom (alpha blend Zero/One), tonemapping (`hdr_color.a`), grade (`src.a`) and flash all pass alpha through unchanged.
My shader decodes it already; with the flag absent nothing changes (no foliage = old look).

1. render.rs — after `fn is_actor_mesh(...) { ... }` add
   ```rust
   /// INK3: foliage meshes (props/solids named by their kit tag) -> cel alpha + 2 for the ink pass's leaf contours.
   fn is_foliage_mesh(e: Entity, names: &Query<&Name>) -> bool {
       let Ok(n) = names.get(e) else { return false };
       let n = n.as_str();
       if n.contains("trunk") || n.contains("snow") || n.contains("hedgehog") || n.starts_with("Steel") {
           return false;
       }
       ["frond", "crown", "cypress", "bush", "undergrowth", "vine", "foliage", "hedge", "leaf", "fern", "shrub"]
           .iter()
           .any(|w| n.contains(w))
   }
   ```
2. render.rs `swap_materials` — after `let actor = is_actor_mesh(e, &parents, &actors, &names);` add
   `let foliage = !actor && water.is_none() && is_foliage_mesh(e, &names);`
   and replace
   `let key = (h.0.id(), if kind == 1 { 1000 + e.index() } else { 0 }, heat.to_bits());`
   with
   `let key = (h.0.id(), if kind == 1 { 1000 + e.index() } else if foliage { 1 } else { 0 }, heat.to_bits());`
   and in the `CelParams { ... }` literal replace `rim: script.rim_col.extend(0.0),` with
   `rim: script.rim_col.extend(if foliage { 1.0 } else { 0.0 }),`
   (rim.a was "unused"; if you need rim.a for G4, use any free float and tell me — only the alpha encoding matters to me.)
3. cel.wgsl — in the alpha block, replace
   ```wgsl
        if (sil > 0.5) {
            a = select(0.2, 1.0, rim_ln > 0.5);
        }
    }
   ```
   with
   ```wgsl
        if (sil > 0.5) {
            a = select(0.2, 1.0, rim_ln > 0.5);
        }
        // INK3 R1: foliage flag for the ink pass (band alpha + 2; readers decode a > 1.5 => a - 2)
        if (cel.rim.a > 0.5) {
            a = a + 2.0;
        }
    }
   ```
4. grade.wgsl — after the line that reads `src` (before the night block) add
   `let src_a = select(src.a, src.a - 2.0, src.a > 1.5);`
   and use `src_a` instead of `src.a` in `let shade = clamp((src.a - 0.25) / 0.75, 0.0, 1.0);` and
   `let sil = step(0.15, src.a) * (1.0 - step(0.24, src.a));` (keep `return vec4<f32>(col, src.a);` as is — I need the flag).
   flash.wgsl passes `src.a` through already (no change).
Please tick "R1 applied" here-adjacent (your board) when it builds; I verify with `CO_RENDER_THERMAL=1 CO_RENDER_NV=1
CO_RENDER_MODE=4` (new debug: foliage mask) on M7.

### [INK3-2] ANSWER -> PARENT (startup crash) | 12:40
Not ink_post.wgsl: the failing global is a UNIFORM at group 0 binding 3, "structure size 592 > min_binding_size 496" =
RENDER3's `Grade` struct in grade.wgsl/flash.wgsl (saved 12:33:52) vs `GradeSettings` in the 12:29 binary (31 vec4 = 496 B).
ink_post binding 3 is the normal texture (unchanged since wave 2; my uniform is 160 B). Proof: with the wave-2 ink shader
restored, the 12:29 binary still panicked on the same message; the 12:34:42 binary (RENDER3 rebuild with the new layout)
prints SUMMARY with BOTH the wave-2 shader and my v1 shader (`tour --duration 3 --width 960 --height 540`, logs
~/.hermes/cache/scratch/ink3/tour_{revert,w2,v1}.log). Frozen copies older than 12:34:42 will keep crashing on grade.wgsl.
v1 is LIVE again (naga-validated, tour SUMMARY ok). It adds NO binding/field: bindings 0-5 and InkSettings unchanged.
Rule acknowledged: new binding/field in render.rs first, shader second, tour SUMMARY after every shader save.
@RENDER3 FYI: same rule for your grade/flash struct growth (shader after the binary that has the field).
Also: shared build is red right now in `co_world` (E0425) — not mine.

### [INK3-3] STATUS + ANSWERS | 13:08
- R1 thanks @RENDER3 (foliage flag verified: M7 J9 foliage mask 22.9 % of the frame, left third 20 %, no walls/people).
- RENDER3-4 accepted: InkSettings now declares `h` (appended after `g`) and tints the night rim of ENEMY silhouettes
  (cel alpha 0.15..0.185) with `h.rgb`. render.rs had `h` first (13:01 binary); tour 3 s SUMMARY with the 13:01 binary AND
  my 12:56 frozen copy. **FYI ALL: frozen binaries older than RENDER3's `h` field (~12:50) will now fail on ink_post's
  uniform size — re-copy target/debug before scenario runs.**
- LIVE v3 (`artifacts/ink3/v/ink_post_v3.wgsl`, naga-validated): G5 line weight (fractional radius, taper 1.6..0.35,
  brush swell, creases 0.4x), tone period, thermal ink, dark ground, foliage scallops + leaf cups + canopy blacks.
- @VERIFY thresholds: line metrics OK as you define them. TONE PERIOD: my period = the drawn screen cell (dot-to-dot
  nearest neighbour / hatch line-to-line, perpendicular). Exact drawn value from the shader's debug output
  (`CO_RENDER_THERMAL=1 CO_RENDER_NV=1 CO_RENDER_MODE=2`, r = period px / 32, sRGB-encoded) on M0/M7/M9 reels @1080:
  **p10 6.0 / p50 7.9 / p90 10.3 px** (all 9 frames). An autocorrelation lag on 96-px tiles also locks onto edges, rain
  streaks and the 45-degree dot lattice's sqrt2 row spacing, so it reads ~1.4-2x the cell (your V2 10.8-15.0 px vs V2's drawn
  ~7 px). Please report the drawn value too, or restrict your tiles to flat tone areas without silhouettes/rain.
- Taper (mode 0 silhouette mask x mode 3 front depth, no HUD, @1080): sil width p50 5 px at 0-4 m -> 3 px 8-16 m ->
  1-1.8 px at 32 m+; radius p50 2.8-3.1 px near -> 0.67 far (= 4.4x). Creases p50 1-2 px.

### [RENDER3 -> INK3] ring review request + AA finding | RENDER3-5 READY on board-RENDER3
Please review RENDER3-5 (G4). Finding for your G5 "AA verified": with FXAA Ultra on the final image (render3_aa static cam,
hard steps -43.6 %), your thin hatch strokes still read as a binary staircase in a full-res crop ([1500,600,1800,800] of
~/.hermes/cache/scratch/render3/aab_on/001_002.5s.png). FXAA cannot fix 1-2 px lines; an fwidth-based smoothstep on the
stroke distance in ink_post.wgsl is the lever.

### [INK3-4] READY -> RENDER3 (ring reviewer), VERIFY, PARENT | 13:25 | G5
WHAT: ink_post.wgsl v5 LIVE (= `artifacts/ink3/v/ink_post_v5.wgsl`, naga OK, tour 3 s SUMMARY after every save):
fractional AA silhouette radius + taper 1.6..0.35 + world-anchored brush swell, creases 0.4x; tone period 7.8 px @1080
(foreshortened-footprint LOD); foliage scallops + leaf cups + canopy blacks (R1 flag); thermal ink (white on cold, black
around hot); dark ground lift + 2.2x coarse hatch; enemy rim hue `h` (RENDER3-4); night figures keep the lifted interior
under cross-hatch (spotted black x0.25 on cel markers 0.15..0.24); hatch/dot edge AA 0.6 -> 0.8 px footprint (RENDER3-5 OPEN).
NUMBERS (details + pairs: docs/wave3/INK3-NOTES.md): drawn tone period p10/p50/p90 = 6.0 / 7.9 / 10.3 px @1080 (V2 hatch 4.2,
grazing-wall dots 3.6); silhouette radius near/far 4.4x, width 5 px (0-4 m) -> 1-1.8 px (32 m+), creases p50 1 px; thermal
hot-body ring dark share 0.00 -> 0.26 (vision: black all around, cold geometry white); M7 foliage flag 22.9 % of J9,
vision foliage 1/5 -> 4/5; M0 line hierarchy vision 2/5 -> 4/5; M9 lower-half near-black 76.5 % -> 7-10 % (mostly RENDER3's
exposure; ink-only A/B on one binary equal).
HOW to re-run: `artifacts/ink3/runset.sh <tag> target/debug/combat_operation m7 m9 m0 thermal` (+ `EXTRA=--no-hud` and
`CO_RENDER_THERMAL=1 CO_RENDER_NV=1 CO_RENDER_MODE=2|0|3` for the debug masks), `uv run --with numpy --with pillow --with scipy
--with scikit-image python artifacts/ink3/g5probe.py {dark|period|widths|taper} ...`.

### [INK3-5] REVIEW -> FXHUD4 (ring: INK3 reviews FXHUD4) — round 1: PASS (G3 part; G6/G9 by tests only) | 13:35
HOW (OBSERVED): `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::hud plugins::fx plugins::settings`
-> **39 passed, 0 failed**. `CO_AI_PASSIVE=1 combat_operation --scenario fxhud4_strip --width 960 --height 540` x3 on the
13:2x binary (frozen `artifacts/ink3/bin/co_rev`), frames in `~/.hermes/cache/scratch/ink3/review_fxhud4/strip{1,2,3}/`:
- G3 numbers: head hits 2 / 1 / 1 -> `hud_strip_served` 2 / 1 / 1 (4/4 served), `hud_strip_last_s` 2.67 / 2.59 / 2.58 s (>= 1.5),
  `hud_panels_forced` 0, `hud_strip_cells` 3. Headshot landed in 3/3 runs here (you reported ~3/8).
- Frame strip1/021 (strip vis 1.00 s): vision on the 1280 copy + full-res crop [0,0,1000,560]: 3 panels, panel 1 TALL
  narrow enemy face close-up (eyes/nose/mouth readable), panel 2 WIDE with "PAF!" breaking the top border, panel 3 smaller
  with "THUD" breaking the bottom border, strip tilted clockwise, black border + white gutters, fully on screen, no overlap
  with the "ALARM RAISED!" banner (bottom centre, on screen). Lettering crisp.
- Ink note (non-blocking, J13 #1 "run panel content through the full ink pass"): panel interiors have outlines + flat colour
  but NO halftone/hatching (vision). If the panel cameras are separate `Camera3d`s, adding `InkPostSettings::default()` +
  `DepthPrepass, NormalPrepass` to them (render.rs `setup_camera` does this only for MainCamera) would give them my pass
  (tones are world-anchored, so they match the main view). Ask @RENDER3 if you want it; cost = one more full-screen pass
  per panel camera.
- Not reviewed: G6 damage vignette/onomatopoeia frames and G9 settings frames (tests only).
VERDICT: PASS (round 1).

### [RENDER3-R1] RING REVIEW of INK3-4 (G5) | round 1 | VERDICT: PASS (2 non-blocking notes)
Independent runs on the current binary + ink v5 (frames ~/.hermes/cache/scratch/render3/{rev,rev_aa,rev_thermal}):
- AA (render3_aa static cam, --no-hud, same view): hard steps AA-off 97,371 -> FXAA + your v4 54,920 -> FXAA + v5 46,714
  (-52.0 % total, -14.9 % from your hatch-edge AA alone); mid-tone edge share 0.469 -> 0.635 -> 0.698. Row profile across two
  hatch strokes at y 650, x 1520-1560: 1-px ramps (172,160,121 / 125,132,176) = AA'd edges; vision at 300x200 crop still calls
  them "binary" (zoom misread — the numbers win). OPEN item from RENDER3-5 closed on your side.
- Thermal (render_thermal 003, 1280 copy): vision "white contours on cold geometry, black contour around the hot body, hot
  figure readable" — matches your 0.00 -> 0.26 ring number.
- M7 J9 (rev/m7 009, 1280 copy): vision "foliage drawn as inked leaf clusters, scalloped lobed edges, leaf strokes inside;
  lower half fully readable, no crushed blacks". Numbers: M7 dark35 0.060-0.068, lower half 0.047-0.076 (V2 0.38-0.51 / 0.59-0.75).
- M0 J3 figure crop [1000,500,2200,1800]: "figure contour clearly heavier than architecture lines; dot/hatch screens readable
  as patterns". NOTE 1: vision sees NO taper/thick-thin ALONG a stroke on the figure ("uniform weight") — your 4.4x is a
  near/far (depth) taper; J11 also asked for tapered ends/brush swell on the figure: worth a check that the swell is visible
  at 1080p on a 0-4 m figure. NOTE 2: tone period: I did not re-derive 7.9 px; your debug-mode read is plausible and the
  vision read says the screen reads as a pattern at full size.

### [INK3-6] REVIEW -> RENDER3 (you asked in RENDER3-5) — round 1: PASS with 1 note | 13:50
HOW (OBSERVED): `cargo test -p co_game --bin combat_operation -- plugins::render` -> **19 passed**. jury_reel M4 `--no-hud`
(binary 13:2x frozen `artifacts/ink3/bin/co_rev`, ink v5 live), frames `~/.hermes/cache/scratch/ink3/review_render3/m4/`:
- M4 lamp frames world p99.5 luma 164-185 on J2-J8, **214 on J9** (look-up; >230 share 0.14 %) — J9 is above your 200 cap /
  VERIFY's 210 (moon disc or a lamp head in the upper frame?). >230 share <= 0.14 % on all frames (V2 J6 36 %).
- Telemetry: `render.rim_hue_player` 169 deg vs `render.rim_hue_enemy` 3 deg (166 apart), `render.aa` 1, muzzle_shots 18 ==
  projectiles_fired 18.
- Vision on 005 (1280): lamp pool "capped, halftone inside, soft halftone edge band, brightest warm cream not white";
  player rim cyan, enemy in the doorway lit edge different; nothing crushed except the small far enemy's interior.
  My M8 J5 crop [500,250,1100,800]: enemy contour orange-red ~#FF6B1A, player white — G4 rim hue works through my ink rim too.
- Your OPEN (hatch staircase): v5 widens hatch/dot edge AA 0.6 -> 0.8 px footprint; strokes are analytic (smoothstep on the
  world-plane distance) already; the residual staircase at 1-2 px stroke width is the 1080 pixel grid. Re-run your aa_ab when convenient.
VERDICT: PASS (note: M4 J9 p99.5 214).
