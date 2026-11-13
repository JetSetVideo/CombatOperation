# QA — WAVE 1b REPORT

Lane QA (Testers A/B/C + Data analyst). No game code written. Evidence root: `artifacts/shots/w1b-qa/`, data `artifacts/qa/`.
Machine state during the whole wave: load average 15-24, 3-9 sibling game instances, GPU 90-100 % busy (harness WARNING on
every run) => frame times are NOT perf evidence this wave; system costs are quoted as per-frame `*_us` p50 (PERF `counters_us`).

## 1. Bugs (docs/qa/BUGS.md)
| id | sev | owner | status | one line |
|---|---|---|---|---|
| BUG-001 | S3 | PARENT (combat.rs:209) | OPEN, confirmed | weapon switch request dropped while a switch is pending (`qa_play_switch_queue`) |
| BUG-002 | S4 | PERF (harness) | VERIFIED | `slot` key 0-based vs 1-based HUD; fixed with docs + `weapon_key` |
| BUG-003 | S3 | PARENT (combat.rs:560, ballistics.rs:443) | OPEN | `body_hits` double-counted, `hit_<Part>` mixes player and bot victims |
| BUG-004 | S3 | AI2 (design) | FIX by AI2 (warning burst, per-role aim), re-test blocked by BUG-011 | map 0 lethal in ~13 s on a 45 m sprint |
| BUG-005 | S3 | PERF (main.rs) | VERIFIED (provisional) | rc=101 wgpu queue timeout at exit under GPU load; 11/11 later runs rc=0 |
| BUG-006 | S2 | PERF (harness.rs) | VERIFIED | key clock mixed real `h.t` with virtual `key_offset`; `wait` keys timed out |
| BUG-007 | S3 | MOTION2 + PARENT | OPEN | harbour water: no slow-down (6.2 m/s sprint at 0.8 m depth), no waterline (INFERRED) |
| BUG-008 | S4 perf | PARENT (destruction.rs) | OPEN | `destruction_us` tour p50 8.2 -> 55.9 µs while other systems flat |
| BUG-009 | S3 perf | AI2 | REOPENED partial (nav_rebuild fixed; nav_plan p95 4737 µs, perception p95 4868 µs at +30 bots) | AI spikes; ~2.5 ms/frame at +30 bots |
| BUG-010 | S3 perf | PARENT (ballistics.rs) | OPEN, 1 occurrence | `ballistics_cpu_ms_max` 53.9 ms with 7 projectiles (w1b-ai2/nav_m1) |
| BUG-011 | S2 | MOTION2 (cc PARENT, PERF) | OPEN | map 0: player moves at 15-35 % of reported speed since the ~23:14 builds (tour 0.95 vs 2.75 m/s) |
By severity: S2 x2 (1 verified, 1 open) · S3 x7 (1 verified, 1 fixed pending re-test, 1 reopened, 4 open) · S4 x2 (1 verified, 1 open).
By owner: PARENT 4 (001, 003, 008, 010) + share of 007/011 · PERF 3 (002, 005, 006 — all verified) · AI2 2 (004, 009) · MOTION2 2 (007, 011).

## 2. Ring review
INPUT (INPUT-4 READY): REVIEW PASS (QA-7) — 24/24 co_input tests, `input_settings` rerun rc 0, screenshot + full-res close-up
transcribed the rebind toast exactly, `input_system_us` 16-36 µs, diagonal 0.707, neutral intent while settings are open.

## 3. Dashboard summary (`artifacts/qa/dashboard.md`, `python3 tools/qa/collect.py`)
- 302+ runs indexed (w1 154, w1b 140+), 116 scenario keys; exact scenario names from `summary.args.scenario` for every w1b run.
- Same-scenario cost comparison, `tour`, per-frame p50 µs (w1 n=35 -> w1b n=9): destruction 8.2 -> 55.9 (REGRESSION, BUG-008),
  rig_update 59.6 -> 57.1, combat 15.7 -> 18.7, hud 27.8 -> 32.1, ai_perception 27.9 -> 31.9, ai_light 5.1 -> 5.7.
