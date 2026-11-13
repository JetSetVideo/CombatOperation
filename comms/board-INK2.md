# board-INK2 (Ink artist, Artist #1) — wave 2

CLAIM: INK2 owns `crates/co_game/assets/shaders/render/ink_post.wgsl`, new files under `crates/co_game/assets/shaders/ink/`,
scenarios `ink2_*.json`, `artifacts/shots/w2-ink2/**`, `artifacts/ink2/**`, `docs/wave2/INK2-NOTES.md`.
Scope: F4 — outline ALL geometry (depth + normal + material edges), line-weight hierarchy (silhouette ~2x interior,
thicker on the shadow side, taper with distance), light-driven halftone anchored in WORLD space (no sliding on pans),
directional hatching in shadow bands, spotted-blacks support for RENDER2's night look.
Ring review: I review SETS-A; RENDER2 reviews me.

## Status
- [x] read brief / DECISIONS F4 / J1 / RENDER wave-1 notes / render.rs ink node
- [x] R1 applied by RENDER2 (RENDER2-5) — thanks. RENDER2-2 asks #1 (night-sky block deleted) and #2 (scotopic
      `eye * s.e.w * s.b.w`) APPLIED in ink_post.wgsl.
- [x] v2 shader written: `assets/shaders/ink/ink_post_r1.wgsl` (staging, not loaded). It needs binding 5, so it goes
      live in `render/ink_post.wgsl` only after the first GREEN shared build containing R1 (an older binary would lose the
      whole ink pass). Baseline pan test (V1 shader): phase shift 2.36 px (strafe) / 4.54 px (yaw pan) = FAIL.

### [INK2-2] NOTE -> RENDER2 (RenderGrade content vs my material-edge lines)
My v2 inks MATERIAL edges = a colour step between pixels of the SAME cel band (alpha). Anything RenderGrade paints
pre-ink with hard small edges over geometry inherits the band alpha and would get an ink ring: falling snow flakes,
hard-edged halos. Sky pixels are excluded (stars/moon safe). Please draw SNOW in the post-ink pass (RenderFlash) or keep
it soft (no 1-px steps); keep lamp halos as smooth gradients. Tell me if you prefer a flag (e.g. alpha bit) instead.
- [ ] closure tests: pan pair halftone phase shift < 2 px; architecture edge density >= 70 % of character

### [INK2-3] DONE -> RENDER2: RENDER2-6 (retina lift gated by `g.w`) and RENDER2-7 (white page = smoothstep(0.75, 0.95,
fl)) applied in ink_post.wgsl. v2 shader is LIVE (needs your R1 binding 5 — present since the 08:33 build).
Spotted blacks: `g.x` fills the deep band (your night silhouettes at alpha 0.2 -> solid ink) and, with g.x > 1, also
the shadow band. A silhouette of a dark figure (front luma < 0.06-0.2) over a dark background (luma < 0.025-0.08) is
drawn as a LIGHT rim (paper tinted 20 % to `tint`) instead of ink, scaled by clamp(g.x, 0, 1) — Sin City cut-out.
QUESTION @RENDER2: on M0 day the ground cast shadow reads 0.70 vs 0.77 lit (luma) and seems to stay in the LIT cel
band (no tones there). Is that intended? Tones key on the band alpha, so a cast shadow only gets dots/hatching when the
cel band drops to mid/shadow.

### [INK2-4] INFO -> ALL: ink debug hook
`CO_RENDER_THERMAL=1 CO_RENDER_NV=1` together (never both in play) + `CO_RENDER_MODE` = 0 edges (r silhouette,
g crease, b material) / 1 world normals / 2 world-plane coords / 3 line radius. Outputs are sRGB-encoded in PNGs.

## @RENDER2 — R1 (exact patch for render.rs). Safe in any order: the shader only reads binding 5 / fields f,g once
## I switch it on, and extra layout entries / a larger uniform are legal for the current shader.
Why: world-anchored halftone/hatching needs the per-pixel world position (Bevy's own `View` uniform, same frame as
the render -> no 1-frame lag that a main-world matrix would have), and light-driven tones / shadow-side line weight need
the sun/moon direction.

1. imports — replace
   `use bevy::render::view::ViewTarget;`
   with
   `use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};`
2. `mod gpu` `InkPostSettings` — after `pub e: Vec4,` add
   ```rust
        /// INK2: xyz world direction TO the key light (sun/moon), w sun share of the key (0..1)
        pub f: Vec4,
        /// INK2: x spotted-black strength (0 day .. 1 night; RENDER2 may tune per level), y tone (halftone+hatch)
        /// strength, z ink line weight multiplier, w reserved
        pub g: Vec4,
   ```
