# AI lane notes — wave 1 (Neurologist + Programmer #2)

## What was built (file:line)
- `crates/co_ai/src/lib.rs` — `Occluder` trait (client wraps `WorldSolids::raycast`), `SolidList` (tests/tools),
  `visual_transmission` (product of material `transparency` along a segment, steps through up to 6 solids),
  `acoustic_transmission` (per solid `0.7 * (1 - acoustic_absorption)^(1 + thickness/0.15 m)`).
- `crates/co_ai/src/light.rs` — `light_level_at(pos, lights, sky, occ)`:
  `sky * (0.35 + 0.45*sun_visible + 0.20*zenith_visible) + Σ lamp intensity*(1-d/range)^2*transmission(pos, lamp)`, clamped 0..1.
- `crates/co_ai/src/senses.rs` — vision and hearing:
  - range `55 m * (0.2 + 0.8*light)`; acuity 1 in the central 110° cone, fading to `0.25*(0.4+0.6*min(speed/3,1))` at 180°
    (periphery mostly sees motion); distance falloff `(1-(d/range)^4)/(1+(d/(11 m*range/55))^2)`;
    motion `min(0.55 + 0.45*speed/4.6, 1.2)`; LOS fraction = mean visual transmission of rays to 5 body points
    (head, chest, hips, knee, foot from `HitboxSet`, or stance-scaled fallback points).
  - **score = visibility × (0.1 + 0.9·light) × motion × falloff × acuity × LOS fraction**.
  - footsteps: sneak 0.04, walk 0.15, run 0.30, sprint 0.42 (crouch ×0.8, prone ×0.6); audible radius `70 m * L^1.3`;
    occluded radius = radius × max(acoustic transmission, 0.4 diffraction floor); strength = 1 - d/radius_eff.
- `crates/co_ai/src/mind.rs` — `Mind::step`: level += 1.3·score·dt (×3 once Searching), hearing +1.0·strength·dt
  (continuous) / +0.6·strength (impulse), capped 0.85 (hearing alone never reaches Combat); corpse/alarm → ≥0.82;
  hit → 1.0 + Combat; ally callout → ≥0.7. Enter thresholds 0.25/0.5/0.8/1.0 (Combat also needs sight);
  exit = one step down only when level < enter - 0.12 AND state held ≥ 2 s; decay after 3 s without stimulus
  (0.2/0.08/0.06/0.04 per s); Combat → Alerted after 6 s unseen. Memory confidence `exp(-age/20 s)`.
- `crates/co_ai/src/behaviour.rs` — `choose()` priorities: flee (hp < 25 %, Alerted+) > hide (suppression > 0.6) >
  per state (Patrol / Stare 1.5 s → Investigate / Investigate → Search pattern / Alarm → Cover → Peek / Cover → Peek or Engage).
  `find_cover` samples 5 points behind every solid ≥ 0.85 m tall within 22 m, keeps those whose crouched chest is
  hidden from the threat, scores `run distance + 0.4*|dist_to_threat - 14|` (+30 if < 5 m); `find_peek` = stand up in place
  (low cover) or side-step ≤ 4 m past the edge. Fair aim: `reaction_time` 0.35..0.65 s (MIN 0.35), gaussian aim
  (sd = 0.75 × cone half-angle). Bot weapons: 7.62×39 / 9 mm / 5.56 bursts.
- `crates/co_ai/src/table.rs` — generates `artifacts/ai/detection_table.md` (distance × light × gait × stance → seconds).
- `crates/co_game/src/plugins/bots.rs` — `CoSet::Ai` chain `light_levels → brain → death_topple → ai_telemetry`:
  - `light_levels`: `WorldLights` (or the spawned `PointLight`s + sky 1.0 day / 0.06 night when WORLD left it empty)
    → `StealthSignature.light_level` for the player every frame, bots 1 frame in 8.
  - `brain`: reads `SimEvent` Noise/BodyHit/NearMiss via `SimBus`, perceives (sight, footsteps, noises, corpses, alarm),
    steps `Mind`, writes `Awareness` (level/state/last_known/cause) on every bot, moves bots (Kinematics velocity/gait/
    body_yaw/stance + Transform, wall sliding, no ledge drops), shouts a callout `Noise{Voice}` on entering Combat,
    fires `ShotFired` + `Noise{Gunshot}` only in Combat, after ≥ reaction time of continuous sight, when exposed and
    with clear eye AND muzzle lines (transmission ≥ 0.5: glass ok, walls never). Cone = `co_combat::bot_spread(0.35,
    settle, dist, target_speed) + 6°·own suppression`, ×(1 + 1.2·(1 - target light)) in the dark.
  - `death_topple`: skipped as soon as MOTION sets `PoseC.ragdoll`.
  - Telemetry: `ai_max_awareness`, `ai_states_<unaware|suspicious|searching|alerted|combat>`, `ai_shots_fired`,
    `ai_act_<activity>`, `ai_bot<i>_{awareness,light,state,act,x,yaw}` (i < 6), `ai_player_light`, `ai_player_visibility`,
    `ai_alarm_raised`, `ai_perception_us`, `ai_light_us`.

## How to see it
- `./target/debug/combat_operation --scenario ai_stealth --shots artifacts/shots/w1-ai/stealth_day` (add `--night`).
- `./target/debug/combat_operation --scenario ai_alert --shots artifacts/shots/w1-ai/alert_day` (add `--night`).
- Tests + table: `CARGO_TARGET_DIR=target-ai cargo test -p co_ai`.

## Measured
- `CARGO_TARGET_DIR=target-ai cargo test -p co_ai` -> 25 passed.
- Detection table (`artifacts/ai/detection_table.md`, seconds to full detection, guard staring at you, open ground):
  walk 10 m: day 1.6 / dusk 6.2 / night never; crouch-sneak 10 m: day 3.6 / night never; walk 5 m at night 8.3.
  Footstep radius: sneak 1.1 m < walk 5.9 < run 14.6 < sprint 22.7; gunshot 70 m open, 28 m behind 30 cm concrete.
- `ai_stealth`: day — player ends crouched 6 m behind bot0, ai_max_awareness peak 0.07, all bots Unaware (one earlier run: bot0
  turned early and reached 0.39 Suspicious); night — same end point, peak 0.026, player light 0.26 vs 1.0.
- `ai_alert`: day — 5 bots Alerted+, alarm raised by a bot, cover/peek/flee, 22 bot shots, player hp min 87; night — 6 bot shots, 0 damage.
- Perf (`tour`, debug p50): 18.6 ms baseline -> 18.18 / 16.61 ms after; AI work 12-70 us (`ai_perception_us`) + 2-22 us (`ai_light_us`).
- Screenshots: `artifacts/shots/w1-ai/{stealth,alert}_{day,night}/` (+ `small/` copies).

## Known gaps / requests
- No `GameEvent::AlarmRaised`; a raised alarm = every bot's `Awareness.cause == "alarm"` + `Noise{Voice, 1.3}` at the alarm.
- Earlier `--night` builds were 3-5× slower (48-96 ms p50, not AI); the latest night runs are back to ~19 ms. When frame time is
  above 50 ms the clamped dt slows the sim and scripted routes desync.
- Bots path straight with wall sliding (no navmesh); cover search is O(solids) and throttled to ≤ 1/s per bot.
