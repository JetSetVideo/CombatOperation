# SETS-A — wave 2 notes (Map specialist + 3D set artist + Historian, M1–M4)

Owns `co_world/src/maps/{l01_castle,l02_villa,l03_base,l04_yacht,kit,palette}.rs`, `co_game/src/plugins/world.rs`.
Scope: F3 sets for M1–M4 with `PropDef`, F12 geometry (cover lines, mid-cover on the pistol levels M2/M4), night
lit windows + lamps (M1/M4).

## What was built
| Level | Set (props, decoration only) | New solids (all tagged `set ...`) |
|---|---|---|
| M1 Werfen 1954 (night, snow) | rock buttresses + snowy scree on the crag faces, crag falling north; crenellations on all 4 curtain walls, snow on the wall-walks; 4 round corner towers with snow-capped cones; gatehouse (block + snowy gable, 2 half-round flanking towers, portcullis, arch, coat of arms); **Bergfried** round keep 24 m + cone roof + flag (landmark); keep/archive tower merlons + roof snow + bartizan; lit windows/slits; cable car (2 cables lower→upper station, lattice pylon, gantry + bullwheel, 2 red cabins with lit windows); snowy gable roofs + chimneys + shutters on the village; chalet balcony; onion-dome church; frozen fountain; US Army jeep (American zone 1954); lamp posts; snowy pines (in-bounds, trunk solid) + forest ring; Alpine massifs; snowfield to ±700 m | Bergfried core, 2 gate-tower cores, church nave + tower, jeep, fountain, 11 pine trunks, 9 cover posts (cube trees removed: −16) |
| M2 Villa Les Mouettes 1959 (dusk, pistol) | terracotta tiled eaves band round the villa roof, open belvedere loggia with terracotta roof, parapet cap, string course; shutters + lit windows; balcony with balusters; bougainvillea; roof pergola + vine; terracotta pool house; pool rim, diving board, parasols; terrace-B balustrade (balusters); garden-party string lights (terraces) + paper lanterns over the gate; party tables + candles; lamp posts; gate pillars + urns, terracotta wall coping; **gate lodge** (terracotta roof, shutters, lit windows); umbrella pines, palms, cypress rows, oleanders; Citroën DS19 + chrome on the parked cars; beach strip, shore rocks, sea to the horizon, sailboats, Cap Ferrat headlands, hill villas | DS19, lodge, 7 pine trunks, 8 cypress trunks, 18 `set cover` (benches/urns/planters/sideboard/piano/crates), 3 cover posts (cube trees removed: −20) |
| M3 Kingfisher Cay 1963 (day) | palms (beach, start view, compound edges), mangroves with arching roots (swamp), reeds, sand/mud lobes on the straight water edges, lagoon + sand spits + surf + reef rocks (irregular shoreline), sea round the island; compound barbed wire + danger signs; watchtower thatch + searchlight; transmitter lattice braces, **radar dish** (dish + hub + feed horn + struts + pedestal), aerials, beacon, guy wires; bunker hazard stripe + roof radar + vents; cylindrical fuel tanks; hangar gable roof + sign; seaplane (fuselage, wing, floats, tail, prop); launch; quay bollards + crane; jeep; canoes + drying net; **volcano** backdrop with plume; neighbouring cays; jungle canopy ring | 7 mangrove trunks, 6 palm trunks, 7 cover posts (cube trees removed: −26) |
| M4 Port Hercule 1968 (night, pistol) | **Calypso Nera**: black hull (solid recoloured), teak deck, pointed bow + rounded stern, gold sheer stripe, red boot-top, portholes (glow), lit superstructure windows, trim, raked funnel with gold band, mast + yard + radar + masthead/port/starboard lights, **dressing lights bow→mast→stern**, jackstaff, Monaco ensign, cushions, tender; **Riva runabouts** (8 + the moored speedboat), 5 sailing yachts with anchor lights; Belle-Époque **quay lamps** on every lamp post + 5 glow-only; **casino** silhouette (twin towers with copper cones, dome on a drum, pediment, clock, cornice, portico columns + lit canopy, lit arched windows); café awning (striped) + shutters; harbour office windows; lighthouse drum + gallery + lantern room + red cap; 1968 cars (body, wheels, headlights); palms on the boulevard; breakwater + green/red harbour lights; open sea; **hillsides of Monaco** (La Condamine south, Monte-Carlo NE, Le Rocher NW with the Prince's palace) with 35 pastel blocks and lit windows | 2 casino towers, 5 palm trunks, 20 `set cover` (planters/crates/nets/drums/pontoon crates), 6 cover posts |

Shared kit (`kit.rs`, add-only): `side_normal`, `jitter`, `WinSlot` + `house_windows(&House)`, `Kit::{pbx, gbx, span, rod,
gable_roof, merlons, round_tower, dress_window, mountain, massif, snowy_pine, conifer, far_pine, umbrella_pine, cypress,
bush, string_lights, lamp_post, balusters, runabout, rock, sheet, mangrove, volcano, post_cover}`.
`palette.rs`: M1 fog 25/130 → 60/520 (the castle at 105–150 m was fully fogged from the start zone).
`world.rs`: emissive props draw `base_color × glow` (HDR) so lit windows / lanterns / neon read brighter than lit
surfaces (unlit materials ignore `emissive`).

## Tests (co_world, `CARGO_TARGET_DIR=target-setsa cargo test -p co_world`) — 43/43 green
- `kit::sets_a_tests::sets_a_counts` — prints solids/props per tag (`-- --nocapture`).
- `sets_a_solids_keep_mission_routes_clear` — every `set ...` solid stays ≥ 0.4 m (+capsule) off the goto route of
  `mission_<id>_run.json` for M1–M4.
- `sets_a_pistol_levels_have_mid_cover` — **F12 closure number**: longest scripted-route stretch with no cover solid
  (0.8–3.2 m tall, base on the walker's floor, ≤ 4 m from the path): **M2 129.5 m → 14.6 m, M4 171.0 m → 8.5 m** (< 15).
- `sets_a_probe::sets_a_probe_box` — debug aid (`SETS_A_PROBE="<id> x0 y0 z0 x1 y1 z1"` lists overlapping solids).
- The MAPS invariants (spawns, reachability, ≤ 400 solids, ≤ 3 shadow casters, straight patrol legs) all hold.

## Numbers
| level | solids before → after | props before → after | lights | world_build_ms (one-off) |
|---|---|---|---|---|
| M1 | 389 → 400 | 0 → 610 | 9 (unchanged) | 4.6 |
| M2 | 200 → 222 | 0 → 619 | 8 | 0.4 |
| M3 | 249 → 243 | 0 → 574 | 5 | 2.3 |
| M4 | 353 → 388 | 0 → 611 | 13 | 0.7 |
No new `LightDef`s (F2 budget is RENDER2's); all new light is emissive props. WORLD per-frame systems are trivial
(`tick_level`, `apply_fog`); the only cost is the one-off build above.
Pixel probes, J2/J3 start frame (pxstat mean / sd): M1 92.3/50.6 → 105.8/50.2; M2 124.8/45.4 → 102.8/52.4 (more dark
architecture + foliage in frame); M3 188.4/43.8 → 183.3/53.8; M4 83.6/56.9 → 100.0/50.8. Castle region of M1 J3
[900,250,2300,1050]: mean 62.7 → 82.5.

## Before / after (V1 jury frame → wave-2 frame; `sets-a_reel` = jury_reel keys, shots J2@4.6, J3@6.6, 13.0, J8@16.2)
- M1: `docs/jury/V1/inputs/full/M1_J3.png` → `artifacts/shots/w2-sets-a/m1_reel_b/001_004.6s.png`; M1_J9 →
  `m1_reel_b/004_016.2s.png`; overview `artifacts/shots/w1-maps/overview_1/` → `m1_ov_b/`.
  Vision: "crenellated wall with central gate, round keep with conical roof + flag, round towers, mountains, snowy pitched
  roofs, orange lit windows" (V1: "flat-roofed blocks, no castle, no snow").
- M2: `M2_J3.png` → `m2_reel_b/001_004.6s.png`; overview → `m2_ov_a/`. Vision: "gate with terracotta roof, string lights
  with paper lanterns over the wall, villa with terracotta eaves in the distance".
- M3: `M3_J3.png` → `m3_reel_b/001_004.6s.png`; overview → `m3_ov_a/`. Vision: "palm trees with fronds, radar dish,
  distant volcano, sea"; overview: mangroves with prop roots, lattice transmitter + dish, hangar roof, volcano.
- M4: `M4_J3.png` → `m4_reel_b/001_004.6s.png` (+ `m4_reel_a`); overview → `m4_ov_a/`. Vision close-up: "black-hulled
  yacht, lit amber windows, mast with yard, green/red navigation lights + masthead light, moored boats, amber lantern
  lamp posts along the waterfront".

## Mission runs (must still complete) — final maps
- M1 `mission_1_run`, final M1 (binary `artifacts/sets-a/co_bin_m1run2`, incl. cover posts): **completed=true, phase 2,
  260.2 s, grade B**, objectives 11 + 12, debrief written (`artifacts/shots/w2-sets-a/m1_run2/debrief.json`). Earlier run
  on the first dressed castle: completed, 249.6 s (`m1_run/`).
  TACTICS' check (stuck on tower floor 2 at (10.65, 12.4, -52.65), alarm=1): no SETS-A solid exists in the tower
  (probe `SETS_A_PROBE="1 9.5 12.45 -58 14 14.2 -51"` = original walls/sills/windows/floor2->roof flight only); the agent
  was pinned at z -52.6 with the descent hole open in front of it — a body on the flight (AI behaviour) is the likely cause.
- M4 `mission_4_run`, final M4 (`co_bin_m4run2`): **completed=true, phase 2, 263.4 s, grade B** (`m4_run2/debrief.json`).
  Run 1 (`m4_run/`) stuck in the cabin after the safe; stateroom curtain moved off that path.

## Coordination
- CAMERA2 landmarks posted ([SETS-A-2]); consts `LANDMARK` in each level file (M3 also `VOLCANO`, now (80, 65, −250)).
- RENDER2: M1 fog note + emissive-only lights ([SETS-A-3]).
- TACTICS: cover lines on M2/M4 + `post_cover` next to every open patrol stop they listed for M1–M4 (25 posts placed).

## Open items
- Mountains on M1 still read as "flat triangles" to the vision model in the J2 frame (cel-shaded cones); a drawn
  backdrop card (RENDER2/INK2) would read better than geometry at 250–330 m.
- M3 irregular shoreline reads from above (overview) but at eye level the swamp edge is still a straight line.
- M2: the villa sits 104 m from the spawn behind the garden wall; the start frame carries the Riviera read with the
  lodge/lanterns/eaves, the full villa reads from terrace A onward.
