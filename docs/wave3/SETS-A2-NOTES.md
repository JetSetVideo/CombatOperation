# SETS-A2 — wave 3 notes (Map specialist + set artist + Historian, M1–M4)

Owns `co_world/src/maps/{l01_castle,l02_villa,l03_base,l04_yacht,kit,palette}.rs`, `co_game/src/plugins/world.rs`
(took over SETS-A). Fix: G8 for M1–M4 (J19 historian, J16 cinematographer, J12 colourist, J20 maps).

## What changed
| Level | Signs (legible lettering, `sign:<TEXT>` tags) | Period vehicles | Other |
|---|---|---|---|
| M1 1954 | Wegweiser 14 m ahead of the spawn: SCHLOSS KRAEHENFELS / < SEILBAHN / WERFEN 3 KM > (yellow, black caps); GASTHOF ZUR POST (inn); PENSION EDELWEISS (chalet); SEILBAHN (valley station gantry); SCHLOSS KRAEHENFELS banner over the gate (lit cream caps) | BMW R75 + sidecar (field grey, the dossier's exfil motorcycle) left of the square; US jeep (wave 2) | HUD LEVEL name `Werfen Castle` -> **`Schloss Kraehenfels`** (dossier: "above Werfen, the fortress SCHLOSS KRAEHENFELS"; the intro récitatif keeps WERFEN, AUSTRIA). Cable car rebuilt high: valley-station gantry tower (rope 10.2 m) -> lattice pylon on the crag rim (-41.4, 6..21.5, -14, red beacon) -> upper station; 1.5x cabin at mid-span (-42.2, ~13.8, -19) visible from the start; all props tagged `cablecar ...`; Bergfried props tagged `landmark ...` |
| M2 1959 | wrought-iron arch over the gate VILLA / LES MOUETTES (black caps on the dusk sky); SAINT-JEAN CAP-FERRAT town-entry sign (white, red border); AVENUE DES MOUETTES blue enamel plate | Vespa against the wall right of the gate; DS19 (wave 2) | villa dressing tagged `landmark` |
| M3 1963 | PRIVATE PROPERTY / OBSIDIAN FOUNDATION / NO LANDING beach board; OBSIDIAN FOUNDATION / KINGFISHER CAY board over the compound gate; ESSO roundel on the white tank | Land Rover Series IIA (bronze green, sand tilt) on the beach; jeep + seaplane (wave 2) | sand one step darker (sRGB 0.90,0.82,0.58 -> 0.85,0.76,0.52, spits/lobes too), sea sheets deeper (0.10,0.55,0.62 -> 0.02,0.36,0.55), lagoon band kept turquoise; radar dish tagged `landmark` |
| M4 1968 | squared transom CALYPSO NERA / MONACO (gilt, faint gold-leaf glow) facing the start quay + the name on both bows; QUAI ALBERT 1ER / PORT HERCULE plate; CAPITAINERIE rooftop board on the harbour office; lit HOTEL DE PARIS letters on Monte-Carlo (NE) | 9 Riva runabouts (`Kit::riva`: varnished mahogany, maple caulking, cream seats, chrome, ensign) replace the generic runabouts; 1968 cars (wave 2) | casino portico light pink "neon" -> warm incandescent (J19: "1980s synthwave"); yacht tagged `landmark` |

kit.rs (add-only): `text_extent`, `retag`, `Kit::{letters, sign, motorcycle, riva, vespa, land_rover}` + a stroke font
(A–Z, 0–9, J/Q, umlauts/acute, `. , : ' / - + ! < >`), bold strokes 0.15 h, inset to the ink edge. One Box prop per stroke
(shared unit mesh + one material per colour => instanced). Vehicle helpers prefix `vehicle`.

## Tests (co_world, `CARGO_TARGET_DIR=target-setsa cargo test -p co_world`) — 45/45 green
- New `kit::sets_a2_tests::sets_a2_g8_closure` (`-- --nocapture` prints): per level >= 3 distinct sign groups, >= 1 period
  vehicle kind, `landmark` props on M1–M4, `cablecar` props + LEVEL name on M1, props <= 1100.
  M1: 5 sign groups / 7 texts, moto+sidecar+jeep, landmark 11, cablecar 70, props 1010; M2: 3 / vespa+ds19, landmark 125,
  props 817; M3: 3 / landrover+jeep+seaplane, landmark 6, props 866; M4: 5 / riva+cars, landmark 257, props 1028.
- Wave-2 tests still green: routes clear of `set` solids (no new solids this wave), mid-cover M2 14.6 m / M4 8.5 m.

## Numbers / before-after (V2 jury frame -> wave-3 frame, `sets-a_reel` J2 @4.6 s, scratch `~/.hermes/cache/scratch/sets-a2/`)
- M1 `full/M1_J3.png` (vision: "no vehicles, no cable car, no legible signage") -> `m1_b/001_004.6s.png`: Wegweiser read
  exactly at full res (crop [1850,300,2400,700]); J3 walk frame `m1_b/002_006.6s.png`: "red cable-car cabin hanging from a
  cable attached to a lattice pylon", "motorcycle with sidecar". First attempt (1.0x cabin, `m1_a`) measured ~20x15 px at
  3200 px and read as "a small red box" -> cabin 1.5x + ropes 0.16 m.
- M2 `full/M2_J3.png` ("in-world signs: none") -> `m2_b/001_004.6s.png`: "VILLA / LES MOUETTES", "SAINT-JE.. CAP-FERR..",
  "AVENUE", "Vespa-style scooter".
- M3 `full/M3_J3.png` ("no readable diegetic signage") -> `m3_b/001_004.7s.png`: all three landing-board lines, "OBSIDIAN
  FOUNDATION", "Series-style Land Rover". luma>200 share (`artifacts/sets-a2/hi200.py`): J3 59.7 % -> 49.0 %, J4 59.2 % ->
  46.6 % (build-wide: RENDER3/INK3 changes are in the same build; the pre-change binary can no longer run the live shaders).
- M4 `full/M4_J3.png` (signs illegible, "speedboat: none") -> `m4_b/001_004.7s.png`: "CAPITAINERIE", "QUAI ALBERT 1ER / PORT
  HERCULE" (crop [1300,450,2700,1000]), CALYPSO NERA on the stern only at 3x zoom ("faint") -> name 0.7 -> 0.85 m + glow 1.3,
  MONACO 0.3 -> 0.42 m; "two wooden speedboats".

## Mission runs (must complete) — final maps, binary `artifacts/sets-a2/bin/co_c`, `artifacts/sets-a2/runmissions.sh`
- `mission_4_run`: **completed=true, 248.2 s, grade C** (`~/.hermes/cache/scratch/sets-a2/run_m4/debrief.json`).
- `mission_1_run`: **completed=true, 237.5 s, grade B** (`run_m1/debrief.json`). No new solids were added this wave
  (signs, vehicles, cable car are props), so routes and nav are unchanged.
- Later M4 tweaks (transom size/glow, one decorative lamp post moved) are props only.

## Open items
- Props per level now 820–1030 (wave 2 ~610): needs a clean gate-3 frame-time check (no sibling instances).
- M1 gate banner is small (4.7 m between the flanking towers): reads from the stairs, not from the start.
- M3 shadow-band colour (J12) is RENDER3's cel shader; I only moved sand/sea values.
