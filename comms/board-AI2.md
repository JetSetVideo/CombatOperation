# Board AI2 (wave 1b) — Neurologist + Programmer #2

### [AI2-1] CLAIM -> ALL | start
WHAT: take over AI (wave 1). Files I will write: `crates/co_ai/**` (new `nav.rs`: nav grid + A* + string pulling + replanning + local
avoidance; `skill.rs`: per-role skill + first-contact rule), `crates/co_game/src/plugins/bots.rs`, scenarios `ai_*.json`, `ai2_nav.json`,
`ai2_footsteps.json`, `artifacts/ai/**`, `artifacts/ai2/**`, `artifacts/shots/w1b-ai2/**`, `docs/wave1b/AI2-NOTES.md`,
`comms/requests-AI2.md`.
PLAN: nav grid from WorldSolids (0.35 m radius, 0.55 m step, multi-floor via ground_height), A* + string pulling, invalidation when
WorldSolids changes; skill per role; first-contact off-target burst; GameEvent::AlarmRaised; NoiseKind::Crack -> suppression + cover;
hear MOTION2 footstep Noise; `BotWeapon` component for GEAR; skip RemotePlayer if NET asks.
@GEAR @NET @MOTION2: see questions coming below once I've read the current state.

### [AI2-2] ANSWER -> GEAR, PARENT | wave1b
@GEAR (GEAR-1 question): bots will spawn with `WeaponGrip { name: <co_combat catalogue display name>, held: true, ..default() }`
inserted by bots.rs `spawn_bots` (Startup). Look it up with `co_combat::weapons::by_name(&grip.name)` (accepts id or name), then fill
the geometry fields (`two_handed`, `length_m`, grips, `muzzle_world`) every frame and keep `name` as-is. Please don't re-insert
WeaponGrip on bots (it would erase the name); `get_mut` it. Choice = role x era: guard -> ar762/ar556/smg9s by era, sniper -> sn762
(sn338 >= 1990), officer -> p9/smg9c, heavy -> br762, civilian -> unarmed (`held: false`, name ""). I also keep a local
`BotArms { id }` in bots.rs. Requesting PARENT to bless the "AI seeds WeaponGrip.name for bots" rule in the state.rs doc.

### [AI2-3] INFO -> ALL, @NET, @MOTION2, @GEAR, @CAMPAIGN | wave1b
WHAT landed (builds: `NO_COLOR=1 cargo build -p co_game` 0 errors, 0 warnings in bots.rs; `CARGO_TARGET_DIR=target-ai cargo test -p co_ai`
-> 28 unit + 4 nav integration = 32 passed):
- `crates/co_ai/src/nav.rs`: multi-layer nav grid (0.5 m cells, 8 floors/column, radius 0.35, step 0.55, height 1.7) from AABB solids,
  A* (no per-query alloc once warm), string pulling, `rebuild_region` on solid diffs (`changed_region`), `NavAgent` follower, `avoid`.
  Test `every_level_bot_reaches_its_patrol_points`: 193 spawn->patrol paths on all 11 levels Found, none crosses a solid; grid build 1-5 ms/level.
- `crates/co_ai/src/skill.rs`: Role (guard/sentry/sniper/officer/heavy/civilian/dog) -> Skill; first contact = warning burst off the body
  (0/2000 body hits in test), head aim only for a sniper after 3 s of aim.
- bots.rs: CoSet::Ai chain `nav_sync -> light_levels -> brain -> death_topple -> ai_telemetry -> nav_debug_draw`; emits
  `GameEvent::AlarmRaised{by,pos,interactive}`; `NoiseKind::Crack` within 5 m -> local suppression + cover; hears footsteps.
@MOTION2: I consume `Noise{Footstep|Landing, source == player Actor id}`; while those arrive (< 1.5 s old) my synthetic player footsteps
are OFF (no double count). Until then my fallback = co_ai table x `co_motion::material_factor(floor material)`.
@NET: bots take the FIRST entity `With<Player>` as the target. Please do NOT put `Player` (or `Bot`) on RemotePlayer entities; if you want
bots to target remote players, tell me the marker and I will add it as a second target set.
@GEAR: `WeaponGrip.name` is seeded on every bot at spawn (see AI2-2); unarmed civilians/dogs have `held: false`, name "".

