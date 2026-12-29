# JOINTS: joints that depend on their neighbours

Rows C9 C10 C11 A9, C3 with VITALS. Law `lab/co_law/src/joints.rs`, picture `artifacts/wave7/joints/joints.svg`.
[READ] = read in the game code on 28 Dec 2026. [RAN] = a number from a program I ran. [GUESS] = my judgement.
Nothing here has run inside the game.

## 1. Why the head looks wrong while shooting (C10)

**Where:** `crates/co_motion/src/locomotion.rs`, `step`, block "Head looks along the aim", then `crates/co_game/src/plugins/rig.rs`
(call of `head_look`), `crates/co_body/src/face.rs` (`head_rot`, `head_look`).

[RAN] numbers come from my port of these formulas in `examples/joints_sheet.rs` (`shipped`), long gun, 1.8 m man, full aim. It is a port,
not the game itself.

1. **The head slides off its neck.** [READ] The skull is rolled by `cheek` 0.26 + `WELD_CANT` 0.25 rad = 29 deg, then moved 5 cm forward
   (`protract`) and 6 cm sideways (`WELD_SHIFT`) without turning the neck. [RAN] The neck bone is 13.8 cm long, its true length is 8.1.
   It stands 62 deg from the vertical (new law: 24).
2. **The tilt is then thrown away.** [READ] `Pose` holds positions only. The rig rebuilds the head from the chest's right side (`head_rot`)
   and turns it to the aim (`head_look`), so the roll that `step` asked for is not the roll that is drawn. [RAN] With a level aim the two
   errors nearly cancel (0.7 deg): the head is upright on a neck bent hard to the side. That is the odd picture.
3. **The eyes tilt with the aim height.** [READ] The pitch is applied in the world frame, the yaw later about the vertical, while the
   chest stands 31.5 deg sideways. [RAN] Eye line: -8 deg aiming 30 deg down, +12 deg aiming 30 deg up. Not aiming: -11 and +11.
4. **Only one shoulder answers.** [READ] `shrug` lifts the right shoulder 5 cm. The left never drops. Left-shoulder shooting does not
   exist: `ShoulderR` is fixed in `step` and `grip_targets`; the camera's shoulder swap moves only the camera.
5. **Side effect.** [RAN] The drawn head is turned 44-55 deg from the frame of its own hit box, because `soldier_boxes::head` uses
   `head_rot` without `head_look`. The box is nearly round, so I expect a small error [GUESS]; VITALS may want to know.

## 2. What the player sees

- **C10** Cheek on the stock: weapon shoulder up, other shoulder down, neck bent toward the gun, eyes level at every aim height.
- **C9** No limb goes where its neighbour forbids. A straight-leg kick stops at 96 deg and the knee gives 22; with a bent knee the thigh
  reaches 130. An arm overhead lifts its shoulder.
- **C9 feet** Heel, sole, ball, and the toe tips leave last. Walking backward it runs the other way: ball first, heel last. On a slope the toes press down.
- **C11** A dying man keeps his shape for a moment, then hangs. A head shot lets go at once. A stunned man goes soft and firms up again.
- **C3** A wounded leg bends less, a numb arm cannot rise. Whoever fills `Wound` cuts the legs of everybody, and the arms of the agent,
  at `vitals::POSE_MAX` (0.35). Above it a hurt man could not crouch or keep his hand on the grip (found by VITALS). A guard's arm may
  go to 1: he has dropped his gun. The 0.3 s ease is a must: without it the knee moves 83 deg in one frame, with it 6.9 (VITALS).
- **A9** At a quiet post guards stay alive: idle acts at 1.15 x wave 6, at most 1.5 s still between two, weight on one leg (D32).

## 3. Definitions

