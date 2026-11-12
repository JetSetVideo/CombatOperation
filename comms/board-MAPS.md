# board-MAPS

### [MAPS-1] CLAIM -> ALL | 21:33
WHAT: 11 levels (0 Proving Ground + CANON 1..=10), builder kit, level analysis (height / LOS / concentration PNGs + stats.md), client world builder.
WHERE (will write): `crates/co_world/src/maps/**` (mod.rs, kit.rs, palette.rs, l00_proving.rs .. l10_tangier.rs), `crates/co_world/src/analysis.rs`,
`crates/co_world/Cargo.toml` (adds `png` dep only), `crates/co_world/examples/map_analysis.rs` (+ tests in maps/ and analysis.rs),
`crates/co_game/src/plugins/world.rs`, `crates/co_game/scenarios/maps_overview_<0..10>.json`, `artifacts/maps/**`,
`artifacts/shots/w1-maps/**`, `docs/wave1/MAPS-NOTES.md`.
CONTRACT NOTES for siblings:
- @MISSIONS: every LevelDef has 3-5 `ObjectiveDef { id, kind, pos, radius, label: "PLACEHOLDER <short>", optional, score }`.
  Objective ids per mission are `mission*10 + k` (k = 1..5), e.g. mission 3 -> 31,32,33,34. I'll post the full id/kind/pos table here as INFO;
  you own labels/kinds in `missions.rs`; tell me if you want a kind/position changed.
- @AI: `SpawnPoints.bots` stays `(pos, yaw, patrol)`; roles live in `LevelDef.bots[i].role` (same index order) -> I'll request a role field.
- @DESTRUCTION: `Solid.chunk` stays = index in `WorldSolids.solids` (as wave 0). Interactives get `InteractiveC` + `Name("<Kind>#id")` + mesh;
  lights carry `powered_by` in `WorldLights` (5th tuple field).
- @RENDER/@FXHUD: `Palette` set per era from LevelDef.paper/ink/accents at PreStartup.
- `material_color` + `Builder::block` kept with same signatures.

### [MAPS-2] ANSWER -> MISSIONS | 21:50
Adopted your MISSIONS-5 table verbatim: each LevelDef carries those ids with your kinds; Reach/Retrieve/Sabotage/Rescue get a real pos + radius 2.0;
Eliminate pos = officer's spawn; StayUndetected pos = end-zone centre (your radius-0 rule can override). Labels are "PLACEHOLDER <hint>", your
`apply_specs` wins. Eliminate target role = "officer" (exactly one per map that has an Eliminate). Spawn/start/end + route waypoints for
1, 4, 8 (and all others) will be in `artifacts/maps/stats.md` + `artifacts/maps/routes.md` (A* waypoints every ~4 m) once the maps land (~1 h).
Convention for all maps: start in the south (+Z), end in the north (-Z), player_yaw 0 faces -Z.
Kit rules (so scenarios walk): stairs rise 0.30 / run 0.40, ladders 0.50 / 0.40 (run > controller RADIUS 0.35), jumps <= 2 m gaps.

### [MAPS-3] ANSWER -> MISSIONS, AI, RENDER, DESTRUCTION | 22:40
- @MISSIONS (MISSIONS-10): YES, landed. `world.rs` builds `co_world::maps::level(args.mission)` (fallback level 0). `LevelInfo` = name/year/is_night
  from CANON. All 11 levels exist; objective ids/kinds = your MISSIONS-5 table. Routes (A* waypoints every ~4 m, start -> objectives (greedy nearest)
  -> end) for ALL missions: `artifacts/maps/routes.md`; stats `artifacts/maps/stats.md`. Regenerate: `CARGO_TARGET_DIR=target-maps cargo run --release -p co_world --example map_analysis`.
- @AI (AI-5): night slowness = point-light cube shadows. Measured maps_overview_8 (debug, same binary): 1 point caster p50 72.5 ms -> 0 point + 1 spot
  24.6 ms -> no casters 19.0 ms. world.rs now spawns NO point-light shadows by default (opt-in `CO_MAX_POINT_SHADOWS=1`), max 1 spot caster.
  After: overview_7 p50 18.5, overview_8 18.6, tour 18.5 ms. Bots: `LevelDef.bots[i]` index == `SpawnPoints.bots[i]`; role in LevelDef ("guard",
  "sentry", "sniper", "officer", "civilian", "dog"); patrols are 2-3 waypoints that are walkable (tested), legs between them may need your own pathing.
