# MISSIONS — wave 1 notes (Historian + Cinematographer)

## 1. What is built
| Piece | Where | What |
|---|---|---|
| Campaign data | `crates/co_world/src/missions.rs` | `missions()` (10 `MissionDef`s built from `def::CANON` + a story table), `mission(id)`, `objective_specs(m)` / `objective_spec(m, id)` (ids `m*10+k`, MAPS' scheme), `apply_specs(&mut LevelDef)` (my kind/label/optional/score win, MAPS' pos/radius kept; unplaced ids -> end-zone centre, radius 0), `objective_defs`, `matricule_ok`, `conditions_line`, `CATALOGUE` (mirror of COMBAT ids + `era_from`), `weapon_min_year` |
| Scoring | `crates/co_world/src/scoring.rs` | `RunStats -> score() -> ScoreCard { objectives, speed, accuracy, accuracy_ratio, style, style_lines, total, percent, grade }`, `multi_kill_extras`, `speed_points`, `accuracy_ratio`, `grade_for` |
| Client flow | `crates/co_game/src/plugins/mission.rs` | briefing dossier UI, objective tracking, alarm, combat bookkeeping from `SimEvent`, `MissionStatus` every frame, `ObjectiveCompleted` events, debrief comic panels, telemetry `mission_*` |
| Scenarios | `crates/co_game/scenarios/mission_briefing.json`, `mission_<id>_run.json` | dossier screenshots; scripted start -> end walks |

### Agents (one per era, matricule `CO-<year>-<2 digits>-<letter>`)
| # | Year | Place | Operation / title | Agent | Matricule |
|---|---|---|---|---|---|
| 1 | 1954 | Werfen, castle (winter night, snow) | EDELWEISS — Where the Ravens Nest | Hugo Valcourt | CO-1954-07-K |
| 2 | 1959 | Cap Ferrat, villa (summer dusk) | OPALE — A Thief on the Corniche | Celeste Marchand | CO-1959-03-C |
| 3 | 1963 | Crab Key, secret base (spring day) | OBSIDIAN — The Beam over Crab Key | Nathaniel Crane | CO-1963-11-J |
| 4 | 1968 | Monaco, yacht (summer night) | CALYPSO — Night Tide at Port Hercule | Vittoria Lanza | CO-1968-05-V |
| 5 | 1972 | Berlin, rail yard (autumn night, fog) | KESTREL — Wagon Seven | Konrad Feld | CO-1972-09-B |
| 6 | 1977 | Marseille, docks (autumn day, overcast) | MISTRAL — The Aluminium Case | Antoine Mercadier | CO-1977-02-M |
| 7 | 1985 | Val Verde, jungle compound (summer dawn, rain) | TOUCAN — Rain at First Light | Ray Calderon | CO-1985-14-R |
| 8 | 1988 | Los Angeles, skyscraper (winter night) | TINSEL — Silent Night, Halcyon Tower | Dana Whitlock | CO-1988-24-W |
| 9 | 1997 | Hong Kong, commercial center (summer dusk, rain) | LANTERN — Rain on the Glass Atrium | Kit Lau Wing-kei | CO-1997-06-H |
| 10 | 2010 | Tangier, medina rooftops (spring day) | SIROCCO — Rooftops of the White City | Nour Benali | CO-2010-01-T |

Historian rules applied: real history is public background only (four-power Austria 1945-55, Fifth Republic 1958, Jamaican
independence 1962 + missile crisis, May 68 / Prague Spring, the 1972 Basic Treaty, the 1970s Marseille docks, the 1997 Hong Kong
handover, Tangier's new container port). Every organisation, villain and named person is fictional (THE GREY HAND, LE SYNDICAT OPALE,
THE OBSIDIAN FOUNDATION, Lucien Varga, SECTION GREY, THE CARLOTTI SYNDICATE, FRENTE SOMBRA, Anton Kessel, THE JADE LANTERN,
PROJECT NOCTUA...). The player's agency is the C.O.D. (Combat Operation Directorate); each dossier is signed by an era desk letter
that matches the matricule letter. Text is ASCII only (Special Elite glyph coverage; tested).

