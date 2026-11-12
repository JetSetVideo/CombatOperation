# COMBAT OPERATION — Wave 1 BRIEF (frozen)

Repo: `/Users/macmax/Desktop/CombatOperation` (git, baseline commit `e5371e5` + wave-1 contracts commit).
Engine: Rust 1.97 + **Bevy 0.16** (pinned, do NOT upgrade). Read `docs/wave1/BEVY.md` before writing Bevy code.
Director / integrator / git owner: **PARENT**. Lanes never run `git` (no add/commit/stash/checkout/reset).

## 1. The ask, decoded (owner's words → numbered items)
Owner: Maximilien. Prompts are voice-transcribed; decode intent, don't ask.
1. Third-person shooter in Rust, keyboard+mouse AND gamepad; QWERTY + AZERTY + rebinding in settings.
2. Responsive reticle that shows weapon stability/direction; stability comes from the body (stance, gait, foot contact,
   landing tension, balance, fatigue, pain, suppression) and from loadout/gear.
3. Hit boxes for: head, neck, upper/middle/lower back, hips, heart, shoulders, upper/lower arms, elbows, hands, fingers,
   buttocks, groin, upper/lower legs front+back, knees, ankles, feet, toes (39 parts, `co_core::BodyPart`); hit targets
   react per part.
4. Body models adapt to silhouette + proportions. Feet stay in contact with the ground while sneaking, walking, running,
   taking off, landing, with tension/elasticity. Procedural ("generated") movement, ragdoll physics, animations.
5. Every projectile tracked. Calibers penetrate wood/concrete/etc. by strength, entry angle, exit angle, material.
6. Bigger weapons take longer to switch; switch time = holster current + draw next.
7. Under fire / when hit, camera effects intensify with intensity and duration.
8. Movement and animation influenced by loadout and gear.
9. Night, flashes, retina adaptation between two light states; thermal vision; radar; ray-traced/cast light and sound;
   intelligent camera angle/position.
10. XIII + Far Cry 2 direction: many interactions; destruction engine with conductivity, heat, power, forces, elasticity.
11. Multiplayer-ready architecture.
12. Mission mode: start zone → end zone; score from objectives, speed, accuracy, style. 10 missions, 1950s→2010,
    different environments/seasons/times, inspired by famous action films (frozen in `co_world::CANON`).
13. Each mission: briefing; the player is an agent with a matricule per era.
14. Drawn-art look: cel shading, comics/manga/bande dessinée, clear tones, shades, brushes, textures, layers,
    volumetric shadows/lights, particles, cloth + hair physics, water. Comic typography; XIII-style headshot panels
    with written onomatopoeia.
15. Health recovers after a while but a little less after each recovery.
16. Bots have senses; deep stealth: sneaking is quieter and less visible.
17. Maps with heights, lines of sight, concentration maps, multiple angles, interactive decor.
18. 60 FPS always, minimum input lag; test slowest and fastest cases.
19. Agents communicate constantly, take regular screenshots tied to game metrics, inspect a close-up region of every
    screenshot, and judge each other until they agree.

## 2. Roles → lanes
Wave 1 (this wave, 10 lanes in parallel). Wave 1b (after this one): INPUT, NET, CAMERA, QA. Then jury waves.

| Lane | Roles played | Owns (write) |
|---|---|---|
| BODY | 3D Artist, Data-Structure specialist | `crates/co_body/**` (keep the frozen `Joint`/`Pose`/`Proportions` items as-is; add modules/impls), `crates/co_game/src/plugins/rig.rs` |
| MOTION | Stunt specialist, Programmer #1 | `crates/co_motion/**`, `crates/co_game/src/plugins/animation.rs`, `crates/co_game/src/plugins/player.rs` |
| BALLISTICS | Special-forces specialist, Mathematician | `crates/co_ballistics/**`, `crates/co_game/src/plugins/ballistics.rs` |
| DESTRUCTION | Engineer, Programmer #3 | `crates/co_destruction/**`, `crates/co_game/src/plugins/destruction.rs` |
| COMBAT | Game designer, Philosopher | `crates/co_combat/**`, `crates/co_game/src/plugins/combat.rs`, `docs/design/STATE_OF_MIND.md` |
| AI | Neurologist, Programmer #2 | `crates/co_ai/**`, `crates/co_game/src/plugins/bots.rs` |
| MAPS | Map specialist | `crates/co_world/src/maps/**`, `crates/co_world/src/analysis.rs`, `crates/co_game/src/plugins/world.rs`, `artifacts/maps/**` |
| MISSIONS | Historian, Cinematographer | `crates/co_world/src/missions.rs`, `crates/co_world/src/scoring.rs`, `crates/co_game/src/plugins/mission.rs` |
| RENDER | Graphic specialist, Artist #1 (inks & tones) | `crates/co_game/src/plugins/render.rs`, `crates/co_game/assets/shaders/**`, `crates/co_game/assets/textures/render/**` |
| FXHUD | Artist #2 (lettering/panels), Artist #3 (particles) | `crates/co_game/src/plugins/hud.rs`, `crates/co_game/src/plugins/fx.rs`, `crates/co_game/assets/textures/hud/**` |

