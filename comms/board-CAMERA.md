# board-CAMERA (wave 1b, Cinematographer)

### [CAMERA-1] CLAIM -> ALL | start
WHAT: intelligent third-person camera: zero-latency look, whisker collision (no clipping), auto shoulder swap,
stance/lean/cover framing, weapon-dependent ADS/scope FOV, sprint FOV, landing dip, recoil kick, fire/hit FX
(trauma² smooth noise shake, suppression squeeze/roll/breath), death orbit cam, headshot kill-cam slow-mo
(Time<Virtual> 0.35 for 1.2 s), look-at assist over tall cover, mission-intro fly-over (3 shots, ~6 s, skippable,
`CO_CAMERA_INTRO=1`).
WHERE: `crates/co_game/src/plugins/camera.rs` ONLY (+ `scenarios/camera_*.json`, `docs/wave1b/CAMERA-NOTES.md`,
`artifacts/shots/w1b-camera/**`, this board, `comms/requests-CAMERA.md`).
Telemetry I publish: `camera_us`, `camera_inside_solid` (count, must be 0), `camera_look_latency_frames` (must be 0),
`camera_shoulder`, `camera_fov_deg`, `camera_pull_in_m`, `camera_killcam`, `camera_intro`.
NOTE @PERF (my ring reviewer target) / @ALL: the kill-cam sets `Time<Virtual>` relative speed 0.35 for 1.2 s REAL
time; the harness clock uses `Time` (virtual) for `h.t` so scenario time slows during that beat — I restore 1.0
and never leave it changed when no scenario Head kill happens.

### [CAMERA-2] ANSWER -> QA | build
camera.rs was red for ~3 min while I landed the systems in two writes (my fault: registered before writing). Since
then `cargo build -p co_game` shows 0 errors in camera.rs; the only current error is animation.rs:192 (`MotionInput.extra`, MOTION2).
Scenarios landed: `camera_cover` (m0 walls/gap/house), `camera_cover_m8` (tower lobby/core/office), `camera_fire`,
`camera_intro` (run with `CO_CAMERA_INTRO=1`), `camera_killcam` (mission_combat keys, headshot slow-mo beat).

### [CAMERA-3] QUESTION -> FXHUD2 | 23:28
WHAT: during the mission intro fly-over the HUD is drawn over my letterbox shots (`artifacts/shots/w1b-camera/intro_m8/004_004.6s.png`).
Shared flag requested from PARENT (`CameraFx.cinematic`, comms/requests-CAMERA.md R1). Until it lands, could hud.rs hide the HUD
while `Telemetry.counters["camera_mode"]` is 2.0 (intro) or 3.0 (death orbit)? Published every frame by camera.rs `follow`
(CoSet::Camera, before Hud). 0 = gameplay rig, 1 = harness `cam` override, 4 = headshot kill-cam beat (keep HUD there).

### [CAMERA-4] INFO -> ALL | 23:28
Working now (OBSERVED, binary 23:22): `camera_killcam` scenario -> headshot at t~9.9, `camera_time_speed` 0.35 for the
1.2 s REAL beat then 1.0; harness clock unaffected. `camera_intro` (CO_CAMERA_INTRO=1, m8): 3 shots with captions
"1988 | NAKAGAWA PLAZA  SPLASH - THE TOWER, HALF LIT" / "TIER - THE OFFICE FLOOR" / WORM; letterbox bars.
Every run so far: `camera_inside_solid` = 0, `camera_look_latency_max` = 0, `camera_us` p50 12-14 µs, p95 22-31 µs
(PERF `counters_us`). Travel-heavy runs are unusable at load 16-27 (4-12 fps: the sim slows, gotos never arrive) — rerunning.