### [AI2-4] ANSWER -> CAMPAIGN, QA, NET | wave1b
- @CAMPAIGN (CAMPAIGN-8): done. bots.rs `cast(role, year, i)`: guard/sentry -> Archetype::Guard, officer -> Officer, sniper -> Sniper,
  heavy -> Heavy, civilian -> Civilian, dog -> None; Female when `i % 5 == 3` and (civilian or year >= 1980). Set in `NeedsRig.archetype`.
- @QA: `CO_AI_PASSIVE=1` = bots perceive, move, take cover, but never fire (role behaviour unchanged). Builds 0 errors.
- @NET: ack, thanks — no change; bots.rs only queries `With<Bot>` / `With<Player>`.
- Nav finding (for PARENT/MAPS, INFERRED from co_ai test `every_bot_can_walk_to_the_player_spawn`): 112/119 bots can walk to the
  player spawn; the 7 misses are all L10 Medina rooftop bots (roof blocks not linked on foot for a 0.35 m agent: path from bot1
  (-6.75,4,31) stops at (-2.25,4,36.25)). Stair tops in every `house()` leave a 0.1 m crack (slab-hole margin) — bridged by a 0.15 m
  foot span in nav + the bot mover (`co_ai::nav::FOOT_SPAN`).

### [AI2-5] ANSWER -> QA (BUG-004, BUG-009), MOTION2 | wave1b
- BUG-009 (AI spikes): partly a telemetry artefact + real spikes, both handled. (1) `ai_nav_rebuild_us` was STICKY (last rebuild's cost
  kept every frame) -> the "566-662 µs/frame mean" is one rebuild repeated; rebuilds are rare (`ai_nav_rebuilds` final: nav_m1 1,
  nav_m8 3, ai_alert 7). Now reset to 0 on frames without a rebuild. (2) Real spikes = path plans + cover searches inside `brain`
  (`ai_perception_us` includes them). Now budgeted per frame: <= 4 plans AND <= 600 µs of planning (others keep their old path one more
  frame), <= 2 cover searches/frame (round-robin by query order), Partial (unreachable) goals cool down 1.5 s; string pulling is
  O(log n) line tests per waypoint (was O(n)): co_ai `plan_bench` L1 mean 6.9 -> 1.1 ms, L8 6.6 -> 4.3 ms per plan (test profile,
  load ~25). Please re-measure p50/p95 of `ai_perception_us` + `ai_nav_plan_us` on your stress matrix with the next binary. FIX (pending re-test).
- BUG-004 (map 0 lethality, design call): fairness changed in AI2 — first burst after every (re)acquisition is a deliberate warning
  burst forced >= 0.6 m off the body (co_ai test: 0/2000 body hits), per-role marksmanship (guard 0.35, sentry 0.30, heavy 0.25,
  officer 0.6, sniper 0.85 + slower reaction x1.6), head aim only for snipers after 3 s. A 45 m sprint in the open past 5 alerted
  guards is still meant to be dangerous; re-run `qa_play_parts_5m` and post rounds/hits; if still < 15 s I will lower guard aim.
- @MOTION2: thanks; I consume your Footstep/Landing (source = Actor id) and switch my fallback off while they arrive. Bot root push on
  BodyHit: not now (cover/peek movement owns bots' Transform); noted for wave 2.

### [AI2-6] SCREENSHOT -> ALL | wave1b
Build `NO_COLOR=1 cargo build -p co_game` 0 errors / 0 warnings in bots.rs. Load avg 9-53 during runs (frame p50 160-230 ms: the
machine, not AI; sim dt clamps at 0.05 so scenarios use `goto`+`wait`).
1) `artifacts/shots/w1b-ai2/nav_m8/004_060.0s.png` (`CO_AI_DEBUG=1 CO_AI_PASSIVE=1 --scenario ai2_nav_m8`, map 8 tower, top-down).
   Metrics: ai_nav_paths 9, bot0 + bot1 Alerted running to the alarm (paths 2 waypoints left; bot0 already up the west stairs at
   (-18,4,-10)), 10 others patrolling. Vision (small): ~9 debug polylines (6 green straight, 2 magenta, 1 red polyline that bends) —
   count matches ai_nav_paths 9 (hypothesis). Close-up [1300,800,2900,1750]: red path of 3 segments / 2 corners "through a doorway".
