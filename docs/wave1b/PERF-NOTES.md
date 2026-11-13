# PERF — wave 1b notes (Optimiser)

## What I built (file:line refs are to the current tree)
- `crates/co_game/src/main.rs`
  - `WinitSettings { focused_mode: Continuous, unfocused_mode: Continuous }` — removes Bevy's default
    `reactive_low_power(1/60 s)` throttle for unfocused windows (the 18.5 ms signature, see `docs/perf/PACING.md` M1).
  - `macos::disable_app_nap()` — `NSProcessInfo beginActivityWithOptions:(UserInitiated|LatencyCritical) reason:` via
    plain libobjc FFI (no new crate); token retained for the process lifetime.
  - `PacingConfig` resource (published in `summary.json.pacing`), A/B knobs: `CO_UPDATE=game`, `CO_APPNAP=1`,
    `CO_FOCUS=0`, `CO_PIPELINED=0` (disables `PipelinedRenderingPlugin`), `CO_FRAME_LATENCY=N`
    (`Window.desired_maximum_frame_latency`), `CO_FPS_CAP=N` (sleep-based cap for swarm screenshot runs),
    `CO_CLEAN_EXIT=1` (keep Bevy teardown).
  - `fast_exit` (Last): exit the process on `AppExit` with its code — fixes QA BUG-005 (wgpu teardown panic → rc 101).
- `crates/co_game/src/harness.rs` (all additive; existing keys unchanged)
  - Input-to-present proxy: `script_intent` stamps (sim_frame, µs); render world `extract_frame_mark`
    (ExtractSchedule) + `stamp_views` (after ManageViews) + `stamp_prepared` (after Prepare) + `stamp_present`
    (Cleanup, after `present()`); matched in `record_and_capture`. Outputs `input_to_present_ms/frames`,
    `fire_to_present_ms`, render split `render_acquire_us / render_prepare_us / render_encode_present_us`.
  - `main_update_us` (First→Last), `gap_us` (Last→next First), `sets_us` (wall time per CoSet via stamps between the
    chained sets + `first_to_update` + `post_update_to_last`), `counters_us` (every telemetry key ending `_us`,
    sampled per frame → mean/p50/p95/p99/max).
  - `window` (focused/unfocused/occluded frames), `request_focus` (winit `focus_window` at frames 3/63/123 when
    unfocused), `contention` (other game processes + Apple GPU utilisation at start/end, `valid_perf`, WARNING line).
  - Requests from siblings: `Key.wait`/`wait_max` (CAMPAIGN-3), `god` + `player.id` (QA-3), `weapon_key` 1-based +
    `slot` doc (QA BUG-002), key clock on sim time (QA BUG-006), exit waits for every PNG (`SHOTS_SAVED`).
- `tools/perf/` (python3 stdlib): `perf_run.py` (N runs → runs.json + table.md, machine sampling: load, sibling
  instances, GPU util, frontmost app; `--steal-focus`, `--hide`, `--quiet`, `--bin`), `perf_matrix.py` (11 maps ×
  day/night × stress 0/30 + Proving Ground HUD-off fastest case → MATRIX.md with clean-condition count),
  `pacing_ab.py` (interleaved A/B with the PARENT idle gate: `pgrep -x combat_operation` every 20 s, drop rounds where
  a sibling appeared), `paired_ab.py` (simultaneous paired runs: relative GPU cost under contention).
- Scenario `crates/co_game/scenarios/perf_sweep.json` (walk, sprint, aim + 2 trigger pulls, 360° pan; shots 6.5/11 s).

## How to see it
`python3 tools/perf/perf_run.py --scenario tour --runs 3 --label x` → `artifacts/perf/x/table.md`.
`python3 tools/perf/perf_matrix.py --label idle1 --runs 3` (PARENT, idle machine) → `artifacts/perf/matrix-idle1/MATRIX.md`.

## Numbers, gaps, requests
See `docs/perf/REPORT.md`, `docs/perf/PACING.md`, `comms/requests-PERF.md`.
