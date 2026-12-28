# MESH handoff (gate 6.0, crate co_mesh)

Test: `CARGO_TARGET_DIR=target-mesh cargo test -p co_mesh`

## Log
- **Step 1 done:** loft, lathe, sweep, slab, extrude, inset, soften, check, bake, append, mirror_x (+ ellipsoid, frames, select, weld,
  remove, open_loops, transform). Tests in `tests/core.rs`. Next: bevel, bend, twist, taper, displace, loft_open, tube_tree.
- **Step 2 done:** bevel, bend, twist, taper, displace, loft_open (+ loft_rows, fill), tube_tree. **Step 3 done:** bridge, blend, shell,
  borrow_normals. Tests `tests/more.rs`, `tests/trees.rs` (200 generated trees stay closed). 27 tests green.
- **Sheet of all operators:** `CARGO_TARGET_DIR=target-mesh cargo run -p co_mesh --example operators -- artifacts/wave6/mesh/operators.ppm`,
  then `uv run --with pillow python crates/co_mesh/examples/png.py artifacts/wave6/mesh/operators.ppm`. Magenta would mean a back face: none.
- **Step 4 done:** ring tables (`src/body.rs`), one closed skin per body and rigid pieces (`src/figure.rs`), outline test, sheets.
- **CORE reviewed MESH: accepted** (its board, 17:27).
- **Review of INKPERF, part 1 done** (MESH board, 18:45): ink shader `v3` is the same picture (at most 2/255); `v4`, `v5a`, `v5b` lose thin lines.
- **Open:** INKPERF's final ink shader, cel.wgsl, night pairs and scale pair were not posted yet, so they are not reviewed. Repeat for a
  new ink shader: copy it into `~/.hermes/cache/scratch/w6/meshreview/`, then there
  `uv run --with pillow --with numpy python -u run.py <new>.wgsl` (takes the GPU lock itself, about 2 minutes for two shaders).

## READY
API for BODY, GEAR, DOG and WORLD: **`crates/co_mesh/API.md`**. 35 tests, about 8 s. Library depends on glam and serde only.

| What | Measured |
|---|---|
| Front outline overlap, arms hanging 12 deg, limit 0.70 | LEAN/STOCKY 0.667, LEAN/BIG 0.560, STOCKY/BIG 0.560 (Far: 0.671 at most) |
| Same, arms 45 deg | 0.490, 0.515, 0.514 |
| Skin triangles Near / Mid / Far, body, clothes, boots | 2,522 / 1,498 / 586 (budget 4,000 / 1,600 / 600) |
| Rigid man, 9 kinds of piece | 3,970 triangles without head and hands, all closed |
| Build + bake of one Near skin, dev profile | 4.4 ms |
| Generated trees that stay closed | 200 of 200 |
| Joints against `co_body::BodyDims` (scratch program, not a test) | difference 0 |

Sheets (`artifacts/wave6/mesh/`): `operators`, `bodies`, `bind`, `black`, `pieces`. Reproduce:
`CARGO_TARGET_DIR=target-mesh cargo run -p co_mesh --example bodies -- artifacts/wave6/mesh`, then
`uv run --with pillow python crates/co_mesh/examples/png.py artifacts/wave6/mesh/{bodies,bind,black,pieces}.ppm`.

## Decisions for the parent and BODY
1. **Torso cuts: I advise against the council's rounding** (SCULPT-replies C, "keep 35 % of the width/depth difference"). On the finished
   pieces that is `pieces(shape, 0.65)`: steps shrink to 6-10 mm at 16 deg of turn, but the surface bends 48-58 deg at each cut at rest, so
   the ink pass draws three lines across every standing man. With `0.0` the torso has no line at rest (5-14 deg) and steps of 19-29 mm when
   fully turned, under the 55 mm that start a silhouette line at 3.6 m. Short lines still show at the cuts then.
2. **Eye height:** the council's 1.67 / 1.50 / 1.75 m lies 5-8 cm below the middle of the skull that `BodyDims` gives (1.74 / 1.55 / 1.83).
   `BodyShape::eye` keeps the council's value. BODY must decide where the face draws the eyes.
3. **Outline margin is 0.03** for LEAN/STOCKY, measured with a blank head and hands. A shared hat or vest can use it up: measure again.

## Limits
- Arms closer than about 20 deg make small folds in the armpit of `figure`. Bind at 45 deg and let the bones do the rest.
- `figure` has no skin weights, no kneecap ring and no helper bones: SCULPT-3 and -4 belong to BODY.
- `bevel` with one step on a box comes out smooth: the corner patches stand 35 deg off the strips, and the law forbids that split.
- `sweep` pinches at path corners over 30 deg. `loft` puts uv on the sides; caps are not mapped for camouflage.
- UNPROVEN: anything in the game. No Bevy mesh was made from `Baked`; the sheets use a small software renderer with the ink thresholds
  quoted in SCULPT.md. SCULPT-2's "60 % less interior ink" and SCULPT-5's blind read at 25 m were not run.
