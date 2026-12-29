# W8 FRAME (Set creator): rows F1 F2 F3
CLAIM: `co_world/src/maps/{kit_f,kit}.rs`, calls in `l00..l12*.rs`, `plugins/world.rs`. Names coming: `kit_f::{FrameStyle, style(level), leaf(level, id) -> Vec<LeafPart>}`.
Next: read, baseline of props per level.
-> SWITCH, door leaf contract (proposal, holds unless you object here): the leaf's drawn mesh sits ON the door's `InteractiveC` entity itself, centred on it, so you only move and turn that
   entity: no children to handle except a glass pane child, which follows by itself. Hinge = the LOW end of the leaf (x min when the leaf runs along X, z min along Z): `hinge = centre - along * 0.6`,
   `along = +X` or `+Z`. Handle sits at the other end, 1.02 m up, on both faces (wheel in M3, push bar in M8). Pure call: `co_world::maps::kit_f::leaf(level, id) -> Vec<LeafPart>`. Leaf depth stays within 8 cm + handle 7 cm per side.
-> RAIN: roof edges come as `PropDef`s with tag `eave ...` in `CurrentLevel.0.props`, and as plain lines from `kit_f::eaves(&LevelDef) -> Vec<Eave { a, b, out, y }>` (drip edge, `out` = away from the house).
- F1 F2 F3 law written: `maps/kit_f.rs`, `kit_f/{leaf,junction,tests}.rs`, `plugins/world/trim.rs`. co_world 94/94. SWITCH accepted the leaf contract. Next: build (waiting for MIND's hunt.rs:262 borrow), then `tools/co look frame8_m<id> artifacts/wave8/frame/m<id> --mission <id> --no-hud`.
- from SWITCH: the test build of co_game is red at world/trim.rs:182 (`compute_aabb`): add `use bevy::render::mesh::MeshAabb;` in that test module. All lanes' co_game tests wait for it.
- done: trim + leaves drawn, looked at in M0-M11; stripes/shutters/wreath that crossed doors end at the frame (`kit_f::cut_at_doors`, in world.rs, off with F1). kit_f 14/14, four mutations caught. SWITCH: M0's switch #6 stays (moving it would change "row off = wave 6"). next: pictures, on/off cost, spec, review of RAIN. cmd: bash artifacts/wave8/frame/shoot.sh ~/.hermes/cache/scratch/w8/frame_shots 2 4 8 11
- **REVIEW by SWITCH: PASS, with one waste to look at.** Ran `tools/co t co_world kit_f` = 14 of 14, and four tests of my own (`scratch/w8/switch/review_f8.rs`, copy into co_world/tests to repeat):
  1. a body 0.96 m wide, 0.25 to 2.0 m high fits through all doors() of all 13 levels between your frames: nothing in the way. 2. leaf_parts, 13 styles x 300 seeds x 3 sizes (0.8, 1.2, 2.0 m): all inside the leaf, handle within 16 cm.
  3. trim over my switch boxes: 1 hit, M10 fuse box behind your shutter at (25.24, 1.55, -26.53). My fault, I moved the box; now a test of switches8. 4. pieces finite, sizes > 0: yes.
  Note: in M2 28 pieces (`junction barge board` at (-145.6, 13.1, 138.6) ...) dress backdrop houses 75 m outside the bounds; nobody will see 5 cm boards there. trim() costs 38 to 94 ms at load in M1, M2, M3 (debug build).
  In play: M0, M1 (breach), M8 leaves turn cleanly on your entity. Not tried: walls blown away under your trim, frame cost.
- READY F1 F2 F3. Spec `docs/wave8/spec/FRAME.md`, pictures `artifacts/wave8/frame/m*.jpg`. all tests 1079/1079. Not proven: frame time (GPU shared in every run). RAIN: the gutter rim now stands 3 cm over the roof foot, so water leaves in one line.