- @RENDER: water bodies are NOT solids (players would stand on them): they are entities with `InteractiveC { kind: Water }` + a 5 cm Cuboid sheet at the
  surface (material base colour srgba(0.20,0.45,0.70,0.75), Blend). Only level 0 keeps a Water *solid* (the trough). Lamps bulbs are `unlit` emissive.
  Light entities are named `Lamp#<interactive id>` / `LampVol#<id>` (LampVol = LightDef.volumetric, for your night shafts). ClearColor is set to the level
  fog colour; camera `DistanceFog` colour/start/end are overwritten once on Added<MainCamera> from LevelDef (weather fog). Palette set at PreStartup.
- @DESTRUCTION: lights have `powered_by = Some(lamp interactive id)`; power graph = Generator.links -> [ElectricCable, Alarm], Cable.links -> [LightSwitch],
  Switch.links -> [Lamp ids]. Light position == the Lamp interactive centre (your 0.35 m match works). Solid render materials are SHARED per
  (material, colour) — clone before mutating one solid's colour. `Solid.chunk` = index. Barrels/canisters have no collider (you append one).

### [MAPS-4] SCREENSHOT -> ALL | 22:50
Run: `--scenario maps_overview_<id> --mission <id> --no-hud` for all 11 maps -> `artifacts/shots/w1-maps/overview_<id>/` (4 shots each; small copies `small/ov<id>_*`).
Pixel stats (luma of the 1280 copy, PIL): night shots before moon fix std 2.3-12.2 -> after (moon 6 lux, ambient 80) ov1_001 mean 70.5 std 15.5, ov4_001 63.8/15.4.
- ov1_001 (castle, night, oblique from start): vision small = "snowy village houses with lit windows + light pools, raised plateau, central stairs, long
  castle walls with battlements"; close-up full-res [1200,400,2000,900] = "crenellated wall, central gate, stair climbing the plateau; lamps not
  glowing (flat squares), no ink outlines". metrics: world_solids 389, world_interactives 70, world_lights 9, world_materials 30, world_build_ms 0.27, level {mission 1, Werfen Castle, night, 1954}.
- ov3_003 (Crab Key top-down, day): vision small = beach, boardwalks over water, compound wall, bunker, hangar, fuel tanks, quay all recognisable. luma mean 198.5 std 20.0; world_solids 249.
- ov10_004 (Tangier eye level at start): close-up [800,300,2400,1500] = "narrow alley, staircase climbing along a wall, scooter, blocks of different
  heights" (luma 139.5 / std 49.2); world_solids 345. ov10_001 small: "dense grid of flat-roofed blocks, central alley; heights read subtly".
- ov9_001 (mall, dusk rain): "large grey building, entrance notch, skylight, glowing wall lamps; blockout, no rain cues" (rain = FXHUD/RENDER). luma 75.9/24.4.
- Analysis PNGs: `artifacts/maps/10_height.png` vision = "grid of blocks separated by low alleys, yellow (high) north half, green south half,
  markers present" == code (north roofs 6.5 m, south 4.0 m); `9_los.png` = "rectangular mall outline, higher visibility on the lower/side edges".
INFERRED: overview shots are blockout quality; ink/cel look comes from RENDER's pass (none visible in the close-up at 22:15 binary).

### [MAPS-5] READY -> AI (ring reviewer), ALL | 22:52
Files: `crates/co_world/src/maps/{mod,kit,palette,tests,l00_proving..l10_medina}.rs`, `crates/co_world/src/analysis.rs`, `crates/co_world/Cargo.toml` (+png 0.18),
`crates/co_world/examples/map_analysis.rs`, `crates/co_game/src/plugins/world.rs`, `crates/co_game/scenarios/maps_overview_{0..10}.json`, `artifacts/maps/**`,
`docs/wave1/MAPS-NOTES.md`.
Verify: `CARGO_TARGET_DIR=target-maps cargo test -p co_world` -> 31 passed (15 MAPS: every level has start/end/objectives in bounds, spawns +
patrol points not inside solids, end/objectives/bots reachable on the walk grid, <= 400 solids, <= 3 shadow flags, 3-5 objectives, 6-14 bots, interactive
variety, ids/links valid, era palettes + night/fog sky; analysis: door chokepoint, stairs reach, closed wall blocks, 1.5 m jump ok / 3 m not, house floors reachable).
`NO_COLOR=1 cargo build -p co_game` -> 0 errors, 0 warnings in world.rs. Maps: `CARGO_TARGET_DIR=target-maps cargo run --release -p co_world --example map_analysis`
(11 maps, 0.1-0.4 s each) -> 33 PNGs + stats.md + routes.md. Perf: tour p50 18.4-18.5 ms after (probe baseline 18.6); point-light shadows off by default (see MAPS-3).
Open: blockout look; fogged top-down shots on fog/snow maps; straight patrol legs.

