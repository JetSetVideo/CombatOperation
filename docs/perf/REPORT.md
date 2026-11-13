# PERF REPORT — wave 1b (Optimiser)

**Bottom line:** I found and fixed the cause of the 18.5 ms runs (M1 below). No absolute frame-time number from this
wave is valid evidence. 3-13 sibling game instances kept the GPU 60-100 % busy for the whole wave: the idle gate
skipped every pacing A/B run for 60 min, so I have 0 clean rounds. Per PARENT's rule, the verdicts on frame time and
latency are left to the idle-machine runs, using the tools below. The CPU-side numbers (`*_us`, `sets_us`) are valid.
They show the main thread at ~4.3 ms p50 under load 15-60, so the CPU is not what blocks 60 FPS.

## 1. Pacing root cause (details: `docs/perf/PACING.md`)
- **M1, fixed:** Bevy's default `WinitSettings::game()` updates an UNFOCUSED window once per 16.67 ms timer
  (`reactive_low_power`). That timer plus ~2 ms of work gives the 18.5 ms, 54 fps signature. Signature run: p50
  18.6 ms while the render world took 6.5 ms and the main update 2.5 ms (`ab_run1 old_focused r3`, unfocused on 100 %
  of frames). Fix: main.rs now runs Continuous whether focused or not, turns App Nap off, and the harness asks for
  focus.
- **M2, environmental:** sibling instances share the GPU. In 28 of 30 runs, render-world time was ≥ 85 % of the frame
  time. Frame p50 was 6.5 ms with the machine to itself and 14-478 ms with 0-13 siblings. The harness now flags this
  itself (`summary.json.contention`, plus a WARNING line).

## 2. Matrix (slowest = 11 maps × day/night × stress 0/30; fastest = Proving Ground, HUD off)
- Tool: `python3 tools/perf/perf_matrix.py --label idle1 --runs 3` writes `artifacts/perf/matrix-idle1/MATRIX.md`
  with p50/p95/p99/max/over_16.8/over_33, main/render µs, input→present, the top `*_us` counters and a clean-condition
  count.
- This wave, contended, **not evidence** (smoke test of the tool, `artifacts/perf/matrix-smoke/MATRIX.md`,
  `matrix-smoke2/`):

| cond | level | p50 ms | p95 ms | main p50 µs | main p95 µs | others | load1 | valid |
|---|---|---|---|---|---|---|---|---|
| fastest_m0_day_s0_nohud | Proving Ground | 157.7 | 221.7 | 4892 | 40624 | 4 | 30.9 | False |
| m7_night_s0 | (m7) | 153.3 | 184.1 | 4533 | 7593 | 5 | 58.8 | False |
| m7_night_s30 | (m7) | 198.9 | 282.4 | 5393 | 32095 | 5 | 53.4 | False |

  Worst case so far is m7 night stress 30: p95 282 ms (contended). The worst condition and the p95 per condition
  wait for PARENT's idle run.

## 3. Input latency
- Proxy: intent sample → `present()` of the same sim frame (render-world stamp in `RenderSet::Cleanup`). Photon adds
  GPU completion plus at most one refresh.
- `input_to_present_frames` = **2.0 at p50 and p95 in every run** (that is the pipelined-rendering structure, and it
  does not depend on contention). The ms values are contended, e.g. 249 ms p50 at a 126 ms frame p50
  (`artifacts/perf/prof_m3_night_s30`). That is ≈ 2 frames, as the structure predicts.
- `fire_to_present_ms` (new: trigger-pull sample → present of that frame) was 296 ms mean, 353 ms max at a 126 ms
  frame p50 (`prof_m3_night_s30`, 2 pulls), i.e. 2-3 frames, contended. The existing `input_to_shot_ms` probe
  (trigger → `ShotFired`) was not re-checked this wave.
- Knobs for the idle A/B: `CO_PIPELINED=0` (expected: 1 frame), `CO_FRAME_LATENCY=1`, `--vsync`. The default flip is
  proposed in `comms/requests-PERF.md` P2.

## 4. CPU profile (median over 63 runs' p50/p95, `artifacts/perf/**/summary.json`; contended CPU, load 15-64)

| span / counter | p50 µs | p95 µs | owner |
|---|---|---|---|
| main update total (First→Last) | 4333 | 13961 | all |
| post_update_to_last (transforms, visibility, UI layout) | 1223 | 3331 | Bevy / rig pieces (GEAR P3) |
| set_ai | 672 | 1691 | AI2 |
| first_preupdate / fixed_main_loop (tour, 2 runs) | 421-455 / 944-1143 | 963-1594 / 1606-1884 | Bevy (fixed loop ~16×/frame at 260 ms frames) |
| set_rig / rig_update_us | 193 / 99 | 644 / 207 (883 at stress 30) | GEAR |
| set_camera | 171 | 711 | CAMERA |
| set_hud | 170 | 493 | FXHUD2 |
| destruction_us | 58 | 250 | PARENT/destruction |
| motion2_anim_us | 74 | 178 | MOTION2 |
| ai_nav_rebuild_us | 103 | 103 | AI2 (stale counter, P5) |
| PERF's own systems (set_script + set_harness) | 18 + 47 | 88 + 159 | PERF |

Requests with exact patches: `comms/requests-PERF.md` (P1 swarm GPU hygiene, P2 pipelining default, P3 rig LOD,
P4 GPU feature A/B, P5 AI counters, P6 INPUT head split).

## 5. Evidence (screenshot + numbers)
- `artifacts/shots/w1b-perf/prof_m3_night_s30_001.png` (Crab Key 1963, night, stress 30, t = 6.5 s; the window
  covering this shot had 50 frames at 7.6 fps, 42 bots alive, 2685 entities; metrics in
  `artifacts/perf/prof_m3_night_s30/run_0/metrics.jsonl`).
  - Vision on the 1280 px copy: the frame is complete with no missing regions or tearing; it is night; there are 5-7
    figures; the HUD is complete.
  - Vision close-up at region [1200,600,2000,1200]: crisp ink outlines; the reticle and "?" glyph are complete; no
    tearing, half-drawn frame or banding.
  - Read with the 7.6 fps number, contention lowers throughput only; frames are not corrupted. (Vision reads are
    hypotheses.)
- Exit / PNG fix: `artifacts/shots/w1b-perf/exit_test/` (rc = 0, PNG saved, 3 siblings, GPU 96 %).

## 6. Open items
- Clean A/B (`tools/perf/pacing_ab.py`): 0 clean rounds out of the attempted ones (machine never idle for 3 × 20 min).
  The verdict is PARENT's.
- GPU cost per render feature is unmeasured, because the paired method failed its controls (P4).
- The tour p50 with `uptime` load at the end of the wave is contended: 258 / 284 ms at load 21.4 / 17.6 with 7
  siblings (`artifacts/perf/prof_tour_head`).
