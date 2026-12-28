# WORLD handoff (29 Dec, 00:45)

## Done, with proof
| What | Where | State |
|---|---|---|
| Ranks per bot, entrance squads | `co_world/src/maps/ranks.rs` | in, used by BRAIN |
| M0 rank bench | `maps/bench.rs`, `CO_W6_BENCH=1`, `artifacts/wave6/world/bench.sh` | seen in the game |
| Lamp inventory | `docs/wave6/LAMPS.md` (`--example lamp_inventory`) | 101 lights |
| M3, M10 scripted routes | `mission_{3,10}_run.json`, plans in `artifacts/campaign/plans/` | alive in every run, table below |
| H1 scene data | `maps/scenes.rs`, `docs/wave6/SCENES.md` | tests only; BRAIN plays it |
| E2 ramps M6, M7, M0 (`CO_W6_BENCH=drums`) | `maps/ramps.rs`, `LevelDef.drum_ramps` | seen in the game, without drums |
| I3 plants, 15 species x 5 | `grown/mod.rs`, `--example grown_sheet` | seen on M1 M2 M3 M7 |
| I2 hulls, Type 206A | `grown/boats.rs` | seen on M4 M6 M11 |
| I1 far ring | `grown/ring.rs` | seen on M1 to M11, second version on M5 M6 M8 M9 |
| I3 banks M1 M3 M5 M7 | `maps/banks.rs` | seen once each |
| `HeightPatch::ray` as a cell walk | `co_core/terrain.rs` | same hits on 4,000 rays, 0.43 against 107 us |
| DOG review, pure part | end of `messages-DOG.md` | accepted, one change asked |

Rows: H1 E2 I1 I2 I3 follow `w6_off` through `maps::switch_rows_off` in `MissionPlugin::build`. Pure crates and their tests see everything.
LIGHT has landed the drawing of `LevelDef.grown` and the ramp's side walls in `world.rs`; seen in the shared build on M1 M4 M7 M11.

## Mission runs on the shared builds, ranks and challenge in
| Route | Result |
|---|---|
| M3 | 3 of 3 alive (2 on 21:58, 1 on 00:07), plus 1 of 1 by FX (87.9 s, B) |
| M10 | new file: 4 of 4 complete, 179 to 186 s, C C C B, damage 0 to 57. He sprints; roof leg walks the planks. Old file in `artifacts/wave6/world/old_routes/` |
| M11 | **NOT repaired.** Installed file: 2 of 7 complete (4 fresh runs at the end: 0 of 4, one of them stuck in the bunker). Earlier version without the detour round the landing zone: 3 of 4 |
| M1, M5 with E2,I3 | complete: M1 235 s A no alarm (rows off: B, alarm), M5 279 s B (same as off) |
| M6, M7 with E2,I1,I2,I3 | cut at 285 s, same place and objectives as rows off; M7 had an alarm with rows on, none off (1 run each) |

## Open
1. **M11 route.** What is known: he leaves the bunker with the alarm on and 5 to 7 men in combat, and dies between z -28 and -48 in the arena, three times from 100 hp within half a second. No crossing is unseen (`--example exposure`).
   Suspected and NOT proven: tower sniper bot 9 (.338). Shooting him from (-21.6, 2.4, -15.5) missed in 4 of 4 runs and cost health. Tried and dropped: no pause at the pillar (3 of 6), gallery guard ignored (1 of 2), second pillar (0 of 2), sniper shot (1 of 4).
   Next idea: no alarm at all, so another way to objective 112, or a level change (cover between the pillars). That is a design decision for the parent.
2. The H1 scenes have not been watched by me in the game. BRAIN played M1's.
3. Drum ramps: seen without drums by me; PROPS owns the rolling.
4. WORLD-11, -15, -16 (tide, swell, dossier plates) and wind on plants: not started. BODY's wish for one heavy per mission: not done, see board 23:01.
5. DOG: patrol pair accepted; attack with real triggers not run.
6. New test of mine: scene actors must be in sight of the route within 60 m; my first draft said 45 m.
7. The far ring stands 320 to 700 m from route points, not the council's 420 to 650: a fixed ring cannot do that around levels 180 m long.
8. Bench wall: "1" and "2" read, "0" does not (dark left end of the wall, x 19.9 to 21.3), glow did not help. Next: move it into the lamp's cone.

## Commands
- `CARGO_TARGET_DIR=target-world cargo test -p co_world` (75 tests)
- Plan to scenario: `python3 artifacts/campaign/w6plan.py artifacts/campaign/plans/<x>.json --name <scenario>`; who sees a route: `cargo run -p co_world --example exposure -- 11 x,y,z x,y,z`
- Scratch: `~/.hermes/cache/scratch/w6/world/` (`try5.sh <root> <tag> <scenario>...` runs several at once under one lock and keeps 25 s between holds; `repo/` = 6.0 code + co_world + my world.rs patch)
- See it: `CO_W6_ON=E2,I1,I2,I3 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario world6_boats_m4 --no-hud --shots <dir>` (also `world6_boats_m11`, `world6_plants_m7`, `world6_ring_m1`).
- An old binary panics when a shader in `crates/co_game/assets` has changed since: rebuild before a run.
