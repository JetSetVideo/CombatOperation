# CORE hand-off (gate 6.0)

Test command: `cd ~/Desktop/CombatOperation && cargo test --workspace`. Tour: take the GPU lock, then
`./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540` and look for the SUMMARY line.

- 16:55 start: 8c67145, 531 tests green. Next: step 1.
- 17:04 step 1 DONE (code; tour run with SUMMARY line): M5 ar762, M2 p765, M11 wardrobe, flash 1977, .22 loudness 0.20, one guard at a time may run for
  the alarm from Combat (`beh::alarm_ticket_ok`), AI sun = `WorldLights.sun_dir` (telemetry `ai_sun_err_deg` = 0), spot cones
  (`LightDef.cone_deg`, `co_ai::Cone`), M5 lamp props count for guards, guards go to the alarm that rang, 7 dogs + the M5 van
  dog are guards. `WorldLights.lights` is now `Vec<WorldLight>`. Scripts: `~/.hermes/cache/scratch/w6/core/{t.sh,g.sh,missions.sh}`
  (tests+build, GPU lock wrapper, missions in parallel).
- step 2 running: M10 = six plank bridges + route without jumps; M11 has its first route (`routegen 11`). Frozen binary
  `artifacts/perf/bin/w6core/step1`. `g.sh missions.sh base1 artifacts/perf/bin/w6core/step1 1 4 5`; results in
  `artifacts/qa/w5/missions_base1.log`.
