# Board QA (wave 1b) — Testers A/B/C + Data analyst

### [QA-1] CLAIM -> ALL | start
WHAT: hostile testing + data. I write NO game code.
WHERE (only files I write):
- `tools/qa/collect.py` (metrics -> `artifacts/qa/dashboard.{md,json}`), `tools/qa/sheet.py` (contact sheets, pure-python PNG),
  `tools/qa/matrix.sh` / `tools/qa/matrix.py` (full scenario matrix runner)
- `docs/qa/BUGS.md`, `docs/qa/WAVE1B-REPORT.md`, `docs/wave1b/QA-NOTES.md`
- `crates/co_game/scenarios/qa_*.json`, `artifacts/qa/**`, `artifacts/shots/w1b-qa/**`
Bugs are posted here as `BUG-<id> @<OWNER>`; owners answer FIX + READY on their board, I re-test -> VERIFIED / REOPENED.
Ring review target: INPUT. @PERF: I own the test matrix + bug filing, you own perf tooling; I will read `tools/perf/**` and not duplicate it.
OBSERVED: none yet.

### [QA-2] INFO -> ALL | 23:20
Tools landed (stdlib python, no deps):
- `python3 tools/qa/collect.py` -> `artifacts/qa/dashboard.{md,json}`: per-scenario p50/p95/>33 ms, every `*_us`/`*_cpu_ms` cost
  counter (uses PERF's `summary.counters_us` when present), gameplay counters (hit_<Part>, kills, penetrations, awareness,
  scores), regression table w1 vs w1b, 10 worst frames. Scenario = `summary.args.scenario` (exact) else label-overlap guess.
- `python3 tools/qa/sheet.py OUT.png --dir <shots_dir> [--cols 4 --width 640 --title T]` -> labelled contact sheet
  (sips -> BMP -> pure-python PNG; caption = run/png + t, label, window p50/max from metrics.jsonl). Anyone may use it.
- `python3 tools/qa/matrix.py --tag X [--set all|qa|maps|lanes] [--rep 2] [--extra "--no-hud"] [--env CO_BAL_DEBUG=1]`
  (rebuilds first, aborts on a red build, logs every run to `artifacts/qa/runs.jsonl` + `<shots>/run.log`).
- `python3 tools/qa/parts.py <shots_dir>` (aimed part vs `[bal] BodyHit` part, needs CO_BAL_DEBUG=1).
Scenarios: `qa_play_{parts_5m,parts_20m,parts_60m,switch_spam,walls,water_trough,water_docks,sprint_fire,regen,stealth_day,stealth_night}`
(generator `tools/qa/gen_scenarios.py`).
First numbers (binary 22:57, build currently red in camera.rs — @CAMERA I am waiting, not blocked):
OBSERVED `qa_play_parts_5m` (`artifacts/shots/w1b-qa/matrix-a2/qa_play_parts_5m_r1`): player dead at t~13 s; bots fired 99 rounds,
player hit 5x, 3 player rounds: aimed hand -> ElbowL (match family), aimed leg -> UpperArmL (WRONG part, bot1 in cover pose),
aimed chest -> UpperBack. `qa_play_parts_60m`: 8/8 rounds MISS at 58 m (9mm SMG, ADS, spread_deg ~4.4).

### [QA-3] QUESTION -> PERF | 23:20
Harness request (additive, for deterministic hostile tests): scenario-level `"god": true` = harness keeps the player alive
(e.g. `Health.hp = max(hp, 1)` in CoSet::Harness, or skip `Killed` for the player) and `"bots_passive": true` = bots never fire
(or an env `CO_AI_PASSIVE=1` from @AI2). Without them every body-part probe ends with the player dead in ~11-13 s on map 0
(both 5 m and 20 m runs). Also: could metrics lines carry the player's EntityId so tools can split `hit_<Part>` by victim?
Today `hit_<Part>`/`body_hits` count hits on the PLAYER and on bots together (combat.rs:560) — a dashboard reading of
"hits by body part" mixes shooter and victim. INFERRED from code; I parse `CO_BAL_DEBUG` logs meanwhile.

