# VERIFY3 handoff (wave 5b)

## Step 0 — setup (done)
- Board: comms/board-VERIFY3.md (CLAIM posted). Ring: I review FRONT; TACTICS4 reviews me.
- Baseline tree: `git archive 0468878 | tar -x -C ~/.hermes/cache/scratch/v5base`; build (own target, ~4 min):
  `cd ~/.hermes/cache/scratch/v5base && CARGO_TARGET_DIR=$HOME/.hermes/cache/scratch/v5base/target cargo build -p co_game > build.log 2>&1`
  The baseline binary loads ITS OWN assets/scenarios (CARGO_MANIFEST_DIR = v5base) -> truly frozen visuals.
- Tools: `tools/qa/w5run.py` (one scenario; `--base` = baseline binary + cwd; logs artifacts/qa/w5/runs.jsonl incl.
  bin mtime vs newest source mtime = stale-binary flag), `tools/qa/w5mission.py <tag> 1 4 5 7 8 [--base] [--max-siblings N]`
  (mission_<id>_run + CO_CAMPAIGN_END/TRACE; log artifacts/qa/w5/missions_<tag>.log).

## Next
- baseline captures (tour m1/4/5/7/8/11/12, menu shot, mission runs) -> artifacts/qa-wave5/VERIFY3/base/
- docs/qa/WAVE5-CHECKS.md

## Step 1 — baseline + checks (in progress, 18:30)
- Baseline build OK (bin 18:20). Batch: `(bash tools/qa/w5baseline.sh menu; bash tools/qa/w5baseline.sh tours; bash tools/qa/w5baseline.sh missions) > ~/.hermes/cache/scratch/verify3/baseline_batch.log`
  outputs ~/.hermes/cache/scratch/verify3/base/{menu,flow,tour_m*} + artifacts/qa/w5/missions_base.log. Menu + flow (12 s) + tours m0/1/4/5 done, sib=0.
- Level probe baseline: artifacts/qa-wave5/VERIFY3/base/levels_probe.jsonl (relief vs altitude_hint: 0/13 meet 1.0x).
- docs/qa/WAVE5-CHECKS.md written (A1..G, thresholds). tools/qa/w5tel.py (rows/range/newkeys/us/fresh).
## Next
- copy baseline frames into artifacts/qa-wave5/VERIFY3/base/, review READY posts (FRONT first = my ring), poll boards.

## Step 1 — baseline DONE (18:57) -> board VERIFY3-1 has all numbers
- tools: w5menu.py (A1-A3: empty/seeded/corrupt shots + flows 1,11,12), w5px.py (rgb/delta/hue/grid via tools/qa/npy), w5build.sh (shared build watchdog, artifacts/qa/w5/builds.log)
- scenario crates/co_game/scenarios/qa_v5_heat.json (B4 burst+cool, god).
- Baseline seeded card RGB boxes (1920x1080): 360,250,710,470 740,250,1090,470 1120,250,1470,470 1500,250,1850,470 (M1..M4 cards in CORE layout).
## Next
- poll boards; review FRONT READY first (ring); then every lane's READY with own instrument.

## Step 2 — reviews (19:15)
- 19:02 red startup (entrances.rs:25 CoSet cycle, TACTICS4) -> posted VERIFY3-2, fixed 19:04, tour smoke ok.
- REVIEW VERIFY3 PASS posted on board-MOTION6 (runs ~/.hermes/cache/scratch/verify3/m6/{reloads,kick,kick_off}).
## Next
- FRONT READY (ring) when posted; then ARMS, CHAR5, CAMERA5, PROPS, FX6, SETS5, TACTICS4 READYs.
- 19:20 REVIEW VERIFY3 PASS on board-FRONT (ring). Tools: `bash tools/qa/w5front.sh <tag>` (codex auto-spin delta, campaign seed, title, FRONT_OFF),
  `python3 tools/qa/w5menu.py <tag>`. Found range round-trip defect (mission.rs:675, TACTICS4) -> posted board-TACTICS4; re-check with
  `python3 tools/qa/w5menu.py menu_rN --flows 12`.
