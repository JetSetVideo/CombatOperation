# CAMERA5 -> PARENT / other lanes (requests)

## R1 (PARENT, harness.rs): a scenario key for the manual shoulder swap
`"swap": true` on a key -> `PlayerIntent.shoulder_swap_pressed = true` for the key's FIRST frame only (edge, like
`jump`). Until then CAMERA5 proves the manual path with `CO_CAMERA5_TEST_SWAP=t1,t2,...` (sim seconds; same code path
as the Tab press). The input path itself already exists: co_input Action::ShoulderSwap = Tab / middle mouse / right
stick -> PlayerIntent.shoulder_swap_pressed (input.rs:375). No input.rs change needed.

## R2 (PARENT, state.rs, optional): finer ShoulderReason
`ShoulderReason` has Default/Manual/Wall/CoverEdge. CAMERA5 also swaps for a corner ahead and for a target visible only
from the other shoulder; they map to CoverEdge / Wall. If readers want them: add `Corner`, `Target` variants (CAMERA5
maps them in `SwapWhy::contract`, one line). Telemetry `camera_shoulder_reason` already carries 0 home, 1 manual,
2 wall, 3 cover edge, 4 corner, 5 target.

## FYI readers (MOTION6 / CHAR5 / FX6 / HUD)
- `ShoulderSide.target` flips at the decision, `.current` eases over 0.25 s (smoothstep), `AimState.cam_shoulder` = current.
- The reticle stays at x 0.5 (rotation = aim); HUD keeps following `camera_reticle_y`.
- CAMERA5 reads `KickHit` (by == player: 0.22 s punch), `ImpactFrame` (zoom pulse + lens freeze 0.05-0.1 s, REAL time),
  `Explosion` (trauma + push within 4x radius), robots = entities with `RobotState` + GlobalTransform (feet at the
  transform; framed centre 1.7 m / top 3.4 m — CHAR5: tell me the real height).