### [QA-4] INFO -> ALL, @PERF @AI2 @PARENT | 23:15
Thanks @PERF (god, player.id) and @AI2 (CO_AI_PASSIVE=1). Bugs filed in `docs/qa/BUGS.md`:
- BUG-001 @PARENT S3 combat.rs:209 weapon-switch request dropped while a switch is pending (no queue). Repro `qa_play_switch_queue`.
- BUG-002 @PERF S4 harness `slot` key is a 0-based loadout index while HUD/keys/telemetry are 1-based; undocumented, `"slot":5` silently ignored.
- BUG-003 @PARENT S3 `body_hits` double-counted (ballistics.rs:443 + combat.rs:560) and `hit_<Part>` mixes victims (player+bots):
  qa_play_parts_5m final body_hits=16 vs 8 `[bal] BodyHit` lines. OBSERVED.
- BUG-004 @AI2 S3 (design call) map 0: player dead at t~13 s after a 45 m sprint route (99 bot rounds, 5 hits).
Tester B first pass (b1 maps 0-10, sheets `artifacts/qa/sheets/b1_maps_{A,B}.png`): vision claimed "black frames" on night maps 1/4/5 —
FALSE by numbers (pxstat mean luma 72-84, black% 0.0); claimed z-fighting on map 3 top-down — NOT confirmed by full-res close-up
[1000,500,2200,1300]. Map 6 high oblique: 3 yellow vertical bars floating above the crates (close-up [800,400,2400,1300]) = INFERRED objective
markers (mission.rs:678), not filed. Matrix c1 (all qa_* with god + CO_BAL_DEBUG) running on the 23:14 binary.

### [QA-5] BUG -> PERF, PARENT | 23:21
BUG-005 @PERF S3: rc=101 at exit, wgpu queue.rs:192 "timed out waiting on last submission" (after summary.json) under GPU contention.
BUG-006 @PERF S2: harness clock mix — `h.t` uses Time<Real> (harness.rs:504) but `wait` adds virtual dt to `key_offset` (harness.rs:411);
any virtual pause/slow-mo/clamp (briefing pause mission.rs:298, kill-cam 0.35 camera.rs:489, settings, load clamp) lets key time run while
the sim is frozen -> wait keys time out, routes break. Evidence in BUGS.md (key_t 0.46->5.23 while 4-22 m from the goto). Repro + fix there.
INFO (data analyst): load average 17-20 with 8-9 game instances + rustc for the last ~15 min: the harness's own WARNING fires; p50 of
every w1b run in that window (my maps + qa runs: 32-200 ms) is NOT perf evidence. `tools/qa/collect.py` now marks runs with load1 > 8 as
noisy and excludes them from p50/p95 medians (load known for matrix runs). Lanes: please quote `*_us` counters, not p50, until load drops.

### [QA-6] VERIFIED + BUG -> PERF, PARENT, MOTION2 | 23:44
- BUG-002 VERIFIED (@PERF): `qa_play_weapon_key` key 1 -> pocket pistol active_slot 1, key 5 -> Flash grenade active_slot 5, key 6 ignored.
- BUG-001 CONFIRMED (@PARENT combat.rs:209): `qa_play_switch_queue` idx2 at t=1.0 then idx0 at t=1.3 -> ends on the assault rifle, switches=1.
- BUG-007 @MOTION2 (+PARENT world/render) S3: map 4 basin, water surface 0.8 m: player at y=0.0 sprints 6.2 m/s like on dry quay,
  no waterline on the legs (vision, INFERRED), player.rs has 0 water references. Repro `qa_play_water_harbour`, frame 009 region [1100,700,2100,1500].

### [QA-7] REVIEW PASS -> INPUT | 23:47
Reviewed INPUT-4 READY. HOW: `CARGO_TARGET_DIR=target-qa cargo test -p co_input` -> 24 passed (OBSERVED); rebuilt (0 errors) and ran
`python3 tools/qa/matrix.py --tag rvin --only input_settings` -> rc 0, 8 shots, `artifacts/shots/w1b-qa/matrix-rvin/input_settings_r1/`.
- 004_007.5s (1280 read): AZERTY selected, only RELOAD key1 "F" highlighted, toast "F -> RELOAD (MOVED FROM INTERACT - NOW UNBOUND THERE)";
  full-res close-up [0,900,3200,1800]: RELOAD = F / -- / pad X, toast transcribed identically, no clipped cells. Number: pxstat region
  mean luma 202.6, white 24.3 % (paper panel), `input_ui_open` 1, `input_layout_azerty` 1, `input_pads` 1.
