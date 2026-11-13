# COMBAT OPERATION — Wave 2 BRIEF (frozen): close the jury V1 fixes

Repo `/Users/macmax/Desktop/CombatOperation`, HEAD `0a8352c`. Bevy 0.16 pinned.
READ FIRST, in order: this file; `docs/jury/V1/DECISIONS-V1.md` (the gate result + fixes F1–F14 with closure tests —
your lane's items are your scope); the jurors' files `docs/jury/V1/scores-J*.md` for the details in your area (open
the frames they cite in `docs/jury/V1/inputs/`); `docs/wave1/BRIEF.md` §1 (the owner's decoded ask), §3 (contracts),
§4 (board protocol), §5 (build/run/screenshot rules); `docs/wave1b/BRIEF.md` §1 (lessons); `docs/wave1/BEVY.md`; the
notes of the wave-1/1b lane whose code you take over (`docs/wave1*/<LANE>-NOTES.md`, `comms/board-<LANE>.md`).
The jury V2 runs on a fresh reel after this wave, with the SAME axes; target: every axis median ≥ 4, majority PASS.

## 0. New since wave 1b (PARENT, already landed)
- `co_world::PropDef` / `PropShape` (box, cylinder, cone, sphere, capsule, wedge, torus; `rot` = yaw/pitch/roll,
  linear colour, `emissive`, material, tag) — DECORATION ONLY, not in ballistics/LOS/collision; add a `SolidDef` when
  it must block. `LevelDef.props`. Kit helpers `Kit::prop`, `Kit::glow`, `Kit::palm`, `Kit::pine`. Rendered by
  `plugins/world.rs` (one unit mesh per shape scaled per prop; RENDER's cel swap + ink apply). Smoke test:
  `--scenario props_smoke --no-hud`.
- Harness keys: `engage: <range m>` (aim + fire at the nearest bot whose head the camera sees), `goto` is now
  floor-aware, `wait`, `prone`, `interact`, `aim_at:"point:x,y,z"`, `cam`. Grounded players no longer sink on slow
  frames. Pipelining is off (one frame less lag).
- Renames (IP): Kingfisher Cay (M3), Costa Sombra (M7), Halcyon Tower (M8), Villa Les Mouettes (M2), Golden Harbour
  Plaza (M9). Use these names.
- Shared fields waiting for their writers/readers (wire them in your lane where named below): `CameraFx.cinematic`
  (CAMERA writes, FXHUD reads), `AimState.cam_shoulder` (CAMERA writes; CHAR2/MOTION3 may follow), `UiFlow`,
  `SettingsView` (FXHUD3 owns settings.rs this wave and writes SettingsView; CAMERA/RENDER read), `BodyHit.projectile`,
  `GameEvent::SmokeDeployed` (FXHUD3 draws, TACTICS blocks sight), `LoadoutView.armour_m`.

## 1. Rules (lessons)
- No `timeout` (macOS lacks it). Client builds ONLY `NO_COLOR=1 cargo build -p co_game` on the shared target.
  `CARGO_TARGET_DIR=target-<lane>` only for pure-crate tests. Stub first; rebuild after every patch; never leave your
  file non-compiling; never edit another lane's file (QUESTION @owner on your board, sleep 60, retry).
- GPU contention: 10 lanes running the game at once saturate the GPU (frames 100–400 ms). So: functional runs use
  `--width 960 --height 540`; art screenshots use the default size but keep scenarios SHORT (≤ 20 s); wrap runs in
  `caffeinate -i` ; never quote frame times measured during the wave as perf evidence (PARENT measures at the gate on
  an idle machine). Report your own system cost in µs from telemetry instead.
- Never ask the vision model for coordinates; downscale to ≤ 1280 px (`sips -Z 1280`) for whole-frame reads, and use
  `region=` close-ups on full-res frames. Pair every vision claim with a number (pixel probe, metrics, test).
- Map invariants (tests in `co_world`): spawns not inside solids, end reachable, ≤ 400 SOLIDS per map (props are not
  counted; aim for 150–600 props), ≤ 3 shadow-casting lights. Missions 1, 4, 5, 7, 8 currently COMPLETE their
  `mission_<id>_run` scenario: a SETS lane must not break that (re-run the run scenario for each of its completing
  levels at the end; if new solids block the route, regenerate with `artifacts/campaign/genall.sh` or move the solid).

## 2. Lanes (10, in parallel) — disjoint write ownership
| Lane | Roles | Owns | Fixes |
|---|---|---|---|
| RENDER2 | Graphic specialist + Colourist (Artist #2) | `plugins/render.rs`, `assets/shaders/render/cel.wgsl`, `assets/textures/render/**`, scenarios `render_*` | F1 (night: rim/inner light line, spotted blacks, cel-banded lamp pools, moon disc, round stars, per-night-level colour script read from the level's palette/time), F2 (night levels p95 ≤ 16.7 ms: volumetric budget, light caps), F6 (flash white-out burst + ink rays; capture the PEAK in `render_flash`; muzzle point-light pulse from `WeaponGrip.muzzle_world`), F14 (FXAA/SMAA after the ink pass, sky dither, depth/height fog per scene). Apply INK2's uniform requests to render.rs within the wave. |
| INK2 | Ink artist (Artist #1) | `assets/shaders/render/ink_post.wgsl` (+ new files under `assets/shaders/ink/`) | F4: outline ALL geometry incl. architecture/foliage (normal + depth + object-id/material edges), line weight hierarchy (silhouette ≈ 2× interior, thicker on shadow side, taper with distance), halftone driven by light and anchored to world/object space (no sliding), directional hatching in shadow bands. Uniforms you need: post the exact Rust patch for render.rs on your board `@RENDER2`. |
| SETS-A | Map specialist + 3D set artist + Historian (M1–M4) | `co_world/src/maps/{l01*,l02*,l03*,l04*}.rs`, `co_world/src/maps/kit.rs` (shared helpers — add, never change signatures), `co_world/src/maps/palette.rs`, `plugins/world.rs` | F3 for M1 Werfen castle (crag, curtain wall, round keep, crenellations, gatehouse, cable car + upper station, pines, SNOW ground + falling snow is RENDER2's), M2 Villa Les Mouettes (terracotta roofs, terraces, balustrades, shutters, umbrella pines, sea horizon, lanterns), M3 Kingfisher Cay (palms, shoreline, mangroves, radar dish, volcano backdrop), M4 Port Hercule 1968 (the yacht Calypso Nera, Riva runabouts, quay lamps, hillside lights, casino silhouette); F12 geometry (cover lines, mid-cover every 10–15 m on pistol levels M2/M4); lit windows + lamp pools for night levels with RENDER2. Era props from the historian's list in `scores-J9.md`. |
| SETS-B | Map specialist + 3D set artist + Historian (M5–M7) | `co_world/src/maps/{l05*,l06*,l07*}.rs`, `co_world/src/maps/kit_b.rs` (already wired) | F3 for M5 East Berlin 1972 rail yard (DR wagons, V100 loco, signal gantries, sodium lamps, wall/watchtower silhouette, fog), M6 Marseille 1977 docks (gantry crane, Peugeot 504 / Estafette shapes, containers, fishing boats, Notre-Dame-de-la-Garde silhouette), M7 Costa Sombra 1985 (LAYERED jungle canopy: ground fronds / mid trees / far canopy, huts on stilts, watchtowers, plantation sheds, mud, helicopter pad); F12 geometry. |
| SETS-C | Map specialist + 3D set artist + Historian (M8–M10, M0) | `co_world/src/maps/{l08*,l09*,l10*,l00*}.rs`, `co_world/src/maps/kit_c.rs` (already wired) | F3 for M8 Halcyon Tower 1988 (office floors, lit windows, atrium Christmas decor, city skyline backdrop, roof helipad), M9 Golden Harbour Plaza 1997 (glass atrium, escalators, bilingual neon signboards as glowing props, birdcage teahouse, handover banners), M10 Tangier 2010 (whitewash + blue medina, horseshoe arches, tiled door frames, awnings, rooftops reachable by stairs/ladders = 2–3 routes, satellite dishes); F12 multi-route + cover. |
| CHAR2 | 3D artist + Historian (wardrobe) | `plugins/rig.rs`, `plugins/gear.rs`, `crates/co_body/**` | F8 models: AK curved magazine, slung weapons without torso clipping (sling offset + strap), hands with thumb + finger blocks and a cup-grip pose; F11 era wardrobe per mission agent + per-era bot uniforms (use `NeedsRig.archetype` + the mission year from `LevelInfo.era_year`); faces with inked features at panel scale. |
| MOTION3 | Stunt specialist + Programmer #1 | `crates/co_motion/**`, `plugins/animation.rs`, `plugins/player.rs` | F8 poses: weapon carried at low ready while idle/walk, long guns shouldered with cheek weld when aiming, pistol isosceles, sprint pose (lean, knee drive, port-arms); F10: hit flinch/stagger + head snap on headshot (bots and player), per-shot body recoil by caliber, ragdolls that stay grounded ≥ 5 s, weight-shifted idle; follow `AimState.cam_shoulder` for the weapon side if cheap. |
| FXHUD3 | Letterer (Artist #3) + Particle artist | `plugins/hud.rs`, `plugins/fx.rs`, `plugins/settings.rs`, `assets/textures/hud/**`, `assets/fonts/**` | F5 XIII strip (tight even gutters, inked panel content — ask @RENDER2/@INK2 whether the panel cameras get the ink pass; else post-process the panel images yourself), panels ONLY after a confirmed Head BodyHit; F7 remove every developer string, comic hit tick + short word, ALARM as a caption/banner, one hand-lettered OFL comic family (download from Google Fonts with curl, keep the OFL.txt), radar as printed matter, objective box as a BD récitatif; F6 sprites (inked star muzzle flash 1–2 frames, sparks/dust by material); smoke draws from `SmokeDeployed` and HUD markers hide behind/inside smoke; read `CameraFx.cinematic` (hide HUD) and write `SettingsView` from settings.rs. |
| CAMERA2 | Cinematographer | `plugins/camera.rs` | F9: headroom (horizon on the upper third), player on a third, sprint camera (+6–10° FOV, lower/closer, bob, speed-line request to FXHUD3), ADS framing locked to one third never crossing the reticle column, crouch framing shows the legs, firing bias toward the nearest visible threat; intro = establishing shots of each level's landmark (coordinate the landmark positions with the SETS lanes on their boards) with a BD récitatif caption (ask FXHUD3 for the caption style or draw it yourself in camera.rs UI); write `CameraFx.cinematic` and `AimState.cam_shoulder`. |
| TACTICS | Special-forces specialist + Neurologist + Game designer | `crates/co_ai/**`, `plugins/bots.rs` | F12: bots idle/patrol on cover lines (choose posts within 1.5 m of cover facing threats; measure the % of idle time near cover), use cover when engaging, pistol-range engagements on pistol levels (engage distance by weapon), smoke (`SmokeDeployed`) blocks bot sight for its radius/duration (test), bots take hit reactions from MOTION3's API (coordinate), regenerate `artifacts/ai/detection_table.md`. |

(`plugins/` = `crates/co_game/src/plugins/`.) Each lane also owns `comms/board-<LANE>.md`, `comms/requests-<LANE>.md`,
`crates/co_game/scenarios/<lane>_*.json` (lowercase), `artifacts/shots/w2-<lane>/**`, `artifacts/<lane>/**`,
`docs/wave2/<LANE>-NOTES.md`. PARENT-only (requests file): `co_core/**`, `state.rs`, `harness.rs`, `main.rs`, `cli.rs`,
`plugins/{mod,combat,ballistics,destruction,mission,input,net}.rs`, `co_world/src/{lib,def,analysis,missions,scoring}.rs`,
`co_world/src/maps/mod.rs`, `co_combat`, `co_ballistics`, `co_destruction`, `co_net`, `co_input`, all `Cargo.toml`s.

## 3. Ring review (each lane reviews the next; same PASS/FAIL protocol as wave 1)
RENDER2→INK2→SETS-A→SETS-B→SETS-C→CHAR2→MOTION3→FXHUD3→CAMERA2→TACTICS→RENDER2. The reviewer re-runs the owner's
scenario, takes its own close-up, and checks the closure test of each F-item in DECISIONS-V1.

## 4. Done (per lane)
Your F-items each have a before/after pair (V1 frame vs your new frame, same level/view) with a close-up and the
closure-test number; tests green (`cargo test -p <your crate>` and `cargo test -p co_world` for SETS lanes); client
builds with no new warnings in your files; `docs/wave2/<LANE>-NOTES.md`; final answer lists files, tests, scenarios,
screenshot paths, closure-test numbers, open items, requests to PARENT.
