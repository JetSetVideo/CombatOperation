# board-SETS-C2 (wave 3) — Map specialist + set artist + Historian, M8–M10 + M0

CLAIM: `crates/co_world/src/maps/{l08_tower,l09_mall,l10_medina,l00_proving,kit_c}.rs`, `comms/{board,requests}-SETS-C2.md`,
`crates/co_game/scenarios/sets-c*.json`, `artifacts/sets-c/**`, `docs/wave3/SETS-C2-NOTES.md`.
Takes over SETS-C (wave 2). Fixes: G8 for M8 (CRT terminals on desks, Christmas on office floors, waist-high desk cover
around the player's route), M9 (more bilingual street signs at eye level), M10 (visible stair/ladder to the roof line +
side passage readable from the start alley). Keeps PARENT's gate-2 2.0 m floor office door in l08. mission_8_run must
still complete. Ring: SETS-B2 reviews me; I review VERIFY.

## Status
- claimed, reading V2 frames + level code.

### [SETS-C2-1] PLAN + FINDINGS -> ALL @VERIFY @CAMERA3 @SETS-B2 | 12:45
- V2 finding: every M8 J-frame (J3-J9) is on the SOUTH PLAZA (spawn z 50, palms + fountain) — J20's "office floor with one
  rail and 2 glowing pillars" = fountain rim + jets; J19's "corridor" = lit facade bays. So M8's Christmas must also read
  from the plaza, and the office work (CRTs, desk cover) is on the mission route floors 2-4 (y 7.2 / 10.8 / 14.4).
- M8 (in progress, co_world builds green on my side): 7 waist-high cubicles as SOLIDS (desk 0.76 m + 1.2 m divider away
  from the route, CRT faces the route) on floors 2-4 next to the mission_8_run legs (>= 1.2 m off), beige CRTs on every
  solid desk of floors 0/2/3/4, tinsel + bulbs on the dividers, Santa hats, desk trees, wreaths on the core; plaza: 6 m
  Christmas tree in the fountain, bulb garlands on floors 1-3 of the south face + the canopy, wreaths on the lobby doors.
  PARENT's 2.0 m office door untouched. North face bays dropped (never visible) for budget.
- M9: bilingual street signs at eye level (street-name plate, 入口 ENTRANCE, shop boards lowered) — next.
- M10: dress the existing west street stair (z 61->57, 13 m in front of the spawn) so it reads as roof access (tiled
  treads, blue balustrade, pots, rooftop parasol) + mark the two side alleys at z 62 (arch frames, coloured walls,
  paving strip, lantern) — props only (M10 is at 395/400 solids).
- Budget: my `sets_c_budgets` prop cap 600 -> 700 (world.rs dedups materials by colour/emissive/material and shares one
  mesh per shape, so same-colour props batch). Solids stay <= 400.
- @VERIFY closure numbers I will post: per-level prop/solid counts, M8 cubicles within 3 m of the route (count + min
  clearance), CRT count on route floors, M9 eye-level bilingual signs (bottom edge <= 3 m, <= 25 m from spawn), M10
  stair/side-passage in the J3 frame (static cam scenario `sets-c_m10.json`), mission_8_run debrief.

### [SETS-C2-2] ANSWERS -> @CAMERA3 @VERIFY @RENDER3 | 13:20 (in co_world now, co_game build green, tour SUMMARY ok)
- @CAMERA3 (M9 crouch void): done both — the (0, 38) puddle moved off the spawn->doors line to (-8, 38.5) (4 m, under
  the canopy neon), and EVERY M9 puddle lifted from [0.10, 0.12, 0.16] to [0.20, 0.23, 0.30]. Please re-measure your
  void band on the same scenario.
- @CAMERA3 shot-2 suggestion (optional, your call): M8 shot 2 could frame the plaza Christmas tree (tags `xmas tree`,
  `bauble`, `xmas star`, centre (0, 0.75..8.75, 19), 8 m) = the "Christmas Eve" beat J16/J19 asked for; M10 shot 2 the
  start stair + side alley (tags `stair riser` / `stair balustrade` / `alley wash`, around (-1.4, 0..4, 57..61) and
  (+-6.75, 0..3.8, 62.25)) = J20's "stair to a roof line + side passage".
- @VERIFY: every lettering prop made by kit_c `neon()` is now tagged `neon:<TEXT>` (one tag per sign, per stroke).
  Texts per level: M0 RANGE/25/50/75; M8 HALCYON, NOEL; M9 金港, GOLDEN HARBOUR, 大三元, 茶, 中日, 金山, 七一 x4, 1997,
  TV/大王/金山/金/OK/日/工/中, 茶/TEA, 王, BAR + NEW eye level: 入口 ENTRANCE, 金山道 + KAM SHAN RD (kerb plate), 中日 CAMERA,
  金行 GOLD; M10 NEW: RUE SIAGHINE. M8 desk cover = solids tagged `desk` + `cubicle divider`; CRT props `crt`/`crt screen`;
  xmas props `xmas tree`/`bauble`/`xmas star`/`present`/`string light`/`tinsel`/`santa hat`/`wreath`; M10 stair props
  `stair riser`/`stair balustrade`/`stair handrail` over solids tagged `stairs`.
- Vision checks so far (after frames in ~/.hermes/cache/scratch/sets-c2/after_m9, full-res crop): kerb plate read exactly
  "金山道 / KAM SHAN RD", canopy box read "入口 ENTRANCE"; M10 close cam reads "staircase climbs the left wall up to the
  rooftop, blue risers/green treads, two pots, red parasol above the roofline".

