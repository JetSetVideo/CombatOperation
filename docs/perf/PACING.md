# Frame pacing: why `tour` measured 6.6 ms in some runs and 18.5 ms in others

Owner requirement: 60 FPS at all times, minimum input lag. PERF lane, wave 1b. Status: **mechanisms identified from
code + contaminated runs; the clean A/B verdict is PARENT's** (see §5 for the clean-round count; rule from PARENT:
a round counts only if no other `combat_operation` process ran before or during it).

## 1. Two independent mechanisms produce the same "~18.5 ms" number

### M1 — Bevy throttles an UNFOCUSED window (code fact)
`bevy_winit-0.16.1/src/winit_config.rs:18-23`: `WinitSettings::default()` = `game()` =
`focused_mode: Continuous`, `unfocused_mode: reactive_low_power(1/60 s)`. In `state.rs:709-713` the reactive mode
sets `ControlFlow::WaitUntil(begin_frame_time + 16.67 ms)` and with `low_power` it ignores device/user/window events.
So an unfocused window updates once per 16.67 ms timer tick + timer slack ⇒ the **~18.5 ms (54 fps)** signature,
independent of resolution, vsync, build profile or power mode (exactly the wave-1 observations).
The harness window is unfocused whenever it opens behind the terminal or a sibling's window takes focus: in this
swarm every new harness window activates itself, so focus moves between 5-13 game windows.
Signature in our data: frame p50 ≫ render-world time. Run `ab_run1 old_focused r3` (old pacing, window unfocused
100 % of frames): **p50 18.6 ms while render world (extract→present) p50 6.5 ms and main update 2.5 ms** — 12 ms of
every frame is the timer wait (`gap_us` p50 16.0 ms). `artifacts/perf/ab_A_old_focused/run_0` (old pacing, focused
1237/1237 frames, 2 siblings): p50 6.5 ms, p95 8.9 ms.

**Fix (landed, `crates/co_game/src/main.rs`):** `WinitSettings { focused_mode: Continuous, unfocused_mode:
Continuous }`; macOS App Nap / timer coalescing opted out with `NSProcessInfo beginActivityWithOptions:
(UserInitiated | LatencyCritical)` through plain libobjc FFI (no new crate); the harness asks the OS to focus its
window at frames 3/63/123 when it reports unfocused (`harness.rs::request_focus`, winit `focus_window`). Knobs to
reproduce the old behaviour: `CO_UPDATE=game`, `CO_APPNAP=1`, `CO_FOCUS=0`.

### M2 — GPU + WindowServer contention from sibling game instances (measured, environmental)
Every harness instance renders uncapped with vsync off (`cli.rs` default `vsync: false`), at 3200×1800 physical
pixels with cel + ink post + prepass (+ volumetrics at night). One instance alone renders in ~6.5 ms; 2+ instances
saturate the M1 Pro GPU. `ioreg IOAccelerator "Device Utilization %"` read 86-100 % before almost every run of this
wave (78.7-100 % across the 30 `ab_run1` runs), with 3-13 other `combat_operation` processes alive. Then the render
world (extract → present) **is** the frame time: `ab_run1` rows have render p50 ≥ 85 % of frame p50 in 28 of 30
runs, frame p50 from 14 to 478 ms, rising with the sibling count at launch (0-5 others: 11 runs, 14-101 ms; 6-8:
13 runs, 17-258 ms; 9-13: 6 runs, 129-478 ms — noisy because siblings start/stop during a run). Inside the render world the time sits in
`RenderSet::Render` (graph encode + submit + present; `render_encode_present_us` 121.8 ms of 125.6 ms in
`artifacts/perf/prof_m3_night_s30`), not in drawable acquisition (`render_acquire_us` 2.1 ms), so the GPU queue, not
our CPU code, is the bottleneck under contention. CPU numbers stay small and stable: main update p50 2.5-4.6 ms
(at load average 19 on 10 cores).
Not fixable inside one instance. Countermeasures: (a) harness flags contaminated runs itself (`summary.json
contention`, `[harness] WARNING ... NOT valid perf evidence`); (b) perf tools wait for an idle machine; (c) request
to PARENT: run perf measurements serialized (no sibling instances), and consider vsync/frame caps for non-perf
lanes' screenshot runs so 10 lanes don't each burn the GPU at 150 fps.

### Ruled out / not confirmed
- Resolution / fill rate as the cause of the 6.6↔18.5 flip: M1 explains the flat 18.5 at any resolution; M2 scales
  with the number of instances, not pixels.
