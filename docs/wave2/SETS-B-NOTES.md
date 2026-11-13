# SETS-B — wave 2 notes (Map specialist + 3D set artist + Historian, M5–M7)

Owner files: `crates/co_world/src/maps/{l05_railyard,l06_docks,l07_jungle,kit_b}.rs`. Fixes: F3 (sets), F12 (geometry).

## What changed
- `kit_b.rs` (helpers, props unless noted): `rod/beam/disc/orient/gable`, DR two-axle wagon dressing (through-props:
  underframe band, wheelsets, buffers, ribs, sliding door, DR placard, curved roof), tank wagon (2 solids), DR V 100
  (2 solids), signal gantry, Hl signal, sodium lamp, buffer stop (solid), sleeper stack (solid), BT-11 tower, border
  wall with pipe top, Czech hedgehog, Plattenbau, period saloon (Trabant / Wartburg / Peugeot 504, 1 solid), Renault
  Estafette (1 solid), container dressing, pointu / trawler, bollard, banana, fronds, jungle tree (bark-trunk solid +
  root + 3 crowns), canopy tree, undergrowth mound, far canopy, thatch cone, stilt hut (1 solid), coffee drying shed
  (solid table), mud + puddle, UH-1 Huey, helipad marks, windsock, `cover_crate` (TACTICS posts), `tag_landmark`.
  Tests `kit_b::sets_b_tests`: budgets (<= 400 solids, 150–600 props, a `landmark` prop), new cover solids keep the
  `mission_<id>_run` routes clear, cover within 7.5 m at least every 15 m of route.
- **M5 Rangierbahnhof Ost, East Berlin, Nov 1972 (night, fog).** Brown DR G-wagons (2 solids each: underframe core + body, wheels on the gauge under the body) + a grey-green pair on track 0 in the
  spawn sightline, black tank wagon with hazard band, V 100 (wine red, ivory band, lit cab) on track −12, a signal bridge
  with Hl heads across all tracks at z 66 + a short one at z −50, Hl signals on posts, sodium yard lamps (8 poles, 4 real
  point lights) and the 4 flood masts re-coloured sodium (1.0, 0.66, 0.30), ballast beds, buffer stops, concrete sleeper
  stacks (mid-cover), Trabant 601 + Wartburg 353 by the checkpoint, pipe top on the inner wall, death-strip lamps,
  Kolonnenweg, hedgehogs, the border wall at z −89.5, two BT-11 towers, three Plattenbau blocks in the fog.
  Historian: no catenary (Berlin main lines electrified only from 1984); BT-11 towers from 1969; pipe-topped wall is
  early-70s practice (Grenzmauer 75 came later).
- **M6 La Joliette, Marseille, Oct 1977 (overcast day).** Portal crane completed (crane rails + bogies, X-braces above the
  portal, A-frame apex + boom ties, counterweight, boom lattice, cab, trolley, hoist, slung container), all 26 row
  containers ribbed with doors + lock bars + line logos, freighter bow (two wedges), boot-topping, funnel, derricks,
  lifeboats, portholes, 12 bollards, 4 fishing boats (3 pointus + 1 trawler), Peugeot 504s replace the generic cars (one
  solid less each; Vehicle interactive kept), Renault Estafette + a third 504 as mid-cover, warehouse 12 pitched roof +
  high windows (its 8 glass windows became props: −32 solids), loading canopy, roller door, sign band; skyline: La Major
  (green/cream striped domes, west) and Notre-Dame-de-la-Garde (striped bell tower, gilded Virgin glow) on a cone-foot +
  stepped limestone crag with pine scrub (south-west, ~180 m).