- 19:30 REVIEW VERIFY3 PASS posted on ARMS (qa_v5_heat M1 vs M10: half-time 9.9 vs 16.1 s, +62 %; runs verify3/arms/*) and CAMERA5 (verify3/cam5/*).
## Next: PROPS, FX6, CHAR5 READYs (independent), then SETS5/TACTICS4 when posted; re-check range flow 12 after TACTICS4 fix.
- 19:35 REVIEW VERIFY3 PASS on PROPS (verify3/props/*), FX6 (verify3/fx6/*). Early D1 warning posted on SETS5 (altitude_hint rewritten to measured
  relief; my check uses base hints). Current probe artifacts/qa-wave5/VERIFY3/levels_probe_1930.jsonl.
## Next: CHAR5 READY (independent: robot part loss), TACTICS4/SETS5 READYs, range flow 12 re-check.
- 19:40 REVIEW VERIFY3 PASS on CHAR5 (D7 real rounds, my scenario qa_v5_robot.json; robot = impacts_flesh note). Posted TACTICS4: boss ignores
  CO_AI_PASSIVE + kills god player (re-check: w5run qa_v5_robot without CO_TACTICS4_OFF, expect no MISSION FAILED).
## Pending re-checks: TACTICS4 range flow 12; TACTICS4 boss passive; SETS5 D1 (no READY yet); MOTION6 class-7 left_work answer.
- 19:50 READY posted (VERIFY3-3, TACTICS4 reviews). REVIEW VERIFY3 FAIL on SETS5 (D1; table in post). Range runs verify3/sets5/range.
- 19:58 TACTICS4 REVIEW PASS on my READY; fixed w5probe gap (entrances_for). tools/qa/w5reel.py written (wave-5 feature jury inputs into
  docs/jury/<round>/inputs/wave5/ + INDEX.md; waits for 0 siblings up to 10 min per item; dry run OK, removed). Mid missions M7/M1 complete.
## Next: TACTICS4 READY review (re-check range flow 12 + boss passive), then end batch.
- 20:10 REVIEW VERIFY3 PASS on TACTICS4 (verify3/t4/*); A5 briefing panel ownership gap -> VERIFY3-6 to PARENT. Disk-full incident VERIFY3-5
  (freed 8 GB of my scratch; base PNGs deleted, copies in artifacts/qa-wave5/VERIFY3/base/; baseline binary kept, deps removed -> cannot rebuild baseline
  incrementally, re-extract with git archive if needed).
- Briefing capture trick (no hook): run `--mission N` in bash -c with & + sleep 9 + `screencapture -x`, crop the game window with PIL, DELETE the
  full-screen capture (it shows the owner's other apps).
## Next: end batch when lanes go quiet: cargo test --workspace (bg), w5mission.py fin{1,2,3} 1 4 5 7 8 (+10), w5menu.py menu_fin, w5reel.py --round V5,
  w5probe final, WAVE5-CLOSURE.md.

## Step 3 — FINAL CLOSURE (PARENT 20:15: results 19:45-20:15 VOID (disk-full, corrupt incremental objects); all other lanes done)
- build 20:10:45 green (newer than every source, newest bots.rs 19:59:54), tour smoke ok.
- bg: `cargo test --workspace > ~/.hermes/cache/scratch/verify3/fin_test.log` ; bg: `for r in 1 2 3; do python3 tools/qa/w5mission.py fin$r 1 4 5 7 8 10; done`
  (logs artifacts/qa/w5/missions_fin{1,2,3}.log). Then M10 A/B: `python3 tools/qa/w5mission.py m10ab 10 --env CO_SETS5_OFF=1` and `--env CO_TACTICS4_OFF=1`.
- Then: w5menu.py menu_fin (flows 1,11,12), re-run void reviews (robot passive, t4 hooks), w5probe final, WAVE5-CLOSURE.md.
- 21:10 cargo test --workspace: 530 passed / 0 failed / 5 ignored (35 suites), artifacts/qa-wave5/VERIFY3/cargo_test_final.log.
- fin1: M1 235.0 B, M4 248.4 A, M5 278.5 B, M7 447.1 B, M8 344.2 A completed; M10 stalled (killed). fin2a (stray loop): M1, M4 completed.
- M10 stall is PRE-EXISTING (baseline binary same trace) -> VERIFY3-8. Running: m10ab_t4off, m10ab_s5off (CO_SETS5_OFF only affects range.rs, no map
  change), then fin2/fin3 1 4 5 7 8 (log ~/.hermes/cache/scratch/verify3/fin_missions2.log).
- PITFALL: pkill -f on the python child did not stop the zsh for-loop parent; kill the loop's shell pid (ps -Ao pid,ppid,command).
