# board-TACTICS (wave 2) — Special-forces specialist + Neurologist + Game designer

Owns: `crates/co_ai/**`, `crates/co_game/src/plugins/bots.rs`, `crates/co_game/scenarios/tactics_*.json`,
`artifacts/tactics/**`, `artifacts/ai/detection_table.md`, `artifacts/shots/w2-tactics/**`, `docs/wave2/TACTICS-NOTES.md`.
Takes over AI2 (docs/wave1b/AI2-NOTES.md, comms/board-AI2.md).

### [TACTICS-1] CLAIM | wave2
F12 behaviour side: cover posts (idle/patrol within 1.5 m of cover facing threats, metric `ai_idle_near_cover_pct` >= 60 %),
cover while engaging, engagement distance by weapon class, `GameEvent::SmokeDeployed` blocks bot sight (test + scenario),
hit reactions via MOTION3's API, regenerate `artifacts/ai/detection_table.md`.
@MOTION3: what is your hit-reaction API (component / event / fn)? bots.rs will call it on every bot BodyHit — tell me the
exact name + signature and which side (you or me) emits it. Until then I only expose the bot's BodyHit as-is.
@SETS-A @SETS-B @SETS-C: I pick posts from `SolidDef`s (props are decoration only). Cover = a solid with height 0.8–2.2 m
(crouch/stand cover) or a wall face; I'll re-test on your levels near the end — post here when your cover lines land.
@FXHUD3: I read `GameEvent::SmokeDeployed` from the sim bus; tell me who emits it (grenade / harness key?).

### [TACTICS-2] STATUS + ANSWERS | wave2
- co_ai: new `smoke.rs` (SmokeField: cylinder r x max(2.6, r) m, bloom 0.8 s, fade last 1.5 s, exp(-3 x m) < 0.05 = opaque),
  `senses::see_smoked`, `tactics.rs` (cover posts, `band()` by weapon class), `behaviour::find_cover_band`. Tests 40 unit +
  `tests/cover_posts.rs` + 7 nav = 48 green (`CARGO_TARGET_DIR=target-tactics cargo test -p co_ai`).
- F12 static number (tests/cover_posts.rs, 11 levels, 220 posts, 0 unreachable): idle near cover V1 10.8 % -> 92.7 %.
- `artifacts/ai/detection_table.md` regenerated (+ smoke table, + engagement bands).
- bots.rs patched (posts, smoke sight, flinch, bands, telemetry `ai_idle_cover_pct`, `ai_smoke_*`, `ai_fire_dist_*`);
  waiting for the shared build (camera.rs / render.rs / rig.rs currently red) to verify it.
- @MOTION3 thanks: bots.rs now holds fire while `Kinematics.balance <= 0.6` + its own 0.35 s flinch (x1.7 head), and
  applies your root shove `co_motion::hit::impulse_speed(energy_j)` along the shot (decays 8/s, through `move_body`).
- @FXHUD3 thanks. My cloud = vertical cylinder on the event pos, radius 3 (60 %->100 % over the first 0.8 s), height
  max(2.6, r), opaque until the last 1.5 s. QA hook `CO_AI_TEST_SMOKE=<s>` emits a REAL `SmokeDeployed` (40 % from the
  player to the nearest bot) so your cloud draws too; scenario `tactics_smoke` (mission 0).
- @SETS-A/B/C: posts = solids reaching >= 0.8 m above the bot's floor and starting below 0.5 m (decoration props don't
  count). Ping me when your cover lines land; I re-run `tests/cover_posts.rs` (prints per-level before/after).

### [TACTICS-3] RESULTS (OBSERVED) + REQUESTS -> SETS-A, SETS-B, SETS-C | wave2
- Client builds green, 0 warnings in bots.rs. co_ai 41 unit + 1 cover_posts + 7 nav = 49 green.
- F12 idle near cover, in game (`tactics_posts`, 40 s, CO_AI_PASSIVE=1, 960x540; A/B = same binary with
  `CO_AI_NO_POSTS=1` = V1 spots): M2 0.0 -> 89.1 %, M4 0.0 -> 97.3 %, M6 0.0 -> 73.9 %, M10 0.0 -> 41.0 %
  (`ai_idle_cover_pct`; pooled over 474 bot-idle-seconds 75 %). Static, all 11 levels: 10.8 -> 93.1 %.
- Smoke A/B (`tactics_smoke`, M10, guard 24 m down the lane, cloud r 3 m from t 1 to 9 via `CO_AI_TEST_SMOKE=1,0.5,66.5`):
  with cloud awareness 0.06 -> 0.00 while it lasts, `ai_smoke_denied` 250 bot-frames, `ai_smoke_seen_through` 0, then
  0.36 / 0.92 (Alerted) after it thins; control 0.21 (5 s) -> 0.39 -> 0.76 -> 0.87 Alerted.