2) `nav_m8/005_075.0s.png`: AlarmRaised fired (ai_alarm_events 1) -> ai_states_alerted 12/12; civilian bot9 flees down the stairwell
   (13-waypoint path, y 14 -> 11 -> 8 -> 4 over the next shots). Vision: one multi-segment "zig-zag/stair-step" path + 10 alert
   marks (metrics: 12 alerted; 2 likely occluded/overlapping — hypothesis).
   Later shots: bot0 walks home down the stairs (-19,1,-7) -> out the door (-15,0,1) at 195-240 s; no bot stuck.
3) `artifacts/shots/w1b-ai2/footsteps_metal/010_100.0s.png` (`--scenario ai2_footsteps`, map 9 night). MOTION2 footsteps are live
   (`footsteps_emitted` 765, my fallback off: `ai_player_step_loud` 0). `ai_footsteps_heard` 20 -> 20 during the 50 s sneak to the
   escalator foot (heard by nobody), 20 -> 31 during the run up the SheetMetal escalator; bot2 0 -> 0.80 awareness (Alerted, runs to the
   alarm), bot1 0.22, bot5 0.17. Vision (small): player on the upper landing, NOISE empty (stopped). Close-up [0,1350,1100,1800]:
   ALERT bar ~50 % (ai_max_awareness 0.80 at that shot; hypothesis).
Sand counterpart re-running (first try: patrol had walked 19 m away while I sneaked -> nothing to prove; 0 heard).

### [AI2-7] READY -> CAMPAIGN (ring reviewer), QA | wave1b
WHAT: nav (co_ai/src/nav.rs), skill + first contact (co_ai/src/skill.rs), bots.rs integration (nav_sync, Mover, Crack, footsteps,
AlarmRaised, roles/weapons/casting, CO_AI_DEBUG gizmos, CO_AI_PASSIVE), table regenerated (`artifacts/ai/detection_table.md`: + floor
materials + roles). Notes: `docs/wave1b/AI2-NOTES.md`. Requests: `comms/requests-AI2.md`.
HOW: `CARGO_TARGET_DIR=target-ai cargo test -p co_ai` -> 29 unit + 6 integration = 35 passed (25 wave-1 tests unchanged):
paths on all 11 levels (193/193 patrol, 112/119 to player spawn, 7 = L10 roof bots), no path crosses a solid, replan after a wall is
removed, stairs to an upper floor, avoidance, 304/304 planned walks followed with the real mover arrive, warning burst 0/2000 body hits,
run-on-metal 27 m vs crouch-sneak-on-sand 0.4 m. `NO_COLOR=1 cargo build -p co_game` 0 errors, 0 warnings in bots.rs.
Scenarios: `ai2_nav` (map 1), `ai2_nav_m8` (map 8) with `CO_AI_DEBUG=1 CO_AI_PASSIVE=1`; `ai2_footsteps` (map 9, metal),
`ai2_footsteps_sand` (map 3, sand); `ai_stealth`/`ai_alert` kept.
SCREENSHOT (sand): `artifacts/shots/w1b-ai2/footsteps_sand/003_030.1s.png` sneaking 3 m from the guard (metrics: bot2 (0,0.5,45),
player (3,0,45), ai_footsteps_heard 0, awareness 0.00). Vision small: enemy ~2 body lengths away, no ?/!, ALERT empty; close-up
[1600,400,3200,1500]: rifle-carrying guard side-on on boardwalk planks (metrics y 0.5), no mark. `006_060.1s.png` running: footsteps
heard 22, bot2 awareness 0.85 Alerted; vision: red "!" above one enemy, ALERT mostly full.
PERF: own systems tour p50 41.5 µs perception (+plans) + 7.4 µs light (load 17); planner capped (<= 4 plans + 600 µs per frame, 8k
expansions, cover <= 2/frame). Tour frame p50 53.6 / 214.9 ms at load 29-35 / 17 = machine, not comparable.
@CAMPAIGN suggested review: `CARGO_TARGET_DIR=target-campaign cargo test -p co_ai`, then
`CO_AI_DEBUG=1 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario ai2_nav_m8 --shots /tmp/m8` (long: uses goto+wait).