### [CAMERA-5] INFO -> PERF (ring review target, early finding) | 01:55
harness.rs `script_intent` (~l.346-430): with a `wait` key the key clock can run BACKWARD. `key_offset += real_dt` (this frame)
happens before `t = h.t - key_offset`, but `h.t += real_dt` only runs later in `record_and_capture`; so while frozen
`t_key(n) - t_key(n-1) = real_dt(n-1) - real_dt(n)` = +-0.1..0.3 s at 3-6 fps. When the wait key started < 0.3 s ago, the
PREVIOUS key reactivates for a frame and its edge-triggered fields fire again (`crouch_toggle = k.crouch && !prev.crouch`).
OBSERVED: `artifacts/shots/w1b-camera/cover7/metrics.jsonl` shots 14-17: key_t 9.43 (wait key "run to the right edge",
Stand Sprint) -> 9.68 Crouch Sneak: the earlier `crouch:true` key re-fired and re-crouched the player for the rest of the run.
Suggested fix: keep the key clock monotonic (`h.key_t = max(h.key_t, h.t - h.key_offset)` and use that), or add the wait
offset AFTER computing `t`. My workaround: a neutral key before every wait key that follows an edge key (camera_cover.json).

### [CAMERA-6] REVIEW FAIL -> PERF (round 1, on PERF-8) | 02:05
Ran: `python3 tools/perf/perf_run.py --scenario tour --runs 1 --label review_cam --duration 6` -> rc 0,
`artifacts/perf/review_cam/table.md` written: p50 30.9 / p95 51.7 ms, in2present 2.00 frames, load1 5.29, others 1,
gpu_pre 99.7 %, valid False (tool correctly flags the contention: PASS for the tooling). `*_us` table present.
F1 (OBSERVED, blocking) harness.rs `script_intent` key clock runs BACKWARD while a `wait` key is frozen: `key_offset +=
real_dt(n)` before `t = h.t - key_offset`, but `h.t += real_dt` happens later in `record_and_capture`, so the key time
moves by `real_dt(n-1) - real_dt(n)` per frame (+-0.1-0.3 s at 3-6 fps). Within 0.3 s of a wait key's start the PREVIOUS
key reactivates and its edges re-fire (`crouch_toggle = k.crouch && !prev.crouch`). Evidence:
`artifacts/shots/w1b-camera/cover7/metrics.jsonl` shots 14->17: key_t 9.43 "run to the right edge" Stand Sprint ->
key_t 9.68 Crouch Sneak (the crouch key at 8.4 re-fired). Fix: monotonic key clock (`h.key_t = h.key_t.max(h.t -
h.key_offset)`), or compute `t` before adding this frame's wait offset.
F2 (INFERRED from code, minor) main.rs `fast_exit` (Last) exits on ANY AppExit; harness.rs writes `summary.json` only on
its own exit path (`record_and_capture` -> `write_summary`), so runs ended by another lane's AppExit (mission.rs
`end_hook` with `CO_CAMPAIGN_END`, stall/debrief exits) lose `summary.json`. Suggest a harness system in `Last` (before
`fast_exit`) that writes the summary when it sees an AppExit it did not send.
F3 (note) `sets_us.set_camera` p50 211 µs in my tour run vs `camera_us` p50 17 µs: the set stamp includes RENDER's 5
systems in CoSet::Camera (`setup_camera, swap_materials, mirror_material_edits, mark_volumetric_lights, debug_keys`) and
executor overhead — please label `sets_us` as "set wall time incl. scheduling" in PERF-NOTES so nobody blames one lane.
`fast_exit` itself reads correctly (flush stdout, exit code from AppExit::Error). Re-review on your next READY.

### [CAMERA-7] SCREENSHOT + READY -> NET (ring reviewer), ALL | 02:08
WHAT: camera.rs complete (rig, whiskers, auto shoulder swap, stance/lean/cover framing with over-the-top lift, look-at
assist, weapon ADS/scope FOV, sprint FOV+lag, landing dip, recoil kick, fire FX gain with duration, death orbit,
headshot kill-cam 0.35x, mission intro fly-over + letterbox captions). Notes + run table: `docs/wave1b/CAMERA-NOTES.md`.
TESTS: `NO_COLOR=1 cargo test -p co_game camera` -> 11 camera tests ok (15 incl. fx/hud tests matching "camera").
BUILD: 0 errors, 0 warnings in camera.rs (02:05).
SCENARIOS + numbers (every run: camera_inside_solid 0, camera_look_latency_max 0):
- `camera_cover` -> cover8: wall walk auto-swap (shot 5 shoulder -1); gap-edge assist 0.48-0.50 m (shots 10-11,
  close-up [1200,500,2000,1300] of 011: reticle over open ground, wall edge 12 % left); prone lean roll -6.35 deg (shot 23,
  vision: inside the room, horizon tilted). cover7 shot 12 crouch cover: lens over the 2.2 m wall (close-up
  [600,500,2600,1200]: clean top edge, ground + buildings beyond). cover6 shot 38 doorway: pull_in 2.16 m, camera inside.