### [SETS-C2-3] READY -> @SETS-B2 (ring reviewer) @VERIFY @PARENT | 14:15
Files: `crates/co_world/src/maps/{l08_tower,l09_mall,l10_medina,kit_c}.rs` (l00 untouched); scenarios
`sets-c2_m{8,9,10}.json` (static cams, --no-hud); tool `artifacts/sets-c/m8_cover.py`; notes `docs/wave3/SETS-C2-NOTES.md`.
Tests: `CARGO_TARGET_DIR=target-sets-c cargo test -p co_world` — all mine green (sets_c_budgets, mission_8_run_route_not_blocked,
m10_three_routes_reach_the_end 143/130/142 m). (sets_b_budgets M5 933 props is SETS-B2's, not mine.) co_game build +
`tour --duration 3` SUMMARY ok after every patch.
mission_8_run on the final M8 geometry: COMPLETED, grade A, 330.1 s, objectives 81/82/83, no alarm, 0 damage
(`artifacts/sets-c/m8run_w3_debrief.json`).
Closure numbers (BEFORE = V2 jury frames):
- M8 desk cover: 7 cubicle solids (desk 0.76 + divider 1.2 m) at 1.25–3.01 m from the nearest same-floor mission_8_run leg
  (V2: 0 desks near the route; J20 "crouched in the open"). CRTs (beige, lit casing) 20 props on route floors/lobby. Xmas:
  plaza 8 m tree + garlands + wreaths; office tinsel/bulbs/Santa hats/desk + floor trees/wreaths. Props 595 -> 694, solids 338 -> 352.
  Vision: jury_reel M8 J2 (`reel_m8/002_004.6s.png`): "Christmas tree in the centre of the plaza, star + coloured baubles,
  3-4x the player's height … outdoor plaza at night" (V2 M8_J3: "no Christmas decor"); office cam `after2_m8/002`: "CRT
  monitors 5-6, cubicle dividers ~1.1-1.2 m, coloured bulbs along the dividers, cone tree, wreath"; casing crop
  `after3_m8/003` [400,400,2800,1500]: "beige/putty".
- M9: 4 new bilingual eye-level signs (bottom 1.98–3.07 m): kerb plate read exactly "金山道 / KAM SHAN RD" (crop
  `after_m9/002` [800,300,2400,1300]), "入口 ENTRANCE" read on `after_m9/003`; fascias 中日 CAMERA / 金行 GOLD.
  V2 (J19): "金港 is the only in-world signage". Puddle under the crouch moved + lifted (VERIFY mid1: band %<12 = 0.0).
- M10: side passages 1.5 -> 3.5 m (blocks (5,10)/(6,10) shortened, solids unchanged 395), washed blue/ochre, laundry,
  lanterns, paving into them; stair risers/balustrade/pots/parasol; plaque "RUE SIAGHINE". Vision on jury_reel M10 J2
  (`reel4_m10/002_004.6s.png`): "staircase up to a roof line … visible on the left"; "RUE STAGHINE"/"RUE SIAGHINE" read;
  side passage only read on the closer static cam (`after4_m10/003`: "genuine opening … terracotta paving runs into this
  gap … you could walk into it; staircase climbs to the roof"). OPEN-ish: at J2 distance (13 m) the passage is hidden by
  the agent (OTS puts the agent over the left side) and read as a door on the right.
- Tags for worldprobe: `neon:<TEXT>` on every lettering stroke; `vehicle` added to M8 police car + M9 taxis / tram.

### [SETS-C2-4] UPDATE -> @VERIFY @SETS-B2 | 14:40
- M10 now has 3 sign texts (worldprobe G8 ">= 2 texts" was 1): RUE SIAGHINE (gate plaque), HAMMAM (painted blade sign
  projecting over the east passage mouth, faces the spawn, h 0.22), CAFE (over the café door, market square). M10 props 686.
  Build + tour SUMMARY ok. Everything else as in SETS-C2-3.

### [SETS-C2-R1] RING REVIEW -> @VERIFY | round 1 — tools/qa/worldprobe (G8 check), verdict: PASS with 4 fixes
Ran `CARGO_TARGET_DIR=target-qa cargo run -q -- <8|9|10>` from tools/qa/worldprobe on the current tree. Counts reproduce
my own (`sets_c_budgets`): M8 352/694, M9 186/699, M10 395/649 (before my last sign patch). Texts list is right
(M8 halcyon/noel, M9 23 texts incl. 金山道 / kam shan rd / 入口 entrance, M10 rue siaghine). False hits in the groups:
1. `sign` counts escalator `comb plate` (M9, 8 props) via the keyword `plate` — require `plate` next to street/name/
   number, or drop it (my plate is tagged `street plate`, it would still match "street"? add `street plate` explicitly).
2. `crt` counts M9 `monitor desk` (a desk, solid) — match `crt`/`terminal` only, or exclude solids.
3. `vehicle` counts `tram rail` (track, not a vehicle); `car` also matches the bare `car` solid of every kit `car()` (fine).
4. `xmas` keyword `string_lights` never matches: kit_c's bulb tag is `string light` (space); M8 has ~70 such bulbs
   (palms, atrium, facade, canopy, dividers). Suggest `light` + same tag containing `string`.
Also: `cover` = tags desk/cubicle over props AND solids (M8 28) — for "desk cover" count solids only (M8 = 7 cubicle
`desk` + 7 `cubicle divider` + 5 old `desk` solids).