- **M7 Costa Sombra, 1985 (dawn, rain).** Layered jungle: ground layer (fronds, banana plants, 104 undergrowth mounds incl. ridge-face shrubs,
  leaf-litter sheets), mid layer (26 jungle trees: bark-trunk solids replace the cube trees' 2 solids, prop crowns),
  canopy layer (19 emergent canopy trees overhanging the trail and the north ridge), far layer (30 pale haze domes at 15 spots
  outside the bounds); earthen banks + shrubs on the gorge ridges; rope-bridge posts + hand ropes, river rocks; thatched
  watchtowers (cone + X braces + searchlight), thatch on the hostage hut, 3 decor stilt huts, 2 coffee drying sheds +
  secadero patio + sacks, tin roofs on the command hut / barracks, mud + puddles, helipad H / ring / lights + UH-1 Huey
  (cabin solid hides the Vehicle box) + windsock; cover: logs, boulder, firewood, ammo crates, sandbags, drum stacks.

## Closure numbers (F3 / F12)
| | M5 | M6 | M7 |
|---|---|---|---|
| props (V1 -> now) | 0 -> 577 | 0 -> 493 | 0 -> 599 |
| solids (<= 400) | 246 -> 277 | 398 -> 373 | 259 -> 277 |
| longest route stretch without cover (7.5 m radius) | 101 -> 13 m | 30 -> 14 m | 151 -> 14 m |
| route metres with cover <= 7.5 m | 54.9 -> 85.4 % | 84.6 -> 91.9 % | 30.1 -> 85.5 % |
(cover = ground solid >= 0.8 m, or a wagon body with base < 1.1 m: box wagons are now a 1.2 m-wide underframe core + the
body above 1.05 m, so the wheels sit under the body in a recess.)
| TACTICS `cover_posts` idle near cover | 32 -> 100 % | 33 -> 100 % | 59 -> 100 % |
Pixel numbers (`artifacts/sets-b/huefrac.py`, maps_overview, same camera): M5 sodium-orange pixels 0.0 % -> 25–42 %;
M7 eye-level foliage-green 8.3 % -> 17.6 %; vision on the M7 eye-level frame: vegetation ~10 % -> 60–70 %, sky 45 % -> 15–20 %.
Mission runs on the final geometry (frozen binary `artifacts/sets-b/bin/co_sb`, 960x540, CAMPAIGN end hook):
`run5c` M5 completed=true 291.8 s, 3/3 required objectives, 5214 pts grade B; `run7c` M7 completed=true 352.8 s, 3/3
required, 5067 pts grade B. Both raise the alarm (optional stealth objective failed); the wave-1b run r5m5 still had alarm=0 at
285 s — the M5 detection happens inside the signal box (unchanged interior) while TACTICS also reworks bot
posts this wave, so the cause is not isolated.

## Before/after pairs (`artifacts/shots/w2-sets-b/`; `small/` = 1280 px copies)
- M5: V1 `docs/jury/V1/inputs/full/M5_J2.png` vs `reel_final2/m5/002_002.8s.png` + `003_005.2s.png` (wagon close-up
  region [1800,300,3200,1500]); sodium-orange pixels 0.9 % -> 10-11 %. Overview `before/m5/004` vs `final2/m5/004`.
- M6: `before/m6/002_003.6s.png` vs `final/m6/002_003.6s.png` (vision: "generic port, not Marseille" -> "Notre-Dame
  de la Garde ... would identify Marseille"); props 0 -> 493.
- M7: V1 `M7_J2.png` vs `reel_final2/m7/002_002.8s.png` (vision vegetation 5-10 % -> ~60 %, sky 30-40 % -> ~10 %;
  close-up region [0,200,1500,1500]: fronds/banana leaves attached, inked). Overview `before/m7/004` vs `final2/m7/004`.

## Tools
- `artifacts/sets-b/lvlcheck` (standalone crate): counts, route blockers vs `mission_<id>_run.json`, patrol-leg
  blockers, F12 cover metric (`TAGS=1`, `BARE=1`). `CARGO_TARGET_DIR=target-sets-b cargo run -q --release
  --manifest-path artifacts/sets-b/lvlcheck/Cargo.toml -- 5 6 7`.
- `artifacts/sets-b/overview.sh <tag> [ids]` (maps_overview runs), `artifacts/sets-b/runmission.sh <id> <tag>` (run with
  CAMPAIGN's end hook), `artifacts/sets-b/huefrac.py` (green / sodium-orange pixel share).

## Open items
- Foliage props (undergrowth, crowns) are decoration: they do not block LOS, so bots see through bushes. A
  `concealment` flag on props (AI-only sight attenuation) would be a TACTICS/PARENT contract change.
- M5 adds 4 point lights (14 total, still 2 shadow casters); RENDER2 caps active lights per frame (F2).
- Vision on high oblique frames over-reads "floating" parts; close-ups did not confirm any.
