# SETS-C notes (wave 2) — Map specialist + 3D set artist + Historian, M8 / M9 / M10 / M0

Files: `crates/co_world/src/maps/{kit_c,l08_tower,l09_mall,l10_medina,l00_proving}.rs`, scenarios
`crates/co_game/scenarios/sets-c_m{8,9,10,0}.json` (static cams, 3.5 s holds, one shot per hold), tool
`artifacts/sets-c/luma30.py` (luma<30 / >150 shares; reproduces DECISIONS' V1 M8_J3 86.4 %), shots `artifacts/shots/w2-sets-c/`.

## kit_c.rs (helpers, all decoration unless noted)
- `neon(k, text, centre, yaw, h, col, glow, vertical, board)` — stroke font: Latin A–Z subset + digits + a CJK set
  (一 十 三 工 王 土 上 口 日 中 田 山 大 人 元 七 金 茶 港). One prop per stroke; glow 0 = painted letters (M0 boards).
  `neon_frame` outline. Orientation contract: yaw t faces n = (sin t, 0, cos t), reads along r = (cos t, 0, -sin t).
- `union_flag`, `sar_flag`, `banner`, `skyscraper` (backdrop + ≤3 lit bands + beacon), `string_lights`, `xmas_tree`
  (baubles on the cone skin), `crt`, `chair`, `pot_plant`, `lamp_head`, `sat_dish` (cone dish on a mast), `awning`,
  `arch_door` (horseshoe = door box + wider disc on a tile frame), `laundry`, `birdcage`, `lantern`, `escalator_dress`
  (balustrade / handrail / truss sloped with the flight, comb plates both ends), `bar`, `beam`, `hash`.
- `cut_slab(k, top, rect)` (SOLIDS): opens an atrium in every `floor/roof/gallery` slab at that height.
- Tests (co_world): `sets_c_budgets` (≤400 solids, ≤600 props, finite transforms, tag histogram — run with
  `--nocapture` for the numbers), `mission_8_run_route_not_blocked`, `m10_three_routes_reach_the_end`.

## Per level (solids / props before → after)
- **M8 Halcyon Tower 1988** 339/0 → 338/595 (248 glowing). Curtain wall (lit warm/cool vs dark-glass bays merged per
  floor, bronze mullions, spandrel lines, cyan crown = `crown neon landmark`), HALCYON roof sign, lobby atrium (floor-1
  slab cut + 4 glass railings) with a 6.4 m Xmas tree and garlands, office floors (CRT desk pods, dividers, ceiling
  panels, cabinets, cooler, ficus), party floor 4 (tables, champagne, balloons, NOEL banner, 2nd tree), reception +
  elevator doors + floor indicators, helipad (H, ring, 8 pad lights, windsock), HVAC, antenna beacon, LAPD helicopter,
  LA palms with string lights (block trees removed: −12 solids), street (asphalt, crosswalk, lane dashes, LAPD light bar,
  wheels/headlights, phone booth, news boxes, hydrant), canopy, flags, skyline (11 towers + City Hall stepped spire +
  black ARCO twins, beacons). Cover (TACTICS): dock crates, cabinet f3, copier f4.
- **M9 Golden Harbour Plaza 1997** 183/0 → 186/591 (339 glowing). Bilingual neon: 金港 (`landmark`) + GOLDEN HARBOUR,
  vertical boards 大三元 / 茶 / 中日 / 金山, atrium shop signs (TV, 大王, 金山, 金, OK, 日, 工, 中), teahouse 茶 + TEA;
  handover eve: Union + SAR flags, four 七一 banners, rooftop 1997 billboard; glass curtain + ribs, skylight ribs + dusk
  glass, escalator dressing, CRT TV wall, pager kiosks, red lanterns, gallery light strips, birdcage teahouse (3 cages,
  teapots, steamers, round tables); street: wet asphalt, 7 puddles with neon reflections, red Crown taxis with TAXI
  signs, double-decker tram (1 solid) with lit decks, umbrellas, phone box, news stand, tenements (AC units, lit floors,
  王 / BAR / 上 / 大); harbour skyline (Bank of China prisms + lit X bracing, Central Plaza gold bands + spire, Peak).
  Cover: crate L0 west, planter L2.
- **M10 Tangier 2010** 345/0 → 395/573. Three routes (test): street / west roofs / east roofs; plank bridges over every
  alley of columns 5–6, 2nd cross-street ladder, 4 horseshoe-arch gate bridges (z 68, 31, −31, −68) linking the roof
  routes, north street ladder; street cover every ~12 m off the patrol line; 1 m roof parapets for every roof bot
  (TACTICS). Whitewash + pale-blue blocks, blue dados, 21 tiled horseshoe doorways, awnings, wall lanterns, laundry over
  alleys and roofs, satellite dishes (props, the 6 old dish solids removed), aerials, rugs, plastic chairs, market goods,
  hanging carpets, café terrace, palm, minaret (solid shaft; tile bands, merlons, lantern, dome, jamour = landmark).
- **M0 Proving Ground 1965** 48/11 → 48/256 (solids 1:1 so every wave-0 scenario still lines up). Mesas + talus,
  3 Quonset huts (doors + numbers on the end walls), water tower, 25/50/75 boards, range flags, 8 pop-up silhouettes on
  berms, 2 jeeps, telephone line, perimeter fence, cacti/scrub, bleachers, fuel drums, RANGE sign, tower roof +
  searchlight, windsock.

## Closure numbers
- F3: props/level ≥ 120 → M0 256, M8 595, M9 591, M10 573 (≤ 600); solids ≤ 400 (max 395). `cargo test -p co_world` 44/44.
- F1 (sets side) M8 luma<30: V1 M8_J3 86.4 % → `a3_m8/001_003.1s.png` 11.1 % (a1 run 5.7 %); overview top-down
  `w1-maps/overview_8/004` 95.9 % → `ov3_m8/004` 19.1 %. (RENDER2's grade is part of the gain; frames --no-hud.)
- F12 M10: 3 routes reach the end — street 143 m, west roofs 130 m, east roofs 142 m.
- mission_8_run: COMPLETED with the final M8 geometry (`m8run_final/debrief.json`: completed, grade A, 330.6 s,
  objectives 81/82/83, no alarm).

## Open items
- M9 rain: CANON Weather::Rain — no falling rain drawn by anyone yet (asked RENDER2 on my board).
- M10 satellite dishes read as discs at distance (no LNB arm: prop budget).
- `mission_10_run` / `mission_9_run` were not completing before this wave; not re-generated here.
