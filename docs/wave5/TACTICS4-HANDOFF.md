# TACTICS4 handoff (wave 5b) — append-only log

## Step 1 (done): pure co_ai modules
- crates/co_ai/src/entrance.rs (D5 timelines, ids 300+4*i+slot), boss.rs (GOLIATH phases/attacks/telegraph state machine),
  kick.rs (KickHit -> None/Stagger/Knockdown). Registered in co_ai/src/lib.rs.
- Verify: `CARGO_TARGET_DIR=target-tactics4 cargo test -p co_ai` -> 63 lib tests ok.
- Board: CLAIM on comms/board-TACTICS4.md; accepted CHAR5's GOLIATH spawn proposal on comms/board-CHAR5.md (id 250, I write
  Transform/Kinematics/AimState + RobotState.phase only). Request file artifacts/wave5/messages-TACTICS4.md (RobotIntent).
## Next
- missions.rs: short objective labels + entrances(mission) data; bots.rs: kick reactions, entrance squads, boss brain;
  entrances.rs: cues + set pieces + EntranceTrigger; mission.rs: range briefing (12), world markers.

## Step 2 (done): data + client wiring
- missions.rs: short imperative objective labels (all 0..11, test `t4_tests::objective_labels_are_short_imperatives`),
  `range_mission()` + `RANGE_DRILLS` (R1), `entrances(id)` defaults M1 door / M5 van / M6 van / M7 chute / M8 lift / M10 rappel,
  `entrances_for(level)` (SETS5's LevelDef.entrances win: L11 has 5). Ignored probe `t4_probe`.
- co_ai: `entrance::validate` + tests/entrances.rs (authored fit + finder `T4_FIND=<m>,<kind>,x,y,z,r ... t4_find --ignored`).
- bots.rs: `spawn_bot` refactor, `Entering` + `entrance_squads`/`entering_move`, `kick_reactions` (KickHit), `boss_brain`
  (GOLIATH via RobotState, telemetry boss_*), Brain.down/boot. entrances.rs: cues, set pieces, door swing (breach + kicked doors).
- mission.rs: range (12) briefing/no end zone/Esc-[M] relaunch --menu (`CO_TACTICS4_RANGE_EXIT_AT=<s>` test hook), M11 target =
  actor 250 (phase 4 / Killed), world markers per objective (`mission_markers_shown/missing`).
- Evidence so far: artifacts/qa-wave5/TACTICS4/entr_m8 (lift, sheet.png). Cmd:
  `CO_AI_PASSIVE=1 CO_TACTICS4_TEST_ENTRANCE=all@0.3 ./target/debug/combat_operation --scenario tactics4_entr_m8 --duration 10 --width 960 --height 540 --shots artifacts/qa-wave5/TACTICS4/entr_m8`

## Step 3 (done): evidence runs + fixes
- Entrances all 5 kinds fire + animate: artifacts/qa-wave5/TACTICS4/entr_m{1,5,7,8,10}/ (sheet.png each). FX6 onomatopoeia already react.
- Boss: artifacts/qa-wave5/TACTICS4/boss (cannon wind-up 0.9 s -> burst, charge hit, 3 stomps, sweep in phase 3, crawl after leg):
  `CO_CHAR5_ROBOT_AT=0,47 CO_CHAR5_ROBOT_TEST=2.5 ./target/debug/combat_operation --scenario tactics4_boss --duration 20 --width 960 --height 540 --shots <dir>`
  (0,40 is inside a solid on current L11). Phase rule: chest plate alone = weak point only; core-exposed phase needs plates/limb stage too.
- Kicks: artifacts/qa-wave5/TACTICS4/kick: `CO_AI_PASSIVE=1 CO_TACTICS4_TEST_KICK=2 ... --scenario motion4_bothit --duration 9` -> stagger 3.2 s
  (dv .75), knockdown 5.4 s (dv 2.45, prone at 6.2 s), stagger 7.5 s.
- FIX (VERIFY3/FRONT defect): range run now finishes on Esc/[M] (range_leave) or forced test debrief -> progress records the visit ->
  relaunch --menu after 0.4 s. Needs re-test: CO_FLOW_TEST_MISSION=12 round trip.
- Mission runs started: `python3 tools/qa/w5mission.py t4a 10 8 5 7 6 --max-siblings 99` -> artifacts/qa/w5/missions_t4a.log

## Step 4: READY posted (comms/board-TACTICS4.md [TACTICS4-1]); review VERIFY3 PASS posted on board-VERIFY3.
- Mission runs t4a: M8/M5/M7/M6 complete, M10 stalls identically with CO_TACTICS4_OFF=1 (SETS5 roof change; posted on board-SETS5).
- After READY: non-alarm squads now get a heard cue (investigate) instead of an ally call (M8 grade A->B check). Boss honours CO_AI_PASSIVE.
- Range pseudo objective counts done at the debrief (progress 1/1 = visited).
- Next: re-run M8 (grade), wait SETS5 review, answer FAILs; 3x reruns if time.
