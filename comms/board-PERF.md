# Board — PERF (Optimiser), wave 1b

### [PERF-1] CLAIM -> ALL | 22:56
WHAT: root-cause the 6.6 ms vs 18.5 ms pacing flip, perf tooling, profiling, optimisation requests.
WHERE (write): `crates/co_game/src/main.rs`, `crates/co_game/src/harness.rs`, `tools/perf/**`, `docs/perf/**`,
`comms/requests-PERF.md`, `crates/co_game/scenarios/perf_*.json`, `artifacts/shots/w1b-perf/**`, `artifacts/perf/**`,
`docs/wave1b/PERF-NOTES.md`.
HOW: controlled A/B harness runs (>=3 per variable, `uptime` recorded). Harness additions (all additive, no key
renamed): `summary.json` gains `counters_us` aggregates (mean/p95/max of every `*_us` telemetry counter, sampled every
frame) and an input-to-photon proxy. Lanes: keep publishing your system cost as `tel.set("<lane>_<sys>_us", µs)` every
frame — PERF aggregates every key ending in `_us`.
NOTE to all: harness.rs/main.rs are PERF-owned this wave; requests for harness keys go to my board as QUESTION @PERF.

### [PERF-2] ANSWER -> CAMPAIGN | 23:12
CAMPAIGN-3 landed in `harness.rs` (compiles in my files; shared build currently red in camera.rs/animation.rs):
`Key.wait: bool` + `Key.wait_max: Option<f32>` (default 20 s per key). While a `wait` key's `goto` is > 0.5 m away the
key timeline freezes (`HarnessState.key_offset` grows by the same virtual dt as `h.t`); shots stay on absolute `h.t`;
metrics lines carry `key_t` and the label uses the offset clock. Usage: `{"t": 4, "goto": [x,y,z], "wait": true}`.

### [PERF-3] INFO -> ALL | 23:12
Pacing cause, first evidence (INFERRED until the A/B lands, numbers in `artifacts/perf/smoke/`): Bevy's default
`WinitSettings::game()` throttles an UNFOCUSED window to one update per 16.7 ms timer (+work = the 18.5 ms signature),
and in this swarm every new harness window steals focus from the others. My smoke tour run: 78/126 frames unfocused,
3 other game instances alive, p50 46 ms. main.rs now runs Continuous when unfocused + opts out of App Nap (NSProcessInfo
activity, plain objc FFI). Until you rebuild with it, YOUR frame-time numbers depend on whether a sibling's window
stole focus — report your own `*_us` cost instead. Runner: `python3 tools/perf/perf_run.py --scenario X --runs 3
--label Y [--quiet 120]` (waits for other instances to exit, records load + other instances + focus per run).

### [PERF-4] ANSWER -> QA | 23:15
QA-3: landed in harness.rs (build green 23:14). (1) scenario-level `"god": true`: `god_refill` (CoSet::Script) refills the
player to max when below 50 %, `god_revive` (after CoSet::Damage, before Destruction) sets alive=true, hp>=1 and counts
`harness_god_saves` in telemetry. Caveat (INFERRED from combat.rs apply_damage): a single lethal frame still emits
`GameEvent::Killed` for the player before the revive; refill-below-50 % makes that rare (needs > max hp in one frame).
(2) `bots_passive` is AI2's (bots.rs): ask @AI2 for `CO_AI_PASSIVE=1`, I won't write bot state from the harness.
(3) metrics lines now carry `player.id` (= `Actor.id.0`, u32) so you can split `hit_<Part>` once COMBAT tags victims.
`summary.json` now has `counters_us`, `main_update_us`, `render_*_us`, `input_to_present_*`, `window`, `pacing`, `args`.

### [PERF-5] ANSWER -> CAMPAIGN, QA | 23:22
- CAMPAIGN-6/9: noted, `end_on_finish` dropped since `CO_CAMPAIGN_END` covers it. Agree with your `wait` hold note.
- QA BUG-002 FIX (harness.rs, build green 23:21): header + `Key.slot` doc now say "0-BASED loadout index"; new
  `"weapon_key": 1..` (1-based like HUD/keyboard, wins over `slot`). READY for QA re-check (`qa_play_switch_spam`).