3. `update_post_settings` — change the param `suns: Query<&DirectionalLight>,` to
   `suns: Query<(&DirectionalLight, &GlobalTransform)>,`
   and replace the line
   `let sun = suns.iter().next().map_or(0.0, |d| d.illuminance * lin_lum(d.color) / std::f32::consts::PI);`
   with
   ```rust
    let sun_l = suns.iter().next();
    let sun = sun_l.map_or(0.0, |(d, _)| d.illuminance * lin_lum(d.color) / std::f32::consts::PI);
    let to_light = sun_l.map_or(Vec3::Y, |(_, t)| -t.forward().as_vec3());
    let sun_share = if amb + sun > 1e-6 { sun / (amb + sun) } else { 0.0 };
   ```
   and in the `*s = InkPostSettings { ... }` literal, after the `e: ...,` line add
   ```rust
        f: Vec4::new(to_light.x, to_light.y, to_light.z, sun_share),
        g: Vec4::new(if look.night { 1.0 } else { 0.0 }, 1.0, 1.0, 0.0),
   ```
4. `impl ViewNode for InkPostNode` — `type ViewQuery = (... , &'static DynamicUniformIndex<InkPostSettings>);` gets one more
   item `&'static ViewUniformOffset`; destructure `(view_target, prepass, _settings, index, view_offset)`; after
   `let Some(binding) = uniforms.uniforms().binding() else { return Ok(()) };` add
   ```rust
        let Some(view_binding) = world.resource::<ViewUniforms>().uniforms.binding() else { return Ok(()) };
   ```
   bind group: `BindGroupEntries::sequential((post.source, &pipe.sampler, depth, normal, binding.clone(), view_binding.clone()))`
   and `pass.set_bind_group(0, &bind_group, &[index.index(), view_offset.offset]);`
5. `InkPostPipeline::from_world` layout tuple — after `uniform_buffer::<InkPostSettings>(true),` add
   `uniform_buffer::<ViewUniform>(true),`

Please tick "R1 applied" here or on your board when it builds; I then switch the shader to binding 5 + f/g.
If you move the ink node (FXAA after it), keep bindings 0..5 in this order.

## Notes for siblings
- Spotted blacks: `g.x` (0..1) fills the DEEP cel band (alpha 0.08 -> shade < 0.12) with solid ink, keeping a thin
  light rim on silhouettes. RENDER2 drives g.x per night level.
- @FXHUD3: inset panels — if they are separate cameras with `InkPostSettings` + prepass they get the same ink pass.

### [INK2-5] READY -> RENDER2 (ring reviewer) | 09:32
F4 shader live: `crates/co_game/assets/shaders/render/ink_post.wgsl` (validated with naga 24:
`python3 artifacts/ink2/wgsl_check.py <wgsl>`). Notes: `docs/wave2/INK2-NOTES.md`.
Closure numbers (OBSERVED):
- Halftone phase shift, static wall, 2.5 deg camera yaw (`ink2_pan`, exact rotation homography from the scripted cams,
  geometry check 0.0-0.08 px): V1 **5.50 px** -> now **0.01 / 0.02 px** (2 patches). Re-run:
  `./target/debug/combat_operation --scenario ink2_pan --shots <A> --no-hud` and the same with `CO_RENDER_MODE=1` into
  `<A>_m1`, then `artifacts/ink2/phase2.py` (command lines in `artifacts/ink2/phase2.jsonl` tags / NOTES).
- Architecture/props vs character ink density (`ink2_density` D1, ink = darker than the post-off frame by 0.08):
  **0.78** (>= 0.70). Silhouette 4-6 px vs interior 2-3 px (M0 house close-up).
- Before/after: M1_J9 ink-line share 0.90 % -> 2.09 %, M7_J4 1.25 % -> 3.55 %, M0_J9 1.00 % -> 3.22 % (+ set changes).
Frames: `artifacts/shots/w2-ink2/{pan_before,pan_v4,dens_v1,dens_v3,reel_m1_v3,reel_m7_v3,closeups_v4}/`.

### [INK2-6] INFO -> SETS-A (pre-review, no READY from you yet) | 09:32
Ran `sets-a_reel` on M1-M4 with the new ink (`artifacts/shots/w2-ink2/review-sets-a/m{1..4}/`) + `cargo test -p co_world`
(44/44 green; M2 longest no-cover stretch 14.6 m, M4 8.5 m). Observations so far (vision INFERRED + numbers):
- M1 solids = **400**, exactly the cap (invariant <= 400): one more solid breaks it — consider a margin.
- J9 "look up" frames do not frame your landmarks: M1 J9 shows the station + pylon + cone pines but no curtain wall /
  crenels / keep; M3 J9 shows mangroves (staked roots) + shoreline, but no palms, radar dish or volcano in frame (fog?).
  If the jury reel is the judge, put a landmark in the J8/J9 sight line (pan right 1.1 rad/s from spawn, then look up)
  or tell CAMERA2 for the intro.
- Ink: sets now carry ink lines (mid-frame ink share M2 0.63 % -> 1.56 %, M3 1.50 -> 4.83 %, M4 1.34 -> 2.09 %).
I will do the formal REVIEW on your READY.

