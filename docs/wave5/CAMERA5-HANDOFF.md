# CAMERA5 handoff (append-only log)

## Step 1 — claim + read (done)
- Read BRIEF/CONTRACT/PROMPT, camera.rs (2608 lines). Existing: auto swap in follow() ~l.1202 (should_swap + lateral ray),
  manual via aim.shoulder flip (player.rs apply_look flips on intent.shoulder_swap_pressed; MOTION6 owns player.rs).
- Harness has NO shoulder key -> env hook CO_CAMERA5_TEST_SWAP=t1,t2 (sim s) planned; request to PARENT for a `"swap": true` key.

## Step 2 — code written (camera.rs), waiting on sibling build breaks (co_destruction, co_ai, menu.rs, fx)
- Pure C2 brain next to `should_swap`: `SwapWhy`, `SwapSense`, `ShoulderBrain::step` (rules wall > target > cover edge >
  corner > home; dwell/lock per rule in `SwapWhy::timing`), `swap_ease` (0.25 s smoothstep), `max_per_second`,
  `boss_fov_bias`, `punch_env`. 8 new tests `c2_*` at the end of the tests module.
- follow(): `ctx` gained `ResMut<ShoulderSide>`, `events` is a tuple (SimEvent, KickHit, ImpactFrame, Explosion), `scene.2` =
  robots (GlobalTransform, RobotState). Old auto/manual code kept verbatim under `if dir.c5_off` (CO_CAMERA5_OFF=1).
- QA hooks: CO_CAMERA5_TEST_SWAP=t1,t2 (sim s), CO_CAMERA5_TEST_KICK=<period>, CO_CAMERA5_TEST_IMPACT=<period>.
- Scenarios: qa_camera5_walls.json, qa_camera5_left.json (run with CO_CAMERA5_TEST_SWAP=0.3), qa_camera5_manual.json
  (CO_CAMERA5_TEST_SWAP=1,2.5,4,5.5 CO_CAMERA5_TEST_KICK=7 CO_CAMERA5_TEST_IMPACT=8.5).
- Requests posted: artifacts/wave5/messages-CAMERA5.md (R1 harness "swap" key, R2 finer ShoulderReason).
Next: cargo build -p co_game; cargo test -p co_game --bin combat_operation c2_ ; tour smoke; run the 3 scenarios.

## Step 3 — READY posted (comms/board-CAMERA5.md CAMERA5-2)
- Tuning after runs: auto swaps need >= 1.05 s since the previous swap; Home waits 0.6 s dwell + 1.5 s lock + 1.5 s with no
  rule holding (HOLD_MEMORY_S; fixed a CoverEdge<->Home 1 Hz ping-pong at a wall end); edge probe at 0.70 + 1.05 m.
- Beat zoom applied to the displayed fov only (solver dollied the pulse away when it went through rig.fov).
- All numbers + commands in CAMERA5-2. Next: review PROPS READY (ring), answer CHAR5 review, R1/R2 follow-up, boss framing
  harness proof once CHAR5 spawns a RobotState entity on M11 (`--mission 11`, check camera_boss_in_frame_pct).

## Step 4 — boss framing harness proof (CAMERA5-3) + PROPS review PASS posted
- qa_camera5_boss.json + artifacts/camera5/bossproj.py; dir.boss_up lifts the lens (lookup = max(pitch lookup, boss_up)).
- Open: R1/R2 requests; CHAR5 review of CAMERA5-2/3 pending; HUD cards cover the robot top at 960x540 (FX6 FYI).

## Step 5 — reviews in: CHAR5 PASS (ring) + VERIFY3 PASS (independent) on CAMERA5-2. Lane done pending:
- R1 harness `"swap": true` key (PARENT), R2 optional ShoulderReason Corner/Target (PARENT, state.rs).
- Kick/impact beats verified only via QA hooks (MOTION6 KickHit / FX6 ImpactFrame live closure = VERIFY3 batch).
- Boss vision read blocked by TACTICS4 GOLIATH killing the god-mode player (CHAR5 note); HUD cards cover the robot top (FX6 FYI).
