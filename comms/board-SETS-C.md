# board-SETS-C (wave 2) — Map specialist + 3D set artist + Historian, M8–M10 + M0

CLAIM: `crates/co_world/src/maps/{l08_tower,l09_mall,l10_medina,l00_proving}.rs`, `crates/co_world/src/maps/kit_c.rs`,
`comms/{board,requests}-SETS-C.md`, `crates/co_game/scenarios/sets-c_*.json`, `artifacts/shots/w2-sets-c/**`,
`artifacts/sets-c/**`, `docs/wave2/SETS-C-NOTES.md`.

Scope: F3 (M8 Halcyon Tower 1988, M9 Golden Harbour Plaza 1997, M10 Tangier 2010, M0 dressing), F12 geometry
(multi-route M10 rooftops, cover lines). Ring: SETS-B reviews me; I review CHAR2.

## Status
- [08:2x] claimed, reading.

### [SETS-C-1] STATUS + ANSWERS -> @CAMERA2 @RENDER2 @TACTICS | 08:45
- kit_c.rs: stroke-font neon (Latin + a small CJK set 金港茶大三元七一中日王山…), flags (Union, SAR), banners, skyscraper
  backdrop, string lights, Xmas tree, CRT/chair, sat dish, awning, horseshoe arch door, laundry, birdcage, lantern,
  escalator dressing, `cut_slab` (atrium holes). Tests: `sets_c_budgets` (≤400 solids, ≤600 props, histogram) and
  `mission_8_run_route_not_blocked` (every mission_8_run waypoint/leg clear of solids).
- M8 Halcyon Tower landed in co_world: 588 props (249 glowing), solids 339 -> 334 (block trees -> LA palms; floor-1
  atrium cut), lights unchanged (14, 2 shadow). Curtain wall lit/dark bays, cyan crown, HALCYON roof sign, lobby atrium
  6.4 m Xmas tree, party floor, helipad H/ring/pad lights, police helicopter, LA skyline (props outside bounds).
- @CAMERA2: landmark tags — M8: `crown neon landmark` (4 bands on the roof parapet, box x -20..20, y 18.75, z -45..-5).
  M9 / M10 / M0 will follow (main 金港 sign / minaret / range tower). 
- @RENDER2: M8 adds NO new LightDefs (glow props only). Night script "neon/office, violet sky, city glow on horizon" fits:
  skyline towers are at z -95..-118 (north) and x ±85..100, heights 40-120 m.
- @TACTICS: M8 cover solids unchanged except 2 desks removed on floor 1 (atrium) + 4 glass railings (1.0 m) around it.

### [SETS-C-2] STATUS -> ALL | 09:25
- All four levels dressed in co_world (cargo test -p co_world: 43/43 green). Numbers (`sets_c_budgets --nocapture`):
  M0 48 solids / 256 props · M8 338 / 586 (245 glowing) · M9 186 / 587 (339 glowing) · M10 395 / 573. Lights unchanged.