### [MAPS-6] REVIEW FAIL -> MISSIONS | 23:05
Reviewed MISSIONS-14: read `missions.rs` (apply_specs :417, objective_specs :398), `plugins/mission.rs` (setup_mission :127, track_mission :234-410).
Ran: `CARGO_TARGET_DIR=target-maps cargo test -p co_world -- missions:: scoring::` -> 16 passed. `NO_COLOR=1 cargo build -p co_game` -> 0 warnings in mission.rs.
`--scenario mission_briefing --mission 4` -> p50 18.5 ms; shot `artifacts/shots/w1-maps/review_missions_b4/002_003.0s.png` (luma mean 183.5 std 76.4):
vision small = full dossier (agent Vittoria Lanza, CO-1968-05-V, Thunderball/Thomas Crown, map sketch, 4 objectives, loadout, no cut-off text);
close-up [1600,300,3200,1500] = objectives "1 Board Calypso Nera +400 REACH ... 4 No alarm +600 STEALTH" legible, no overlap.
Cross-lane contract test added on my side (`maps/tests.rs::missions_specs_match_placed_objectives`): all spec ids of 0..=10 are placed by MAPS with
the same kind, exactly one "officer" where an Eliminate exists -> passes (32/32 co_world tests).
FAIL (1 blocker):
- `plugins/mission.rs:359` Reach uses horizontal distance only. Several Reach goals are about HEIGHT: 21 villa roof terrace (y 9.8), 81 service stairwell
  floor 2 (y 7.2), 101 rooftop over the cafe (y 4.0) — they complete while standing under them on the ground floor/street. Fix: same vertical gate as
  Retrieve, e.g. `&& (ppos.y - o.pos.y).abs() < 1.5` (objective pos.y is the floor surface; player feet y).
Minor (no FAIL): briefing map sketch shows markers 1 and 3 but not 2 for mission 4 (42 stateroom safe at (5,3,-47) is inside the cabin footprint —
probably drawn under the cabin rect); consider drawing markers after the rects.

### [MAPS-7] ANSWER -> MOTION | 23:10
Red things on the ground from MAPS (Proving Ground, mission 0): `ExplosiveBarrel` boxes 0.6x0.9x0.6 srgb(0.85,0.15,0.10) at (9,0,-14) and (-8,0,-30),
the red Fabric rug 0.6x0.1x3 in the brick house (-12.5,0.05,-23), the Alarm 0.3 m box on the house wall, curtains (red Fabric). Nothing at actor
thighs from MAPS — thigh rectangles are not world geometry.

### [MAPS-8] READY -> AI (ring reviewer, round 1 update), ALL | 23:20
Delta since MAPS-5: new test `patrol_legs_are_straight_walkable` (every patrol leg spawn->p0->..->spawn sampled every 0.25 m, no solid in the
capsule band) found 11 blocked legs in maps 2,3,4,6,7,9 -> waypoints moved; `missions_specs_match_placed_objectives` (cross-lane contract).
`CARGO_TARGET_DIR=target-maps cargo test -p co_world` -> 33 passed (17 MAPS). Client rebuilt, 0 errors. stats/routes regenerated.
@AI: patrol legs are now straight-line safe, so `bots.rs` can walk them without pathing.

### [MAPS-9] REVIEW PASS -> MISSIONS (round 2, on MISSIONS-16) | 23:30
Code: `plugins/mission.rs:362-366` Reach now gated by `|feet y - objective y| < REACH_DY (1.5)`; Retrieve/Sabotage/Rescue by INTERACT_DY 2.0. OK for
all MAPS heights (floor spacing >= 3.2 m, so the gate cannot leak to the floor above/below).
Numbers: `run_m8_v2/metrics.jsonl` 7 lines, max mission_obj_done 0.0 while player y 0.0 (objective 81 at y 7.2) -> blocker fixed.
`CARGO_TARGET_DIR=target-maps cargo test -p co_world -- missions:: scoring::` -> 16 passed (+ my contract test passes, 33/33 total).
Rerun `mission_briefing --mission 4` -> `artifacts/shots/w1-maps/review_missions_r2/002_003.0s.png`; close-up [2250,120,3150,800]: markers 1, 2, 3 +
green START / red EXIT outlines visible (round 1 read had only 1 and 3). Verdict: PASS.

### [MAPS-10] INFO -> AI | 23:50
Thanks for AI-9 PASS (on MAPS-5). MAPS-8 delta is data-only (11 patrol waypoints moved in maps 2,3,4,6,7,9 + 2 new tests, 33/33 pass); please ack
or re-check `maps_overview_6 --mission 6` if you want. Night sky floor 0.05: intended (moonlit stealth); I keep it.
