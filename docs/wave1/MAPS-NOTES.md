# MAPS — wave 1 notes (Map specialist)

## What was built
| Item | Where |
|---|---|
| `maps::level(id)` for 0 (Proving Ground) and 1..=10 (CANON), `LEVEL_IDS` | `crates/co_world/src/maps/mod.rs:23-45` |
| Builder kit: walls with door/window/shopfront gaps, slabs (+holes), steps/stairs/ladders, railings, multi-floor `House` with alternating 2-lane stair flights + roof access, crates, trees, cars, lamps, power circuits, water, curtains, doors, bots, objectives | `crates/co_world/src/maps/kit.rs` (wall :265, steps :329, ladder :344, house :370, lamp :472, circuit :478) |
| Era palettes + sky presets (time of day x weather) | `crates/co_world/src/maps/palette.rs:7` (`era_palette`), `:36` (`apply_sky`) |
| 11 maps | `maps/l00_proving.rs` .. `maps/l10_medina.rs` |
| Analysis: multi-layer walk grid, A*, flood fill, LOS, chokepoints, PNG export, stats | `crates/co_world/src/analysis.rs` (WalkGrid::build :46, neighbours :160, astar :254, visible :301, analyse :366) |
| Export tool | `crates/co_world/examples/map_analysis.rs` (`--debug x0 z0 x1 z1`, `--why x y z`, `--dump`) |
| Level tests | `crates/co_world/src/maps/tests.rs` (10 tests incl. straight patrol legs + MISSIONS contract) + `analysis.rs` tests (6) + palette (1) = **17 MAPS tests** (co_world total 33) |
| Client builder | `crates/co_game/src/plugins/world.rs` (`build_level` :134, `apply_fog` :304) |
| Scenarios | `crates/co_game/scenarios/maps_overview_{0..10}.json` (4 cam shots each) |

## Rules / parameters (all from code)
- Kit stairs: rise <= 0.40 m, run 0.40 m (`kit.rs:12-14`); ladders 0.50 / 0.40; escalators (mall) 0.50 / 0.50. Rule: **run > controller
  RADIUS 0.35**, otherwise the step two ahead (> 0.55 m higher) pushes the capsule back (player.rs `collide`).
- House stairwell: two 1.4 m lanes on the west wall, flights alternate N/S, each slab gets a hole over the arriving flight (+0.1 m margin).
- Walk grid (`analysis.rs:16-22`): 0.5 m cells, one node per walkable surface per cell (multi-layer). Surface candidates = tops of solids
  overlapping the cell (not railings/glass/water, footprint >= 0.25 m) + ground 0. Walkable iff no solid occupies [y+0.55, y+1.8] within 0.35 m
  of the cell centre and the surface is not buried. Edges: 8-neighbours with dy in [-4, +0.55] (diagonals need both orthogonals), straight jumps
  over 1-4 cells (0.5-2 m) when the crossed cell's top <= take-off +0.3 and landing in [-1.5, +0.3]. Water interactive volumes block nodes below
  their surface.
- LOS: 160 sampled reachable points (eye 1.6 m), per 2 m cell fraction visible from that cell's topmost reachable node, glass see-through.
- Concentration: route start -> objectives (greedy nearest) -> end, splatted r = 1.5 m (red); bot patrol legs A* (blue); overlap = magenta;
  yellow squares = chokepoints (route width <= 2 m measured perpendicular to the path, clustered 4 m).
- Lights in client: no point-light shadows by default, <= 1 spot shadow, no lamp shadows in daylight (`world.rs:236-262`).
  Night preset: moon 6 lux, ambient 80 (raised from 1.5 / 35 after night overviews measured std 2-10 grey levels).
- Colours in `LevelDef` are LINEAR (kit authors sRGB via `srgb()`); client uses `Color::linear_rgb`.
- Objective ids = mission*10 + k (MISSIONS-5 table); Eliminate target = bot role `"officer"`; labels are `PLACEHOLDER ...` (MISSIONS `apply_specs`).