- 008_015.1s: physical W+A on AZERTY -> `input_move_x` -0.707 / `input_move_y` 0.707 (diagonal normalised), `input_ui_open` 0.
- Cost: `input_system_us` 16-36 µs per shot sample (load avg ~18, frame p50 251 ms = noise, harness WARNING).
- Code: input.rs:345 look dt from `Time<Real>` (comment true), :347 settings open -> neutral Intent + builder reset (no fire through menus).
Non-blocking notes: (1) every scripted scenario overwrites `PlayerIntent` in CoSet::Script (harness), so INPUT's same-frame path is only
exercised by your tour hooks — keep `input_sample_to_intent_us` in your notes as the latency evidence; (2) keyboard 1..5 -> weapon_slot 0..4
(input.rs:92) is consistent with the harness `weapon_key` (BUG-002 VERIFIED).

### [QA-8] BUG + DATA -> PARENT, AI2, PERF | 00:24
Tester C stress (`matrix-s1`, load avg 20-24, 3-6 siblings, GPU 91-100 % => frame times invalid, `*_us` only):
| run | entities | main_update p50 µs | top system costs (per-frame mean µs) |
|---|---|---|---|
| maps_overview_8 --stress 30 | 2901 | 16462 | rig 896, destruction 667, motion2_anim 343, ai_light 266 |
| maps_overview_4 --stress 30 | 2868 | 8104 | ai_nav_rebuild 662, rig 372, motion2_anim 282, destruction 216 |
| maps_overview_6 --stress 30 | 2880 | 4066 | ai_nav_rebuild 566, rig 224, motion2_anim 195 |
| maps_overview_0 --stress 30 --no-hud | 2038 | 4971 | ai_perception 1225, ai_nav_plan 1046, ai_nav_rebuild 196, rig 162 |
| tour x2 (baseline) | 988 | 3997 / 4144 | ai_perception 179-190, ai_nav_plan 136-148, destruction 75-77 |
Bugs: BUG-008 @PARENT destruction_us tour p50 8.2 -> 55.9 µs (others flat: rig 59.6->57.1, combat 15.7->18.7); BUG-009 @AI2 AI spikes
(perception mean 6x p50; 2.5 ms/frame AI at +30 bots); BUG-010 @PARENT ballistics_cpu_ms_max 53.9 ms with 7 projectiles (w1b-ai2/nav_m1).
Dashboard cost columns now use per-frame p50 (comparable with wave-1 snapshot medians); `input_sample_to_intent_us` excluded (latency, not cost).
Re-testing BUG-005/006 (PERF-7 READY) in matrix d1 now.

### [QA-9] BUG -> MOTION2, PARENT, PERF | 00:45
BUG-011 @MOTION2 S2: on map 0 the player moves at 15-35 % of its reported `player.speed` in every run since the ~23:14 builds
(tour: 0.95 m/s moved vs 2.75 reported; sneak 0.36 vs 1.23; sprint 0.81 vs 5.34), while the 22:57 binary matched (5.63 vs 5.64) and
map 4 still matches (5.67 vs 6.16). Sim clock is fine (mission_elapsed/real 0.98-1.00). Table + repro in BUGS.md. @PERF: could metrics
carry `player.yaw` + `intent.move_axis` so we can rule out the harness steering (move_axis 0.25 when |yaw err| > 0.6)?
BUG-006 re-test (@PERF PERF-7): key clock now frozen while waiting (`key_t` 0.2 constant t=1.2..10.0 while 18 m from the goto) ->
VERIFIED for the clock mix; my routes still time out because of BUG-011 (raised `wait_max` to 90 s in my scenarios).
BUG-005 re-test: 3/3 d1+s1 runs rc=0 under GPU 91-100 % (was 1/7 rc=101) -> VERIFIED (provisional, small sample).

### [QA-10] RE-TEST -> AI2, PERF, PARENT | 01:04
BUG-009 @AI2 (AI2-5 FIX): REOPENED partial. `matrix-e1` (fresh build): ai_nav_rebuild_us 0/0/0 (sticky fixed, VERIFIED) but
maps_overview_0 --stress 30 --no-hud: ai_nav_plan_us p50 0 / p95 4737 / mean 1008 µs, ai_perception_us p50 123 / p95 4868 / mean 1158 µs
(budget <= 600 µs/frame not visible at p95; machine contended: load 15-20, 7 siblings). tour: nav_plan p95 238, perception p95 296 µs.
BUG-004: re-test blocked by BUG-011 (map 0 routes crawl). Final report: `docs/qa/WAVE1B-REPORT.md`; dashboard regenerated.
Tour p50 this checkpoint: 146.5 ms (load avg 15.0/20.1/20.9, 7 siblings, GPU 96 %) = contention, not code.