## 2. Scoring (documented weights, `scoring.rs` header)
- objectives = sum of done objectives' `score` (required 400-1000, optional 400-800).
- speed (completed runs only) = `2000 * par / (par + t)` -> 2000 at t=0, 1000 at par, 667 at 2 x par (strictly decreasing).
- accuracy (completed runs only) = `1500 * min(hits, shots) / shots`; 0 shots = 1.0 (ghost run). BodyHit pellets are clamped to shots.
- style: headshot 100 · through-the-wall (penetration) kill 150 · ricochet kill 250 · long shot >= 50 m 120 · multi-kill 200 per
  extra kill chained within 2 s · silent takedown (victim was Unaware/Suspicious last frame) 150 · no alarm 500 · no damage 400.
- grade: percent = total / (all objective scores + 1000 + 1500 + 900); S >= 1.00, A >= 0.85, B >= 0.70, C >= 0.55, D below, F = not completed.
- Client attribution (mission.rs): each player BodyHit is linked to the player projectile whose last streak (`ProjectileView`
  prev -> pos) passes within 0.6 m of the hit point; a kill is "through the wall" / "ricochet" only if that projectile earlier emitted a
  Penetration (not Flesh/Bone/Kevlar) / Ricochet. Long shot = player-victim distance at the Killed event.

## 3. Mission flow (client)
1. `Startup`: mission def (`--mission N`; 0 = Proving Ground training dossier), level objectives from `maps::level(N)` +
   `apply_specs`, Eliminate target = first bot with `role == "officer"` (actor id `100 + index`), briefing UI spawned.
2. Briefing: Space / Enter / gamepad South closes it. With `--scenario`: auto-close after 2 s real time, except scenarios whose
   name starts with `mission_briefing` (kept open for dossier shots).
3. Running (system after `CoSet::Destruction`, before `CoSet::Camera`): Reach = horizontal distance <= radius; Retrieve/Sabotage/Rescue
   = within max(radius, 1.5 m) and (F / interact pressed, or 1.5 s spent there = "search" so scripted runs can complete); Eliminate =
   Killed of the target (first `officer`, else the bot spawned nearest the Eliminate point); StayUndetected fails on any bot
   `AlertState::Combat` or awareness cause "alarm" (an `Alarm` InteractiveC `on` only means powered).
4. Finish = in end zone with all required objectives done (or player killed -> F). Debrief panels: title strip, OBJECTIVES, SPEED,
   ACCURACY, STYLE, TOTAL, GRADE stamp.

## 4. Shot list for CAMERA (Cinematographer) — film moments, framings, set pieces
Grammar for all missions: the gameplay camera is an over-the-shoulder 3/4 rear (TPS). The "comic" moments are short scripted
cut-ins (<= 1.5 s, never during player input bursts) and inset panels (FXHUD). Framings are named by comic panel types:
SPLASH (full-width establishing), TIER (wide strip), INSET (small square), CLOSE (face/hand/object), WORM (low angle up), BIRD (high down).

### M1 · 1954 Werfen castle — Where Eagles Dare / The Great Escape
- Opening SPLASH: cable car gondola crossing the snow-filled valley, castle lit above, BIRD from 25 m over the cable line, lens 35 deg.
- Set piece: fight on the cable-car roof (Where Eagles Dare) — TIER side-on, wind snow streaks horizontal, ink speed lines.
- Archive tower: CLOSE on gloved hand lifting the microfilm canister, desk lamp single light source, deep blue night tones.
- Alarm bells: if triggered, INSET of the bell tower swinging with "DONG! DONG!" lettering.
- Exfil: motorcycle at the gatehouse (The Great Escape) — WORM from the snow at wheel level as the player reaches the end zone.
- Palette: blue-white snow, warm yellow window light, red accent only on the Grey Hand armbands.

### M2 · 1959 Cap Ferrat villa — To Catch a Thief / North by Northwest
- SPLASH: villa on the cape at dusk, pink-orange sky, pines in silhouette, sea below (wide 50 deg from the cove).
- Rooftop crawl along terracotta tiles (To Catch a Thief) — BIRD over the roof ridge, cat-like low silhouette.
- Party terrace: TIER at guest eye-level, lanterns, the necklace glinting (single specular highlight).
- Cliff path to the cove: high exposure, open ground with a lone pursuer car/plane silhouette on the ridge (North by Northwest homage, no
  vehicle gameplay needed) — wide, small figure, big negative space.
- Fireworks at exfil (if objectives done): flashes drive eye adaptation; INSET "FWOOSH".

