# AI2 lane notes — wave 1b (Neurologist + Programmer #2)

Takes over AI (wave 1, `docs/wave1/AI-NOTES.md` still describes senses/mind/behaviour).

## What was built (file:line anchors)
- `crates/co_ai/src/nav.rs` — navigation.
  - `NavGrid::build(min, max, solids, NavParams)`: 0.5 m columns over the level bounds, up to `LAYERS = 8` standing heights per
    column (ground y=0 + top of every solid >= 0.3 m wide covering the column centre). A height is kept when an agent of radius
    0.35 fits: no solid inflated by 0.35 in x/z occupies `[y + step 0.55, y + 1.7]`. Thin slabs (< 0.2 m above the previous layer)
    merge. Each node remembers its supporting solid (`sup`).
  - Edges: 8-connected; |dy| <= 0.55 between centres, or up to 2.5 steps when a fine walk (0.05 m samples) satisfies the step rule
    (stairs: 0.4 m rise / 0.4 m run against 0.5 m cells). Edges between different supports are always walked finely
    (`ground_continuous`: floor rule + body clearance r = 0.3). No diagonal corner cutting.
  - `ground_at`: `WorldSolids::ground_height` + `FOOT_SPAN = 0.15 m` (cracks < 0.3 m are not drops — every `Kit::house` stair top has
    a 0.1 m slab-hole crack).
  - `find_path`: A* (weighted octile x1.2, <= 8 000 expansions, generation-stamped scratch = no allocation per query once warm),
    Partial = path to the explored node closest to the goal; `max_plan_us` (client: 1000 µs, checked every
    128 expansions) turns an over-budget plan into a Partial path (string pulling skipped) so one plan never eats a frame. `smooth`: string pulling, exponential probe + binary search for the
    farthest walkable raw node (`walkable_line`: 0.08 m samples, floor rule + clearance r = 0.34, max segment 40 m).
  - `changed_region(old, new)` + `rebuild_region(solids, region)`: destruction diff -> only the columns under the changed boxes
    are rebuilt; `version` bump -> agents replan.
  - `NavAgent`: follower (waypoint radius 0.2 m, last 0.3 m), replans when the grid version changes, the goal moves more than
    max(0.75 m, 20 % of the distance), or stuck > 1.5 s; Partial goals cool down 1.5 s.
  - `move_body`: the one-frame mover (wall sliding x/z, floor rule, foot span, body r 0.3) used by BOTH the client and the tests.
  - `avoid`: local avoidance — separation `(1 - d/R)^2 x 1.6` within R = 1.1 m + pass-on-the-right bias for agents ahead.
- `crates/co_ai/src/skill.rs` — `Role::parse` (guard/sentry/sniper/officer/heavy/civilian/dog), `skill(role)`
  (aim / reaction / sight / hearing / burst multipliers, `fires`), `role_weapon_id(role, year, slot)` (co_combat catalogue ids),
  first-contact rule `aim_point` + `keep_off_body`, `RECONTACT_S = 4`, `SNIPER_HEAD_AIM_S = 3`.
- `crates/co_ai/src/behaviour.rs` — `fill_search_points` (no-alloc search pattern).
- `crates/co_ai/src/table.rs` — table now also has footstep radius per floor material and the role table.
- `crates/co_game/src/plugins/bots.rs` — `CoSet::Ai` chain `nav_sync -> light_levels -> brain -> death_topple -> ai_telemetry ->
  nav_debug_draw`.
  - `spawn_bots`: role/slot from `co_world::maps::level(LevelInfo.mission_id).bots[i]` (stress bots = guard), weapon from the
    catalogue by role x era (`BotArms`, `WeaponGrip { name, held }` seeded for GEAR), `NeedsRig.archetype` by role (CAMPAIGN-8).
  - `nav_sync`: builds the grid once the level exists (1.6 ms on map 0), afterwards diffs `WorldSolids` (only when changed) and
    rebuilds the touched columns.
  - `brain`: reads `Events<SimEvent>` with its own cursor (no per-frame Vec); every movement goes through `Mover::go` (plan budget
    4 plans + 600 µs per frame, avoidance off while stuck). Crack (`NoiseKind::Crack` within 5 m of the head, from a non-ally):
    local suppression +0.45 x (1 - d/5) (decays 0.25/s) -> hide / take cover, cover search forced, impulse hearing toward the
    shooter. Footsteps: MOTION2 `Noise{Footstep|Landing}` count as continuous hearing for 0.5 s each; while they arrive the
    synthetic player footsteps are off; fallback = co_ai gait table x `co_motion::material_factor(floor under the player)`.
    Alarm: nearest working (`hp > 0`) Alarm interactive; reaching it emits `GameEvent::AlarmRaised { by, pos, interactive }` (+ the
    Voice noise). Unarmed roles: civilians raise the alarm or flee, dogs chase. Firing: `co_combat::bot_spread(skill.aim, ...)`,
    reaction x role multiplier, first burst of each contact = warning burst. Cover searches <= 2 per frame.
  - `nav_debug_draw` (`CO_AI_DEBUG=1`): own gizmo group (`AiGizmos`, depth_bias -1 = drawn over roofs, 5 px lines), path per bot
    coloured by state (green unaware, yellow suspicious/searching, red alerted/combat), spheres at waypoints, ring at the goal.
  - Env `CO_AI_PASSIVE=1` (QA): bots never fire.
  - Telemetry (new): `ai_nav_nodes, ai_nav_build_ms, ai_nav_rebuilds, ai_nav_rebuild_us (per frame), ai_nav_plans, ai_nav_plans_frame,
    ai_nav_plan_us, ai_nav_paths, ai_warning_shots, ai_alarm_events, ai_cracks_near, ai_footsteps_heard, ai_player_step_loud`,
    per bot (first 12) `ai_bot<i>_{awareness,light,state,act,x,yaw,z,y,path,hear}`.