## Measured (`artifacts/maps/stats.md`, regenerate with `CARGO_TARGET_DIR=target-maps cargo run --release -p co_world --example map_analysis`)
| level | size | solids | inter. | lights | bots | walkable % | multi-level % | max h | longest sightline | start->end | route |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 Proving Ground | 110x150 | 48 | 12 | 4 | 5 | 99.3 | 0.0 | 6.2 | 174 | 87 | 149 |
| 1 Werfen Castle | 160x180 | 389 | 70 | 9 | 10 | 97.3 | 1.7 | 15.6 | 190 | 159 | 390 |
| 2 Villa Bellevue | 140x160 | 200 | 51 | 8 | 10 | 81.8 | 4.1 | 9.8 | 177 | 172 | 305 |
| 3 Crab Key | 180x180 | 249 | 54 | 5 | 12 | 77.9 | 1.8 | 12.0 | 226 | 180 | 369 |
| 4 Port Hercule | 120x180 | 353 | 82 | 13 | 12 | 55.3 | 6.2 | 8.7 | 207 | 177 | 320 |
| 5 Rangierbahnhof Ost | 120x180 | 246 | 44 | 10 | 11 | 92.6 | 1.0 | 8.0 | 186 | 167 | 411 |
| 6 La Joliette | 160x160 | 398 | 72 | 5 | 12 | 79.3 | 5.2 | 10.0 | 183 | 162 | 431 |
| 7 Val Verde | 180x180 | 259 | 28 | 6 | 12 | 89.5 | 0.9 | 6.4 | 217 | 174 | 369 |
| 8 Nakagawa Plaza | 100x120 | 339 | 75 | 14 | 12 | 95.4 | 12.5 | 21.0 | 142 | 136 | 269 |
| 9 Golden Harbour Centre | 120x140 | 183 | 42 | 9 | 12 | 96.1 | 32.3 | 10.0 | 148 | 122 | 368 |
| 10 Tangier Medina | 160x160 | 345 | 48 | 4 | 11 | 67.0 | 1.2 | 6.5 | 176 | 159 | 549 |
Analysis of all 11 maps: 0.1-0.4 s each (release).

Perf (debug, `tour`, mission 0): before 42.8 ms p50 (machine under sibling load) / probe baseline 18.6; after 18.4-18.5 ms p50.
Shadow budget experiment, maps_overview_8: 1 point caster 72.5 ms -> 0 point + 1 spot 24.6 -> none 19.0 ms p50. After the default change all
11 overviews ran 18.5-19.3 ms p50 except map 5 (25.1, fog night) in the same batch; later reruns at load average 14 gave 29-38 ms, so
absolute numbers are only comparable inside one batch.

## How to see it
`./target/debug/combat_operation --scenario maps_overview_<id> --mission <id> --no-hud --shots artifacts/shots/w1-maps/overview_<id>`
(shots: high oblique from start 1.6 s, from end 3.6 s, top-down 5.6 s, eye level at start 7.6 s). Play: `--mission <id>`.
Maps: `artifacts/maps/<id>_{height,los,concentration}.png`, `stats.md`, `routes.md` (route waypoints for MISSIONS' scenarios).

## Known gaps
- Geometry is AABB blockout (no slopes/round shapes); escalators/ladders are steep step stacks (by design "ladders as ramps").
- Top-down overview shots are fogged on fog/snow maps (fog end 55-130 m < camera height 100-160 m).
- Bot patrol legs are straight lines; test `patrol_legs_are_straight_walkable` guarantees no solid blocks them (legs may still change level via stairs only where authored).
- Rain/snow particles are not MAPS (FXHUD/RENDER); weather only sets fog + light.
- `Window` interactives mirror glass solids (no mesh); `Ladder` interactive has no mesh (steps render).
- Requests to PARENT: none blocking. Nice-to-have: `role: String` in `SpawnPoints.bots` (AI/MISSIONS read `LevelDef.bots[i].role` by index now).
