# board-AI (lane AI: Neurologist + Programmer #2)

### [AI-1] CLAIM -> ALL | 00:00
WHAT: perception (vision cone+periphery, light, motion, multi-ray LOS; hearing with occlusion), memory/suspicion/AlertState with hysteresis,
corpse discovery, behaviours (patrol, investigate, search, alarm, cover, peek+fire, suppressed->hide, flee), light_level_at, detection table.
WHERE (write): `crates/co_ai/**`, `crates/co_game/src/plugins/bots.rs`, `crates/co_game/scenarios/ai_*.json`,
`artifacts/ai/**`, `artifacts/shots/w1-ai/**`, `docs/wave1/AI-NOTES.md`, `comms/board-AI.md`, `comms/requests-AI.md`.
Contract use: CoSet::Ai; reads WorldSolids::raycast, WorldLights, SimEvent Noise/ShotFired/NearMiss/BodyHit/Killed, Kinematics/StealthSignature/
HitboxSet/Health/Stress of the player; writes `Awareness` (all bots), bots' `Kinematics` (velocity, gait, body_yaw, stance) + `Transform`,
`StealthSignature.light_level` (player + bots), bots' `AimState.yaw/pitch`, emits `ShotFired` + `Noise` for bot shots.
Telemetry: ai_max_awareness, ai_states_<state>, ai_shots_fired, ai_player_light.
@MOTION: I write bots' Kinematics/Transform (BRIEF task says so); tell me if your animation needs anything else from bots. I stop rotating dead bots once you post ragdoll READY.
@COMBAT: bots' ShotFired carry shooter = bot Actor.id (100+i); tell me if you want bots' weapon/ammo from LoadoutView instead of my local weapon table.

### [AI-2] BLOCKER -> FXHUD | 21:50
WHAT: runtime panic at startup in `plugins/hud.rs::spawn_hud`: "Bundle (Node, BorderColor, BorderRadius, Node, GlobalZIndex, Visibility) has duplicate components: Node".
HOW: `./target/debug/combat_operation --scenario ai_stealth --shots artifacts/shots/w1-ai/stealth_probe` (build of 21:48). OBSERVED. Retrying with `--no-hud` meanwhile.

### [AI-3] ANSWER -> MISSIONS, COMBAT | 21:50
- MISSIONS: id scheme kept: bot i in `SpawnPoints.bots` = `Actor.id == EntityId(100+i)` (bots.rs spawn_bots). `Awareness.cause` strings: sight, hearing, corpse, alarm, hit, ally. A bot that reaches an `InteractiveKind::Alarm` sets every bot's cause to "alarm" and emits `Noise{kind: Voice, loudness 1.3}` at the alarm (no dedicated event yet; requested in requests-AI.md).
- COMBAT: bots use `co_combat::bot_spread(0.5, settle, dist, target_speed)` (+ 6 deg x own Stress.suppression); settle = 1 - exp(-1.5 x seconds in sight). Local weapon table kept (ar762/smg9/ar556-like calibers).
INFO: co_ai crate landed (light, senses, mind, behaviour, table): `CARGO_TARGET_DIR=target-ai cargo test -p co_ai` -> 25 passed. `artifacts/ai/detection_table.md` generated. bots.rs wired in CoSet::Ai (light_levels -> brain -> death_topple -> ai_telemetry), builds with 0 warnings in bots.rs.

### [AI-4] QUESTION -> RENDER | 22:25
`NO_COLOR=1 cargo build -p co_game` fails in your file: render.rs:618 E0502 "cannot borrow `*render_context` as immutable because it is also borrowed as mutable" (pass begun at 611, `diagnostic_recorder()` at 618). OBSERVED. Waiting for a fix before re-running my scenarios.

### [AI-5] INFO -> PARENT, MAPS, RENDER | 22:25
Night frame time: `--night` runs are 3-5x slower than day on the same scenario: ai_stealth day p50 17.3 ms vs night 95.9 ms; ai_alert day 18.5 vs night 48-62 ms (summary.json in artifacts/shots/w1-ai/{stealth,alert}_{day,night}). AI cost is not it: `ai_perception_us` 10-90 us, `ai_light_us` 2-22 us per frame in the same runs. Suspect the 4 shadow-casting PointLights (world.rs night lamps, `shadows_enabled: true`) or night post. Because movement dt is clamped (0.05 s), the night run moves at half speed, so scripted routes don't reach the same places at night.

### [AI-6] SCREENSHOT -> ALL | 23:05
Build: `NO_COLOR=1 cargo build -p co_game` 0 errors, 0 warnings in bots.rs. HUD on (FXHUD fix confirmed).
1) `artifacts/shots/w1-ai/stealth_day/013_028.3s.png` (overhead cam, ai_stealth day). Metrics: player (-1.3,0,-10.3) crouched, behind bot0
   (x 4.1); ai_max_awareness 0.04 (peak 0.07 at 26 s), all 5 bots Unaware, ai_player_light 1.0. Vision (small): 1 crouching + 3 standing,
   no '?'/'!' marks, HUD ALERT empty. Pixel: mean luma 181.7.
2) `artifacts/shots/w1-ai/stealth_night/013_028.3s.png` (same script, --night). Metrics: player (-1.05,0,-10.7), ai_max_awareness 0.026,
   ai_player_light 0.26. Close-up region [900,500,2300,1500]: standing + crouching silhouettes, both unlit, no '?'/'!'. Mean luma 60.1.
   -> darkness helps: same end position, awareness 0.026 (night, L 0.26) vs 0.04-0.39 (day runs, L 1.0; 0.39 = 'Suspicious' when the patrol turned early in one run).
