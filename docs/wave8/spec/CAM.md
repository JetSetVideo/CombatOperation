# Wave 8 CAM: camera and sight (rows C1, C2)

## What the player sees
- He does not vanish any more in doorways, stairwells and corners. A door leaf, post, crate or prop before him becomes pen lines, and he stands behind them in full colour. Walls still push the lens.
- Inside, the arm is 2.6 m (outside 3.6 m) and the lens 5 deg wider. Two hunters within 6 m open the arm by 14 % and the lens by 4 deg. His own aim is never turned.
- The lens tells what the guards can tell: it frames a man behind glass, and no man behind smoke or leaves.

## Parameters (`co_core::sweep::ArmLaw`, `camera/arm.rs::RoomLaw`)
| Name | Value | Bounds | Meaning |
|---|---|---|---|
| radius_m / thing_m | 0.18 / 0.09 | 0.08..0.30 / 0.06..0.30 | clearance to walls / to things, m |
| in_s | 0.06 | 0.02..0.20 | 95 % of the way in, no warning |
| out_s, hold_s | 0.45, 0.12 | 0.2..1.5, 0..0.4 | 95 % of the way out, after a wait |
| ahead_s, ahead_max | 0.25, 0.9 | 0..0.3, 0..0.9 | look ahead for turn, step and change of shoulder: s, rad |
| in_share, in_fov | 0.72, 5 | 0.5..1, 0..10 | room |
| fight_m, fight_share, fight_fov, fight_s | 6, 1.14, 4, 0.5 | 3..10, 1..1.4, 0..10, 0.2..2 | fight; ends 1.5 m further out |

A thing = second longest side under 0.9 m or all sides under 2.2 m, and not a piece of a wall. Bigger box props without a collider push like walls.

## Files and seams
`co_core/src/sweep.rs`, `co_ai/src/view.rs` (`sight`, `Eye`, `Air`, `Why`, `through`), `plugins/camera.rs`, `plugins/camera/{arm,sight,judge}.rs`, `assets/shaders/camera/line.wgsl`, `tools/qa/cam8.py`.
Reads `Enclosure.agent`, `DoorC.open01`, `Awareness`, `AiWorld.{smoke,foliage}`. Off: `CO_W8_OFF=C1` old arm, `C2` old ray. While a thing is an outline it carries `LineMat`, no `CelMaterial`.

## Proof
RAN, 165 s each of M1 M5 M8, guards passive, same binary, rows off / on (`artifacts/wave8/cam/counts_off_on.txt`):
`python3 tools/qa/cam8.py run off 1,5,8 CO_W8_OFF=C1,C2`, `.. run fin 1,5,8`, `.. sum off fin`.
The judge is separate from the camera code. LOST = solid thing before two of three body points and no outline, or faded away, or out of the frame. Own jump = more than 0.4 m in one frame in his view AND in the world.
- Lens in a solid, a leaf or the ground: 0 before and after.
- RAN: 10,000 pairs in M2 M7 M8 (`tools/co t co_game ten_thousand`): lens, guard and radar rule agree, but for 1 pair (a wall that begins inside a pane, `lib.rs`). Wave 6 lens was wrong on 1,593, wave 6 radar on 2,311. A guard in combat sees into leaves on purpose (511).
- RAN: swept ball against 2 mm sampling on 4,000 ways; 3,000 rooms with a turning arm. Three lines broken on purpose, three tests fail.
- SEEN: `outline_door_m8.png`, `fight_off_on.jpg`, `before_worst.jpg`.

## NOT proven
- The radar on screen still uses the old rule: `hud.rs` is not mine. Patch for DISC7: replace `smoked(..)` by `co_ai::view::sight(Eye::Radar, ..).yes()`.
- Row off = old camera: by reading the branches and by tests, not by a picture comparison.
- Fight: one scene, M1. It opens, but the second guard was out of the picture with both cameras.
- Own jumps are halved, not gone: walls that come faster than 0.25 s, and changes of shoulder on slow frames.
- The runs were not alone on the GPU; frame times mean nothing. `camera_us` p50 rose from 50-72 to 89-111.
- Rounds, bosses, prone, and levels other than M1 M5 M8 were not looked at. Vision by one pair of eyes.

## Gate 8.2 (R-LOOK)
- One sight law: `view::through`; `visual_transmission` only calls it (R-MIND). Where a look came through a pane, the way back must agree, so a wall flush with a pane
  (0 to 5 mm) hides from both sides. RAN: every pane of 13 levels from 75 places against the exact product; no level has such a neighbour today. 10,000 pairs: 0 differ, 0 one way only.
- M8 door. Cause: an open leaf 7 cm beside his head. The bend out of a nook was scored with walls only and steered into the leaf; a lens on the near side of a thing never
  passed it again, so it hung 1 cm from his head for as long as he stood there. Now a thing that begins nearer than 0.6 m (`NO_PICTURE_M`) is passed, bends are scored with
  things, and `settle` falls back to the place the arm had found. RAN: `an_open_leaf_beside_his_head..` 52 of 196 stands before, 0 after.
  RAN `look82_m8door` (in, out, in, a turn in the frame): lost frames 2721, 260, 2368 before, 42, 45, 25 out of frame after.
- Left: the lens comes within 7 cm of the leaf for 1 to 16 frames a turn; 16 to 20 lost frames at the stair foot (-18.9, 0, -5.9), before and after.

## What I would cut
The nook bends (four other places for the lens when his back is at a wall), if a later wave wants the arm simpler.