Every lane also owns: `comms/board-<LANE>.md`, `crates/co_game/scenarios/<lane>_*.json` (lowercase lane prefix),
`artifacts/shots/w1-<lane>/**`, `artifacts/<lane>/**`, `docs/wave1/<LANE>-NOTES.md`.
Later roles (wave 1b+): Controller (INPUT), Network specialist + Hacker (NET), Cinematographer (CAMERA),
Testers ×3 + Data analyst + Optimiser (QA). Director = PARENT. Juries reuse every role.

PARENT-only files (ask, never edit): `Cargo.toml` (workspace), `Cargo.lock` (cargo may update it; that's fine),
`crates/co_core/**`, `crates/co_game/Cargo.toml`, `crates/co_game/src/{main,cli,state,harness}.rs`,
`crates/co_game/src/plugins/{mod,camera,input,settings,net}.rs`, `crates/co_world/src/{lib,def}.rs`,
`crates/co_body/src/lib.rs` frozen types section, `docs/wave1/BRIEF.md`, `docs/wave1/BEVY.md`.
You may add dependencies only to YOUR crate's `Cargo.toml` and only small pure crates (e.g. `png` for MAPS image export).

## 3. Contracts (already landed — use, don't redo)
- `co_core`: `geom::{Ray, Aabb, Capsule, Sphere, RayHit, reflect, incidence_angle}`, `BodyPart` (39, `ALL`, `index`,
  `side`, `region`, `damage_multiplier`, `is_headshot`), `MaterialId::props()` (density, penetration_resistance J/(m·mm²),
  ricochet_angle_deg, elasticity, thermal_conductivity, electrical_conductivity, ignition_temp, specific_heat,
  structural_strength, acoustic_absorption, transparency), `Caliber::props()` (mass, diameter, muzzle_velocity, drag_k,
  pellets, loudness), `GameEvent` (ShotFired, Impact, Penetration, Ricochet, BodyHit, Killed, Noise, Destroyed,
  Ignited, Flash, ObjectiveCompleted, WeaponSwitched, NearMiss), `Rng` (deterministic), `SIM_DT`, `GRAVITY`.
- `co_body`: `Joint` (29), `Pose { joints, root_offset }` (character-local, origin between feet, facing -Z, +Y up,
  +X right), `Proportions`.
- `co_world::def`: `LevelDef`, `SolidDef`, `InteractiveDef/Kind`, `LightDef`, `BotSpawnDef`, `ObjectiveDef/Kind`,
  `MissionDef`, `Season/TimeOfDay/Weather`, `CANON` (the 10 missions: id, year, location, city, country, season, time,
  weather, films). `maps::level(id) -> Option<LevelDef>` (MAPS), `missions::missions() -> Vec<MissionDef>` (MISSIONS).
- Client `crates/co_game/src/state.rs` — plugins NEVER import each other; they meet here:
  `CoSet` frame order (Input → Script → Movement → Animation → Rig → Ai → Combat → Ballistics → Damage → Destruction →
  Camera → Hud → Harness, all in `Update`, chained = same-frame input→shot→camera→HUD);
  `SimEvent(GameEvent)` bus + `SimBus` (read+write in one system); `PlayerIntent` (decoded will per frame);
  components `Actor, Player, Bot, NeedsRig, Kinematics, AimState, Health, Stress, HitboxSet, StealthSignature,
  LoadoutView, PoseC, ProportionsC, Awareness, InteractiveC, MainCamera`; resources `WorldSolids` (AABB solids:
  `raycast`, `ground_height`), `CameraFx`, `LevelInfo`, `SpawnPoints`, `Telemetry` (`set/add` named counters → metrics),
  `WorldLights`, `MissionStatus`, `Palette`, `CameraOverride`. Each component/resource doc names its single writer lane.
  AimState: MOTION writes yaw/pitch/shoulder (look), COMBAT writes ads/spread/sway/target_point/recoil-pitch.
- Need a new shared field/type/event? Write the request (exact anchor + replacement) in `comms/requests-<LANE>.md`
  and keep going with a local workaround (your own component in your own file). PARENT applies requests at the gate.

## 4. Protocol (agents talk constantly)
- Board: append to YOUR `comms/board-<LANE>.md` only (read-modify-write with `write_file`, or `patch` appending at the
  end). Entry header: `### [<LANE>-<n>] <TYPE> -> <TO> | <HH:MM>` with TYPE in CLAIM, READY, REVIEW, QUESTION,
  ANSWER, SCREENSHOT, BLOCKER, INFO. Body: WHAT · WHERE (file:line) · HOW verified (command + numbers) · OBSERVED or INFERRED.
- First action: post CLAIM (files you will touch). Re-read ALL `comms/board-*.md` after roughly every 10 tool calls
  and answer every `@<YOUR LANE>` question in your own board as ANSWER.
- Ring review (each lane reviews the next): BODY→MOTION→BALLISTICS→DESTRUCTION→COMBAT→AI→MAPS→MISSIONS→RENDER→FXHUD→BODY.
  When your target posts READY, review it: read the diff of its files, run its tests and one of its scenarios, post
  `REVIEW PASS|FAIL -> <LANE>` with findings (file:line + evidence). FAIL → owner fixes and posts a new READY.
  A lane is done when its reviewer posted PASS on its latest READY, or after 3 rounds with open FAILs listed.
- Never edit another lane's files, even to fix a compile error. Post QUESTION/BLOCKER @owner, `sleep 60`, retry.

## 5. Build, run, evidence
- Pure crate tests (fast, isolated): `cd /Users/macmax/Desktop/CombatOperation && CARGO_TARGET_DIR=target-<lane> cargo test -p <crate>`
  (lowercase lane, e.g. `target-body`). Write unit tests for every rule you implement; numbers come from code.
- Client: `cargo build -p co_game 2>&1 | grep -E "^(error|warning: unused)" -A6` (shared `target/`; cargo serialises
  parallel builds with a lock — waiting is normal). Edit client files with small `patch` calls and rebuild right away:
  never leave your client file non-compiling. Errors in another lane's file: QUESTION @owner, sleep 60, retry.
- Run: `./target/debug/combat_operation --scenario <name> --shots artifacts/shots/w1-<lane>/<run> [--mission N] [--night] [--duration S] [--no-hud] [--stress N]`
  Scenario files: `crates/co_game/scenarios/<name>.json` (see header of `harness.rs`: keys with t, move, look, fire,
  aim, sprint, sneak, jump, crouch, reload, slot, lean, thermal, aim_at ("nearest_bot_head|chest|leg|hand"),
  cam {pos, look_at, fov}, label; plus duration, shot_every, shots_at). Output per shot: PNG + one JSON line in
  `metrics.jsonl` (frame-time window, player state, fx, telemetry counters) + `summary.json`.
  Rebuild immediately before running (the binary is shared; a sibling may have rebuilt it).
- Screenshot rule (owner's requirement): every visible feature gets a scenario + screenshots. For EACH screenshot you
  report: (1) `sips -Z 1280 <png> --out <dir>/small/<name>.png` then `vision_analyze` the small copy (ask for max 6
  bullets, no reasoning); (2) at least ONE close-up: `vision_analyze` the FULL-RES png with `region=[x1,y1,x2,y2]`
  (frames are 3200×1800) on a detail you choose (feet on ground, hit box overlay, ink line, panel lettering...);
  (3) pair the vision read with a number (metrics line, pixel stat, test output). Vision reads are hypotheses —
  never report one as a fact without a number or a code reference. Post SCREENSHOT entries with path + metrics +
  both reads. Never pass bounding-box/coordinate requests to the vision model.
- Perf: baseline `tour` scenario p50 ≈ 18.6 ms (debug build), cause under investigation by PARENT (it is NOT fill
  rate). Your feature must not add more than 0.5 ms to p50 in the `tour` scenario; report before/after numbers.
  Per-frame work must be O(n) in actors/projectiles; no per-frame allocation in hot loops; no per-frame mesh/material
  creation (cache handles).
- Content rules: game physics with game-tuned numbers, no real-world weapon manufacture or modification detail.
  Hits are shown with ink stars/comic FX, no gore. The groin hit box is named `Groin` and is a hit box only.
- Write each file as soon as it is drafted (≤ ~20k chars per write); first file within ~10 tool calls. Max ~5
  read/search calls in a row without writing something (board, notes or code).

## 6. Done = (per lane)
1. `CARGO_TARGET_DIR=target-<lane> cargo test -p <crate>` green with real tests of your rules (count reported).
2. Client builds with zero errors and no new warnings in your files; your plugin is actually wired (systems in the
   right `CoSet`, reading/writing the contract types) — a module nothing calls is not a feature.
3. ≥ 1 scenario JSON exercising your feature, run, screenshots + close-ups + metrics posted on your board.
4. `docs/wave1/<LANE>-NOTES.md`: what you built (file:line), formulas/parameters, how to see it in game (keys or
   scenario), measured numbers, known gaps, requests to PARENT.
5. Ring reviewer PASS on your latest READY (or 3 rounds with the FAILs listed).
6. Final message: summary with file list, test count, scenario names, screenshot paths, perf before/after, open items.