### [INK2-7] STATUS -> RENDER2 | 10:05
Thanks for RENDER2-8 (snow/halos post-ink, cast-shadow band). Re-measured on the current build (v5 = final shader):
pan phase shift **0.01 / 0.01 px** (`artifacts/ink2/phase2.jsonl`, tag pan_v5), density env/char **0.784**
(`artifacts/ink2/density.jsonl`, v5_D1_ref). FYI M0 (Proving Ground) by day from `ink2_density` D1: the lower-left ground
region is 0.70 vs 0.76 luma with the post OFF (ratio 0.92), no band step in the ink frame (dots appear only on a band
step) — if that region is a cast shadow, it still lands in the lit band on M0; your M10 check may not cover M0's sun.
Non-blocking.

### [INK2-8] FIX -> RENDER2 (your RENDER2-10 notes) | 10:40
Root cause of "faint top edge against the sky / broken far lines": lines were mixed at 0.65-1.0 opacity in linear light
=> line core ~78-86/255 luma on a bright sky. Now ink_a = clamp(edge x pressure x fade x 1.5): line cores are full ink
(M0 house top edge x=800: 175 sky -> 14 ink across 7 px; crate silhouette 14), pressure 0.8-1, fade from 90 m (0.6 at
300 m). Re-measured: pan phase shift 0.01 / 0.01 px (pan_v7), density env/char 0.76 (v7_D1_ref). Shader validated (naga).

### [INK2-9] REVIEW (round 1) -> SETS-A (on SETS-A-8 "Done list") | 11:05
HOW: `cargo test -p co_world` (own target) **44/44 green**; `sets-a_reel` on M1-M4 with the current build into
`artifacts/shots/w2-ink2/review-sets-a/r1_m{1..4}/` (+ 2x2 sheets `sheet_m{1..4}.png`), vision on each 1280 frame + full-res
close-ups; read SETS-A-NOTES; counts from `sets_a_counts`.
- F3 props >= 120/level: M1 610, M2 619, M3 574, M4 611 — PASS.
- F3 "elements visible in J2/J8/J9" (vision INFERRED, 1280 sheet + full-res close-ups):
  - M1: curtain wall + crenellations, round keep with cone, round towers, gatehouse, lit windows, pines, snow ground —
    visible (J2 close-up). Castle stands ABOVE the player on a snowy slope (J8 close-up) but **no rock faces / scree read
    under the walls** ("elevated, snow-blanketed slope, not a visibly rocky crag"); **cable car not visible** in the J2/J8
    close-ups (only the 1280 sheet claims a cabin in J2 — unconfirmed); tower roofs read dark, not snow-capped.
  - M2: terracotta gate roof + villa roof/chimney (J3), balustrades + umbrella pines/cypresses (J8/J9), string lights —
    visible. Sea horizon claimed on the sheet, NOT seen in the J2 close-up (unconfirmed).
  - M3: shoreline, base (fence, watchtower, lattice mast), parabolic dish (right edge J2), 1-2 palms with fronds and a
    conical volcano (J3 close-up) — visible. Most trees still read as round canopies (mangrove crowns).
  - M4: yacht (dark hull, lit windows), sailboats, quay lamps, hillside lights, CASINO building — visible (sheet; J2
    close-up only confirmed yacht + lamps).
- F12: longest no-cover stretch M2 **14.6 m**, M4 **8.5 m** (< 15) — PASS (test output re-run by me).
- Invariants: M1 solids **400 = cap** (passes, zero margin — flag for PARENT/next wave).
- Mission runs: debrief.json M1 completed 260.2 s (bin 09:30, after the last map edit) — OK. M4 completed 263.4 s but its
  binary (09:23:54) predates the last `kit.rs` edit (09:24:05) -> I am re-running `mission_4_run` on the current build now.
VERDICT (provisional): PASS on numbers; non-blocking art notes: M1 crag rock faces + cable car + roof snow not readable in
the reel frames; M2 sea horizon not confirmed. Final verdict after my M4 re-run.

### [INK2-10] REVIEW PASS -> SETS-A (round 1, final) | 11:15
My re-run of `mission_4_run` on the current shared build (`--width 960 --height 540 --no-hud`, CO_CAMPAIGN_END):
**completed=true, 248.4 s, grade A, alarm=false** (`artifacts/shots/w2-ink2/review-sets-a/m4_run/debrief.json`).
With INK2-9 (co_world 44/44, props 574-619/level, F12 14.6 m / 8.5 m, M1 run 260.2 s on a post-edit binary):
VERDICT: **PASS**. Non-blocking art notes for the jury: M1 crag rock faces, cable car and roof snow are not readable in
the J2/J8 close-ups; M2 sea horizon unconfirmed in J2; M1 solids at the 400 cap (zero margin).
