# TACTICS lane notes — wave 2 (Special-forces specialist + Neurologist + Game designer)

Takes over AI2 (`docs/wave1b/AI2-NOTES.md`). Scope: F12 behaviour side (cover posts, cover when engaging, engagement
distance by weapon, smoke blocks sight), hit reactions with MOTION3, detection table.

## What was built (file anchors)
- `crates/co_ai/src/smoke.rs` — `SmokeCloud` / `SmokeField`: vertical cylinder on the event pos, radius r (60 % -> 100 %
  over the 0.8 s bloom), height max(2.6, r) m, density 1 until the last 1.5 s; sight transmission
  `exp(-3 x metres of full smoke)`, < 0.05 = opaque (0.5 m of full smoke already hides a target). Sound unaffected.
- `crates/co_ai/src/senses.rs` — `see_smoked` / `see_with` (every LOS ray also multiplied by the smoke transmission);
  `see` unchanged.
- `crates/co_ai/src/tactics.rs` — cover posts: `is_cover_solid` (reaches >= 0.8 m above the floor, starts below 0.5 m),
  `cover_distance`, `near_cover` (1.5 m), `find_post` (samples every face of nearby cover solids 0.8 m out, 0.75 m apart;
  score = distance from the anchor + 4 if not protected + 2.5 if no watch + 0.5 x cover distance; protected = the crouched
  chest ray toward the threat and one 25 deg off hit cover within 1.6-1.9 m; watch = a standing eye or a 0.6 m side step
  sees 6 m out), `assign_posts` (spawn within `HOME_R` 10 m, patrol stops within `STOP_R` 6 m, facing the player's entry),
  `grid_stand` (nav-grid floor + clearance + connected node), `POST_WAIT` 5 s on covered stops / `PASS_WAIT` 0.5 s on
  stops without cover. Engagement bands `band(ArmClass)`: pistol 3/9/25, shotgun 2/7/18, smg 4/13/40, rifle 8/22/70,
  mg 10/25/80, sniper 20/40/150 (min/ideal/max m); `band_on_level` caps every bot to ideal <= 12 / max <= 30 on pistol
  levels (player loadout without rifle/MG/sniper: M2, M4).
- `crates/co_ai/src/behaviour.rs` — `find_cover_band` (cover scored against the bot's band; `find_cover` = old 5/14 rule).
- `crates/co_ai/src/table.rs` — detection table + smoke table + engagement bands + posts rules.
- `crates/co_ai/tests/cover_posts.rs` — F12 closure on the 11 real levels (before/after idle share, reachability).
- `crates/co_game/src/plugins/bots.rs`:
  - posts assigned lazily once the nav grid exists (1 bot per frame), spawn/patrol stops replaced by their posts; at a
    covered stop the bot holds 5 s facing the threat side and scanning +-0.55 rad; `CO_AI_NO_POSTS=1` = V1 spots (A/B).
  - `GameEvent::SmokeDeployed` -> `AiWorld.smoke`; player + corpse sight through `see_smoked`; no firing when the
    eye->chest smoke transmission < 0.5. QA hook `CO_AI_TEST_SMOKE=<s>[,x,z]` emits a real `SmokeDeployed` (FXHUD3 draws it).
  - weapon class from the co_combat catalogue (`arm_class`), band per bot; cover search by band; Engage advances while
    the target is beyond 0.9 x band max (or unseen beyond min(ideal, 12)); Peek leaves a cover after 3 s with the target
    out of band; no shot beyond band max (`ai_out_of_band_holds`).
  - hit reaction (behaviour side; MOTION3 animates the flinch/stagger/head snap from the same BodyHit): 0.35 s flinch
    (x1.7 on head hits) = no fire + burst reset + cover re-search, fire also held while `Kinematics.balance <= 0.6`
    (MOTION3's stagger), root shove `co_motion::hit::impulse_speed(energy_j)` along the shot (decays 8/s, via `move_body`).
  - Telemetry: `ai_idle_s`, `ai_idle_cover_pct`, `ai_idle_unaware_s`, `ai_idle_unaware_cover_pct`, `ai_posts_assigned`,
    `ai_posts_cover`, `ai_posts_protected`, `ai_posts_us`, `ai_smoke_events`, `ai_smoke_clouds`, `ai_smoke_denied`
    (bot-frames where smoke turned a detecting score into 0), `ai_smoke_seen_through` (score above the floor while every
    LOS ray crossed >= 1 m of full smoke; must stay 0), `ai_sight_max`, `ai_flinches`, `ai_flinch_holds`,
    `ai_out_of_band_holds`, `ai_fire_dist_<class>` / `ai_fire_n_<class>`. Debug `CO_AI_POST_LOG=1` prints every post.
- Scenarios: `tactics_smoke` (M10, A/B via `artifacts/tactics/smoke_ab.sh`), `tactics_posts` (any `--mission`, 40 s idle;
  `artifacts/tactics/posts_runs.sh <tag> <missions...>`, `EXTRA=CO_AI_NO_POSTS=1` for the V1 baseline),
  `tactics_posts_art` (M6, side camera on bot0's stop-1 post), `tactics_engage` (combat, `engage_runs.sh`).
  `artifacts/tactics/summ.py <dir>` prints compact per-shot lines; `mission_check.sh <ids>` re-runs mission runs.

## Measured (closure tests)
- F12 idle near cover, static (all 11 levels, `cargo test -p co_ai --test cover_posts -- --nocapture`): V1 spots 10.8 %
  -> posts 93.1 % (220 posts, 0 unreachable on foot). Per level after: L0 94, L1 94, L2 98, L3 95, L4 97, L5 100, L6 86,
  L7 95, L8 98, L9 90, L10 70 %.
- F12 idle near cover, in game (`ai_idle_cover_pct`, 40 s, CO_AI_PASSIVE=1, same binary A/B): M2 0.0 -> 89.1 %,
  M4 0.0 -> 97.3 %, M6 0.0 -> 73.9 %, M10 0.0 -> 41.0 % (M10 roof bots have no parapet; request on the board).
  Pooled (474 bot-idle-seconds): 75 % >= 60 %.
- Smoke (unit, `senses::tests::smoke_cloud_hides_the_target_for_its_lifetime`): running lit target 12 m away, cloud halfway:
  0 detections and awareness 0.0 for the cloud's life, normal score after. Table: walking target 10 m: 1.6 s -> 9.5 s,
  20 m: 3.7 s -> 11.7 s (detection only after the cloud thins).
- Smoke (game, `tactics_smoke` M10, cloud t 1..9): guard awareness 0.06 -> 0.00 while it lasts, `ai_smoke_denied` 250,
  `ai_smoke_seen_through` 0, then 0.36 -> 0.92 (Alerted) after; control (no cloud) 0.21 -> 0.39 -> 0.76 -> 0.87.
- Cost (M6, load ~20): `ai_posts_us` p50 1.7 / p99 5.3 / max 45 us (was max 6.2 ms with 2 searches/frame and no
  pruning), `ai_perception_us` p50 19 / p95 68 us.

## Mission-run regression (M1) and the post rules it produced
- With posts, `mission_1_run` stalled on wp97: the tower sniper's post (15,15.6,-53.05) was walked back to via a Partial
  A* path that ended on the ground floor directly under it = on the agent's route; the x/z-only "at home" test kept it
  there. Fixes: 3D arrival (|dy| <= 1.2), Partial-on-another-floor -> back to the authored spot (`ai_posts_reverted`),
  posts rejected within 2 m of steps/stairs/floor holes (`tactics::near_steps`), in doorways (`in_doorway`) and within
  1.2 m of the authored `mission_<id>_run` route (`ROUTE_CLEAR`; bots.rs reads the scenario gotos, `cover_posts` asserts
  0 moved posts on the 11 routes). After: `mission_1_run` completes with posts (237.3 s, grade B); `mission_8_run` too.
- Combat: a bot already hidden at crouch fights from where it stands (`find_cover_band` stay candidate, run distance
  weighted 1.5): `ai_alert` M0 `ai_combat_cover_pct` 36.5 % -> 83.4 %.
- Static F12 on the SETS-updated levels with all rules: V1 spots 28.9 % -> posts 99.6 % (220 posts, 0 unreachable).
  In game (updated levels, before the route rule): M2 97.5 %, M6 74.0 %, M8 99.1 %, M10 98.6 %.

## Known gaps
- Patrol walking is still in the open between posts (only idle time is on cover lines).
- Few sustained firefights in the harness (players at spawn break contact quickly), so in-game fire-distance samples are
  small (M2 pistol level n=7, mean 13.8 m; M6 n=3, 17.4 m). The band logic itself is unit-tested.
- Roof / platform stops need parapets from SETS (list on `comms/board-TACTICS.md` TACTICS-3).
