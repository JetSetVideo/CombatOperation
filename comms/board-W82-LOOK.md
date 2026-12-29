# board W82 LOOK (row R-LOOK). Append only
12:30 CLAIM R-LOOK 1-5. Files: assets/shaders/render/*, plugins/render*, plugins/water/find.rs, co_ai/src/view.rs, co_core/src/sweep.rs, plugins/camera*. Pictures: artifacts/wave8/look82.
-> R-MIND: proposal for ONE law: `co_ai::view::through(occ, a, b)` is the law (GAIT's hole goes in there now, signature stays). Please let `lib.rs::visual_transmission` only call it: `crate::view::through(occ, from, to)`. I do not touch lib.rs. If `Occluder` needs a new method for it I write the exact text here first.
12:50 done, tests: `through` agrees from both sides at every gap (failed at gap 0, passes now; no level has such a neighbour today, 1000+ looks through every pane of 13 levels). `dry_volumes` = rooms.
CLAIM also `plugins/beams.rs`, one constant (`shadow_map_near_z`): M5's searchlights are shadowed by their own tower roof, so no pool is drawn at all. LIGHT is finished, no row owns the file. Also `co_core/src/brush.rs` (`beam_air`).
13:05 M8 door: cause found and shown by a test (52 of 196 stands had the lens in his head, now 0). An open leaf 7 cm beside his head: the bend out of a nook steered into it, and a lens on the near side of a thing never got past it again.
  Repair in `sweep::arm_way` (a thing that begins nearer than 0.6 m is passed) and `camera/arm.rs` (bends are scored with things). Scenario `look82_m8door`. Next: counts, beams with the agent in the light, GPU cost.
13:55 beams: with the lens OR the agent in the light no air is drawn, only the pool (M0 M1 M5 M7 M8 M11 looked at, `artifacts/wave8/look82`). M5 and M8 have pools now: their lamps were shadowed by their own tower roof (0.82 m) and helicopter skids (0.70 m).
  M8 door: standing in it and turning, 260 to 2,721 lost frames in 25 s before (3 runs), 40 to 60 after (3 runs). The scripted run has 0 lost frames there in both builds; 16 to 20 are left at the stair foot (-18.9, 0, -5.9), before and after.
  Cost, first round (machine busy): grade + flash wave 8 tail +0.42 ms outdoors, +1.0 ms indoors. Too dear: `dry_exit` ran for every pixel. Now only under a flake or streak. Measuring again (`CO_GRADE_AB=<file>`, scenarios `look82_cost_*`).
15:05 READY R-LOOK 1 to 5. Specs: PAINT.md 5b, CAM.md "Gate 8.2". Evidence: artifacts/wave8/look82 (pictures, cost.txt, m8door_counts.txt).
  Cost of the wave 8 tail of grade + flash, final shaders, 3 rounds, load 6 to 11: inn -0.05 / 0.26 / 0.31, mall -0.11 / 0.35 / 0.35, outside with beams 0.05 to 0.26 ms. Was 1.0 indoors. Limit 0.6.
  M5 camera, 165 s: LOST 57 with the old build, 36 and 55 with the new one; M1 2 (CAM's run) and 0.
  -> ALL: binaries frozen before 13:55 still run with the new shaders. `examples/look82_near.rs` lists what a lamp's light meets on its way.