### M3 · 1963 Crab Key base — Dr. No / You Only Live Twice
- SPLASH: north beach at dawn-day, turquoise water, volcano cone behind. Lens 28 deg, horizon low.
- Mangrove path: WORM through roots, green filtered light, guard boots splashing.
- Volcano hangar / control room (You Only Live Twice): BIRD from the gantry over the transmitter dish, steel and white overalls.
- Sabotage: CLOSE on the charge placement, then a 1 s TIER of the dish tipping, "KA-BRAKK!".
- Exfil seaplane at the jetty: wide, prop wash spray.

### M4 · 1968 Monaco yacht — Thunderball / The Thomas Crown Affair
- SPLASH: Port Hercule at night, harbour lights reflected, the yacht lit gold, casino on the hill.
- Boarding from the pontoon: low over-water WORM (Thunderball underwater mood above the surface), rope and fenders.
- Stateroom safe: split-screen INSET triptych (Thomas Crown multi-panel) — hands on dial / guard in corridor / party on deck.
- Chess motif: a chessboard on the aft deck — CLOSE as the player passes ("checkmate is a quiet word").
- Exfil speedboat from the stern: TIER side-on, wake lines in ink.

### M5 · 1972 Berlin rail yard — The Spy Who Came in from the Cold / Funeral in Berlin
- SPLASH: fog-drowned yard, sodium lamps making cones (volumetric), signal box on stilts, black-and-grey palette with one sickly yellow.
- Signal box: BIRD from the box window over the tracks; patrol torches moving in the fog.
- Wagon seven: CLOSE on the crate stencil "MACHINE PARTS"; the coffin-crate opening (Funeral in Berlin).
- Searchlight sweeps: long shadows, the player framed small against the wall of wagons (cold, lonely).
- Exfil storm drain: WORM looking up the ladder, fog spilling in.

### M6 · 1977 Marseille docks — The French Connection / Ronin
- SPLASH: overcast flat light, gantry cranes, containers, the freighter's hull filling half the frame.
- Warehouse 14: TIER through slatted wood (bullets shred plywood — penetration showcase).
- The case: CLOSE on the aluminium case under a single bulb; everybody wants it (Ronin) — 3 INSETs of 3 crews' faces when it is picked up.
- Gantry crane: BIRD from the crane cab; jamming it is a destruction set piece.
- Exfil car at gate 3: low TIER at bumper height (car-chase grammar), engine "VROOM".

### M7 · 1985 Val Verde jungle — Commando / Predator
- SPLASH: dawn rain over the river, rope bridge, mist in the canopy; green-gold palette, rain streak overlay.
- Treeline POV: occasional BIRD "watcher in the trees" shot from canopy height looking down at the player (Predator homage; no creature).
- Fuel depot: TIER explosion with fire + heat shimmer, "KA-BOOM!" panel; drums cascading.
- Hut rescue: CLOSE on cut ropes; hostage silhouette in doorway.
- Exfil helicopter on the ridge: WORM with rotor wash flattening grass.

### M8 · 1988 LA skyscraper — Die Hard / Heat
- SPLASH: night skyline, the tower half-lit, Christmas lights on the party floor, a helicopter searchlight.
- Service stairwell: vertical BIRD down the stairwell shaft (vertigo), red emergency light.
- Office floors: glass partitions (shatter showcase), barefoot agent — CLOSE on feet on broken glass (no gore, just "CRUNCH").
- Vault relay: CLOSE on sparks (electrical conductivity showcase).
- Heat homage: disciplined crew advance in open-plan office — TIER from low cover, muzzle flashes lighting faces.
- Exfil rooftop helipad: WORM up at the helicopter, city below.

### M9 · 1997 Hong Kong commercial center — Police Story / Hard Boiled / Face/Off
- SPLASH: dusk rain on the glass atrium, neon signs reflecting, escalators crossing diagonally (great diagonal panel).
- Teahouse: TIER with birdcages hanging (Hard Boiled), wooden screens to shoot through.
- Mirror stand-off: two figures mirrored in a glass storefront (Face/Off) — CLOSE + its reflection side by side.
- The light pole slide (Police Story): BIRD from the top of the atrium as the player reaches the ground-floor exit.
- Doves on the mezzanine scatter on gunfire — particles + "FLAP FLAP".

