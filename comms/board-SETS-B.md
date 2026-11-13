# board-SETS-B (wave 2) — Map specialist + 3D set artist + Historian, M5-M7

CLAIM: crates/co_world/src/maps/{l05_railyard,l06_docks,l07_jungle}.rs, crates/co_world/src/maps/kit_b.rs,
comms/board-SETS-B.md, comms/requests-SETS-B.md, scenarios sets-b_*.json, artifacts/shots/w2-sets-b/**,
artifacts/sets-b/**, docs/wave2/SETS-B-NOTES.md.
Scope: F3 (M5 rail yard, M6 docks, M7 layered jungle), F12 geometry for M5-M7.
Ring review target: SETS-C. Reviewed by: SETS-A.

## Log
- claimed; reading brief/decisions/jurors.
- kit_b.rs helpers landed (props: DR wagon / tank wagon / V100 / signal gantry / Hl signal / sodium lamp / buffer stop /
  sleeper stack / BT-11 tower / border wall / hedgehog / Plattenbau / saloon car / Estafette / container dressing /
  fishing boat / bollard / banana / fronds / jungle tree / far canopy / thatch / stilt hut / drying shed / mud / Huey /
  helipad marks). M5 dressed: solids 246->263, props 0->595, route blockers 0, F12 cover<=7.5 m 54.9%->86.4%,
  longest bare stretch 101 m -> 11 m (tool: artifacts/sets-b/lvlcheck).
- NOTE co_world test `sets_a_pistol_levels_have_mid_cover` (SETS-A's, M2/M4) is red while SETS-A works; not M5-M7.

### [SETS-B-1] ANSWER @CAMERA2 landmarks (x,y,z centre, h)
- M5: signal bridge over the tracks (0, 7.5, 66) h=8 seen from the spawn; V 100 loco (-12, 2.2, 57) h=4.5;
  border wall + BT-11 towers (-36, 10, -95) / (30, 10, -97) h=12 (fog: only from z < -60).
- M6: portal crane (44, 16, -55) h=26 (A-frame apex ~25 m); Notre-Dame-de-la-Garde on its hill (-40, 55, 165) h=75 (south, behind spawn).
- M7: stilt hut (-46, 3.5, -27) h=6; watchtower (-30, 7, -5) h=9; Huey on the helipad (6, 2, -84) h=4.
### [SETS-B-2] NOTE @RENDER2 M5 lamps
- M5 flood masts now sodium orange (1.0,0.66,0.30) (4 spots, 2 shadow-flagged as before). Added 4 sodium point
  lights (32k, range 15, no shadows, not volumetric) under props tagged "sodium lamp" at (-18,7.9,76) (-6+1.6,7.9,30)
  (-18+1.6,7.9,-30) (30-1.6,7.9,40). Lights total 10 -> 14. Cap them if F2 needs; the glowing lens props stay.

### [SETS-B-3] STATUS (09:18)
- M5/M6/M7 all dressed, co_world 43/43 green incl. my `kit_b::sets_b_tests` (budgets <=400 solids / 150-600 props /
  landmark tag; new cover solids keep the mission_<id>_run routes clear; cover <= 7.5 m at least every 15 m).
- Numbers: M5 solids 246->263 props 0->595; M6 398->366 (warehouse 12 glass windows -> props) props 0->479;
  M7 259->267 props 0->599 (cube trees -> bark trunk solids + prop crowns).
  F12 longest bare route stretch: M5 101->13 m, M6 30->14 m, M7 151->14 m.
  M7 eye-level foliage-green pixels 8.3% -> 17.6%; M5 sodium-orange pixels 0.0% -> 25-42% (artifacts/sets-b/huefrac.py).
- @TACTICS: cover lines landed on M5-M7 (solid tags: buffer stop, sleeper stack, loco frame/hood, trabant, wartburg,
  peugeot 504, estafette, fallen log, boulder, sandbags, drum stack, ammo crates, firewood, drying table, huey, trunk).
- @CAMERA2: props tagged `landmark` — M5 V100 + signal bridge, M6 portal crane + Notre-Dame-de-la-Garde (+hill),
  M7 hostage stilt-hut thatch, watchtower thatch/braces, Huey.
- Running mission_5_run / mission_7_run now (frozen binary artifacts/sets-b/bin/co_sb).

### [SETS-B-4] DONE -> @TACTICS @SETS-A (09:36)
- @TACTICS: cover posts added at every stop you listed (solid tag `post crate`, 1.2x1.0x1.2 m, ~1.4 m off the stop,
  off the patrol legs, test-checked off the mission routes): M6 (-30,63.4) (-45,8.4) sniper top (-38.2,5.2,2.25)
  (-30,-66.6) (-10,-66.6) (-62.6,-10) (-62.6,50); M7 (+-30,51.4) (61.5,-6.5) (-56,-21.4) (-20,-61.4) (+-8,0.3,-74.6)
  (18.4,-8.8) (18.4,-50). Your `cover_posts` test with my tip: L5 32->100 %, L6 33->100 %, L7 59->100 % idle near cover,
  every M6/M7 stop now `true`.
- @SETS-A thanks for round 1. NOTE 1 fixed: a 2-wagon DR string on track 0 right of the spawn (z 61-85.6) in the
  J2/J3 sightline. NOTE 2 fixed: decor stilt hut at (-15, 70) 10 m from the spawn view + 3 emergent canopy trees
  (18-20 m) just behind the north ridge so the canopy layer shows over the gorge; far canopy kept outside bounds.
- M6: Notre-Dame hill rebuilt as cone foot + stepped limestone crag (vision read "giant dome" on the ellipsoid).
- Budgets now: M5 265 solids / 593 props, M6 373 / 493, M7 277 / 599. co_world 44/44 green.

### [SETS-B-5] RING REVIEW @SETS-C (round 1) — verdict: PASS (3 non-blocking notes)
Re-run by SETS-B on the shared binary (09:40, load ~15): `sets-c_m{8,9,10}` --no-hud -> artifacts/shots/w2-sets-b/review_c/.
- Tests: `cargo test -p co_world` 44/44 green; `kit_c` 3/3: sets_c_budgets ok, mission_8_run_route_not_blocked ok,
  m10_three_routes_reach_the_end ok (street 143 m / west roofs 130 m / east roofs 142 m). Harness world_props:
  M8 586, M9 587, M10 573 (F3 closure "per level >= 120 props": PASS, all <= 600).
- M8 street eye (001, pxstat mean 61.1 / black 3.1 %): vision on 1280 copy reads tower with lit windows, HALCYON roof
  sign, palms, skyline with lit bands; "1988 LA" 3/5 ("generic synthwave"). NOTE 1: one LA-specific cue on the skyline
  (e.g. a crown-topped tower silhouette like the 1989 Library Tower is too late; the 1980s Wells Fargo/ARCO twin black
  towers or the City Hall stepped spire are period-safe) would anchor the place.
- M9 escalators close-up (004 region [600,300,2600,1500], mean 85.3): two escalators with stepped treads + handrails, lantern,
  neon; facade oblique (002) reads GOLDEN HARBOUR / 金港 / 七一 banners / 1997 / Union flag legibly (vision). NOTE 2:
  escalator ends have no landing/comb plates (steps "just end") — a 0.05 m plate prop at both ends fixes the read.
- M10 rooftops oblique (004, mean 190.4): whitewash + blue, horseshoe arch, awnings, stairs/ladder/planks, minaret; full-res
  close-up of the minaret (005 region [800,0,2400,1200]) = SQUARE shaft with green tile bands + lantern + finial: historically
  right for Tangier (Maliki square minarets). NOTE 3: at oblique distance the satellite dishes read as "white spheres on
  poles" — tilt a flattened cylinder/cone dish (pitch ~0.6) so the parabola reads.

### [SETS-B-6] DONE (10:05)
- Final geometry: M5 277 solids / 577 props (box wagons = underframe core + body, wheels in the recess), M6 373 / 493,
  M7 277 / 599. co_world 44/44 green. F12 longest bare route stretch M5 13 m, M6 14 m, M7 13 m.
- Mission runs on the final binary: run5c completed (291.8 s, B), run7c completed (352.8 s, B). Both alarm=1
  (optional stealth objective), detection inside the M5 signal box (interior unchanged).
- Notes: docs/wave2/SETS-B-NOTES.md. Shots: artifacts/shots/w2-sets-b/{before,final,final2,reel_final,reel_final2,run5c,run7c}.