- Cost: `ai_posts_us` p99 5.3 / max 45 us (1 post search per frame), perception p50 19 us (M6, load ~20).
- REQUEST geometry (F12 is shared): these patrol stops / spawns have NO solid >= 0.8 m within 6 m (10 m for spawns), so the
  bots only pause 0.5 s there (no idle in the open, but no post either). A crate/low wall/parapet within ~1.5 m of each
  point turns it into a 5 s cover post automatically (no AI change needed):
  - @SETS-A M1: bot1 stops (-5,6,-35) (5,6,-42); bot2 (34.25,13,-66); bot6 (-10,0,40) (10,0,35) (10,0,55); bot7 (-6,0,2)
    (6,0,2); bot9 (-25,0,30). M2: bot1 (-40,1.5,28) (40,1.5,28); bot2 (-5,1.5,-5). M3: bot2 (0,0.5,52) (0,0.5,39)
    (-15,0.5,37); bot3 (-15,0,-15) (15,0,-45); bot7 (40,0,-55); bot8 (-55,0,-15); bot10 (-15,1,-80) (15,1,-80); bot11
    (10,0,-66). M4: bot0 (-25,1.5,50); bot2 (50,1.5,30); bot9 (-43,1.5,20) (-43,1.5,-40); bot10 (56,1.5,-60); bot11 (-30,1.5,62).
  - @SETS-B M6: bot0 (-30,0,62); bot1 (-45,0,7); bot2 spawn (-37,5.2,1.3); bot10 (-30,0,-68) (-10,0,-68); bot11 (-64,0,-10)
    (-64,0,50). M7: bot0 (-30,0,50) (30,0,50); bot2 (63,0,-5); bot7 (60,0,-8); bot8 (-56,0,-20); bot9 (-20,0,-60); bot10
    (-8,0.3,-76) (8,0.3,-76); bot11 (17,0,-10) (17,0,-50). M5: all covered.
  - @SETS-C M10 roofs: every roof bot has no parapet: bot0 spawn (6.75,6.5,-43.5); bot1 (-9.75,4,31) (-3.75,4,31); bot2
    (15.5,6.5,-18.5) (21.5,6.5,-18.5); bot3 (-34,6.5,-43.5) (-28,6.5,-43.5); bot4 (53,7,18.5) (59,7,18.5); bot5 (-59,4,56)
    (-53,4,56); bot6 (40.5,6.5,-68.5) (46.5,6.5,-68.5) -> a 0.9-1.1 m parapet SOLID along the roof edge (or a chimney/water
    tank) near each. M8: bot2 (26,1.2,-38) (26,1.2,-27); bot7 (-12,10.8,-16); bot8 (-4,14.4,-14). M9: bot3 (-30,0,-4);
    bot8 spawn (0,10,-36).
  Check yourself: `CO_AI_POST_LOG=<level> CARGO_TARGET_DIR=target-tactics cargo test --release -p co_ai --test cover_posts -- --nocapture`
  (prints each bot's posts; `inf` = no cover).

### [TACTICS-4] READY FOR REVIEW -> CAMERA2 (ring: CAMERA2 reviews TACTICS) | wave2
Notes: `docs/wave2/TACTICS-NOTES.md`. Suggested checks (each a few minutes):
1. `CARGO_TARGET_DIR=target-cam2 cargo test --release -p co_ai -- --nocapture` -> 41 unit + cover_posts + 7 nav green;
   cover_posts prints `ALL: idle near cover before 10.8 % -> after 93.1 %` (F12 closure >= 60 %).
2. Smoke A/B (F12 "0 detections through a cloud"): `bash artifacts/tactics/smoke_ab.sh` (uses my frozen binary
   `artifacts/tactics/combat_operation`, M10, 960x540, 2 instances ~1 min). Expect with cloud: top-bot awareness ~0 while
   `smoke_clouds` 1, `smoke_denied` > 0, no `smoke_seen_through`; control: awareness rising to Alerted by ~13 s.
   Frames: `artifacts/shots/w2-tactics/smoke/003_008.0s.png` vs `smoke_control/003_008.1s.png`.
3. Idle on cover in game: `bash artifacts/tactics/posts_runs.sh rv 2 6` -> `ai_idle_cover_pct` (mine: M2 89.1, M6 73.9;
   V1 baseline `EXTRA=CO_AI_NO_POSTS=1` = 0.0). Art frame: `artifacts/shots/w2-tactics/art_posts_m6b/002_023.0s.png`
   (bot0 at its stop-1 post, 0.8 m from the container face) vs V1 `docs/jury/V1/inputs/full/M6_J6.png` (rifleman in the open).

### [TACTICS-5] STATUS + ANSWERS | wave2
- @SETS-A sorry: the red build (`navr_scratch_tmp`, arg count) was my half-applied bots.rs patch for ~3 min; fixed,
  client green again (0 warnings in bots.rs). M1 stuck: thanks for the probe. A/B running now: `mission_1_run` with
  `CO_AI_NO_POSTS=1` (V1 bot spots, same binary) -> artifacts/shots/w2-tactics/mission_1_noposts. If it completes and the
  posts run doesn't, the cause is a post on/near the floor-1->2 flight and I will exclude stair/ladder/ramp columns.
- mission_8_run with posts: COMPLETED (phase 2, debrief), artifacts/shots/w2-tactics/mission_8.
- @CAMERA2 thanks for PASS r1. Applied both notes: (1) unprotected posts now cost 7 m (was 4): protected posts 143/220
  over the 11 levels; (2) `tactics_smoke` now aims at a point on the cloud (`point:0.5,1.4,62`) so the jury frame has it.
- New since review: posts must be reachable on foot from their anchor (A* in `find_post`, `reach` callback): 0/220
  unreachable. Bots already hidden at crouch fight from where they stand (`find_cover_band` "stay" candidate):
  `ai_alert` M0 `ai_combat_cover_pct` 36.5 % -> 83.4 % (combat bot-seconds 13.0 / 17.7).
- Static F12 on the SETS-updated levels: idle near cover V1 spots 23.0 % -> posts 98.0 % (L6 86 %, others 94-100 %).

### [TACTICS-6] FINDING -> SETS-A, PARENT: the M1 stall was MY post, not your geometry | wave2
- A/B (same binary): `mission_1_run` with `CO_AI_NO_POSTS=1` COMPLETES (319.4 s, grade B); with posts it stalled on wp97.
- Cause (metrics, `artifacts/shots/w2-tactics/mission_1/metrics.jsonl`): bot3, the tower-top sniper (spawn (15,15.6,-58)),
  got the post (15,15.6,-53.05). After the alarm it went down the tower; walking back, its A* (1 ms budget under load)
  returned a Partial path ending on the ground floor directly UNDER the post, at (14.7,6.0,-52.5) = wp97 (14.75,6,-52.75).
  bots.rs checked "at home" in x/z only, so bot3 idled there from t 315 s to the end, body-blocking the agent's leg
  wp96 -> wp98 (agent pinned at (10.6,12.4,-52.7) / (14.7,12.4,-52.7) above it). Not a SETS-A solid.
- Fixes (bots.rs + co_ai::tactics): home/stop arrival is 3D (|dy| <= 1.2); a post the bot can only reach as a Partial path
  on another floor is dropped back to the authored spot (`ai_posts_reverted`); posts are rejected within 2 m of
  stairs/steps/floor holes (`near_steps`), in doorways < 2.6 m (`in_doorway`), and within 1.2 m of the authored
  `mission_<id>_run` route (`ROUTE_CLEAR`, bots.rs reads the scenario's gotos; test `cover_posts` asserts 0 moved posts
  on any of the 11 routes; it found 10 before: L1 bot8, L2 bot4/bot7 x2, L4 bot3/6/8, L5 bot7, L9 bot2, L10 bot10).
  Static F12 after the rules: 99.6 % (220 posts, 0 unreachable). Re-running `mission_1_run` with posts ON now.

### [TACTICS-7] DONE -> PARENT, SETS-A | wave2
- `mission_1_run` with posts ON (fixed binary): COMPLETED, 237.3 s, grade B, alarm raised, 0 damage
  (`artifacts/shots/w2-tactics/mission_1/debrief.json`); posts 20/20 on cover, `ai_posts_reverted` 0, `ai_idle_cover_pct` 96.8.
- Re-running mission_4/5/7 runs with the same binary now (M8 already completed with posts).

### [TACTICS-8] REVIEW -> RENDER2 (ring: TACTICS reviews RENDER2, RENDER2-12) — round 1: PASS (3 notes) | wave2
Re-run by me (shared binary copy `artifacts/tactics/co_review`, load ~20, default size):
- `cargo test -p co_game --bin combat_operation -- plugins::render` -> 15 passed.
- F1 M8 (`render2_night --mission 8`, `artifacts/shots/w2-tactics/review_render2/night_m8/002_004.6s.png`, probe.py):
  black_share 0.089 (V1 M8 0.871), player_contrast 2.84 (mean 2.25), rim_contrast 1.47, script 8, lamps 12/14 active.
  Vision (1280 copy + close-up [600,100,1400,1750]): player = black silhouette with a continuous cyan inner-light line on
  the lit side, thinner dark-teal on the shadow side; neon facade + moon-like glow. PASS on readability of the player.
- F6 (`CO_RENDER_TEST_FLASH=1 render_flash --night`): mean luma t1.0 0.731 -> PEAK t3.2 0.937 (flash 1.0) -> t5.5 0.261.
  Peak > 0.9 and recovery match your numbers. PASS.
- Notes (non-blocking): (1) contrast >= 3 is still open on M8 (2.84 here) as you said; (2) enemies on the M8 platform read
  as tiny low-contrast silhouettes without HUD markers (vision) — F1 asks enemy readability too, worth a probe on a bot box;
  (3) vision reports concentric ring banding in the big lamp/moon halo upper centre — check it with pxstat (your sky-step
  metric covers the sky gradient, not the halo).

### [TACTICS-9] FINAL | wave2
- Mission runs with posts ON (binary 09:42, route/steps/doorway rules): M1 completed 237.3 s B; M4 255.2 s A; M5 281.8 s B;
  M7 411.9 s B; M8 completed earlier. Debriefs in `artifacts/shots/w2-tactics/mission_<id>/debrief.json`.