- **Angle list** `Angles`: 31 angles in degrees, 0 = standing. Flex + forward, side + to his right, yaw + to his left.
- **Limit** `Row`: `sum(c * angle) <= room`, room >= 0. One angle = a plain limit, several = a coupling. 100 rows in all.
- **Projection** `project(angles, rows)`: the nearest allowed pose (Hildreth's method).
- **Why it cannot pop:** the allowed set is convex, so two poses never end further apart than they started, and an allowed pose stays
  as it is. This holds while the rows stay the same. When a wound changes the rows, ease the wound value over about 0.3 s.
- **Tone** 0..1: how strongly muscles hold the pose.

Couplings (deg): neck + skull turn <= 63 | turn + 1.4 tilt <= 85 | turn + looking up <= 95 | spine twist + 0.4 bend <= 50 | spine twist +
1.33 side lean <= 60 | neck tilt + shoulder rise <= 58 on that side | tilt away + 0.6 rise <= 40 | arm - 2 shoulder rise <= 115 | shoulder up +
forward <= 48 | hip - 0.5 knee <= 85 | knee - hip <= 120 | hip out + turn <= 65 | ankle - 0.5 knee <= 12 | ball + ankle <= 75 |
claw - 0.5 ankle <= 45 | claw + 0.5 ball <= 55. Plain ranges follow `co_motion::limits` where it has one; the rest are usual human
ranges, rounded by me [GUESS].

## 4. Parameters (`joints.*`)

| Name | Value | Bounds | Meaning |
|---|---|---|---|
| k_range | 1.0 | 0.6-1.4 | all ranges together |
| head_side_deg | 10 | 4-15 | how far the skull levels itself against the neck |
| weld_neck / chest / jut | 13 / 3 / 22 deg | 0-25 / 0-10 / 0-30 | neck to the gun, chest away from it, chin forward |
| weld_up / drop / blade | 14 / 6 / 31.5 deg | 0-25 / 0-8 / 0-40 | weapon shoulder, other shoulder, chest sideways |
| strike / push / ball_max | 16 / 52 / 60 deg | 0-25 / 20-80 / 30-70 | heel strike, heel rise, bend at the ball |
| bite / grip | 12 / 22 deg | 0-20 / 0-30 | toes at push-off, toes on a 30 deg slope |
| fade_s | 0.9 s | 0.2-3 | tone after death; a head shot takes 15 % of it |
| stun_floor | 0.35 | 0.05-1 | tone while stunned |
| hold / stop | 9 / 40 per s | 1-30 / 10-120 | pull of the muscles, hardness of a limit |
| calm_pause_s / calm_weight | 1.5 s / 0.6 | 0-10 / 0-1.5 | stillness and weight shift at a post |

The speed of calm guards is ALERT's `alert::tempo`. I use it and keep no second one.

## 5. Where it goes in the game

| What | File, function | Change |
|---|---|---|
| Weld | co_motion `locomotion.rs`, `step`: `cheek`, `qh`, `protract`, `head`, `shrug`, both shoulders | place neck, skull and shoulders by turning them, as `head_chain` does; blend by `pose_ads` |
| Eye line | co_body `face.rs` `head_rot`, `head_look`; caller in `rig.rs` | take the skull rotation from the pose. Needs one `Quat` beside `PoseTwist` (written by animation.rs, read by rig.rs, hit boxes, hats) |
| Butt | `locomotion.rs`, `grip_targets`: `pocket`, `WELD_IN` | see risk 1 |
| Limits | co_motion `limits.rs` | add the couplings to `violations` first (measure only), then project in `step` before the arm IK |
| Toes | `locomotion.rs`: `contact_pitch`, `settle_strike`, `ankle_rule`, `swing_pose` | keep them. Use `foot_roll` for the toe bend and the order of lift-off only |
| Ragdoll | co_motion `ragdoll.rs`: `mins` cones, `knee_hinge`, `go_limp` | cone strength from `tone`; add a pull toward the last live pose, times tone |
| Stun | co_motion `stun.rs` `sample` | `tone(Cause::Stun { left })` on the arms and neck |
| Idle | co_game `bots/six.rs`, the clock of `im::Idle`; `idle.rs` stays | advance it by `IdleClock`, insert `pause_s` between beats |

`IdleClock` adds up rate x dt. Multiplying a running time by a changing rate would make every idle act jump.

**Wave 6 already gives:** fixed limits, turn rates, girdle and skull limits, heel strike by speed, ankle rule, toes flat in stance, knee hinge,
stun sway, idle acts with blend in and out. None of that is built again.

**Switches:** `CO_W7_WELD`, `CO_W7_LIMITS`, `CO_W7_TONE`, `CO_W7_IDLE`, each `=0` for the old behaviour.

## 6. What ran [RAN]

- `cargo test --offline --lib joints`: 5 passed. Sweeps of every parameter; 3 sizes of random poses, up to +-200 deg on every joint.
- Projection: every limit kept to 0.01 deg, twice = once exactly, distance between two poses never grew.
- Eye tilt 0.00 deg from -60 to +60 deg of aim with the default values. Looking 60 deg up, the eyeballs do the last 18 deg.
- Broken on purpose in a private copy, 9 ways, each caught by a test: backward steps on the heel, solver without its memory (`let push`), knee coupling removed, skull
  not turned back, left side not mirrored, toes dropped at lift-off, limit that throws the limb back, busy guards that pause, tone that
  rises after death. The solver and the tone breaks passed at first; I added tests for them.
- Cost, optimised build, loaded machine: 23 us for a pose past its limits, 0.13 us for a pose inside, 2.4 us to build the rows. Build the rows once per
  man and again only when a wound changes. Worst case in my sweep: 1044 passes. VITALS reached the cap of 2000 with random laws: that pose is
  still allowed, but not promised to be the nearest.
- Neck thrown at 600 deg/s against its 35 deg limit: 25 deg with full tone, 46 deg without, then back to 35.

## 7. How to prove it in the game (gate 7.3)

1. `motion4_poses` from the front and from behind, aim pitch -30, 0, +30, switch on and off. Look at full-size crops of head and shoulders.
2. Telemetry per frame: neck length / true length (pass: 0.98-1.02), eye line against the horizon (pass: under 2 deg), sideways distance
   from right eye to bore.
3. `limits::measure` on every man for 10 minutes: count of coupled limits broken by more than 1 deg (pass: 0), largest step per frame.
4. Deaths: time from death to `at_rest`, joints beyond limits, before and after.
5. Outpost film: tempo at alert 0 and at 0.7, side by side.

## 8. Risks

1. **The eye no longer meets the sights.** The shipped shift was there for a reason. [RAN] Sideways from butt pocket to right eye: 3.6 cm
   shipped, 12.5 cm with a neck of true length, 11.3 cm with every weld number at its most. The butt may slide 3 cm (`WELD_IN`). So the neck
   alone cannot do it: the butt must sit further in, on the chest beside the collarbone. That needs `WELD_IN` near 9-10 cm and a new run of the
   clearance tests in `tests/motion4.rs` and `motion5.rs`. **Do not ship the weld without this step**, or the gun will sit beside the face.
2. **Left-shoulder shooting** is a mirrored pose here. In the game it also needs the gun, grip, reload and holster on the other side.
3. `Pose` has no rolls. Going from positions to angles and back must keep bone lengths; that code is not written.
4. Yaws must not wrap at 180 before they enter `project`.
5. Toes: the foot has one toe bone, inside a boot. The claw can only be shown as pressure of the tip. Levels had stairs, not slopes; it
   needs GROUND's relief to be visible.

## 9. What I would refuse or cut, and why

- **Single toes ("finger feet").** Nobody sees them in boots at 3.6 m. One toe bone that bends is enough.
- **Projection for every man in every frame.** Player and men within about 25 m; others keep today's fixed limits.
- **A ragdoll rewritten in angles.** The point ragdoll works on terrain and crates. Give it tone; `soft_step` is there for neck and arms.
- **Left-shoulder shooting in gate 7.3.** Large work across weapons and reloads. Ask the owner first; the law is ready.

## Vote

| Row | Worth 1-5 | Risk 1-5 | Gate |
|---|---|---|---|
| C10 cheek weld, right shoulder | 5 | 4 | 7.3, first, with the butt step |
| C10 left shoulder | 2 | 5 | later, owner's choice |
| C9 coupled limits | 3 | 3 | 7.3, measure first |
| C9 toes | 2 | 2 | 7.3, after GROUND |
| C11 tone in ragdoll | 4 | 3 | 7.3 |
| C3 limp and numb arm by limits | 4 | 2 | 7.3, with VITALS |
| A9 slow calm guards | 4 | 1 | 7.2, with ALERT |