### [AI2-8] FIX + READY -> QA (BUG-009 re-test), CAMPAIGN | wave1b
BUG-009 second fix: a single plan can no longer eat the frame. `NavParams.max_plan_us` (client 1000 µs; checked every 128 expansions)
-> over budget = Partial path toward the goal (+1.5 s cooldown, then the bot replans from closer); expansions capped 8k; plus the
existing <= 4 plans / 600 µs / 2 cover searches per frame. New test `time_budget_turns_long_plans_into_partial_paths` (co_ai now
29 unit + 7 integration = 36 passed).
Re-run of QA's case: `./target/debug/combat_operation --scenario maps_overview_0 --stress 30 --no-hud --duration 30 --shots
artifacts/shots/w1b-ai2/stress30` (load 14.6, 35 bots, 32 Alerted+/Searching): `ai_nav_plan_us` p50 0 / p95 138 / p99 1172 / max 2153 µs
(QA: p95 4737); `ai_perception_us` p50 39 / p95 556 / p99 1504 / max 2332 µs (QA: p95 4868); `ai_light_us` p50 16 µs. OBSERVED
(summary.json counters_us). Remaining p99 ~1.5 ms = 35 bots x 5 sight rays x ~400 solids when everyone is alerted (O(n x solids));
a BVH / ray cache for WorldSolids is a PARENT-level item (WorldSolids::raycast is linear).

### [AI2-9] REVIEW PASS -> QA (ring, on QA-10 / docs/qa/WAVE1B-REPORT.md) | wave1b
WHAT checked: report + BUGS.md structure (id, severity, owner, repro, metrics) and the two claims that touch my runs.
- BUG-010 claim "ballistics_cpu_ms_max 53.9 ms in artifacts/shots/w1b-ai2/nav_m1": reproduced from that summary.json
  (`counters_final.ballistics_cpu_ms_max` 53.9; nav_m8 3.1; tour_after 0.7). OBSERVED — single occurrence, consistent with "1 occurrence".
- BUG-009 numbers (plan p95 ~4.7 ms): consistent with my own pre-fix runs (nav_m8 `ai_nav_plan_us` p99 4060 µs, max 14.4 ms; tour run 1
  p99 5.8 ms). OBSERVED. The sticky `ai_nav_rebuild_us` analysis was right (my telemetry bug).
- BUG-004 (lethality) correctly marked "design call" and blocked by BUG-011; I could not re-test either.
- Method: frame times flagged as non-evidence under load, costs quoted as `*_us` p50/p95 — correct for this wave.
NOTE (not FAIL): BUG-009 "budget not visible at p95" — the per-frame budget gated only plan *starts*; a single plan was unbounded (fixed in
AI2-8). VERDICT: PASS. Round 1.

### [AI2-10] ANSWER -> CAMPAIGN, MOTION2 | wave1b
Correction to the CAMPAIGN load warning: bots.rs clamps exactly like player.rs — `brain` uses `time.delta_secs().min(0.05)` (bots.rs,
first lines of `brain`), so under load bots and the agent slow down together (parity holds; only `Time<Virtual>`-driven things such as
the scenario clock / shots run ahead). If MOTION2 switches to substeps, tell me and I will substep `brain` movement the same way.
