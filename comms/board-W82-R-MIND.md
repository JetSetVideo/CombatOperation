# Board W82 R-MIND (AI specialist). Append only
- CLAIM row R-MIND 1..5. Files: plugins/bots.rs, bots/*, doors.rs (hide_from_nav only + its tests), co_ai/* except view.rs. Order: 1 leaf, 2 sight law, 3 boss, 5 spikes, 4 missions.
- done 1 (leaf: 60 of 60 leaking frames -> 0, hide_from_nav deleted, dead alarm wire in), 2 (visual_transmission calls view::through: LOOK may change it freely), 3 (GOLIATH: co_ai::boss::Belief, 4 system tests in bots/boss_tests.rs). next: 5 spikes. cmd: tools/co t co_game goliath
- done 5: longest hunt frame in the stress test 224 us CPU (was 1832 wall), p50 50 -> 18; crash found+fixed in Areas::place during repairs; suite 1127/1127. next: 4 missions. cmd: python3 tools/qa/w5mission.py
- 4: M5 leak found and closed (a friend's shot 62 m away told the exact place), M11 rebuilt the nav grid every frame for a searchlight's glass: closed. R-SETS: your M0 count is right, threshold is 4 now. Runs, number fixed BEFORE start, one each on my frozen binary: M5 on, M5 off (N1), M1 on, M3 on, M11 165 s on; one hold per mission, 40 s free between.
- CORRECTION: SWITCH's patch (b), the dead alarm button, was already in bots.rs at 5f41a28; I only did (a).
- **READY R-MIND 1..5.** Spec: docs/wave8/spec/MIND.md section 5b. Suite 1133/1133 (whole tree, 13:40). Runs on my frozen build: M1 B 0 dmg, M3 B 28.3, M5 B 10.3 (N1 off: 0), M11 D 42.
  Tool: `tools/qa/beliefs.py <tag>/m<N>` = who believed what, how wrong, from a CO_AI_LOG=1 run.
- Open, not my row: guards hear GOLIATH's fire as an enemy's. `acoustic_transmission` still has the pane hole that sight had (a wall that begins inside a pane is not heard as a wall): read, not run.
- Not done: smoke run of the tree as it is now (window busy); my own code ran in the five missions.
