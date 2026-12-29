# Wave 8 FRAME: frames, junctions, variation (F1 F2 F3)

Status: built. Marks: [ran] test or run, [seen] looked at in a picture, [guess].

## What the player sees
- Every hole in a wall has a frame of its year: oak and sandstone 1954, white joinery and French doors 1959, steel hatches with a red wheel 1963, mahogany and
  brass 1968, sheet steel with a slit 1972 and 1977, bamboo 1985, bronze aluminium with push bars 1988, silver aluminium 1997, blue paint and studded cedar 2010, blast doors 2014. [seen M0-M11]
- No bare edge: skirting or band at the foot, cornice at the ceiling, course between storeys, coping, quoins or corner boards, roof edge, gutter, downpipe; icicles in M1.
- Neighbours differ: tone, blinds, curtains, flower boxes (warm places only), one shutter ajar, boards on crates. The same place is the same in every run.

## Parameters (`kit_f::FrameStyle`, one row per level in `kit_f::style`)
| Field | Bounds | Meaning |
|---|---|---|
| jamb_m | 0.02..0.05 | lining inside the gap, per side (contract 4) |
| casing_m, proud_m | 0.05..0.30, 0.045..0.10 | board around the gap, how far it stands out |
| pane_w, pane_h, bar_m | 0.3..3, 0.3..3, 0.03..0.08 | largest pane; bar |
| sill_m, threshold_m | 0.06..0.25, 0.01..0.03 | |
| skirting_m, cornice_m, coping_m | 0..0.25 | 0 = none |
| band_m, eave_m | 0..0.6 | foot band; overhang of a flat roof |
| wear | 0..1 | drift of tone |
| `Vary` tone, width, amount, patches | 0.90..1.10, 0.92..1.08, 0..1, 0..3 | from the seed of the place |
`style.on(material)` slims it for tin, plasterboard and wood.

## Files and seams
- `co_world/src/maps/kit_f.rs` (styles, seeds, openings, frames, crates, anti-flicker), `kit_f/leaf.rs`, `kit_f/junction.rs`, `kit_f/tests.rs`. Pure: `trim(&LevelDef, Rows)` reads a finished level
  and returns props. Solids, routes, nav, sight and bullets are untouched by construction; a test compares the level before and after.
- `plugins/world.rs` + `plugins/world/trim.rs`: bakes pieces to one mesh per 16 m square and finish; pieces on a breakable solid hang on that solid and go with it. Same pipeline as the grown things.
- SWITCH: the leaf mesh sits on the door's `InteractiveC` entity. Hinge = low end, handle = high end.
- RAIN: `CurrentLevel.0.props` gets the props tagged `eave ...` and `junction roof edge` after load.
- `cut_at_doors`: level stripes, facade lines and shutters that ran across a doorway end at the frame; the M8 wreaths move over the door. Off with F1.
- Rows: `CO_W8_OFF=F1,F2,F3`; all off: no trim, no cut, plain leaf box.
- Nothing had to be called inside `l00..l12`; `kit.rs` is unchanged.

## Proof
- [ran] `tools/co t co_world kit_f`: 14. `tools/co t co_game trim`: 5. `tools/co t all`: 1079 passed.
- [ran] Four breaks on purpose, each caught by its own test: jamb 3 cm thicker, slab limit 1.4 m, no neighbour rule, no anti-flicker.
- [ran] 1000 seeds x 13 styles: leaf inside 1.2 x 2.2 m and 13 cm of the middle plane; 1000 facades: neighbours differ, repeat exact.
- [ran] Ceiling corners sampled per level: 0 bare, except M4 with 5 of 402.
- [ran] Draws: trim meshes against props per level: worst M10 110 to 857 (+12.8 %), M7 90 to 760 (+11.8 %), M1 78 to 928; at most 36 800 triangles in the three levels measured (M1, M8, M10).
- [seen] Doors, windows from both sides, ceiling corner, roof edge: `artifacts/wave8/frame/m<id>.jpg`. Again: `cargo run -p co_world --example frame8_cams`, then `bash artifacts/wave8/frame/shoot.sh <dir> <id>..`.

## NOT proven
- Frame time. All twelve on/off runs had another game window on the GPU (`valid_perf: false`). Command for a quiet machine: `bash artifacts/wave8/frame/cost.sh 1 8 10`.
- Trim going down with a wall that is shot away: by construction (child entity), never seen in a run.
- Whole missions with the trim on: not played. The solids are the same, so I expect no change [guess].
- Baking takes 20 to 95 ms at load in the debug build (M1 most).
- M12 has no opening; only its office roof got trim, not looked at.

## Known, left alone
The first two points are repaired in gate 8.2, frame time is measured there, trim outside the bounds is gone: `SETS82.md`.
- M0: the leaf is 1.2 m in a 2 m gap, so its frame stands free with air on both sides; M9: one leaf in the middle of the 6 m back gate, same. Both need a solid beside the leaf.
- M0: old switch #6 hangs in the air in that doorway. Moving it would break "row off = wave 6".
- M1: a snowdrift prop lies in front of the chalet door.
- M10: most houses are solid blocks with painted doors; they get only a corner board and a band.

## What I would cut first
Window handles, icicles, pipe clips.
