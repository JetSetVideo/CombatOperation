# co_mesh: what the lanes call

Order of work: make → edit → deform → `soften(CREASE)` → `check()` → `borrow_normals` (last) → `bake()`.
Metres, +Y up, front is -Z, +X is the character's right. Every maker returns a closed, outward, softened mesh.

## Make
| Call | For |
|---|---|
| `loft(&[Ring], seg, Caps)` | bodies, limbs, dog. `Ring::new(c, half_x, front, back).squared(sq).turned(q)`; `seg` a multiple of 4; point 0 is at the back |
| `loft_open(&[Ring], seg) -> OpenLoft { mesh, start, end }` | hulls, sleeves; close with `mesh.fill(&end)` |
| `loft_rows(&[Vec<Vec3>], around)` | hull frames, leaves, sails from free points |
| `lathe(&[Vec2(radius, y)], seg)` | drums, lamps, scopes, helmets with an inside |
| `sweep(&[Vec2], &frames(points, front, closed), closed)` | straps, pipes, brims, leash |
| `slab(size, cuts)` | boxes, palms; sides carry `TAG_SLAB` (-X +X -Y +Y -Z +Z) |
| `tube_tree(&[Node { p, r, parent }], seg)` | trees, branches, cables; forks are one skin |
| `ellipsoid(c, half, seg, rings)` | heads, and the egg that lends normals to leaves |

`Caps::FLAT`, `Caps::OPEN`, `Caps::dome(height, rings)`, or `Caps { start, end }` with `Cap::{Open, Flat, Dome}`.

## Edit
`select(|centre, normal, tag| ..)`, `tagged(tag)`, `all()` give a `Sel`. `extrude(&sel, by, scale)` and `inset(&sel, width, depth)` return
the moved faces, so calls chain (a finger = three extrudes). `inset` with depth < 0 cuts in. Extrude, inset and `fill` work per connected part.
`bevel(tag or ALL_TAGS, width, 1 or 2)`, `remove(&sel) -> Vec<Loop>`, `open_loops()`, `fill(&loop)`, `bridge(&loop, &loop, rings)`,
`append(mesh)`, `mirror_x()` (bone numbers stay as they are: remap L/R yourself), `weld(eps)`, `moved(by)`, `transform(affine)`,
`paint(&sel, rgb)`, `set_tag`, `set_group(&sel, n)` (forces a line around the group), `quiet()` (no overshoot corners: faces, hands, hats).

## Deform
`bend(ring, angle, span)` (radians; + leads +Y to the back), `twist(ring, angle, span)`, `taper(ring, &[(height, scale)])`,
`displace(|pos, normal| metres)`, `shell(&sel, ease)` (garment; delete `TAG_LINING` faces where hidden), `blend(&other, t)` (same faces only).

## Finish
- `soften(CREASE)`: edges over 40 deg become lines; splits of 20-40 deg are never made. `soften_where` limits which edges may split.
- `check() -> Report`: assert `solid()` (or `sound()` for open meshes) and `lawful()` in your own tests. Also `tris`, `volume`.
- `borrow_normals(&from, within)`: 0.01-0.02 for an ear or thumb, `f32::INFINITY` for a clump of leaves.
- `bake() -> Baked`: `pos`, `nrm`, `uv`, `rgba` (linear), `joints`, `weights`, `idx`, `corners` (for LETTER's overshoot strokes).

Into Bevy 0.16 (glue belongs to the caller): `Mesh::new(TriangleList, ..)` with `ATTRIBUTE_POSITION`, `_NORMAL`, `_UV_0`, `_COLOR` from the
vectors of the same name, `Indices::U32(idx)`; `ATTRIBUTE_JOINT_INDEX` needs `VertexAttributeValues::Uint16x4(joints)`.

## Bodies (lane BODY)
- `body::{LEAN, STOCKY, BIG, ALL}`: ring tables, `props` (in the field order of `co_body::Proportions`), `eye`, `mass_kg`.
- `figure::figure(&shape, Lod::{Near, Mid, Far}, 45.0) -> Figure { mesh, rings }`: one closed skin; `rings` says which vertices belong to which
  table row of which limb: give each row its bones and fill `mesh.skin`. All three bodies share one set of faces and vertex numbers per Lod.
- `figure::pieces(&shape, 0.0)`: nine closed rigid parts for today's rig, right side; `mirror_x` for the left.
- `shape.joints()`: joint places, equal to `co_body::BodyDims`. `shape.resized(0.93, 0.85, 1.06)` = women, `(0.97, 1.0, 1.0)` = 1954.
- `figure::{blank_head, blank_hand, whole}`: stand-ins for measuring only.
- `mask(&mesh, View::Front).overlap(&other)`: outline test. Re-run it with real heads, hats and hands.
- `mesh.winding(point)`: about 1 inside, 0 outside; for the hit-box test of SCULPT-6.