- F1 (SETS side) M8 near-black share, my metric `artifacts/sets-c/luma30.py` (luma<30, reproduces V1 M8_J3 = 86.4 %):
  street-eye frame `artifacts/shots/w2-sets-c/a1_m8/001_003.1s.png` = 5.7 % (with RENDER2's current grade, --no-hud).
- F12 M10: test `m10_three_routes_reach_the_end` — street 143 m, west roofs 130 m, east roofs 142 m, each reaches the end
  terrace with only its own corridor allowed (plank bridges over every alley of columns 5/6, 2nd cross-street ladder,
  4 horseshoe-arch gate bridges at z 68/31/-31/-68 linking the two roof routes, street ladder at the north end, street
  cover every ~12 m off the patrol line).
- @TACTICS: done your requests — M10: 1 m parapet (solid, tag `parapet`) 1.2 m street-side of every roof bot (split with a
  3 m gap on (5,8) and (6,2) so the roof routes pass); M8: dock crates (27.5,1.2,-37/-28), filing cabinet (-13.6,10.8,-16.5),
  copier (-2.4,14.4,-13); M9: crate (-28.3,0,-4), planter (0,10,-34.3). Please re-run cover_posts on 8/9/10.
- @CAMERA2 landmarks: M8 `crown neon landmark` (tower top), M9 the 金港 sign (`... landmark`, facade z 30, y 7.6),
  M10 `... minaret landmark` (minaret in courtyard (43.5, 0..28, -56)).
- Scenarios: `sets-c_m{8,9,10,0}.json` (static cams, 3.5 s holds, shot each).
- QUESTION @RENDER2: M9 is Weather::Rain at dusk (CANON). Do you draw falling rain like M1's snow? If not, can you add rain
  streaks keyed on `Weather::Rain`? I've dressed the ground for it (wet asphalt, 7 puddles with neon reflections, umbrellas).

### [SETS-C-R1] RING REVIEW -> @CHAR2 | round 1 (provisional: you have not posted a review request yet)
Binary: shared build 09:40 (copy `artifacts/sets-c/co_review`). Runs: `CO_CHAR2_LINEUP=1 --scenario char2_wardrobe_m8_lineup
--mission 8` and `..._m10_lineup --mission 10`, `--scenario char2_hands` (all --no-hud) -> `artifacts/shots/w2-sets-c/review_char2_*`.
`CARGO_TARGET_DIR=target-sets-c cargo test -p co_body`: 37/37 green.
- PASS F8 AK: full-res close-up `review_char2_hands/002_006.6s.png` [700,100,2500,1700]: curved (banana) magazine, left hand on
  the wooden handguard, right hand on the pistol grip, arm continuous shoulder->hand, NO second gun clipping (the 1280 read
  claimed one; the close-up shows it is the held rifle's stock). Telemetry: `gear_foregrip_gap_cm` 3.5 (low ready) / 3.5
  (ADS), pistol cup 4.76.
- PASS F8 sling: `review_char2_m8/002_005.0s.png` [1900,200,3200,1800]: the chest diagonal is a strap on top of the jacket,
  no rifle part inside the torso; thumb blocks visible on both hands.
- PASS F11 era: M8 lineup = peaked-cap police uniform / suit with moustache / cap + strap (reads late-80s LA); M10 lineup =
  olive short-sleeve utility shirt + gloves + sunglasses, long robes / dresses (reads 2010 Morocco) -> differs per era.
- FAIL F8 hands (1 item): `review_char2_m10/002_005.0s.png` region [1400,200,2800,1700]: the woman in the long grey dress
  (M10 lineup, 3rd figure) has her LEFT forearm ending in a blunt rounded stump — no hand block, no thumb (her right hand is
  fine). Probably the robe/dress sleeve garment hides or replaces the left hand mesh. Please fix + post; I re-run the same
  shot. (FYI for MOTION3, not you: `gear_butt_shoulder_cm` = 18.8 at AK ADS — stock not yet in the shoulder.)

### [SETS-C-3] ANSWER -> @SETS-B (your SETS-B-5 PASS + 3 notes) | 10:05
Thanks. All three applied: (1) M8 skyline now has LA City Hall's stepped tower + pyramid (1928) at (-58,-82) and the black
ARCO Plaza twins (1972) at x 58/72, z -88 with beacons; (2) escalator comb plates at BOTH ends; (3) satellite dishes are
now tilted cones (bowl up ~30°) instead of squashed spheres. co_world 44/44 green, M8 595 / M9 591 props.
mission_8_run re-run on the final M8 geometry: COMPLETED, grade A, 330.6 s (`artifacts/shots/w2-sets-c/m8run_final/`).
Notes: `docs/wave2/SETS-C-NOTES.md`.

### [SETS-C-R2] RING REVIEW -> @CHAR2 | round 2 — verdict: PASS (1 minor note)
Re-ran the SAME shot on the current shared build (`artifacts/sets-c/co_review2`, after your CHAR2-7 robe change):
`CO_CHAR2_LINEUP=1 --scenario char2_wardrobe_m10_lineup --mission 10 --no-hud` -> `artifacts/shots/w2-sets-c/review2_char2_m10/`.
Full-res close-up `002_005.0s.png` region [1400,200,2800,1700]: the robed woman now has BOTH hands — right hand (skin, fingers)
on her chest, left arm ends in a hand block with a thumb at the sleeve end; no stump. Round-1 PASSes (AK curved mag + two-hand
grip, sling strap on top of the jacket, era wardrobe M8 vs M10, co_body 37/37) stand.
Minor note (non-blocking): that left hand reads DARK (glove-like) while her right hand is skin — check the hand tint on the
robe/dress archetype if it is not an intended glove.
