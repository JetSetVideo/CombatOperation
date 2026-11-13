# TACTICS3 lane notes — wave 4 (Special-forces + Neurologist + Game designer)

Takes over TACTICS (wave 2, `docs/wave2/TACTICS-NOTES.md`). Owns `crates/co_ai/**`, `crates/co_game/src/plugins/bots.rs`,
`crates/co_game/scenarios/tactics_*.json`, `artifacts/tactics3/**`. Fix: H8 (DECISIONS-V3; J30 M8_J5 "enemy mid-stride in the
open beside unused desks", J30/J25 M5/M10 "player takes hits with no visible shooter", J24/J25 distant enemies) + BUG-013 triage.

## What changed (file anchors)
- `co_ai/src/view.rs` (new): the player's screen for the AI. `ScreenView` (pinhole of the MAIN camera, vertical fov, aspect from
  `Projection`), `in_frame` (2 % margin, minus the 4 HUD cards measured at 3200x1800), `bot_on_screen` (>= 2 of head / upper chest /
  chest in frame with >= 50 % visual transmission from the lens), `ViewClock` (`FAIR_VIEW_S` 0.5 s on screen, 0.4 s flicker grace),
  `suppress_point` (deliberate miss 1.3-2.2 m beside, 0.4-1.0 m above the chest). 5 tests.
- Fair-fire rule (`bots.rs` brain, fire block): an AIMED round needs the shooter on the player's screen NOW and for >= 0.5 s; any
  other bot that sees the player suppresses the known position (misses, same off-body rule as the first-contact warning burst).
- Cover (`co_ai/src/behaviour.rs`): `CoverOpts` (default = wave 4, `CoverOpts::V3` = jury-V3 rules): desk-height solids count
  (`LOW_COVER_H` 0.72 m, M8 desks are 0.76), the kneeling torso (0.62 m) must be hidden by a solid within `COVER_REACH` 2 m
  (+`PARTIAL_COVER_COST` 1.5 if the crouched chest 0.9 m shows), low cover (crouched eye sees over it) = `Cover.low` -> the bot
  fights crouched over it (head + shoulders, J30's praised M0_J5 read); a spot with no way to see the threat costs `NO_PEEK_COST` 6;
  `cover_holds` keeps a cover that still hides from a moved threat; `avoid` skips a cover found blind.
- `bots.rs` behaviour: no fire while running to cover (TakeCover; J30 M8_J5 was exactly this: V3 bot0 fired 42 rounds over an 8 s
  run across the plaza); a cover run > 4 s with the target in sight is dropped (fight from here); exposed 3 s at a cover without
  seeing the target -> that cover is avoided 10 s (bots "peeked" 20 s at a blind spot 4 m from the player); low-cover bots stand
  up after 0.6 s blind; Engage without cover kneels to fire.
- `co_ai/src/tactics.rs`: `fighting_from_cover(feet, target, solids)` (>= 0.72 m solid within 1.2 m, in front of / beside the
  shooter) = the `ai_fire_cover_pct` metric. Test.
- QA: `CO_AI_H8=0` = V3 rules on the same binary (A/B); `CO_AI_TEST_ALARM=<s>` = alarm at the player's spot at sim time s.
  Scenario `tactics_h8` (58 s, god: walk at the nearest bot, hold aim, 12 s back turned, engage 45, crouched hold).
  Tools: `artifacts/tactics3/ab.sh` (paired A/B runs), `h8sum.py` (one run), `h8pool.py` (pooled), `missions.sh` (frozen-binary
  mission runs, one at a time).
- Telemetry (cumulative unless noted): `ai_fire_aimed`, `ai_fire_supp`, `ai_fire_offscreen`, `ai_fire_cover_pct` (of ALL rounds),
  `ai_player_hits`, `ai_dmg_offscreen`, `ai_dmg_unfair`, per frame `ai_onscreen_n` / `ai_onscreen_near_m`, `ai_view_us`, `ai_h8`,
  `ai_hold_running`, `ai_cover_kept`, `ai_cover_runs_dropped`, `ai_blind_covers`.

## BUG-013 (mission 1 tower stall) — not an AI cause
The player collides with `WorldSolids` only (bots are never obstacles). Door 1034's gap is x 14.35..15.65 (centre 15.0) and
wp94/wp95 sit at x 14.75 (centre must be 14.70..15.30 for r 0.35); with the harness's 0.5 m arrival the stalled run was "reached"
at (14.32, 6.0, -52.79), then steered into the wall-end corner and slid along the face for 150 s. Fix = route keys (PARENT file),
exact replacement in `comms/requests-TACTICS3.md` R1.

## Measured
See `comms/board-TACTICS3.md` (TACTICS3-4 onward) for the final tables; summary filled in at the end of the wave.
