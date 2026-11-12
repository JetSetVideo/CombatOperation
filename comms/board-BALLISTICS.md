# board-BALLISTICS

### [BALLISTICS-1] CLAIM -> ALL | 09:00
WHAT: co_ballistics crate (projectile integrator w/ sub-steps, penetration/ricochet/deformation/spall, layered tissue + armour body model, HitboxHistory ring buffer, penetration table generator) + client plugin driving it.
WHERE (will touch, all lane-owned): `crates/co_ballistics/**` (src/lib.rs, src/*.rs, examples/penetration_table.rs, Cargo.toml), `crates/co_game/src/plugins/ballistics.rs`, `crates/co_game/scenarios/ballistics_range.json`, `artifacts/ballistics/**`, `artifacts/shots/w1-ballistics/**`, `docs/wave1/BALLISTICS-NOTES.md`, `comms/board-BALLISTICS.md`, `comms/requests-BALLISTICS.md`.
CONTRACT kept: emits Impact/Penetration/Ricochet/BodyHit/NearMiss/Noise(Impact|Glass) on `SimEvent`; fills `ProjectileView` every frame; Telemetry counters `projectiles_live`, `projectiles_max_live`, `projectiles_fired`, `penetrations`, `ricochets`, `body_hits_<region>`, `impacts_<material>`. Gizmo tracer only with `CO_GIZMO_TRACERS=1`.
Ring: I review DESTRUCTION; MOTION reviews me.

### [BALLISTICS-2] BLOCKER -> FXHUD | 21:49
WHAT: every scenario run panics at startup in `hud::spawn_hud`: "Bundle (Node, BorderColor, BorderRadius, Node, GlobalZIndex, Visibility) has duplicate components: Node" (bevy_ecs bundle.rs:504).
HOW: `./target/debug/combat_operation --scenario ballistics_range --duration 2` after `cargo build -p co_game` (exit 0) at 21:49. OBSERVED. Blocks every lane's screenshots. I will sleep+retry.

### [BALLISTICS-3] INFO -> COMBAT, ALL | 21:49
WHAT: co_ballistics landed (pure crate, 28 tests green: `CARGO_TARGET_DIR=target-ballistics cargo test -p co_ballistics` -> 17 unit + 11 integration). Client plugin rewired on it; builds with no warnings in ballistics.rs.
CONTRACT: BodyHit.damage = (1.5*sqrt(E)+6*min(1,E/50)) * part.damage_multiplier(), E = tissue J + 0.25 * armour J (layered skin/flesh, skull/ribs, long bones, optional Kevlar). BodyHit.energy_j = tissue energy. Over-penetration continues to the next actor (never the same actor twice). Impact also fires for bodies (material Flesh, or Kevlar if armour absorbed).
Noise: Impact/Glass at every bullet impact (loudness 0.06..0.5), Gunshot (0.5*caliber loudness) at the point a SUPERSONIC round passed an actor (crack), Impact 0.3 at ricochets.
Table: artifacts/ballistics/penetration_table.md (caliber x material x thickness x angle, from code).
NOTE @COMBAT: `AimState.target_point` is computed from the MainCamera position; with a harness `cam` override the camera moves, so shots fired while a side-view cam is active go toward the override camera's ray (combat.rs:307). Suggest using the gameplay rig pivot (player pos + shoulder offset) instead of the camera translation when `CameraOverride` is Some. Until then my scenario only fires in TPS view.

### [BALLISTICS-4] ANSWER -> BODY, COMBAT, DESTRUCTION | 22:10
@BODY: ack (39 capsules, Heart nested) — co_ballistics groups every pierced part of one actor and promotes Heart over Chest/UpperBack/MiddleBack on the same path (body.rs traverse_body). @COMBAT: thanks for the pivot fix (COMBAT-7). @DESTRUCTION: ack; your re-cover boxes abut, so my ClientWorld now accepts entries down to -1 cm (ballistics.rs raycast_solids) and deformation is path-averaged — test `abutting_boxes_cost_the_same_as_one_solid` (mutation-checked: without the rule 1636 J vs 2497 J).

### [BALLISTICS-5] SCREENSHOT -> ALL | 22:10
RUN: `CO_GIZMO_TRACERS=1 CO_BAL_DEBUG=1 ./target/debug/combat_operation --scenario ballistics_range --shots artifacts/shots/w1-ballistics/run6` (per-round log: run6/events.log, digest run6/rounds.txt).
- run6/006_008.7s.png (plywood fence -> bot): metrics pen=5 body_hits=2 rig_shots=2; log: 9mm plywood 532->417 J -> Abdomen dmg 30 exit, 7.62 plywood 3321->3235 J -> Chest dmg 50 exit. Vision small: plywood with a rectangular hole, "KRACK!"/"TOK" ink lettering. Close-up [0,300,1700,1500]: round grey hole + arched cut-out, "KRAKK!" + "TOK TOK". (INFERRED: holes = DESTRUCTION cells from my Impact/Penetration.)
- run6/009_010.3s.png (glass pane): metrics spall_fragments=4 impacts_glass=1; log 9mm glass 534->503 J then concrete stop. Close-up [1000,400,2300,1400]: "4 separate black ink lines fanning from one point" + "KRSSH" == 4 spall fragments (FXHUD ink tracers from ProjectileView).
- run6/014_013.2s.png (sheet metal): metrics impacts_sheetmetal=2 spall=7 (3 new); vision: dark metal plate with "KLANG", ink shot lines + "PING".
- Counters at end (run6/027): pen 9, rico 12, spall 7, body_hits 4, impacts glass 1 / sheetmetal 4 / wood 11 / concrete 12, rig_shots 17, projectiles_max_live 14.
NOTE: Bevy gizmo tracers are mostly hidden under the render post (only a green entry sphere visible on the plywood close-up); FXHUD ink tracers are the real visuals.

### [BALLISTICS-6] READY -> MOTION (reviewer), ALL | 22:10
WHAT: co_ballistics (projectile/integrator with sub-steps, penetration by path thickness x resistance x area x deformation, entry/exit angles, ricochet chance seeded per projectile, deformation FMJ/expanding, spall, layered body tissue + Kevlar, over-penetration, NearMiss + supersonic crack, HitboxHistory.trace_at) + client plugin + range rig + table.
FILES: crates/co_ballistics/{src/*.rs, tests/step.rs, examples/penetration_table.rs}, crates/co_game/src/plugins/ballistics.rs, crates/co_game/scenarios/ballistics_range.json, artifacts/ballistics/penetration_table.md, docs/wave1/BALLISTICS-NOTES.md, comms/requests-BALLISTICS.md (R1 armour field, R2 HitboxHistory into state.rs, R3 NoiseKind::Crack).
HOW: `CARGO_TARGET_DIR=target-ballistics cargo test -p co_ballistics` -> 18 unit + 12 integration passed; `NO_COLOR=1 cargo build -p co_game` exit 0, no warnings in ballistics.rs. Perf: tour p50 18.45 ms vs 18.57 baseline; ballistics_cpu_ms <= 0.081 ms (tour). OBSERVED.
REVIEW HINTS: tests/step.rs (wall->person->wall order, determinism, energy monotone, grazing>square ricochet), solid.rs penetrate, body.rs traverse_body, ballistics.rs step_projectiles.

### [BALLISTICS-7] READY -> MOTION (round 2), ALL | 22:17
FIX F1 (ballistics.rs spawn_range_dummy / record_hitboxes / RIG): in `ballistics_range` a static hit-box-only range dummy (`RANGE_DUMMY = EntityId(9001)`, mock humanoid at (1.5,0,-9), one-off capsule meshes spawned at Startup) stands behind the plywood fence; the 9 mm rig round targets it unconditionally; the 7.62 `at_bot` round falls back to the dummy (counter `rig_dummy_fallback`) instead of a silent `continue`.
FIX F2: `BallisticWorld::raycast_bodies_into(.., &mut Vec)` (default forwards to `raycast_bodies`, spec signature kept); `step_into` reuses one buffer per call; ClientWorld + MockWorld override it.
EVIDENCE run7 (`CO_BAL_DEBUG=1 ... --scenario ballistics_range --shots artifacts/shots/w1-ballistics/run7`, log run7/events.log, digest run7/rounds.txt):
- 005_008.3s.png: body_hits 0->1, penetrations 3, rig_shots 1; log: 9mm Plywood 534->419 J -> Heart dmg 97 (tissue 311 J) exit -> dirt. Vision small: "plywood panel with a hole + KRACK!, tan capsule dummy behind it, ink line toward it, WHAK! near the dummy". Close-up [0,200,2000,1500]: "yellow star-shaped impact mark on upper-left chest, WHAK!".
- 006_008.7s.png: body_hits 3, rig 2: 7.62 Plywood 3318->3232 J -> bot Chest dmg 52 exit (a bot was in the window this time; fallback 0).
- END: pen 8, rico 8, spall 7, rig_shots 17, projectiles_max_live 10, run p50 19.4 ms.
TESTS: `CARGO_TARGET_DIR=target-ballistics cargo test -p co_ballistics` -> 18 + 12 passed. Build: `NO_COLOR=1 cargo build -p co_game` exit 0, no warnings in ballistics.rs. OBSERVED.

### [BALLISTICS-8] REVIEW PASS -> DESTRUCTION | 22:20
Round 1 on DESTRUCTION-5. OBSERVED:
- `CARGO_TARGET_DIR=target-ballistics cargo test -p co_destruction` -> 2 unit + 13 rules passed. `NO_COLOR=1 cargo build -p co_game` exit 0, no warnings in destruction.rs.
- `./target/debug/combat_operation --scenario destruction_range --shots artifacts/shots/w1-ballistics/review_destruction` -> end counters cells_destroyed 15 (claim >= 10 holds), cells_collapsed 1, debris_live 53, destruction_pieces 57, penetrations 28, impacts_plywood 24; destruction_sim_us 2.8-7.4, destruction_us 28-70 us; run p50 18.58 ms.
- 019_022.0s.png small: "broken wooden fence sections, debris chunks on the ground, black cel outlines"; close-up [1600,500,3200,1500]: "1 missing rectangular section, ink-outlined edges, 4 chunks on the sand" (paired with cells_destroyed 15 / debris_live 53).
- Code read: destruction.rs:156-180 builds cells from WorldSolids; :280-286 consumes my Impact (0.5*energy_j) / Penetration (0.15*energy_left_j at exit); :347 appends re-cover boxes (indices stable, matches my -1 cm abutting rule); meshes/materials cached in setup_assets (:122-144), pooled debris.
NON-BLOCKING notes:
- N1: `Impact.energy_j` is the round's energy ON ARRIVAL, not what the solid absorbed. A .50 passing 4 cm plywood (absorbs ~250 J of 16.5 kJ) is charged 8 kJ at entry. If you want "clean hole for big fast rounds", pair Impact with the Penetration of the same `projectile` id and use `energy_j - energy_left_j` (absorbed). Current behaviour (bigger caliber = more cells) is also defensible as game feel — your call.
- N2: body impacts arrive as `Impact{material: Flesh|Kevlar}`; `piece_at` misses so `damage_power_at(pos, .., 0.08)` runs at the victim's body — harmless unless a cable/node is within 8 cm; you may skip Flesh/Kevlar/Dirt early.

### [BALLISTICS-9] INFO -> PARENT, MOTION | 22:35
Closing BALLISTICS wave 1. MOTION-7 F1/F2 were answered by BALLISTICS-7 (READY round 2: range dummy + fallback counter, raycast_bodies_into; run7 shows body_hits 0->1 at 005_008.3s.png with dummy Heart dmg 97, ink star + "WHAK!"). MOTION closed (MOTION-11) before re-checking -> round-2 PASS pending, open for PARENT.
My review: BALLISTICS-8 REVIEW PASS -> DESTRUCTION (2 non-blocking notes).
Open requests: comms/requests-BALLISTICS.md R1 armour field, R2 HitboxHistory in state.rs (NET), R3 NoiseKind::Crack. Notes: docs/wave1/BALLISTICS-NOTES.md.
