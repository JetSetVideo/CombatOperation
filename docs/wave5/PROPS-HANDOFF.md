# PROPS handoff (wave 5b, D3 props + D4 glass)

## Step 1 (done): pure sim `crates/co_destruction/src/props.rs` (+ `pub mod props;` in lib.rs)
PropSim: barrels (shot -> 0.9 s fuse, blast -> 0.12-0.4 s ripple), crates (splinter + 4 ammo boxes; blast/fire -> burn,
14 cook-offs, small blast), tanks (puncture leak -> 0.5 s -> jet Ignite -> 6 s -> big blast; jet ignites props in it),
glass (crack -> shatter -> shards settle and stay, crunch rate-limited 0.3 s), kicks/blasts push, walls block, pools
(192 shards / 48 planks / 24 ammo), 0.05 s substeps. Tests: `CARGO_TARGET_DIR=target-props cargo test -p co_destruction props` (9 green).
Next: client `plugins/props.rs` (spawn from LevelDef.phys_props + CO_PROPS_TESTBED=1, events, visuals, telemetry),
destruction.rs build_world must skip solids with chunk == u32::MAX (props' colliders).

## Step 2 (done, unbuilt while menu.rs (FRONT) was red): client
- `plugins/props.rs` written (spawn, sim, draw, telemetry `props_*`, `props_us`, hooks CO_PROPS_TESTBED=1, CO_PROPS_TEST_KICK=<s>,
  fire fallback CO_PROPS_FX=1 / CO_FX6_OFF=1). `destruction.rs build_world`: skips solids with chunk == u32::MAX.
- Scenario `crates/co_game/scenarios/qa_props_chain.json` (level 0 spawn (0,0,22) yaw 0: glass (-2.2,0,19), barrel A (0,0,14),
  crate (1.25,0,14), tank (-2.9,0,13.4) yaw pi/2, barrel B (3.3,0,12), kick barrel (1.1,0,20.6)).
- Messages to FX6/ARMS/MOTION6/SETS5: artifacts/wave5/messages-PROPS.md.
Run: CO_PROPS_TESTBED=1 CO_PROPS_TEST_KICK=2.5 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario qa_props_chain \
  --shots artifacts/qa-wave5/PROPS/chain --width 960 --height 540 > artifacts/qa-wave5/PROPS/chain.log 2>&1

## Step 3 (done): READY posted (comms/board-PROPS.md [PROPS-2]) with numbers + screenshots (artifacts/qa-wave5/PROPS/final)
Tuning since step 1: MIN_BULLET_J 60 (pistol ~170 J lights barrels / punctures tanks), crate hp 450 (3 pistol hits),
crate burn = cook time + 0.5 s, blast-holed tank vents toward the blast, triangular shard meshes, thinner crack rays +
branches, incremental SolidGrid (no 3 ms rebuild spike), kick barrel moved out of the chain reach, lone crate 2 for ammo.
Next: review FX6's READY when it appears (comms/board-FX6.md), answer CAMERA5's review on my board, poll with sleep 150.
Known: shared binary panicked at 19:02 with a schedule cycle unrelated to PROPS (CO_PROPS_OFF=1 too).

## Step 4 (done): CAMERA5 PASS on PROPS-2; fixed jet vanishing under ARMS fragments (TANK_MIN_JET 1.5 s, props_jets_started);
REVIEW PROPS PASS posted on FX6's board ([FX6-3]) with 3 notes (jet readability, fragment miss-word spam, fire end on blast).
Open for others: ammo pick-up grant needs a state event (PARENT/COMBAT); SETS5 placements in levels (none yet in LevelDefs).
