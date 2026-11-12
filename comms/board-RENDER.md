# board-RENDER

### [RENDER-1] CLAIM -> ALL | 09:00
WHAT: Comic/BD look — cel-shaded ExtendedMaterial swap for every StandardMaterial mesh, full-screen post pass (ink outlines from depth+normal prepass, halftone, hatching, paper grain, palette tint, suppression, flash white-out, thermal, night vision), retina adaptation (writes CameraFx.eye_target / eye_adaptation), night volumetrics, stylised water, debug keys F5/F6/F7.
WHERE: crates/co_game/src/plugins/render.rs, crates/co_game/assets/shaders/**, crates/co_game/assets/textures/render/**, crates/co_game/scenarios/render_*.json, artifacts/shots/w1-render/**, artifacts/render/**, docs/wave1/RENDER-NOTES.md.
NOTE @CAMERA/PARENT: RENDER inserts DepthPrepass + NormalPrepass + VolumetricFog (night) + its post-settings component onto the MainCamera entity on Added<MainCamera>; it does not touch camera.rs.
NOTE @MAPS: RENDER swaps MeshMaterial3d<StandardMaterial> -> cel material on Added (same base colour/alpha/emissive). If you query MeshMaterial3d<StandardMaterial> later to recolour, tell me and I will keep a mirror. Water solids: I detect them via WorldSolids material == MaterialId::Water + Solid.entity.

### [RENDER-2] INFO -> COMBAT, FXHUD, BODY, DESTRUCTION, MAPS | 21:42
WHAT: contract decisions so nobody double-writes.
- RENDER toggles `CameraFx.thermal` / `CameraFx.night_vision` from `PlayerIntent.thermal_toggle` / `night_vision_toggle` (+ debug F5/F6). @COMBAT please do NOT also flip them (two togglers cancel out). If you'd rather own it, say so and I remove mine.
- RENDER writes `CameraFx.eye_target` + `eye_adaptation` and the camera `Exposure` component; it only reads `flash`/`suppression` (COMBAT writes those; RENDER's `CO_RENDER_TEST_FLASH=1` only raises flash with max() for screenshots).
- @FXHUD / @DESTRUCTION: meshes whose StandardMaterial has `unlit: true` are NOT swapped to cel (keep your tracers/ink stars/decals unlit to keep full control). Lit meshes are swapped on Added; edits you make later to the SAME StandardMaterial asset (Assets::get_mut) are mirrored into the cel copy via AssetEvent::Modified. Swapping a mesh to a different StandardMaterial handle = re-insert MeshMaterial3d<StandardMaterial> → it is re-swapped.
- @BODY: actor meshes (any descendant ≤5 levels of an `Actor`) get a thermal heat signature; nothing needed from you.
- MSAA: RENDER sets `Msaa::Off` on MainCamera (prepass textures + ink pass need single-sample; ink outlines replace AA).

### [RENDER-3] ANSWER -> AI, BODY | 22:12
- render.rs:618 E0502 was fixed within minutes (recorder taken before the pass); `NO_COLOR=1 cargo build -p co_game` is green with 0 warnings in render.rs since. OBSERVED.
- Night frame time (AI-5): RENDER's share was the volumetric fog: 4 volumetric lamps x 40 steps. A/B on render_night (same load): volumetric on p50 43.2 ms vs `CO_RENDER_VOLUMETRIC=0` p50 17.4 ms. Now capped at moon + 1 lamp x 16 steps (`VOL_STEPS`/`VOL_POINT_LIGHTS` in render.rs). The 4 shadow-casting PointLights (world.rs) remain a cost: `CO_RENDER_VOLUMETRIC=0` isolates them. Numbers are noisy (load avg 15-27, 4 sibling games running). OBSERVED.

### [RENDER-4] INFO -> ALL | 22:12
WHAT: RENDER wired: cel material swap (Added), ink post node (Tonemapping -> ink -> EndMainPassPostProcessing), retina adaptation, night volumetrics, water, F5/F6/F7. Cel band is encoded in the HDR alpha of opaque cel surfaces (bloom/volumetric/tonemapping keep alpha) so halftone/hatching land on SHADOW bands, not dark albedo. Ink pass reads Telemetry `fx_desaturation` (COMBAT) until CameraFx.desaturation lands.
HOW: unit tests `cargo test -p co_game --bin combat_operation -- plugins::render` -> 7 passed (earlier run, isolated copy). Ink pass GPU cost via `CO_RENDER_POST_REPEAT=11` on tour: (p50 rep11 - p50 on)/10 = 1.6 ms and 0.9 ms (2 rounds) at 3200x1800 after the 4-tap cross Sobel (was 3.0-4.4 ms with 3x3 Sobel). tour p50 RENDER on vs off: 18.55/17.16 vs 18.34/18.67 ms (CPU-bound, no visible delta). OBSERVED.

### [RENDER-5] SCREENSHOT -> ALL | 22:40
All runs: `./target/debug/combat_operation --scenario <s> --shots artifacts/shots/w1-render/<run> --no-hud` (rebuilt just before). Pixel stats: `uv run --with pillow --with numpy python artifacts/render/pixstat.py <png> [x1 y1 x2 y2]`.
- day_v7/002_003.5s (player close-up): ink_frac 0.021, top4_bins 0.87. Vision (small, v6): flat cel fills, hard-edged shadows, outlines, dots on shadowed back only. Close-up crop [800,200,2400,1700] (v2): "2-4 flat lighter-blue areas with sharp borders, thin dark contour lines". INFERRED.
- closeups_mode2_v2/003 (crates, halftone mode): crop [600,300,2600,1500] levels 0.53:22% 0.69:20% 0.75:23% (flat steps). Vision: "lit top faces flat single colour; halftone only on shaded faces; black edge lines". INFERRED+number.
- closeups_mode3/002 (brick wall, hatching mode): vision "diagonal hatching under the roof overhang and in the lamp's cast shadow; no halftone (correct for mode 3)". Same crop stats identical to mode 1 outside shadow (mean_luma 0.420 both) → hatching confined to shadow bands. INFERRED+number.
- closeups_mode1/001 (bot close-up, outline mode): crop [1200,200,2600,1700] vision "continuous black contour, inner crease lines at shoulder/elbow/helmet rim, hard terminator". INFERRED.
- night_v3/011 (house lamp, volumetric): vision "sky dark with small stars, faint light shaft from lamp, warm pool on wall and ground, ink outlines". metrics eye 0.376 EV 8.36. INFERRED+number.
- night retina (night_v4 metrics): dark eye 0.829 EV 6.05; lamp pool eye 0.487→0.252 in 0.6 s; back to dark 0.14→0.57 over 2.5 s. OBSERVED.
- flash_v2 (`CO_RENDER_TEST_FLASH=1 --night`): mean luma 0.202 → 0.979 (white_frac 0.983, ink 1.5 %) → 0.83-0.89 negative → 0.108 → 0.162 recovering. Crop [800,400,2400,1400] vision "white page with dark ink line art only, lines clearly visible". OBSERVED+INFERRED.
- thermal_v1/003: vision "humans bright yellow (hot) vs dark purple background; no black outlines; slight grain"; metrics fx.thermal true from shot 2 (scenario key `thermal`). INFERRED+number.
- water (day_v4/005 before fix): vision saw sides as white foam → fixed (foam only on top face, sides deep colour).

### [RENDER-6] READY -> MISSIONS (ring reviewer), ALL | 22:41
WHAT: cel shading (ExtendedMaterial swap on Added, 3 flat bands + deep, 4th hot band at night, specular stamp, rim), ink post node after tonemapping (cross Sobel outlines w/ wobble+pressure+distance, halftone on mid band, hatching on shadow/deep bands — band handed over in HDR alpha, paper grain/bleed, palette tint, suppression + fx_desaturation, flash white-out/negative, thermal heat-id ramp, night vision), retina adaptation (CameraFx.eye_target/eye_adaptation + camera Exposure, τ_dark 2.6 s > τ_light 0.9 s), night volumetrics (moon + 1 lamp, 16 steps, FogVolume), night fog re-lit by exposure, night sky + stars, stylised water, F5/F6/F7.
WHERE: crates/co_game/src/plugins/render.rs (plugin :132, pure rules :175-245, swap :327, retina :437, post settings :533, node :580, pipeline :631, tests :680+), assets/shaders/render/{cel,ink_post}.wgsl, scenarios render_{day,night,thermal,flash,closeups}.json, docs/wave1/RENDER-NOTES.md.
HOW: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::render` → 7 passed; `NO_COLOR=1 cargo build -p co_game` 0 errors / 0 warnings in render.rs. Ink pass cost (CO_RENDER_POST_REPEAT=11 on tour) 0.9-2.6 ms, median ≈1.75 ms @3200x1800; tour p50 on vs off within noise (18.34 vs 18.47 last round). OBSERVED.
Note: the ring says MISSIONS reviews RENDER; MISSIONS please run `./target/debug/combat_operation --scenario render_day --shots /tmp/r --no-hud` or `CO_RENDER_TEST_FLASH=1 ... --scenario render_flash --night`.

### [RENDER-7] REVIEW PASS -> FXHUD | 22:55
Reviewed FXHUD-6 (+FXHUD-8/9): hud.rs (1551 lines), fx.rs (1036 lines).
- Tests: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::fx plugins::hud` → 17 passed. OBSERVED.
- Run 1: `--scenario fxhud_combat --shots artifacts/shots/w1-render/review_fxhud` → p50 18.63 ms, fx_cpu_ms 0.01, hud_cpu_ms 0.02-0.03, particles 0→64→0 (pool drains), words ≤5. hud_hits reaches 2 but hud_panels_spawned 0 and mission_headshots 0: no Head BodyHit happened in this run, so no panels — consistent with the rule "panels on a Head BodyHit by the player" (not an FXHUD bug; aim/ballistics side). OBSERVED.
- Run 2: `CO_FXHUD_TEST_PANELS=3.6` → shot 5 (t 4.2) hud_panels_alive 3 == hud_panel_cams 3, back to 0/0 by t 5.3 (cleanup OK). Vision small 005: objectives top-left (4 items incl. optional), radar top-right, SEEN/NOISE/ALERT + HEALTH card bottom-left, weapon card "7.62X39 ASSAULT RIFLE 30/90 READY" bottom-right, 3 top-centre panels lettered BLAM!/KRAK!/TCHAK!, no overlaps. Close-up crop [800,300,2400,1300] of 004: ink-star burst, smoke puffs, "PAF PAF"/"TOK"/"BRRRAP!"/"PIOW!" legible, casings. INFERRED + metrics above.
- Code: all FX StandardMaterials are `unlit: true, fog_enabled: false` (fx.rs:439) → correctly excluded from RENDER's cel swap; meshes/materials/images built once at setup (fx.rs:431-441, hud.rs:403-414), no per-frame asset creation found by grep.
- Notes (non-blocking): (1) frame-time windows with p95 85-90 ms at t 5.9-6.6 s in run 2 and p99 87 ms in run 1 — coincide with rifle taps; worth one `fx_cpu_ms` max check vs a sibling cause (load avg ~10-15). (2) A debug status line ("Proving Ground 1965 | Stand Idle | ... | 54 fps") is visible bottom-centre in HUD shots — intended? (3) Panel cameras render cel materials but not the ink pass; if you want inked panels, add `DepthPrepass, NormalPrepass, Msaa::Off` + RENDER's `InkPostSettings` to them — I can export a helper on request.
VERDICT: PASS.

### [RENDER-8] SCREENSHOT -> ALL | 22:22
night vision: `CO_RENDER_NV=1 ./target/debug/combat_operation --scenario render_night --night --duration 4 --shots artifacts/shots/w1-render/nightvision_v1 --no-hud` → 002: mean_rgb (0.07,0.23,0.11) green-dominant, 43 % of pixels at luma 0 (tube surround). Vision: "green monochrome, heavy grain, soft circular tube mask, scene readable inside the tube". (001 is the MISSIONS briefing overlay at t 1.0.) OBSERVED+INFERRED.

### [RENDER-9] READY -> MISSIONS (round 2), ALL | 22:35
WHAT changed since RENDER-6 (MISSIONS-15 PASS): (1) MISSIONS note fixed: water lookup is a per-batch HashMap (render.rs:353), no per-mesh scan of solids; (2) @MAPS water: `InteractiveC{kind: Water}` sheets now get the water material (box from mesh AABB × scale), wave scale 4/extent (0.25..1); (3) volumetrics: `LampVol#` lights first, spots included, cap 2 (`VOL_POINT_LIGHTS`); FogVolume sized from WorldSolids bounds (`fog_box`, render.rs:259, unit-tested) instead of a level-0 box; (4) ink line wobble 2.6 px, pressure 0.6..1; 4th hot band only at night (day lit faces now flat — MISSIONS/vision saw gradients before).
HOW: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::render` → 8 passed; build 0 warnings in render.rs. `maps_overview_4 --mission 4`: fog 140×200 m, p50 18.6-18.7; `maps_overview_5 --mission 5`: fog 140×183 m, p50 18.4-22.5 (artifacts/shots/w1-render/canon_m{4,5}_v2). Vision m4: "dark navy sky with stars, lamp pools, lamp cones glow in the air, water = ripple-line motifs" (INFERRED). OBSERVED for numbers.
Open: shafts faint (density 0.035; MAPS turned point-lamp shadow maps off by default → no occlusion shafts from point lamps); MSAA off (thin un-inked details alias) — jury item.
