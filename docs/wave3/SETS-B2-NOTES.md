# SETS-B2 — wave 3 notes (Map specialist + set artist + Historian, M5–M7) — G8

Owner files: `crates/co_world/src/maps/{l05_railyard,l06_docks,l07_jungle,kit_b}.rs`; scenarios `sets-b2_m{5,6,7}.json`;
tools `artifacts/sets-b2/runmission.sh`; evidence `artifacts/shots/w3-sets-b2/` (full-res `after/`, 1280 `small/`, `crops/`).

## What changed
- `kit_b.rs`: own sign-painter stroke font (A–Z, 0–9, `- ! . : / '`, J/Q, Ä Ö Ü É È Ñ Ó Í Á) — `letters()` (painted
  capitals, stroke 0.14 h, `lit` > 0 = unlit paint for night legibility), `sign()` (board + inset border + stacked lines),
  `sign_posts()`, `text_w()`; `land_cruiser()` (Toyota FJ40, 1 solid `land cruiser` + props, TOYOTA on the grille);
  `tag_suffix()`. VERIFY probe tags: every lettering prop carries `sign:<TEXT>`, every vehicle prop ` vehicle`
  (saloon / Estafette / V 100 / Huey / Land Cruiser). Saloon glass near-black (cabins read as glazed at night).
- **M5** (`letter()`): wagon B on track 0 (z 61–73, west side) "DEUTSCHE / REICHSBAHN" (h 0.42) + big "DR" (h 0.7);
  DR yard board "DEUTSCHE REICHSBAHN / RBF OST" on posts facing the spawn (-3.3, 58.5); a Trabant 601 on a yard road
  right of the walk lane (-3.1, 73.5, nose to the spawn; solid `trabant`); street sign "MARKGRAFENDAMM" on a post
  (-9.9, 67.5); signal box name board "RANGIERBAHNHOF OST" on the parapet over the door + gooseneck sodium lamp.
  Night paint drawn unlit at emissive 1.0 (flat ivory/enamel, inked like everything else).
- **M6** (`letter()`): one sign gantry 23 m inside the start gate (-16, 47) seen through the gate from the spawn:
  "QUAI DE LA JOLIETTE" plate / "PORT AUTONOME / DE MARSEILLE" (white on blue) / "DOUANE"; warehouse 14 sign band
  "HANGAR 14" (h 0.85) + "P.A.M.". (Boards on the fence beside the gate were hidden by the fence/agent: moved.)
- **M7** (`letter()`): "FINCA SANTA ROSA / CAFÉ DE ALTURA" board on posts right of the trail, a parked Land Cruiser
  FJ40 behind it (7, 71), "PROHIBIDO / EL PASO" stake sign at the decor hut's path (-5, 71), "COMANDANCIA" over the
  command hut door; decor stilt hut moved (-15, 70) -> (-11.5, 66), banana (-7, 69) -> (-8.6, 71.8), undergrowth
  mounds skipped within 6.5 m of the hut / jeep.
- Historian: DR kept "Deutsche Reichsbahn" in the GDR; "Rbf" is the DR abbreviation; Markgrafendamm runs along the
  Rummelsburg yard by Ostkreuz (Friedrichshain); Trabant 601 (1964+), Wartburg 353 (1966+), V 100 computer numbers
  from 1970. Port Autonome de Marseille statute 1966; Quai de la Joliette is the real quay road; Peugeot 504 (1968+),
  Estafette (1959–80). Land Cruiser FJ40 built to 1984 (ubiquitous on Central American fincas and in armies, 1985);
  "café de altura" = high-grown coffee, the plantation sign idiom.

## Closure numbers (G8, M5–M7)
| | M5 | M6 | M7 |
|---|---|---|---|
| sign texts (`sign:` tags, distinct, worldprobe) | 0 legible (V2, J19) -> 7 | 0 -> 6 | 0 -> 6 (incl. TOYOTA) |
| vehicles in the start (J2) frame | 0 (V2) -> Trabant (crop) | 504s/Estafette (kept) | 0 -> Land Cruiser |
| props / lettering props / solids | 577 -> 898 / 300 / 278 | 493 -> 705 / 210 / 373 | 599 -> 837 / 213 / 278 |
| route blockers / longest bare stretch | 0 / 13 m | 0 / 14 m | 0 / 13 m |
Glyph height of each sign in the reel frames at 3200x1800 (projected from camera telemetry, `sign_projection.json`):
M5 J2 "DR" 134 px, "DEUTSCHE REICHSBAHN" wagon 47 px (J3 87 px), DR board (h 0.27) 23 / 34 / 91 px (J2/J3/J5),
MARKGRAFENDAMM 22 px; M6 PORT AUTONOME 25 / 29 / 37 px (J2/J3/J4), DOUANE 21–31 px, HANGAR 14 16 px; M7 FINCA 39 px,
PROHIBIDO 43 px (J2). None under a HUD box except the M5 signal-box board (radar; seen when the player goes there).
Vision (1280 copies of the reel J-frames, `artifacts/shots/w3-sets-b2/small/`): M5 "DEUTSCHE REICHSBAHN" (board) + "DR"
(wagon); full-res crop `crops/m5_002_trabant.png`: "a small boxy car … wheels … bumper" (pre-glass fix: "no windows");
M6 J3 "PORT AUTONOME DE MARSEILLE" exactly (V2 M6_J3: "no legible dock signage"); M7 J2 "PROHIBIDO EL PASO",
"FINCA SANTA ROSA / CAFÉ DE ALTURA" + jeep (V2 M7_J3: "no signs"). Before frames: `small/V2_M{5,6,7}_J3.png`.
Mission runs (CAMPAIGN end hook, frozen binaries, 960x540): `run5a` M5 completed=true 285.4 s, 3/3 required, 5225 B
(alarm as in wave 2); `run7a` M7 completed=true 447.6 s, 3/3 required, alarm=false, 5449 B. Final M5 geometry
(Trabant moved): `run5f` completed=true 297.3 s, 3/3 required, 5205 B.

## Open items
- Prop counts 705–898 per level (wave-2 guidance 150–600): lettering strokes share one unit-box mesh and one material per
  colour (world.rs/render.rs caches), but 300 extra entities per level want a clean gate-3 frame check (PARENT).
- The M5 wagon lettering is grazing in the J2 frame (side faces the walk lane) — it reads in J3/J8 and in close-ups; the
  DR board carries the name in J2.
- Vision repeatedly mis-expands abbreviations / invents words on halftone dots ("MARKTHALLE", "BAMBERG"): trust the
  `sign:` tag list + projected glyph heights, confirm with crops.