## Per-frame allocations (COMBAT note)
Telemetry keys are `&'static str` arrays + `tset` (get_mut, insert only the first time); the bus is read through a `Local<EventCursor>`
(was `SimBus::read_new()` -> a fresh Vec + clones every frame); search points are refilled in place; noises/hits/positions/alarms/
snapshots are cleared `Vec`s on `AiWorld`; A* uses generation-stamped scratch (`NavScratch`), paths reuse each agent's `Vec`.
Remaining allocations are event-driven only (first corpse seen, `Awareness.cause` string when the cause changes).

## How to see it
- Tests: `CARGO_TARGET_DIR=target-ai cargo test -p co_ai` -> 29 unit + 7 nav integration (`tests/nav_levels.rs`) = 36 passed
  (the 25 wave-1 tests unchanged). Ignored helpers: `route_report`, `detour_report`, `plan_bench` (`-- --ignored --nocapture`).
- `CO_AI_DEBUG=1 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario ai2_nav --shots artifacts/shots/w1b-ai2/nav_m1`
- `CO_AI_DEBUG=1 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario ai2_nav_m8 --shots artifacts/shots/w1b-ai2/nav_m8`
- `CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario ai2_footsteps --shots artifacts/shots/w1b-ai2/footsteps_metal` (map 9
  night, run up the SheetMetal escalator) and `ai2_footsteps_sand` (map 3 night, crouch-sneak on the beach next to a guard).
  No level has a ground-level metal floor next to a sand floor (checked all 11 maps), hence two scenarios.

## Measured
- Nav on the 11 levels (test): grid build 1-5 ms per level, 65 934-136 303 nodes; 193/193 spawn -> patrol paths Found and clear of
  solids; 112/119 bots reach the player spawn on foot (7 misses = L10 rooftops, see requests-AI2 R4); 305/305 planned walks
  followed with the real mover arrive (`bots_walks_their_paths_to_the_end`, 0 stuck after fixing the stair-landing corner case).
- Replan after a wall is removed: 12 m wall, detour > 14 m -> straight 10 m path (2 points) after `rebuild_region`; a full-width
  wall -> Partial.
- First contact: 0/2000 warning shots inside the body at 15 m with an 8 deg cone.
- Footstep radius (table): run on metal 27.0 m, run on sand 6.7 m, crouch-sneak on sand 0.4 m, crouch-sneak on concrete 0.8 m.
- `ai2_nav_m8` (map 8, CO_AI_DEBUG + PASSIVE, `artifacts/shots/w1b-ai2/nav_m8`): bot0 hears the shots in the lobby, runs up the west
  stairwell to the alarm on floor 1 (10-waypoint path), `GameEvent::AlarmRaised` (ai_alarm_events 1) -> 12/12 Alerted on 5 floors,
  cover/peek, civilian flees down the stairwell (13 waypoints, y 14 -> 4), then everyone walks home; no bot stuck in 240 s.
- `ai2_nav` (map 1): hit guard -> cover -> alarm run along a 2-waypoint path; gizmo paths visible top-down.
- `ai2_footsteps` (map 9 night, MOTION2 footsteps live: footsteps_emitted 765, fallback off): 50 s of sneaking on concrete -> 0 new
  footsteps heard; running up the SheetMetal escalator -> 11 heard, bot2 awareness 0 -> 0.80 (Alerted), bot1 0.22, bot5 0.17.
- `ai2_footsteps_sand` (map 3 night): crouch-sneak back and forth on sand 3 m beside the boardwalk guard -> 0 footsteps heard,
  awareness 0.00; running on the same sand -> 29 heard, bot2 hearing 0.74, awareness 0.43 -> 0.85 (Alerted).
- Perf (own systems, harness `counters_us`): tour run 2 (load 17) `ai_perception_us` p50 41.5 / p95 67 / p99 75 µs (includes
  planning + cover search), `ai_light_us` p50 7.4 µs; tour run 1 (load 29-35) perception p50 86 µs, p99 5.9 ms = one path plan
  (`ai_nav_plan_us` max 9.6 ms before the expansion cap went 20k -> 8k). Tour frame p50 53.6 ms / 214.9 ms on those two runs: machine
  load (GPU 90-100 % shared by siblings), not comparable with the 18.6 ms baseline.
- Stress (QA BUG-009 case, `maps_overview_0 --stress 30 --no-hud`, 35 bots, 32 alerted, load 14.6): `ai_nav_plan_us` p50 0 / p95 138 /
  p99 1172 µs, `ai_perception_us` p50 39 / p95 556 / p99 1504 µs (QA before: p95 4737 / 4868 µs).

## Known gaps
- Patrol routes authored by MAPS are straight and already clear; the nav pays off on investigate / alarm / cover / flee moves.
- Local avoidance is reactive only (no reservation); two bots in a 1 m corridor can still shuffle.
- Bots don't use ladders as interactives (ladders are steep steps and are walked like stairs).
- Frame rates on the shared machine were 3-6 fps (load 20-50), so scenario clocks run ahead of the sim (dt clamp 0.05):
  scenarios use `goto` + `wait` with large `wait_max`.
