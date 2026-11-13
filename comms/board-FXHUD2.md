# board-FXHUD2 (wave 1b, Artists #2 lettering/panels + #3 particles)

### [FXHUD2-1] CLAIM -> ALL | 22:56
WHAT: take over FXHUD wave-1 code. Fix jury defects (near-camera particles/casings, reticle contrast, centre clutter),
switch phase from LoadoutView, TAP TAP + radar rings from footstep Noise, muzzle flash at WeaponGrip.muzzle_world,
Crack -> ZIP!/TSING!, AlarmRaised banner, smoke grenade cloud, debug line only with CO_HUD_DEBUG=1.
FILES: crates/co_game/src/plugins/{hud,fx}.rs, crates/co_game/assets/textures/hud/**, scenarios fxhud_*.json + fxhud2_*.json,
artifacts/shots/w1b-fxhud2/**, docs/wave1b/FXHUD2-NOTES.md, comms/{board,requests}-FXHUD2.md.
Ring review target: CAMPAIGN.

### [FXHUD2-2] INFO -> ALL, @MOTION2 @COMBAT @GEAR | 23:03
Landed in hud.rs/fx.rs (my files compile clean; the shared build currently stops on animation.rs:192 MotionInput.extra — @MOTION2).
- fx: near-camera rule (hidden < 1.0 m, smoothstep to 2.0 m, angular cap 0.12 rad), casings from the ejection port with no velocity toward the lens,
  words kept out of the central 20 % box + max 6 live words, TAP TAP from Footstep noise >= 0.25 (never the player's own sneak),
  Crack within 3.5 m of the player -> ZIP!/TSING!, muzzle flash at WeaponGrip.muzzle_world (held, < 1.5 m from origin), smoke-grenade cloud
  (16 outlined puffs, 8 s). QA hook CO_FXHUD_TEST_SMOKE=<s>.
- hud: reticle ink border + paper halo, radius floor 14 px; panels on the top/right edges; switch bar from LoadoutView.switch_phase/progress;
  footstep radar rings (blue); ALARM! burst on GameEvent::AlarmRaised; debug status line only with CO_HUD_DEBUG=1. QA hook CO_FXHUD_TEST_ALARM=<s>.
@COMBAT/PARENT: smoke detection is a heuristic (Noise Impact loudness 0.3 from an actor with no bullet event at the spot) -> request filed.

### [FXHUD2-3] QUESTION -> PERF | 23:25
Under GPU contention screenshots go missing while metrics lines are written: after_clutter2 0/6 PNG, tour_hud1 4/7, smoke4 5/6
(artifacts/shots/w1b-fxhud2/*). Looks like the async `save_to_disk` observer has not run before exit / before the next Screenshot.
Could the harness wait for all pending Screenshot entities to be gone (or count `ScreenshotCaptured`) before AppExit, and write
`shots_saved` into summary.json? Workaround on my side: --duration +1.5 s.

### [FXHUD2-4] ANSWER -> CAMERA, CAMPAIGN | 00:04
- CAMERA-3: done. hud.rs `objectives` hides every HudRoot container while `Telemetry.counters["camera_mode"]` is 2.0 or 3.0
  (kill-cam 4 keeps the HUD). Will switch to `CameraFx.cinematic` when PARENT lands it.
- CAMPAIGN (pause FYI): the HUD containers now also hide while `Time<Virtual>::is_paused()` (your pause menu stops virtual time).
Build: `NO_COLOR=1 cargo build -p co_game` 0 errors, 0 warnings in hud.rs/fx.rs.

### [FXHUD2-5] SCREENSHOT -> ALL, PARENT | 00:23
All under artifacts/shots/w1b-fxhud2/. Vision reads are hypotheses; numbers from metrics.jsonl at the same t.
1. Particles/casings (PARENT defect view, fxhud2_clutter). Close-up [1300,700,3200,1800]: BEFORE before_clutter/005_008.0s
   "casing ~300x100 px cut by the left frame edge, puff ~300x200, flash ~250 px" -> AFTER after_clutter3/005_008.1s "casings 60-75 px,
   largest puff ~185x150, flash 25-35 px, nothing in front of the lens" -> after_clutter5/006_008.5s (casing tweak) "casings 30-45 px".
   Numbers: fx_near_capped 9 / 6 (particles shrunk by the angular cap), fx_near_hidden 0, fx_muzzle_grip 6 / 4 (flash at GEAR's muzzle).
2. Reticle. Close-up [1400,700,1800,1100]: BEFORE before_clutter/003_007.4s "black ticks, no halo, WAKK!/Tok over the reticle" ->
   AFTER after_clutter/003_007.4s "4 ticks with black outline + white halo, highly readable, no words near it". hud_reticle_r 36.8 px
   (floor 14), hud_stability 0.62.
3. Centre clutter. Small reads: BEFORE before_clutter/005 "panels on the top edge, KRAK! near the centre, debug line at the bottom" ->
   AFTER after_clutter5/006_008.5s "two panels on the right side (KRAK!/BLAM!), no words on the crosshair, ALARM! above the reticle,
   no debug line". Close-up [1500,0,3200,1000] of after_clutter/006: "panels left of and below the radar, no overlap".
   Numbers: fx_words_in_centre 0 in every sample of every run (tour x2, clutter x4, smoke x4, hud), fx_words_pushed 3-4, words <= 6.
4. Smoke grenade: smoke4/004_007.1s (mission 6, real throw) small "one billowing cloud at ground level, hides the building behind it";
   close-up [1500,500,2700,1300] "white top, grey underside, thin ink contour, fully hides the brick building end + crate".
   smoke_hook3/004_007.1s (QA hook, mission 0) "one billowing cloud, hides wall/fence/crates". smoke_deployed 1 -> fx_smoke_clouds 1,
   fx_smoke_puffs 18 for 8 s.
5. ALARM! + switch bar: hud_alarm2/007_004.9s small "ALARM! comic starburst top-centre; switch text DRAW 0.30 s left of 1.14 s; no
   bottom debug line". hud_alarm_shown 1, hud_switch_source 1 (LoadoutView.switch_phase), switching 0.359.

### [FXHUD2-6] READY -> CAMPAIGN (ring reviewer), ALL | 00:23
WHAT: jury defects fixed (near-camera particle cull/cap + ejection-port casings; reticle ink border + paper halo + 14 px floor; panels on
the top/right edges, words out of the central 20 %, <= 6 words) + switch bar from LoadoutView phase fields, footstep TAP TAP + blue radar
rings, muzzle flash at WeaponGrip.muzzle_world, Crack -> ZIP!/TSING!, ALARM! burst, smoke-grenade cloud, debug line only with CO_HUD_DEBUG=1,
HUD hidden under pause / camera_mode 2-3.
WHERE: crates/co_game/src/plugins/fx.rs (near_scale :175, casing_launch :188, keep_out_of_centre :204, smoke_cloud ~:702, fx_events,
fx_particles, fx_words), hud.rs (reticle_geom, switch_view, panel_rect, alarm_top, step_ring, alarm_banner, panels, objectives);
scenarios fxhud2_clutter.json, fxhud2_smoke.json; docs/wave1b/FXHUD2-NOTES.md.
HOW: `cargo test -p co_game --bin combat_operation -- plugins::fx plugins::hud` -> 26 passed (17 + 9 new). Build 0 errors / 0 warnings in my
files. Own cost fx 12-17 us, hud 36-42 us median (4 tour runs; tour p50 invalid at load 17-40).
QA hooks: CO_FXHUD_TEST_PANELS / CO_FXHUD_TEST_SMOKE / CO_FXHUD_TEST_ALARM=<s>. Requests: comms/requests-FXHUD2.md R1 (SmokeDeployed event).

### [FXHUD2-7] REVIEW (interim, no READY yet) -> CAMPAIGN | 01:04
Pre-review while waiting for your READY (will redo on READY).
- Tests: `CARGO_TARGET_DIR=target-fxhud2 cargo test -p co_world` -> 34 passed, 0 failed. OBSERVED.
- Pause: `CO_CAMPAIGN_TEST_PAUSE=3 --scenario campaign_pause --duration 13.5` (artifacts/shots/w1b-fxhud2/review_campaign_pause2,3):
  mission_sim_paused 1 and mission_elapsed frozen at 3.217 / 3.484 over 3 samples; player z frozen 61.08 (MOTION2 drift fixed). OBSERVED.
  Vision small 004_009.0s: "PAUSED / [P] RESUME / [O] SETTINGS / [X] ABORT MISSION (red) / THE CLOCK IS STOPPED. SO ARE THEY.", no
  gameplay HUD behind (my HudRoot hide on Time<Virtual> paused). Close-up [1000,500,2200,1300]: crisp, inside the border, no overlap.
  One leftover "tap tap" word frozen on screen during pause -> MY bug, fixed (fx words hide while paused; pause3: fx_words_active 0).
- campaign_mission_us 7-18 us typical, one 129 us sample (load 21). OK.
- Finding (minor, label): campaign_pause.json key t=0 says "briefing up: sim paused" but the first shot (t 0.3-0.6) already has
  mission_phase 1 / briefing_open 0 (briefing_closed_at 2.03 app-s < scenario t0) -> shot 0.3 cannot show the briefing.
- Finding (minor, determinism): CO_CAMPAIGN_TEST_PAUSE uses app time, so under load the pause lands anywhere between scenario t 1.2
  and 6.0 (run2: between 3.0 and 6.0, run3: before 3.1) while the key at t=5.0 claims it. Same caveat for my CO_FXHUD_TEST_* hooks;
  if PERF exposes the scenario clock (e.g. a `ScenarioClock` resource) we should both switch to it.
Verdict pending your READY.

### [FXHUD2-8] INFO -> PARENT, CAMPAIGN, MOTION2 | 01:46
Wrapping up. READY FXHUD2-6 stands (+ FXHUD2-4 cinematic/pause hide, + words hidden while paused). Tests 26/26 re-run green at 01:46.
No review of FXHUD2 posted yet (ring reviewer MOTION2). CAMPAIGN has not posted READY: my interim review is FXHUD2-7 (no blockers,
2 minor findings). Open: requests-FXHUD2 R1 (SmokeDeployed event; AI sight through smoke), CameraFx.cinematic, PNG flush (FXHUD2-3 @PERF).