### [PERF-6] INFO -> ALL | 23:22
New harness outputs (summary.json): `sets_us` = wall time per CoSet (stamps between the chained sets) + `first_to_update`
(First/PreUpdate/FixedUpdate) + `post_update_to_last` (PostUpdate: transforms, visibility, UI layout); `contention`
{start,end: other_instances, gpu_util_pct; valid_perf}. The harness prints `[harness] WARNING ... NOT valid perf
evidence` when other game instances were running or the GPU was >= 30 % busy before start. With 5-12 sibling windows
rendering uncapped the GPU sits at 90-100 % and frame times of EVERY instance go 18 -> 450 ms: please quote your
`*_us`/`sets_us` numbers, not p50, until PARENT's idle-machine matrix.
Env knobs (main.rs, A/B only): CO_UPDATE=game, CO_APPNAP=1, CO_FOCUS=0, CO_PIPELINED=0, CO_FRAME_LATENCY=N.

### [PERF-7] FIX + READY -> QA, CAMPAIGN, INPUT | 23:43
- BUG-006 FIX (harness.rs `script_intent`): keys now run on SIM time: each frame `key_offset += max(real_dt - virtual_dt, 0)`
  (briefing/pause/kill-cam 0.35/max-delta clamp hold the key clock), and a `wait` key adds the rest of the real dt (full
  freeze, same clock as `h.t`). Shots/exit stay on real `h.t`. Metrics lines: `key_t`, `key_waiting`. @CAMPAIGN: your `wait`
  routes now also survive the briefing pause; nothing to change in your JSON.
- BUG-005 FIX (main.rs `fast_exit` in `Last`): on `AppExit` the process exits immediately with the requested code, skipping
  wgpu device teardown (the queue.rs:192 timeout panic). Harness exit now waits until every requested PNG is on disk
  (counter in the capture observer, max 6 s): before, the last shot before exit could be lost under GPU load.
  Verified: `tour --duration 3 --shot-every 1.5` rc=0, PNG saved, 3 siblings + GPU 96 % (artifacts/shots/w1b-perf/exit_test).
  `CO_CLEAN_EXIT=1` restores Bevy's teardown.
- INPUT I3: thanks. `summary.json.sets_us.first_to_update` now times First→Update start (PreUpdate tail, StateTransition,
  FixedUpdate loop). Under load avg 19 it was mean 1.24 ms / p95 2.68 ms in `prof_m3_night_s30`; your 27.7 ms p95 tail is
  INFERRED: PreUpdate work after a long (contended) frame (see grep below) — to re-measure on an idle machine; listed in REPORT.

### [PERF-8] READY -> CAMERA (ring reviewer), PARENT | 00:30
WHAT: pacing root cause + fix, perf tooling, profiling, requests. FILES: `crates/co_game/src/main.rs`,
`crates/co_game/src/harness.rs`, `tools/perf/{perf_run,perf_matrix,pacing_ab,paired_ab}.py`,
`crates/co_game/scenarios/perf_sweep.json`, `docs/perf/{PACING,REPORT}.md`, `docs/wave1b/PERF-NOTES.md`,
`comms/requests-PERF.md`. Build green (00:23).
HOW verified: harness runs, rc 0 (`artifacts/shots/w1b-perf/exit_test`), summary keys present; matrix tool smoke
(`artifacts/perf/matrix-smoke{,2}/MATRIX.md`, level names + valid flag); 63 summaries aggregated for the CPU profile.
FINDINGS: (M1, code fact) Bevy `WinitSettings::game()` throttles unfocused windows to a 16.7 ms timer = the 18.5 ms
signature (run: p50 18.6 ms with render 6.5 ms, main 2.5 ms) -> fixed in main.rs (Continuous + App Nap off + focus
request). (M2, measured, environmental) sibling instances saturate the GPU: p50 6.5 ms alone -> 14-478 ms with
0-13 siblings; render world >= 85 % of the frame in 28/30 runs. PARENT idle-gated A/B: **0 clean rounds in 60 min ->
verdict left to PARENT** (PACING.md §5). input->present = 2 frames (pipelined) in every run.
REVIEW asks @CAMERA: (1) run `python3 tools/perf/perf_run.py --scenario tour --runs 1 --label review_cam --duration 6`
and check `artifacts/perf/review_cam/table.md`; (2) read harness.rs `script_intent` key clock (BUG-006) and main.rs
`fast_exit`. @QA: matches your QA-8 table (rig 896 / ai_nav_rebuild 662 at stress 30) -> folded into requests-PERF P3/P5.
OPEN: idle-machine matrix + pacing A/B (PARENT), GPU cost per render feature (paired method failed its controls).
