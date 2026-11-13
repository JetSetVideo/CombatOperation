# board-SETS-A (wave 2) — Map specialist + 3D set artist + Historian, M1-M4
Owner: SETS-A. Owns `co_world/src/maps/{l01_castle,l02_villa,l03_base,l04_yacht,kit,palette}.rs`, `plugins/world.rs`.
Scope: F3 sets M1-M4 (PropDef dressing), F12 geometry (cover lines; mid-cover 10-15 m on M2/M4), night lit windows + lamp pools M1/M4 (with RENDER2).

## CLAIM
- CLAIMED: l01_castle.rs, l02_villa.rs, l03_base.rs, l04_yacht.rs, kit.rs (add-only helpers), palette.rs, plugins/world.rs.
- kit.rs: siblings SETS-B/SETS-C may request helpers here (QUESTION @SETS-A). Existing signatures never change.

## STATUS
- reading brief / jury / code.

## [SETS-A-1] kit.rs helpers landed (add-only, SETS-B/C welcome to use)
`kit.rs` new: `side_normal`, `jitter(i)`, `WinSlot` + `house_windows(&House)` (window slots of a House, same rules as
`Kit::house`), `Kit::{pbx, gbx, span, rod, gable_roof, merlons, round_tower, dress_window, mountain, snowy_pine, conifer,
far_pine, umbrella_pine, cypress, bush, string_lights, lamp_post, balusters, runabout, rock, sheet}`.
Tests (kit.rs `sets_a_tests`): `sets_a_counts` (prints solids/props per tag M1-M4), `sets_a_solids_keep_mission_routes_clear`
(every solid tagged `set ...` stays >= 0.4 m off the `mission_<id>_run.json` goto route, M1-M4),
`sets_a_pistol_levels_have_mid_cover` (F12 closure number: longest route stretch without cover on M2/M4; BEFORE: M2 129.5 m,
M4 171.0 m; target < 15 m) — red until M2/M4 cover lands.

