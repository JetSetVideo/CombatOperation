# SETS-C2 notes (wave 3) — Map specialist + set artist + Historian, M8 / M9 / M10 (+ M0)

Files: `crates/co_world/src/maps/{l08_tower,l09_mall,l10_medina,kit_c}.rs` (l00 untouched), scenarios
`crates/co_game/scenarios/sets-c2_m{8,9,10}.json` (static cams, 3.5 s holds, `--no-hud`), tool
`artifacts/sets-c/m8_cover.py` (cubicle -> mission_8_run leg clearance), frozen binaries `artifacts/sets-c/co_w3{a..d}`
(NB: frozen binaries only stay valid while render.rs layouts match the live WGSL). Shots:
`~/.hermes/cache/scratch/sets-c2/{after*,reel*_m*}/` (numbers-only runs, outside the iCloud tree).
BEFORE = jury V2 frames `docs/jury/V2/inputs/full/M8_*, M9_*, M10_*`.

## Finding that shaped M8
Every M8 J-frame (J3–J9) is on the SOUTH PLAZA (spawn z 50). J20's "open office floor, one low rail, 2 glowing pillars"
= fountain rim + jets; J19's "violet corridor" = lit facade bays. So Christmas had to read from the plaza too, and the
office fix (CRTs, desk cover) went onto the floors the mission route really uses (2/3/4, y 7.2/10.8/14.4).

## M8 Halcyon Tower (solids 338 -> 352, props 595 -> 694)
- 7 waist-high cubicles = SOLIDS (`desk` 3.0 x 0.8 x 0.76 m + `cubicle divider` 1.2 m on the side away from the route;
  CRT faces the route): floor 2 (-10.5,-10.6); floor 3 (-10.5,-10.6), (-6,-10.6), (2.4,-14.5), (-0.5,-34.6),
  (16.9,-38.5); floor 4 (-15,-23). Clearance to the nearest same-floor mission_8_run leg 1.25–3.01 m (m8_cover.py),
  all off the bot patrol lines; PARENT's 2.0 m office door untouched.
- CRTs: beige casing is now a low-emissive unlit prop (the night grade turned unlit beige navy) — 7 on cubicles + 7 on
  the old solid desks (floors 0/2/3/4) + pods + reception = 20 `crt`. `crt_kb(.., keyboard)` added (crt() unchanged).
- Christmas on the office floors: glowing gold tinsel + 3 bulbs per divider, Santa hats (2), desk trees, 1.7 m floor
  trees on floors 3/4, wreaths on dividers / elevator core (floors 2-3). Plaza: 8 m tree on a plinth in the fountain
  (replaces the centre jet), bulb garlands on floors 1-3 of the south face + entrance canopy, wreaths on the lobby doors.
- Budget: north-face bays/mullions dropped (never visible), 1 skyline tower, 4 helipad lights, pod chairs, balloons.

## M9 Golden Harbour Plaza (props 591 -> 699)
- Eye-level bilingual signs on the spawn -> doors walk: kerb street plate 金山道 / KAM SHAN RD (white plate, black
  letters, bottom 1.98 m, (-4.5, 41.4)); lit 入口 ENTRANCE box under the canopy (bottom 3.07 m); shop fascias
  中日 CAMERA (x -28) and 金行 GOLD (x 28), bottom ~3.0 m. New glyphs 入 行 道 in the stroke font.
- CAMERA3 G4 finding (crouch "black void" = puddle under the agent): the (0, 38) puddle moved to (-8, 38.5), every puddle
  [0.10,0.12,0.16] -> [0.20,0.23,0.30].
- Budget: shop CRT wall 12 -> 6, 2 tenement blades, AC units, 2 hanging lanterns, lantern bottom caps, 2 puddles,
  skylight ribs, pagers, one birdcage ring.

## M10 Tangier (solids 395 = unchanged, props 573 -> 686)
- Blocks (5,10) and (6,10) end at z 59.5 (was 61.5): the two side passages at the stair foot are 3.5 m wide (same
  solid count). Passages washed blue (west) / ochre (east) full length + far wall, laundry across each mouth, brass
  lanterns, terracotta paving from the street centre into each passage.
- West street stair (z 61 -> 57 onto the 4 m roofs): blue/green zellige risers, blue sloped balustrade + iron handrail,
  2 geranium pots, red parasol + chair on the roof it lands on.
- Signs (3 texts): blue enamel plaque "RUE SIAGHINE" (white letters, h 0.24) on the z 68 gate band facing the spawn;
  painted blade sign "HAMMAM" projecting over the east passage mouth; "CAFE" over the café door (market square).
- `m10_three_routes_reach_the_end` still 143 / 130 / 142 m.

## Tags (VERIFY worldprobe)
`neon()` strokes are tagged `neon:<TEXT>`. Cover: `desk`, `cubicle divider`. CRT: `crt`, `crt screen`. Xmas: `xmas tree`,
`bauble`, `xmas star`, `present`, `string light`, `tinsel`, `santa hat`, `wreath`. M10: `stair riser`, `stair
balustrade`, `stair handrail`, `alley wash`, `paving band`, `parasol`.

## Budget rule change
`sets_c_budgets` prop cap 600 -> 700: world.rs dedups prop materials by (colour, emissive, material) and shares one
unit mesh per shape, so same-colour props batch. Solids cap 400 unchanged.

## Closure (see comms/board-SETS-C2.md SETS-C2-3/-4)
- mission_8_run on the final M8 geometry: COMPLETED, grade A, 330.1 s, objectives 81/82/83, no alarm
  (`artifacts/sets-c/m8run_w3_debrief.json`).
- Vision pairs (BEFORE V2 jury frame -> AFTER): M8_J3 "no Christmas decor" -> reel M8 J2 "Christmas tree centre of the
  plaza, star + baubles"; J19 "flat-panel wall screen" -> office cam "CRT monitors, beige/putty casing"; M9_J3 "金港 is the
  only sign, nothing at eye level" -> "金山道 / KAM SHAN RD" kerb plate + "入口 ENTRANCE" read exactly; M10_J3 "no stair,
  no side passage" -> reel M10 J2 "staircase up to a roof line on the left", close cam "genuine opening, paving runs into
  the gap, staircase climbs to the roof".

## Open items
- M10 side passage at reel J2 distance (13 m): hidden by the agent on the left (OTS), the right one reads as a door;
  only the closer static cam reads it as a lane. A camera framing change (CAMERA3) or a bigger cue would be needed.
- M8 night grade still washes most props indigo; Christmas reads through glowing parts (tree baubles/star, bulbs, tinsel).
- l00_proving unchanged this wave (no G8 item listed for M0).
