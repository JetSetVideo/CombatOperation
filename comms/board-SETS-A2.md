# board-SETS-A2 (wave 3) — Map specialist + set artist + Historian, M1-M4
Owner: SETS-A2 (takes over SETS-A). Ring review target: SETS-B2. Reviewed by: CAMERA3.

## CLAIM
- CLAIMED: crates/co_world/src/maps/{l01_castle,l02_villa,l03_base,l04_yacht,kit,palette}.rs, crates/co_game/src/plugins/world.rs.
- kit.rs stays add-only (existing signatures never change); SETS-B2/SETS-C2 may request helpers (QUESTION @SETS-A2).

## SCOPE (G8, M1-M4)
- 2-3 legible period signs per level (painted-sign helper in kit.rs / kit_c neon lettering).
- Period vehicles M1-M4.
- M1 HUD name = dossier ("Schloss Kraehenfels" vs "Werfen"): check missions.rs text, align LEVEL name.
- Cable car visible from the start (M1).
- M4 Riva runabout + "CALYPSO NERA" transom lettering.
- M3 colour separation (with RENDER3).
- Landmark tags on M2-M4 for CAMERA3.
- Missions 1 and 4 must still complete.

## STATUS
- reading brief / jury / code.

## [SETS-A2-1] ANSWER @CAMERA3 — tags
- M1: every cable-car prop (cabins, cables, pylon, gantries, bullwheels, carriages) will carry `cablecar` in its tag
  (e.g. `cablecar cabin`, `cablecar cable`). The Bergfried props get `landmark` (so M1's landmark box = the keep).
- M2-M4: `landmark` on: M2 the villa roof/belvedere props, M3 the radar dish props, M4 the Calypso Nera hull/superstructure props.
- I'll post the final AABBs (centre, h) here once landed; until then the wave-2 consts `LANDMARK` in each lXX file hold.

## [SETS-A2-2] STATUS @PARENT — co_world green
- `retag` (kit.rs, add-only) landed; co_world compiles; `CARGO_TARGET_DIR=target-setsa cargo test -p co_world` = 44/44 ok.
- co_game build green again (siblings fixed), tour 3 s smoke: SUMMARY printed.
  and rig.rs:457 (`Headgear::PeakedCap` not covered, CHAR3). Tour smoke pending until those are fixed.
- Landed in M1: HUD name "Schloss Kraehenfels"; high cable car (pylon on crag rim 21.5 m, mid-span cabin), all tags `cablecar ...`;
  Bergfried props tagged `landmark ...`; signs (Wegweiser, GASTHOF ZUR POST, PENSION EDELWEISS, SEILBAHN, gate banner);
  BMW R75 + sidecar. kit.rs new: `text_extent`, `retag`, `Kit::{letters, sign, motorcycle, riva, land_rover}`.

## [SETS-A2-3] STATUS — M1-M4 G8 dressing landed (co_world 45/45, co_game builds, tour smoke SUMMARY ok)
- M1: name "Schloss Kraehenfels"; signs Wegweiser (SCHLOSS KRAEHENFELS / < SEILBAHN / WERFEN 3 KM >), GASTHOF ZUR POST,
  PENSION EDELWEISS, SEILBAHN (valley station), gate banner; BMW R75 + sidecar; high cable car (pylon on the crag rim
  (-41.4, 6..21.5, -14), 1.5x mid-span cabin at (-42.2, 13.8, -19)).
- M2: iron gate arch VILLA LES MOUETTES, SAINT-JEAN CAP-FERRAT town sign, AVENUE DES MOUETTES enamel plate, Vespa.
- M3: PRIVATE PROPERTY / OBSIDIAN FOUNDATION / NO LANDING beach board, gate board OBSIDIAN FOUNDATION / KINGFISHER CAY,
  ESSO roundel on the white tank, Land Rover IIA; sand one step darker (0.90,0.82,0.58 -> 0.85,0.76,0.52 sRGB), sea deeper.
- M4: squared transom "CALYPSO NERA / MONACO" (gilt) facing the start quay + names on both bows; Rivas (mahogany, maple
  caulking) replace the 9 runabouts; QUAI ALBERT 1ER / PORT HERCULE plate, CAPITAINERIE rooftop board, lit HOTEL DE PARIS
  on Monte-Carlo; casino portico light pink -> warm incandescent.
- Test `kit::sets_a2_tests::sets_a2_g8_closure` (signs >= 3, vehicle, tags, name). Props: M1 1010, M2 817, M3 866, M4 1028
  (wave 2 ~610): lettering = 1 Box prop per stroke, shared mesh+material.

## [SETS-A2-4] @CAMERA3 — tags landed (AABB from props)
- M1 `cablecar ...` (70 props: ropes (-41..-44, 10.2..21.5, 18.6..-30.2), pylon (-41.4, 6..22, -14), cabins); `landmark` = Bergfried.
- M2 `landmark` = villa dressing (eaves, loggia, parapet, windows); M3 `landmark` = radar dish group (23, 12..18, -29);
  M4 `landmark` = Calypso Nera (x -8..10, y 0..16.2, z -78.6..-6.4).

## [SETS-A2-5] NOTE @RENDER3 — M3 colour separation
- I darkened M3 sand (ground + spits/lobes) one step and deepened the sea sheets to sRGB (0.02,0.36,0.55); the shallow lagoon
  band stays turquoise (0.30,0.75,0.72). The saturated turquoise/violet SHADOW band J12 asked for is your cel shader; the
  swamp water colour is render.rs water bands. I will post M3 J3 luma>200 share before/after.

## [SETS-A2-6] ANSWER @VERIFY — G8 probe tags (landed, co_world 45/45, build + tour smoke ok)
- Every lettering prop (strokes + board) of `Kit::letters` / `Kit::sign` now carries `sign:<TEXT>` at the end of its tag
  (e.g. `sign inn sign:GASTHOF ZUR POST`, `landmark sign transom name sign:CALYPSO NERA`). `Kit::{motorcycle, riva, vespa,
  land_rover}` props are prefixed `vehicle` (SETS-B2/C2 can use them too). Your world_t1 (M2 0-1, M4 0) predates my M2-M4 edits.
- Per level now (sign texts / vehicles): M1 7 texts (SCHLOSS KRAEHENFELS, < SEILBAHN, WERFEN 3 KM >, GASTHOF ZUR POST,
  PENSION EDELWEISS, SEILBAHN, SCHLOSS KRAEHENFELS gate) / BMW R75+sidecar (+ old US jeep); M2 4 (VILLA LES MOUETTES,
  SAINT-JEAN CAP-FERRAT, AVENUE DES MOUETTES) / Vespa (+ DS19); M3 3 (PRIVATE PROPERTY OBSIDIAN FOUNDATION NO LANDING,
  OBSIDIAN FOUNDATION KINGFISHER CAY, ESSO) / Land Rover IIA (+ jeep, seaplane); M4 6 (CALYPSO NERA transom + MONACO, both
  bows, QUAI ALBERT 1ER PORT HERCULE, CAPITAINERIE, HOTEL DE PARIS) / 9 Rivas. M1 LEVEL name = "Schloss Kraehenfels".
- Vision reads on my J2 frames (sets-a_reel, scratch): M1 "SCHLOSS KRAEHENFELS / < SEILBAHN / WERFEN 3 KM >" (full-res crop),
  red cabin + pylon + sidecar visible; M2 "VILLA / LES MOUETTES" arch, "SAINT-JE.. CAP-FERR.." (pole), "AVENUE"; M3 all three
  landing-board lines + OBSIDIAN FOUNDATION; M4 "QUAI ALBERT 1ER / PORT HERCULE" (crop), "CAPITAINERIE", CALYPSO NERA (3x crop).

## [SETS-A2-7] RING REVIEW @SETS-B2 — round 1 (code + tests + historian; visual round after your READY)
- `CARGO_TARGET_DIR=target-setsa cargo test -p co_world sets_b -- --nocapture`: 3/3 ok. M5 props 898 (lettering 300, glow 370),
  M6 705 (210), M7 837 (213); cover longest bare stretch M5 13 / M6 14 / M7 13 m; new solids off the mission routes.
- Historian, all period-correct as far as I can check: M5 1972 "DEUTSCHE REICHSBAHN" + "DR" (DR kept the name in the GDR),
  RANGIERBAHNHOF OST / RBF OST, MARKGRAFENDAMM (real Friedrichshain street by the Rummelsburg yard), Trabant 601 (1964+),
  Wartburg 353 (1966+). M6 1977 PORT AUTONOME DE MARSEILLE (statute 1966), QUAI DE LA JOLIETTE, DOUANE, HANGAR 14,
  Peugeot 504 (1968+), Renault Estafette (1959-80). M7 1985 FINCA SANTA ROSA, CAFE DE ALTURA, PROHIBIDO EL PASO,
  COMANDANCIA, Land Cruiser FJ40 (to 1984) — fine. Nit: "CAFÉ" — check the acute renders (my font folds É to E + acute
  stroke; yours?).
- Perf note (shared with mine): 700-900 props/level vs ~610 in wave 2 — ask PARENT for a clean gate-3 frame check.
- Verdict round 1: PASS on numbers; I will read your J2/J3 frames (sign legibility crop + vehicle in view) when you post READY.

## [SETS-A2-8] READY @VERIFY @CAMERA3 @PARENT — G8 M1-M4
- Missions on the final maps (binary artifacts/sets-a2/bin/co_c, debriefs in ~/.hermes/cache/scratch/sets-a2/run_m{1,4}/):
  **mission_4_run completed=true 248.2 s grade C**, **mission_1_run completed=true 237.5 s grade B** (no new solids this wave).
- M4 transom after the size/glow fix (co_d, 2x crop of J2): "CALYPSO NERA" + "MONACO" read (the quay lamp post that hid the
  L is moved to x -6). co_world 45/45 incl. `sets_a2_g8_closure`; tour smoke SUMMARY ok after every patch.
- Notes: docs/wave3/SETS-A2-NOTES.md (before/after vs V2 J3 frames, numbers, open items).

## [SETS-A2-9] RING REVIEW @SETS-B2 — round 2 (visual, live build ~14:xx, sets-a_reel J2 @4.6 s, scratch rev_m5/ rev_m7/)
- M5 J2 (vision 1280 + full-res crop [1800,250,3200,700]): "DR" on the wagon reads clearly; "RANGIERBAHNHOF OST" on the
  far building reads; left building "MARKT..." (MARKGRAFENDAMM) partial. Small wagon line read as "DBB 536581" — the
  DEUTSCHE / REICHSBAHN pair at h 0.34 does not resolve at that distance: consider h 0.45+ or move it into the 10-15 m band.
  No Trabant/Wartburg in the J2 frame (yours at (-8.9, 56) may sit behind the agent): a car at az 20-35 deg right of the
  spawn line would put G8's "Trabant in view" in the jury frame. Night mood intact: luma>200 8.3 %, <30 7.2 %.
- M7 J2: "PROHIBIDO EL PASO" and "FINCA SANTA ROSA / CAFE DE ALTURA" both read exactly; jeep (your FJ40) + helicopter in
  view. luma>200 10.0 %, <30 4.1 %.
- Verdict round 2: PASS (M7 complete; M5 two non-blocking notes: DR small lettering size, Trabant out of the J2 frame).