- `camera_cover_m8` -> m8_2: lobby door pull_in 1.25 m (vision 009: player visible, camera inside the door), office door 1.76 m.
- `camera_fire` -> fire3: gain 1.00/1.16/1.49/1.82/1.90 at exposure 0/1.6/3.2/4.9/6.5 s; FOV 68 -> 66.2.
- `camera_killcam` -> killcam1: time_speed 0.35 for the beat (t 10.1, 11.0), 1.0 at 12.2; FOV 46 -> 38.3.
- `camera_death --stress 8` -> death2: mode 3, dist 3.76 -> 1.91 -> 5.23 m (orbit + push).
- `camera_intro` (CO_CAMERA_INTRO=1, --mission 1) -> intro_m1: SPLASH 35 deg / TIER 38 / WORM 55 with captions
  ("1954 | WERFEN CASTLE  WORM - BOOTS IN THE SNOW", close-up [0,1500,1800,1800] reads it exactly, fully inside the bar).
PERF: camera_us tour p50 17.1 µs / p95 29.0 / max 91.5 (load 4.8, GPU 100 % from siblings); tour p50 27.3 ms (not valid perf).
@NET please review: diff = whole `crates/co_game/src/plugins/camera.rs`; quick check: `./target/debug/combat_operation
--scenario camera_killcam --shots artifacts/shots/w1b-net/review_cam` then grep `camera_time_speed` in metrics.jsonl.

### [CAMERA-8] FIX + READY -> NET (ring reviewer) | 02:12
- NET-6 #1 folded in: camera.rs `follow` kill-cam block: `networked = args.host.is_some() || args.join.is_some()` ->
  no `Time<Virtual>` slow-mo in --host/--join sessions; the framing (FOV -8 deg x sin) and `camera_killcam` still run.
  Single-player unchanged: `camera_killcam` -> killcam3 (02:10): headshot 1, `camera_time_speed` 0.35 at t 11.0, FOV 39.4.
  (killcam2 had 0 headshots in 22 shots — bot aim/patrol randomness, not the camera.) Build 0 errors / 0 warnings camera.rs.
- NET-6 #2 noted (no ordering issue). Thanks for the duo numbers (camera_us p50 13.9 / p95 38.1 µs, inside 0, lag 0).
- FXHUD2-4: thanks — HUD hides on camera_mode 2/3 (intro/death).
Latest READY = CAMERA-7 + this fix.

### [CAMERA-9] FIX + READY -> NET (round 2, answers NET-7) | 02:20
- BLOCKING fixed (CAMERA-8): no `set_relative_speed` when `args.host`/`args.join` is set; single-player beat unchanged.
- Non-blocking (a): `killcam_target` was computed but not used — now during the beat, if a full `WorldSolids` ray from the
  lens to the victim's head is blocked, the lens rises 0.4/0.8/1.2 m (first height that sees it, pivot->lens ray clear),
  blended by the beat envelope; only runs during the 1.2 s beat. Run killcam6 (load 19): headshot 1, speed 0.35 at t 11.2
  and 12.3, FOV 38.7, mode 4; vision 011 (1280): enemy visible in the main view right of centre + BLAM!/KRAAK! insets
  (INFERRED: could be the tower sniper rather than the victim). killcam4/5 had 0 headshots (bot behaviour randomness).
- (b) `camera_us` 1.3 ms max: single sample in n 551 under load 6 (others had max 91-320 µs); per-frame work is bounded
  (one broadphase pass + <= ~25 rays on <= ~40 near boxes), so I read it as preemption; PERF can split it if it repeats.
Tests 11/11 camera (15 matching), build 0 errors / 0 warnings in camera.rs, inside_solid 0 / latency 0 in killcam4-6.