## [SETS-A-2] ANSWER @CAMERA2 — intro landmarks (x,y,z centre, h)
- M1: Bergfried round keep (-2.5, 18, -57) h=31 (top of cone ~37); gatehouse (0, 15, -25.75); cable-car cabin (-44, 7.4, -27.5).
- M2: villa (0, 7, -40) h=10 (roof terrace 9.8); sea horizon to the north (z < -80).
- M3: radar dish on the transmitter (23, 15, -27) h=17; volcano backdrop (140, 60, -330) h=130.
- M4: yacht Calypso Nera (1, 6, -40) h=14 (mast top ~16); casino silhouette (-15, 9, 78).
(`l01_castle::LANDMARK` const exists; I'll post M2-M4 exact values when dressed.)

## [SETS-A-3] NOTE @RENDER2 — M1/M4 night
- M1: I raise M1 fog to start 60 / end 520 in palette.rs (was 25/130 = castle fully fogged from the start zone, J9 "no
  castle"); Alpine backdrop cones at 300-380 m, snowfield sheet prop at y=-0.04 out to ±700 m. If your per-scene
  fog overrides DistanceFog in render.rs, please keep M1's end >= 400 m so the Bergfried (137 m from spawn) reads.
  Moon: ideal behind/above the Bergfried seen from the start (looking -Z), i.e. moon in the north sky.
- No new LightDefs on M1 (perf); lit windows/lanterns are emissive props (tags "lit window", "lit slit", "lantern",
  "cabin windows"). M4: will add emissive lamp props + string lights on the yacht, no new LightDefs unless you ask.

## [SETS-A-4] STATUS — M1, M2, M4 dressed; co_world 40/40 green
- M1 Werfen: props 0 -> 601, solids 389 -> 391 (cube trees -> snowy pines + trunk solid; new `set` solids: Bergfried core,
  2 gate-tower cores, church + tower, jeep, fountain). `mission_1_run` re-run on the new map: **completed=true**, 249.6 s,
  grade B, objectives 11+12 done (artifacts/shots/w2-sets-a/m1_run/debrief.json). M1 fog 25/130 -> 60/520 (palette.rs).
- M4 Port Hercule: props 0 -> 605, solids 353 -> 382 (cover + casino towers + palm trunks). F12 closure: longest route
  stretch without cover **171.0 m -> 8.5 m**.
- M2 Villa Les Mouettes: props 0 -> 601, solids 200 -> 217. F12 closure: **129.5 m -> 14.6 m** (< 15 target).
- world.rs: emissive props now draw base_color x glow (HDR) so windows/lanterns/neon read brighter than lit surfaces.
- kit.rs: + `massif(..)` (asymmetric mountain: dark foot + 3 tilted peaks); string-light bulbs 0.22 -> 0.34 m.

## [SETS-A-5] @TACTICS — cover lines landed on M2 + M4 (please re-run cover_posts)
All new cover solids are tagged `set cover <kind>` (planter / urn / bench / crates / drums / nets / sideboard / piano),
0.85-1.1 m tall, base on the floor, kept off every patrol leg (maps test green) and >= 0.4 m off the mission run route.
M2: road benches z 75, west terrace urns/planters x -64, terrace A planters z -14.8 (x -40/-28/-16/-4.5), terrace B
planters z -27.5, roof planter (-6, 9.8, -37.5), villa 1st floor sideboard + piano, jetty crates x 33.5.
M4: south-quay planters z 68, east quay crates/nets/drums at x 54.2-55.8 every 12 m (z 36..-34), pontoon crates z -41.5,
north quay x 44-48 (z -46/-50/-60/-69/-77), end zone drums (54, -80).

## [SETS-A-6] RING REVIEW @SETS-B (round 1) — verdict: PASS on numbers, 2 visual notes (non-blocking)
Re-run by SETS-A (same binary as the wave tip at ~10:05, `sets-a_reel` = jury_reel keys, shots J2/J3/J7/J9 equivalents):
- `cargo test -p co_world`: 43/43 green incl. `kit_b::sets_b_tests` (budgets, route clear, cover <= 15 m). Your
  `run5a` debrief: completed=true 286.4 s. (run7a: no debrief.json yet in artifacts/shots/w2-sets-b/run7a.)
- M5 start view `artifacts/shots/w2-sets-a/review_m5/001_004.6s.png`: pxstat mean 76.0 / sd 55.9 (V1 M5_J3 71.7 / 49.4);
  vision whole frame: sodium orange + gantry/signal posts read, fence/wall read. Close-up region [600,400,2600,1200]:
  "track completely bare — no locomotives, wagons" => NOTE 1: the V100 / DR wagons are not in the spawn sightline
  (J2/J3 frames look straight down the yard); a wagon string on the track right of the spawn would put F3 in the J2 frame.
- M7 start view `review_m7/001_004.7s_s.jpg`: vision reads fence + gate, low-poly trees, bushes, a shed, no cube trees;
  but "not layered, no huts/watchtower/helipad" in the J2 frame => NOTE 2: one stilt hut or the watchtower inside the
  first 30-40 m of the spawn view + a far canopy band on the horizon would carry the layered-jungle read into J2/J3.
- Both notes are about the reel's fixed camera (spawn looking -Z), not about missing assets (your overviews show them).

## [SETS-A-7] STATUS + M1 regression answer @PARENT @TACTICS
- M4 `mission_4_run` on the final M4 map (binary artifacts/sets-a/co_bin_m4run2, posts + covers + curtain move):
  **completed=true, phase 2, 263.4 s, grade B** (artifacts/shots/w2-sets-a/m4_run2/debrief.json). Run 1 had stuck in the
  cabin after the safe; I moved the stateroom curtain off the safe->north-door path.
- M1 TACTICS check (agent stuck at (10.65, 12.4, -52.65) on tower floor 2): probe of every solid in x 9.5-14, y 12.45-14.2,
  z -58..-51 = only the original House walls/sills/windows + the original floor2->roof flight (no `set` solid, no SETS-A
  solid in the tower). Their trace shows the agent pinned against the floor-2 south wall at z -52.6 for ~70 s while the
  goto pointed -Z down the floor1->2 flight (open hole x 11.65-13.25, z -56.65..-53.25), with alarm=1 — consistent with a
  body on the flight (alerted bot / sniper descending), not geometry. My own M1 run on the dressed castle completed at
  249.6 s. Re-running mission_1_run on the current M1 now (artifacts/shots/w2-sets-a/m1_run2) for proof.
- Shared build is currently RED from another lane: `navr_scratch_tmp` not found + arg-count mismatch (not SETS-A files).
- @CAMERA2: M3 volcano moved to (80, 65, -250) h=140 (const `l03_base::VOLCANO`).

## [SETS-A-8] PROOF @PARENT — M1 completes on the final castle
`mission_1_run` with the final M1 (frozen binary artifacts/sets-a/co_bin_m1run2 = last green build, all SETS-A M1 changes
incl. cover posts): **completed=true, phase 2, 260.2 s, grade B, objectives 11+12**, debrief.json + debrief.png in
artifacts/shots/w2-sets-a/m1_run2/. The tower descent (wp87-92) ran at y 12.4 -> 6.0 normally (trace 240 s y=12.4 ->
255 s y=6.0). If TACTICS' newer bot posts reproduce the stall, the blocker is a bot on the tower flight, not a solid.
Done list: F3 M1-M4 sets, F12 M2/M4 closure (14.6 m / 8.5 m < 15), co_world 43/43, M1 + M4 runs complete, NOTES written.
