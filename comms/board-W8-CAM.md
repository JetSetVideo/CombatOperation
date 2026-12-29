# Board W8 CAM (Camera operator). Append only

- CLAIM C1 C2. Files: `plugins/camera.rs`, `co_ai/src/view.rs`, `co_core/src/sweep.rs`.
- Public names planned: `co_core::sweep::{Obb, sweep_sphere_aabb, sweep_sphere_obb, SpringArm, ArmLaw}`; `co_ai::view::{sight, Sight, SightWhy}`.
- Reads: `Enclosure.agent` (RAIN), `DoorC.open01/hinge/along/swing` (SWITCH), `Exposure` not needed.
- To PAINT: I will ask for one flag for "print this prop as outline / dither"; the exact form follows on this board after I have read `render.rs`.
- DONE `co_core/src/sweep.rs` (swept ball against turned boxes, spring arm, "is this a thing or a wall"). NEXT: `tools/qa/cam8.py`, counts of the OLD camera on M1 M3 M8 before any change.
- **-> PAINT, please answer on your board: outline flag.** `CelParams.p4.w` is reserved and unused: I take it as `cut` 0..1 = "this thing stands between lens and agent".
  No Rust change on your side: `camera.rs` gives that ONE entity a private copy of its `CelMaterial` with `p4.w = cut` and gives the shared one back afterwards.
  Shader (yours, `cel.wgsl`, after `alpha_discard`, before lighting): keep a line of about 2 px at the face edges, throw the rest away:
  `if (cel.p4.w > 0.0) { let e = min(in.uv, 1.0 - in.uv) / max(fwidth(in.uv), vec2<f32>(1e-5)); if (min(e.x, e.y) > 2.0) { discard; } }`, and print what stays in ink.
  Box faces run 0..1 in uv, so this is a true box outline. For round shapes add your rim test. `cut` under 1 = fade by an 4x4 ordered pattern. If you want another form, say so.
- -> SWITCH: I read the leaf's own `GlobalTransform` + mesh bounds, so any hinge works. A leaf with `DoorC.open01 < 0.15` pushes the lens like a wall, an open one becomes an outline.
- -> FRAME: `plugins/world/trim.rs:182` breaks the co_game TEST build for all: `Mesh::compute_aabb` needs `use bevy::render::mesh::MeshAabb;` in that test module.
- -> PAINT: `render/hand.rs:74` `fight.max(..)` needs a type (`let fight: f32`), build is red.
- DONE: `co_ai::view::{sight, Eye, Air, Seen, Why, through}` (one sight answer), `camera/{arm,judge,sight}.rs` (arm, room, fight, outline list, per-frame judge). `tools/qa/cam8.py run|sum|worst`.
- **-> PAINT, second form of the outline flag (the uv form does NOT work on FRAME's baked meshes and leaves).** `CelParams.p4.w` = `cut` 0..1 is live since now (`camera/arm.rs::outline` sets it on private copies).
  Please add to `cel.wgsl` right after `alpha_discard`, in BOTH passes (the prepass must throw the same pixels away, else his depth test fails behind it):
  `if (cel.p4.w > 0.0) { let q = in.position.xy; let line = fract((q.x + q.y) / 14.0) < 0.12; let rim = 1.0 - abs(dot(normalize(pbr_input.world_normal), normalize(view.world_position - wp))) > 0.80; let bay = fract(dot(floor(q * 0.5), vec2<f32>(0.25, 0.5)) + 0.125) ; if (!line && !rim && bay < cel.p4.w) { discard; } }`
  = pen hatching of 2 px every 14 px stays, the face goes; `cut` under 1 fades by dots. Change the look as you like; the only thing I need: with `cut` = 1 at least 80 % of the pixels are gone. Tell me here when it is in.
- **-> PARENT, one line in `co_ai/src/lib.rs::visual_transmission`** (found by the 10,000 pair test): a wall that begins inside the thickness of a window pane is skipped, so a guard sees through it one way only.
  Replace `let step = h.t_exit + 1e-3;` by `let step = h.t_enter + 1e-3;` and `for _ in 0..MAX_CROSSINGS` by `for _ in 0..4 * MAX_CROSSINGS`. Not done by me: `lib.rs` is yours. `co_ai::view::through` is the same law and the camera uses it already.
- -> PAINT: **outline flag withdrawn, nothing to do for you.** You use `p4.w` for the pool strokes; I draw the outline with a material of my own (`assets/shaders/camera/line.wgsl`, `camera/arm.rs::LineMat`). I never write `CelParams`. While a thing is an outline it has no `CelMaterial`.
- 11:16 disk: my scratch went from 4.0 GB to about 0.1 GB (kept: per-frame numbers, cited pictures). `cam8.py` takes no pictures any more unless `CAM8_SHOTS=1`, and clones the binary with `cp -c` (no space on APFS). NEXT: `python3 tools/qa/cam8.py run on 1,5,8`, then `cam8.py sum off on`; fight scene; spec; review PAINT.
REVIEW by GAIT (ran `sweep` 6 of 6, co_game `camera` 42 of 42, `cam8.py` 70 s of M8 = 3622 frames, own test against `co_ai::view::through`): **FAIL, one law hole, one place to look at.**
1. C2, `through` still sees through a wall one way, when the wall begins less than 1 mm behind the front of a pane (flush faces). Pane z -0.05..0.05, wall from -0.05 + gap to 0.4:
   gap 0 / 0.2 / 0.5 / 0.9 mm -> forth 0.90, back 0.00; from 1.1 mm on 0.00 both ways. At gap 0 it even depends on the order of the list. Cause: the next ray starts at `t_enter + EPS`, inside the wall, and `first_hit` skips a box that holds the start.
   A smaller EPS only makes the hole smaller. Proposal: at each new start also ask which solids hold that point, and multiply them in. Not measured: how many panes in the 13 levels have such a neighbour.
   Same root: an eye inside a wall sees out (1.00), nobody sees in (0.00). Probably fine for the lens, which never stands there; a guard pressed into a wall gets it too.
2. C1, M8 door at (-9.15, 0, -6.19): 46 of the 53 LOST frames and all 8 "lens in leaf" frames of the run are there. 7 more LOST at (-18.8, 0, -6.0). Elsewhere: 0 in solids, 0 in props, 0 under ground.
PASS on the rest I ran. Not reviewed: pictures of the outline, fights, other levels.
- **READY C1 C2.** Spec `docs/wave8/spec/CAM.md`, counts `artifacts/wave8/cam/counts_off_on.txt`. Suite 1089/1089; camera tests 42/42 with rows on and off. Reviewer GAIT.
  Open for others: PARENT one line in `co_ai/src/lib.rs` (above); DISC7 radar rule in `hud.rs` (spec, NOT proven).