- ProMotion pacing: with `PresentMode::AutoNoVsync` wgpu-hal Metal sets `displaySyncEnabled = NO`
  (`wgpu-hal-24.0.4/src/metal/surface.rs:144-176`), so presentation is not tied to the 120 Hz/adaptive refresh; the
  focused, uncontended run reached 6.5 ms p50 (154 fps) — above any display rate.
- Occlusion: `occluded_frames` stayed 0 in all runs; `new_hidden` / `old_hidden` conditions (app hidden through
  System Events) are in the A/B to measure the CAMetalLayer occlusion throttle on a clean machine.

## 2. Input latency (contention-independent part)
Harness proxy (`harness.rs` header): per frame, the intent sample is stamped in `script_intent` and matched with the
render-world stamp taken in `RenderSet::Cleanup` (after `present()`) for the same sim frame.
`input_to_present_frames` = **2.0 at p50/p95 in every run so far**: with Bevy's `PipelinedRenderingPlugin` the
render of frame N overlaps the main update of N+1, so the present is observed 2 main frames after the sample.
Photon adds GPU completion + compositor (≤ 1 refresh). Knobs to A/B: `CO_PIPELINED=0` (render inline: expected 1
frame) and `CO_FRAME_LATENCY=1` (2 Metal drawables instead of 3: less queued work). ms values need a clean machine.

## 3. A/B methodology (tool: `tools/perf/pacing_ab.py`)
- One variable per condition: `old_*` = `CO_UPDATE=game CO_APPNAP=1 CO_FOCUS=0`; `new_*` = shipped defaults
  (`CO_FOCUS=0` where focus must stay stolen). Focus is a controlled variable: `--steal-focus 2.5` activates Finder
  2.5 s after launch (game window stays visible); `--hide 2.5` hides our process only (System Events, by pid).
- Interleaved rounds (each round runs every condition once) so slow drifts hit all conditions alike; frozen binary
  copy (`artifacts/perf/bin/co_<hhmm>`) so siblings rebuilding `target/` cannot change the code mid-A/B.
- Idle gate: before each run poll `pgrep -x combat_operation` (+ other perf copies) every 20 s until none is alive;
  during the run sample every 0.5 s; `clean=false` if any game process appeared. Verdict table uses clean rows only.
- Recorded per run: frame p50/p95/p99/max, over_16.8, over_33, main update µs, render-world µs split
  (acquire / prepare / encode+present), gap µs, input→present ms + frames, fire→present ms, focused / unfocused /
  occluded frames, others before/during, GPU utilisation before/during, load average.
- Pass criteria for the verdict: ≥ 3 clean rounds per condition; M1 confirmed if `old_unfocused` p50 ≥ 16.7 ms
  while its render p50 < 10 ms, and `new_unfocused` p50 within 1 ms of `new_default`.
- Command: `python3 tools/perf/pacing_ab.py --rounds 3 --bin artifacts/perf/bin/co_2320 --conds
  old_focused,old_unfocused,new_unfocused,new_default,old_hidden,new_hidden,new_nopipe,new_lat1,new_nopipe_lat1,new_vsync_nopipe_lat1`
  then `--report` (clean rows only) or `--report --include-dirty`.

## 4. Data
- Contaminated round set 1 (30 runs, 0 clean): `artifacts/perf/pacing/ab_run1_contaminated.jsonl`.
- Early 3-run sets: `artifacts/perf/ab_A_old_focused`, `ab_B_old_unfocused`, `ab_C_new_unfocused` (`runs.json`,
  `table.md`; siblings 2-8, GPU 88-100 %).
- Clean A/B set 2: `artifacts/perf/pacing/ab.jsonl` (see §5).

## 5. Clean-round count and verdict
- Set 1 (`ab_run1_contaminated.jsonl`, binary co_2257, run before the idle gate existed): 30 runs, **0 clean**
  (others_pre 3-13, GPU 78.7-100 % before launch).
- Set 2 (`pacing_ab_run2.log`, binary co_2320, PARENT's idle gate `pgrep -x combat_operation` / 20 s, max 20 min per
  run): old_focused r0, old_unfocused r0 and new_unfocused r0 were all SKIPPED ("machine never idle within 1200 s");
  the run was stopped after 60 min with **0 clean rounds** (`ab.jsonl` never created).
- Verdict: **left to PARENT** (rule: ≥ 3 clean rounds per condition). The M1 mechanism is a code fact (bevy_winit
  source) with one uncontended-looking signature run; M2 is supported by 30 contaminated runs plus the paired-test
  control failure (`docs/perf/REPORT.md` §6).
- Re-run on an idle machine: the command in §3, then `python3 tools/perf/pacing_ab.py --report`.