### M10 · 2010 Tangier medina rooftops — The Bourne Ultimatum / Inception
- SPLASH: white-blue medina from above at noon, harsh sun, sharp short shadows, satellite dishes and laundry lines.
- Rooftop chase: handheld-feel TIER (more camera trauma), jumps between roofs framed side-on.
- Window jump into an apartment (Bourne): WORM through the window frame.
- Cafe and narrow alleys (Inception's Mombasa chase, shot in Tangier): alley squeeze, crowd silhouettes.
- Exfil port gate: wide with ferry funnel; a quiet final panel "FILE CLOSED".

## 5. How to see it
- Dossier: `./target/debug/combat_operation --scenario mission_briefing --shots artifacts/shots/w1-missions/briefing_m<N> --mission <N>`.
- Full runs: `--scenario mission_<N>_run --mission <N>` (N = 1, 4, 8); debrief at the end.
- Interactive: `--mission N`, Space closes the dossier, F interacts, the debrief appears in the end zone.
- Tests: `CARGO_TARGET_DIR=target-missions cargo test -p co_world` (missions 8 + scoring 8 of mine).

## 6. Measured numbers
- Tests: `CARGO_TARGET_DIR=target-missions cargo test -p co_world -- missions:: scoring::` -> 16 passed (8 missions, 8 scoring).
- Dossier frames (1280 copies, `artifacts/missions/pngstat.py`): paper fraction 0.678 / 0.678 / 0.680 / 0.681 for missions 1 / 4 / 8 / 10,
  0 bright pixels in the bottom margin (opaque backdrop hides the HUD). Telemetry `mission_loadout_unresolved = 0` (all 5 ids resolve in COMBAT).
- Successful debrief (`CO_MISSION_TEST_DEBRIEF=12`, scenario `mission_combat`, mission 0): objectives 1600 + speed 1818 (t = 12 s, par 120 s:
  2000*120/132) + accuracy 273 (4/22 hits) + style 400 (untouched) = 4091 = 82% of reference 5000 -> grade B. Vision read of the frame matches
  every number. Failed debrief (agent killed by the AI in `mission_0_run`): grade F, 0 speed, 0 accuracy.
- Live counters during `mission_combat`: shots 22, hits 1, headshots 1, kills 1, style 250 = headshot 100 + silent takedown 150.
- Cost: `mission_cpu_ms` 0.005-0.019 ms/frame; `tour` p50 9.07 ms, mean 12.48 ms (22:40 binary with every lane's work; BRIEF baseline 18.6 ms).
- Open-loop route walking measured: run 3.96 m/s on the range, ~3.0-3.5 m/s on mission 1 snow; sneak 1.29 m/s; a 90 deg turn in 1 s lands
  within 0.25 deg; turn quantisation is 1 frame x rate per turn (no reset) -> closed-loop `goto` requested (R2).

## 6b. Test hooks / tools
- `CO_MISSION_TEST_DEBRIEF=<s>`: after `<s>` s of play, completes every non-stealth objective and counts as standing in the end zone
  (debrief screenshots only; MISSIONS state only, nothing else is touched).
- `artifacts/missions/route2scenario.py <id> [--sneak] [--max-wp N] [--name NAME]`: MAPS route (`artifacts/maps/routes.md`) -> scenario.
- `artifacts/missions/pngstat.py <png> [x0 y0 x1 y1 fractions]`: paper / ink / stamp-red fractions + bottom-margin brightness.

## 7. Known gaps / requests
- OPEN (blocker for full runs): start -> end walks for missions 1/4/8 need the closed-loop harness `goto` key (requests R2). Open-loop
  scenarios `mission_{1,4,8}_run.json` (generated from MAPS routes, sneak) are in place: mission 8 run keeps hp 100 for 195 s but never climbs
  the stairs; mission 0 daytime runs end with the AI killing the agent (honest F debrief). Regenerate with goto keys once R2 lands.
- Reviews: MAPS-6 FAIL (Reach without a height gate) -> fixed -> MAPS-9 PASS. MISSIONS reviewed RENDER: PASS round 1 (MISSIONS-15) and round 2 (MISSIONS-17).
- Harness has no `interact` key: Retrieve/Sabotage/Rescue also complete after 1.5 s inside the radius ("search").
  REQUEST PARENT: add `interact: bool` to `harness::Key` -> `it.interact_pressed = k.interact && !prev.interact`.
- Bot roles are not on the Bot entity; I map `Actor.id = 100 + i` to `LevelDef.bots[i].role` (AI keeps that scheme).
- The sim is not paused while the dossier is up (`MissionStatus.briefing_open` is published for lanes that want to pause).
- Rescue = freeing the hostage at the point; no escort AI yet (wave 2: hostage follows, must reach end zone alive).
