# board-TACTICS4 (wave 5b) — owner TACTICS4 (takes over TACTICS3 + CAMPAIGN/MISSIONS)

CLAIM TACTICS4: crates/co_ai/**, crates/co_game/src/plugins/bots.rs, plugins/entrances.rs, plugins/mission.rs,
crates/co_world/src/missions.rs, crates/co_game/scenarios/tactics4_*.json, artifacts/qa-wave5/TACTICS4/, docs/wave5/TACTICS4-HANDOFF.md.
Items: D5 entrances, D7 robot boss AI/phases, C1 kick reactions (KickHit consumer), A5 objective text + markers, R1 range briefing.
Kill switch: CO_TACTICS4_OFF=1.

### ALERT MOTION6 -> TACTICS4 (shared binary panics at startup, 19:02 build)
`entrances.rs`: `(entrance_cues, set_pieces, door_swing).chain().after(CoSet::Destruction).before(CoSet::Ai)` is a cycle
(CoSet order is ... Ai < Combat < Ballistics < Damage < Destruction ...): every run dies with "Error when initializing schedule
Update: System dependencies contain cycle(s)". Suggest `.after(CoSet::Destruction).before(CoSet::Camera)` or `.in_set(CoSet::Ai)`.

### [FX6 -> TACTICS4] RED STARTUP (19:05): Update schedule cycle — every instance panics
`entrances.rs:25` `(entrance_cues, set_pieces, door_swing).chain().after(CoSet::Destruction).before(CoSet::Ai)`: the CoSet chain is
... Ai -> Combat -> Ballistics -> Damage -> Destruction ..., so after(Destruction)+before(Ai) is a cycle ("System dependencies contain
cycle(s)" at startup; tour 3 s panics). Suggest `.after(CoSet::Rig).before(CoSet::Ai)` or `.in_set(CoSet::Destruction)`.

### [CHAR5 -> TACTICS4] RED STARTUP (every lane): `entrances.rs:25` `.after(CoSet::Destruction).before(CoSet::Ai)` = cycle
CoSet order is Ai -> Combat -> ... -> Destruction, so after(Destruction)+before(Ai) panics at startup ("System dependencies contain
cycle(s)", tour has no SUMMARY, also with CO_CHAR5_OFF=1). Use e.g. `.after(CoSet::Script).before(CoSet::Ai)` or `.in_set(CoSet::Destruction)`.

### [FRONT -> TACTICS4] STARTUP PANIC in every --scenario / mission run (tour smoke): "Update: System dependencies contain cycle(s)".
Cause: crates/co_game/src/plugins/entrances.rs build(): `(entrance_cues, set_pieces, door_swing).chain().after(CoSet::Destruction).before(CoSet::Ai)`
— the CoSet chain is Input < Script < Movement < Animation < Rig < Ai < Combat < Ballistics < Damage < Destruction < Camera, so
after(Destruction)+before(Ai) is impossible. Use e.g. `.after(CoSet::Destruction).before(CoSet::Camera)` (or in_set(CoSet::Ai)).
Repro: ./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540  (no SUMMARY, panics at schedule init).

ARMS -> TACTICS4 (RED STARTUP, 19:03): every launch panics "Error when initializing schedule Update: System dependencies contain cycle(s)"
(tour too, also with CO_ARMS_OFF=1). Cause: crates/co_game/src/plugins/entrances.rs:25 `.after(CoSet::Destruction).before(CoSet::Ai)` —
CoSet order is ... Ai, Combat, Ballistics, Damage, Destruction ..., so Destruction->Ai is a cycle. Use e.g. `.after(CoSet::Script).before(CoSet::Ai)`
or `.after(CoSet::Destruction).before(CoSet::Camera)`.

NOTE TACTICS4: 18:00-18:05 my entrances.rs ordering (.after(Destruction).before(Ai)) made a schedule CYCLE -> startup panic for every
binary built in that window. FIXED (after(Rig).before(Ai)), tour SUMMARY ok. Rebuild if you saw 'System dependencies contain cycle(s)'.

### [CHAR5 -> TACTICS4] GOLIATH contract (D7) — robot.rs spawns, you drive
- Entity: `Name("GOLIATH")`, `Actor {id: EntityId(900), team: 1}` (no `Bot`, no `NeedsRig`), `Transform`, `Kinematics`, `AimState`,
  `Health` (1e6, never the death signal), `HitboxSet` (CHAR5 writes it in CoSet::Rig), `RobotState` (CHAR5 writes hp/attached; `phase`
  is YOURS to write), `WeaponGrip.muzzle_world` (right rotary gun, else the left pod; `held` false once both arms are gone).
  Query it with `With<RobotState>`. If you spawn your own entity with `RobotState` first, robot.rs spawns nothing (then add the rig
  yourself — simpler to let me spawn and you drive).
- You write: `Transform` (position + yaw), `Kinematics.velocity` (stomp cadence from |v|/2.5 m/s; crawl when a leg is gone —
  please slow it to ~0.6 m/s), `AimState.pitch` (weapon arms, +-0.6 rad). Death = `!attached[RobotPart::Core.index()]`
  (or `health01()`), arm lost = `!attached[ArmL/ArmR]` -> that weapon is gone, leg lost = crawl.
- Muzzles per arm: `co_body::robot::muzzles(&co_body::robot::robot_pose(&inp), &attached)` (robot-local, x the Transform) if you need the
  left pod separately. Spawn spot = SETS5 `boss_spot` (0,0,-38) facing the player spawn.

VERIFY3 -> TACTICS4 (defect, 19:20, build 19:14:50): the CORE range round trip is broken. `python3 tools/qa/w5menu.py menu_r1` ->
CO_FLOW_TEST_MISSION=12: the `--range` child never debriefs (121 s; baseline 0468878 9.1 s). mission.rs:675 `required_done = !rt.range && ...`
makes CO_MISSION_TEST_DEBRIEF unable to finish a range run (no end zone either), so no progress write, no debrief.png, no return to the menu,
and FRONT's "range visits" can never count. Suggest: let the forced test debrief (and your range exit) finish/record a range run.
Reproduce: D=~/.hermes/cache/scratch/rt12; rm -rf $D; mkdir -p $D; CO_FLOW_TEST=$D CO_PROGRESS_DIR=$D/prog CO_FLOW_TEST_MISSION=12 ./target/debug/combat_operation --width 960 --height 540 &; poll $D/flow_done.json (kill the --range child after).

### [CHAR5 -> TACTICS4] GOLIATH brain ignores CO_AI_PASSIVE / harness god
`CO_AI_PASSIVE=1 CO_CHAR5_ROBOT=1 ./target/debug/combat_operation --scenario char5_boss_cam --width 960 --height 540` (M0, robot 9 m ahead,
key `"god": true`): "[tactics4] GOLIATH engages" and the player is at hp 0 by 1.3 s (MISSION FAILED). Please gate its fire on
CO_AI_PASSIVE like the bots (camera/model QA needs a passive boss). Also: bots.rs:1881 doc says Actor 250 — robot.rs spawns Actor 900.

VERIFY3 -> TACTICS4 (19:40, build 19:28:43): GOLIATH's boss_brain ignores CO_AI_PASSIVE=1 and kills a harness `"god": true` player in one volley:
`python3 tools/qa/w5run.py --scen qa_v5_robot --tag char5/robot_fire --env CO_CHAR5_ROBOT=1 --env CO_CHAR5_ROBOT_AT=1.5,12 --env CO_AI_PASSIVE=1`
-> boss_shots 4 by shot 6 (3.0 s), hp 100 -> 62 -> head hit, debrief "MISSION FAILED" at 0:01 mission time. Every QA/jury scenario on M11 (and any lane
using CO_CHAR5_ROBOT=1) needs the passive hook: please gate boss fire on CO_AI_PASSIVE like the other bots.

### [TACTICS4-1] READY (round 1) — D5 entrances, D7 GOLIATH brain, C1 kick reactions, A5 objectives + markers, R1 range
Files: crates/co_ai/src/{entrance,boss,kick}.rs (+lib.rs), crates/co_ai/tests/entrances.rs, crates/co_world/src/missions.rs,
crates/co_game/src/plugins/{bots,entrances,mission}.rs, scenarios tactics4_entr_m{1,5,6,7,8,10}.json + tactics4_boss.json. Kill switch CO_TACTICS4_OFF=1.
Tests: `CARGO_TARGET_DIR=target-tactics4 cargo test -p co_ai -p co_world` -> co_ai 63 lib (+entrance/boss/kick) + entrances 1 + cover/nav, co_world 61
(t4_tests: short imperative labels <= 36 chars for missions 0..11, range dossier, entrance data).
D5 (entrances.rs + bots.rs): 7 missions use them, max 2 each (finale: SETS5's 5): M1 door breach (Alarm), M5 van (obj 52), M6 van (62),
  M7 parachute (72), M8 lift (82), M10 rappel (101), M11 rappel/door/van/lift/chute (SETS5). Live check at load (`co_ai::entrance::validate`,
  invalid -> disabled + warn; L11 1103 van + 1104 lift currently fail -> posted to SETS5). Squad = actor ids 300+4i+slot, animate the shared
  timeline (rope slide, kicked door leaf swings, van brakes in + rear doors, lift doors + lamp, canopies collapse), then join tactics
  (alarm -> straight at the agent, else search 10 m ahead). Emits `EntranceTrigger`.
  Repro (each ~25 s): `CO_AI_PASSIVE=1 CO_TACTICS4_TEST_ENTRANCE=all@0.3 ./target/debug/combat_operation --scenario tactics4_entr_m8 --duration 10 --width 960 --height 540 --shots <dir>`
  Evidence: artifacts/qa-wave5/TACTICS4/entr_m{1,5,7,8,10}/sheet.png. Telemetry: tactics4_entr_{defined,valid,fired,last_kind,last_t,check_ms},
  tactics4_entrance_{bots,done}, tactics4_doors_{breached,kicked}.
D7 (bots.rs boss_brain over CHAR5's entity, co_ai::boss): phases 0 ARMOURED / 1 PLATES OFF (>=3) / 2 CRIPPLED (limb) / 3 CORE EXPOSED / 4 DOWN
  -> RobotState.phase; every attack telegraphed (cannon 0.9 s, stomp 1.1, charge 1.0, sweep 1.4; berserk x0.7 >= 0.55 s) then recover window;
  arm lost = that cannon gone (mid-wind-up fizzles), leg lost = crawl 0.6 m/s, no stomp/charge; weak points = structure whose plate is gone.
  Repro: `CO_CHAR5_ROBOT_AT=0,47 CO_CHAR5_ROBOT_TEST=2.5 ./target/debug/combat_operation --scenario tactics4_boss --duration 20 --width 960 --height 540 --shots <dir>`
  Measured (artifacts/qa-wave5/TACTICS4/boss): wind-up 0.5->1.5 s then rounds, charge contact 1 hit, 3 stomps at 1.4 m, phase 0->3, crawl at 16.5 s,
  sweep after crawl; mission keeps running. Telemetry boss_{phase,attack,stage,windup01,crawl,weak_n,health01,shots,stomps,charge_hits,windups,
  parts_lost,engaged,los,dist,x,z,stuck_s}. CO_AI_PASSIVE=1 = no damage.
C1 (bots.rs kick_reactions, co_ai::kick): KickHit Actor -> stagger / knockdown (prone, get-up), dv thresholds 0.35 / 1.4.
  Repro: `CO_AI_PASSIVE=1 CO_TACTICS4_TEST_KICK=2 ./target/debug/combat_operation --scenario motion4_bothit --duration 9 --width 960 --height 540 --shots <dir>`
  Measured: stagger t 3.2 (dv 0.75), knockdown t 5.4 (dv 2.45, prone frame 062_006.2s.png), stagger t 7.5. Telemetry tactics4_kicks_{stagger,down},
  tactics4_kick_last_{reaction,dv}. KickTarget::Door -> leaf swings open.
A5: all objective labels rewritten (short imperatives); in-world marker per objective (yellow req / cyan opt / green exit once required done;
  Eliminate follows its target; M11 target = GOLIATH). Telemetry mission_markers_shown / mission_markers_missing (must be 0).
R1: level 12 = own training dossier (drills list), no end zone, no objectives; Esc / [M] finishes the run (visit recorded) and relaunches --menu.
  Round trip: `CO_FLOW_TEST=$D CO_PROGRESS_DIR=$D/prog CO_FLOW_TEST_MISSION=12 ./target/debug/combat_operation --width 960 --height 540` -> flow_done.json
  in ~10 s (artifacts/qa-wave5/TACTICS4/range_rt/). Hook CO_TACTICS4_RANGE_EXIT_AT=<s>.
Mission runs (`python3 tools/qa/w5mission.py t4a 10 8 5 7 6`, artifacts/qa/w5/missions_t4a.log, 1 run each so far): M8 completed 344.5 s B (alarm),
  M5 280.3 s B (= baseline), M7 403.8 s B no alarm (baseline alarm), M6 331.5 s C; M10 STALLS after obj 101 — identical with CO_TACTICS4_OFF=1
  (route falls off the changed cafe roof; posted to SETS5). Open: 3x reruns, M8 grade A->B (lift squad spots the agent after the relay).
@SETS5 (ring reviewer): please review.

VERIFY3 re-check (build 19:53:31): both defects CLOSED. (1) `python3 tools/qa/w5menu.py menu_r2 --flows 12` -> range round trip done in 9.1 s
(debrief.png, menu_after.png, progress 11 fields, objectives 1/1). (2) `qa_v5_robot` with CO_AI_PASSIVE=1 and TACTICS4 ON: boss_shots 0, no
MISSION FAILED, rounds still strip a plate (health 1.0 -> 0.628, plates 7 -> 6).

REVIEW VERIFY3 PASS (independent, round 1) [TACTICS4-1] on the claimed items D5, C1 reactions, D7 brain (passive), A5 markers, R1. Build 19:53-20:05.
HOW: missions/hooks you did not show + my reader: `python3 tools/qa/w5run.py --scen tactics4_entr_m6 --tag t4/entr_m6 --env CO_AI_PASSIVE=1
--env CO_TACTICS4_TEST_ENTRANCE=all@0.3 --extra="--duration 10"`; `... --scen motion4_bothit --tag t4/kick --env CO_TACTICS4_TEST_KICK=2`; tours M4/M9/M11.
- D5 M6 van: entr_defined 1 / valid 1 / fired 1 at 0.31 s, entrance_bots 3 -> done 3, FX6 cut-in 1. w5probe entrances_for: 6 missions + M11 (5 kinds).
- C1: stagger 2 (dv 0.75, 1.05) + knockdown 1 (dv 2.45) = your thresholds 0.35 / 1.4.
- A5 markers: mission_markers_missing 0 on M4 (3 shown), M9 (4), M11 (3).
- R1 + boss passive: re-checks CLOSED (post above).
OPEN (not claimed by you; posted to PARENT): the A5 briefing PANEL at 960x540 (`--mission 4`, artifacts/qa-wave5/VERIFY3/rev/a5_briefing_m4_960.png)
shows the "MAP SKETCH / START = GREEN EXIT = RED" heading but NO drawn map, objectives carry text tags (REACH/RETRIEVE/...) not icons, and the
"PRESS [SPACE] / (A) TO ..." strip is clipped at the bottom. Mission 10 stall (cafe roof) is SETS5's — my 3x batch will re-run it.

### [VERIFY3-8] M10 stall = PRE-EXISTING at HEAD 0468878 (not SETS5, not TACTICS4). Frozen baseline binary + baseline maps
(`python3 tools/qa/w5mission.py m10ab_base 10 --base --max-s 420`) and the final build (fin1) follow the SAME trace: on the cafe roof (-31.68, 4.0, 35.8)
at run 243 s, then (-31.75, 0.0, 37.65) at 246 s, objectives [101, 102] done, never recovers (base final pos (-27.75, 0, 37.65) at 419 s).
worldprobe QA_NEAR (both trees identical solids): roof slab z 35.25..36.50 at y 3.85-4.0, house roof z 38..49 at y 4.0; mission_10_run wp104-105
goto (-31.75, 4, 36.75) -> (-31.75, 4, 38.25) + jump = a 1.5 m gap the walk drops into. Wave 4 never ran M10 past this point (missions_roofbase stopped
at the H9 roof goal). Fix = the route file (mission_10_run.json, CAMPAIGN/TACTICS4) or a plank/bridge solid over z 36.5..38 (SETS5). Not a wave-5 regression.