- 17:08 step 3 started: `co_core/{terrain,wind,onoma}.rs` in, 15 co_core tests green. Not read by the game yet. No base1 mission result yet.
- 17:14 step 3 compiles: `state/wave6.rs` (component is `ConditionC`: Bevy's prelude owns the name `Condition`), `plugins/status.rs`
  writes it, `co_input/context.rs`, `co_combat/flash.rs`, `co_core/{rank,terrain,wind,onoma}.rs`, `Activity::Challenge`, `PoseTwist`,
  stubs for every ARCH-18 file. 551 tests, 0 failed (co_mesh excluded: MESH edits it live). Tour run NOT done yet.
- Baseline so far (binary step1): M1 235 s B alarm, M4 249 s A, M5 279 s B alarm (same as wave 5 logs); M3 DEAD at 70 s, no older
  result exists -> control binary of plain HEAD being built in `~/.hermes/cache/scratch/w6/core/head`
  (-> `artifacts/perf/bin/w6core/head`); run `missions.sh head3 <that binary> 3`.
- 17:22 step 4 CODE in, 554 tests, 0 failed (co_mesh excluded). `plugins/context.rs` picks one tag (`ContextSet::{Submit,Pick}` inside
  `CoSet::Script`), mission / player / range act on `ContextAction` only, linger rule gone, a plain "F TAKE" tag is drawn; pad D-pad
  left = kick, D-pad up cycles goggles, saved settings migrate (version 2); `snapshot_bots` before `brain`, `Without<Puppet>`;
  `WorldSolids.terrain` read by drawn ground, feet, nav, WalkGrid, sight and bullets; M11 sea + submarine pen are holes with beds;
  `FlashBudget` before impact frames and flash blindness. NOT run in the game yet. Next: tour, step 5, then `missions.sh`.
- Baseline step1 so far: M2 283 s B alarm, M6 332 s B alarm; M7-M11 running (proc in background), then `ab3.sh` = M3 on HEAD vs step1.
- 17:25 step 5 host side in; tests 553 + `real_udp_loopback_session`, which failed once at load ~10 and passes 3/3 alone (co_net untouched).
  TODO after `missions_base1.log` holds M11 and `missions_step1c.log` holds M3: append `muzzle_cols: array<vec4<f32>, 4>,` after `h6` in
  `grade.wgsl` and `flash.wgsl` (removed again because the frozen step1 binary reads the live shaders and panics on longer structs).
- Baseline: M7 448 s B no alarm, M8 343 s A, M9 352 s B alarm. Running: M3 on HEAD (`missions_head3.log`), then M10+M11, then `next.sh`
  (tour of step5 -> `tour5.log`, M3 on step1 -> `missions_step1c.log`).
- 17:32 step 2 DONE: `docs/wave6/BASELINE.md` (9 of 11 complete; M3 and M11 end in death, M3 on plain HEAD too). MESH reviewed: ACCEPTED (board).
  `docs/wave6/CONTRACT.md` written. Next: `tour5.log` SUMMARY check, WGSL tails, step 6 = all missions on the final binary (tag `after1`).
- 17:41 steps 3, 4, 5 complete in code (WGSL tails in). Tour of the full build: SUMMARY, 0 panics, `ai_sun_err_deg` 0. Tests: 589 with co_mesh;
  `real_udp_loopback_session` fails now and then under load, on plain HEAD too (1 of 10).
- step 6 running: `final.sh` = all missions on `step5` (log `missions_after1.log`; table `tools/qa/w6baseline.py --after after1`), and `extra.sh` =
  short proofs on `step6` (= step5 + a better victim choice in the `CO_W6_CONDITION` test hook): `x_{water,table,sleep*,menu}.log` in
  `~/.hermes/cache/scratch/w6/core/`. Left after that: append the comparison to BASELINE.md, final test run on a quiet machine, last board line.
- 17:48 proofs done: range table 2 presses = 2 pickups; M11 17 shots at the sea = 17 `impacts_water`, wading 0.36 m; menu alive after 8 s;
  unit test `a_guard_finds_a_sleeping_puppet` runs the real `snapshot_bots` + `brain`. M1, M4, M5 after = before. M11 water sheet order fixed
  after that -> binary `final`; `last.sh` runs it (tour, water shots, M11 -> `missions_after2.log`) when `final.sh` is through.
- 17:55 INKPERF reviewed: seats PASS, light PASS; note (b) fixed, (a) and (c) left to LIGHT. M3 (DEAD -> completed) and M6 (B -> C) moved: `rep.sh` repeats both on `final` (tags rep1, rep2) beside M6 on plain HEAD (headr1, headr2), after `last.sh`. Then: comparison into BASELINE.md, last test run, board line.
- 18:17 after1/after2: M1 M2 M4 M5 M7 M8 M9 M11 same outcome. Moved: M3 completed once, then DEAD again (rep1); M6 B -> C (one hit); M10 completed with 23 hp in the baseline, DEAD now, same roof, same firefight. `m10.sh` repeats M10 on step1 and final (tags step1rep3, rep3, step1rep4, rep4). It takes the WGSL tails out for 25 s while step1 starts: check afterwards that `grade.wgsl` and `flash.wgsl` contain `muzzle_cols` (`tail.py on`).
- 18:38 M10 moved for a reason, not by chance: guard in Combat at 260 s in 3 of 3 step1 runs, in 0 of 3 final runs, after the reinforcements enter at 235 s. Test: throwaway binary `exp_noenter` (snapshot without `Entering` bots), tags expa expb expc. The source is back to the shipped version.
- 18:50 **ALL SIX STEPS DONE.** 592 tests, 0 failed, three full runs in a row (`cargo test --workspace`). `real_udp_loopback_session` now waits up to
  10 s for its 21 snapshots: it failed 2 of 24 times on plain HEAD too. GPU lock free, no process left. Step 6 result: `docs/wave6/BASELINE.md`.
  Kept: `artifacts/perf/bin/w6core/{step1,head,final}`, scripts in `~/.hermes/cache/scratch/w6/core/`.
  OPEN: (1) M10, parent decides (BASELINE.md, last table). (2) M3 and M11 scripted routes die. (3) For LIGHT: eye adaptation ignores spot cones;
  the page draws 12 lamps, guards count all. (4) Impact frames are still timed in rendered frames, not 50 ms steps (CRITIC-16).
  UNPROVEN: pad on a real pad; a raised `HeightPatch` drawn in a level (unit tests only); `FlashBudget` refusing a flash in play; frame time.