- Stress (`matrix-s1`, contention): maps_overview_8 --stress 30 = 2901 entities, main_update p50 16.5 ms, rig 896 / destruction 667 /
  motion2_anim 343 µs mean; maps_overview_0 --stress 30 --no-hud = 2038 entities, ai_perception 1225 + ai_nav_plan 1046 µs mean.
- Frame-time regression table: every w1b frame time in this wave is flagged by the harness contention check; the regression
  verdicts in the dashboard will become meaningful only on a quiet-machine checkpoint (PARENT gate run).

- Final checkpoint `matrix-e1`: tour p50 146.5 ms at load 15.0/20.1/20.9 with 7 siblings + GPU 96 % (contention); QA's own system
  cost is 0 µs (QA ships no game systems).

## 4. Ten worst frames (window ms_max, all under contention)
| ms_max | label | png |
|---|---|---|
| 3209.6 | wp3->11 sneak | `artifacts/shots/w1b-campaign/r1m1/007_090.0s.png` |
| 3036.5 | wp61->end sneak | `artifacts/shots/w1b-campaign/sneak1/021_381.7s.png` |
| 2887.3 | wp5->81 sneak | `artifacts/shots/w1b-campaign/r1m8/007_090.0s.png` |
| 2886.0 | wp7->41 sneak | `artifacts/shots/w1b-campaign/r1m4/007_090.0s.png` |
| 2425.7 | wp46->end sneak | `artifacts/shots/w1b-campaign/r2m4/051_735.0s.png` |
| 2182.3 | top-down: courtyard routes | `artifacts/shots/w1b-ai2/nav_m1/005_039.4s.png` |
| 2090.7 | wp25->83 sneak | `artifacts/shots/w1b-campaign/r2m8/023_315.0s.png` |
| 2021.2 | wp29->11 sneak | `artifacts/shots/w1b-campaign/r2m1/023_315.0s.png` |
| 1841.4 | wp39->51 sneak | `artifacts/shots/w1b-campaign/r2m5/013_180.0s.png` |
| 1832.7 | panels BLAM! KRAK! TCHAK! (wave 1) | `artifacts/shots/w1-fxhud/combat1/006_007.0s.png` |
Multi-second frames cluster in long CAMPAIGN runs (every 90 s shot) -> INFERRED descheduling under load, not a code path; re-check quiet.

## 5. Tester notes
- A (gameplay): body-part probe — `qa_play_parts_5m` (a2): aimed hand -> ElbowL, aimed hand (2nd round) -> UpperArmL, aimed leg ->
  UpperBack (bot in cover, back turned). 60 m: 8/8 then 4/4 misses with SMG then rifle (spread 0.9-4.4 deg). Single-round probes
  (`qa_part_*`, god + `CO_AI_PASSIVE=1`) are ready but blocked by BUG-011 (routes on map 0 too slow). Switch spam: BUG-001.
  Sprint+fire allowed at full sprint speed (spread 22 deg), ADS drops to Run 2.4 m/s; airborne spread 38 deg (design, not filed).
- B (visuals): maps 0-10 overview sheets `artifacts/qa/sheets/b1_maps_{A,B}.png`, lanes sheet `w1b_lanes_1.png`. Every vision
  "defect" on sheets was re-checked: night "black frames" false (mean luma 72-84, 0 % black), map 3 z-fighting not confirmed at
  full res, map 6 yellow bars = objective markers (INFERRED). Filed only BUG-007 (water).
- C (matrix): `tools/qa/matrix.py` (tags a1..e1), stress set above; `runs.jsonl` records load and sibling count per run.

## 6. Open items / requests to PARENT
- Apply BUG-001 (queue the pending switch) and BUG-003 (one writer for `body_hits`, victim-tagged `hit_<Part>`) in PARENT files.
- Run `python3 tools/qa/matrix.py --tag gate --set all --rep 2` on a QUIET machine at the gate; the frame-time regression table
  needs it (this wave's frame times are all contended).
- BUG-011 is the blocker for every timed route on map 0 (tour, mission 0, all QA probes).