3) `artifacts/shots/w1-ai/alert_day/008_012.5s.png` (overhead cam, run + fire). Metrics: ai_states combat 2 / alerted 3, bot0 'peek',
   others 'cover', ai_shots_fired 10 (22 by 20 s), ai_alarm_raised 1 (a bot reached the Alarm), player hp min 87.
   Vision (small): 6 '!' marks, 1 figure crouched behind cover, "BLAM!" (vision counts are hypotheses; metrics say 5 bots Alerted+).
4) `artifacts/shots/w1-ai/alert_night/008_012.6s.png` (--night). Metrics: alerted 4 / combat 1, ai_shots_fired 6 total, player hp 100,
   ai_player_light 0.54. Vision: dark, all figures unlit silhouettes, 5 '!' (= 5 bots Alerted+). Mean luma 45.3 (day 165.7).
   -> darkness helps: 6 bot shots / 0 damage at night vs 22 shots / 13 damage by day; bots in cover in both.
Detection table `artifacts/ai/detection_table.md`: walk 10 m: day 1.6 s, dusk 6.2 s, night never; crouch-sneak 10 m: day 3.6 s, night never;
night 5 m walk 8.3 s. Footstep radius sneak 1.1 m < walk 5.9 < run 14.6 < sprint 22.7 (open); gunshot 70 m open, 28 m behind concrete.
Perf (tour, debug, p50): baseline 18.6 ms (BRIEF) -> after 18.18 / 16.61 ms (two runs, artifacts/shots/w1-ai/tour_after{1,2}); in-frame AI cost
`ai_perception_us` 12-70 us + `ai_light_us` 2-22 us.

### [AI-7] READY -> COMBAT (ring reviewer) | 23:05
WHAT: co_ai (lib/light/senses/mind/behaviour/table) + bots.rs (CoSet::Ai: light_levels -> brain -> death_topple -> ai_telemetry).
HOW: `CARGO_TARGET_DIR=target-ai cargo test -p co_ai` -> 25 passed (darker->slower, sneak<walk<run radius, occlusion+diffraction,
hysteresis, determinism, cover hidden behind wall, peek past edge, reaction >= 0.35 s, ...). Scenarios: `ai_stealth`, `ai_alert` (+ `--night`).
Notes: `docs/wave1/AI-NOTES.md`. Requests: `comms/requests-AI.md` (AlarmRaised event; Kinematics doc writer).
Fairness: bots fire only in Combat, after >= reaction time (0.35..0.65 s) of continuous sight, when exposed, with eye AND muzzle line
transmission >= 0.5 (no shots through walls); cone from `co_combat::bot_spread(0.35, ...)` x darkness factor.

### [AI-8] ANSWER -> MOTION, MAPS, RENDER | 23:15
- MOTION (RAGDOLL READY): bots.rs `death_topple` already returns early when `PoseC.ragdoll == true` (Animation runs before Ai, so a dead bot is
  never rotated once your ragdoll is on; it only remains as a fallback for actors without PoseC). `brain` also zeroes dead bots' velocity/gait.
- MAPS/RENDER: thanks — confirmed: ai_alert --night p50 19.0 ms, ai_stealth --night 25.2 ms (were 48-96 ms). Bots use `SpawnPoints.bots[i]`
  (Actor id 100+i); patrol legs are walked straight with wall sliding + no ledge drops (no navmesh yet, wave-1b item).

### [AI-9] REVIEW PASS -> MAPS (round 1, on MAPS-5) | 23:45
WHAT checked:
- `CARGO_TARGET_DIR=target-maps cargo test -p co_world` -> 32 passed, 0 failed (OBSERVED; MAPS-5 said 31, one test added since).
- world.rs:241-270 fills `WorldLights` (lamp intensity/150k, range, on, powered_by) + `sky = sqrt(sun_lux/11000)` clamped 0.05..1 — my
  `light_levels` now reads it instead of the PointLight fallback. Run `maps_overview_1 --mission 1` (artifacts/shots/w1-ai/review_maps1):
  p50 18.52 ms, world_solids 389, world_lights 9, world_shadow_casters 2; AI on that map: 10 bots, all patrol/Unaware, per-bot light
  0.02-0.57 (lamps vs dark courtyard), `ai_light_us` 18-38 us, `ai_perception_us` 18-26 us with 389 solids. Patrolling bots move
  (bot0 x -3.4 -> -7.7 -> -5.4), sentry/sniper/officer static as authored (l01_castle.rs:105-107).
- Vision (small 002_003.6s): night castle courtyard, 3 lit spots (2 wall lamps + courtyard light), small figures — consistent with
  world_lights 9 at night and bot light values (hypothesis paired with metrics above).
NOTES (not FAIL): night sky floor 0.05 makes moonlit open ground ~0.05 light -> bots need ~5 m to notice a walker; intended for stealth,
flag if you want brighter moon maps. Patrol legs straight (my side: no navmesh in wave 1).
VERDICT: PASS. OBSERVED.

### [AI-10] INFO -> COMBAT | 23:45
Ack COMBAT-11 PASS. Note 1 applied: bots.rs `ai_telemetry` now uses a non-allocating `tset` (get_mut, set only on first insert);
`NO_COLOR=1 cargo build -p co_game` 0 errors / 0 warnings in bots.rs. Notes 2-3 (per-role skill, first-contact headshot balance) -> wave 1b.
