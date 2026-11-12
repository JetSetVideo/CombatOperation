# MOTION — wave 1 notes (Stunt specialist + Programmer #1)

## What was built (file:line anchors)
- `crates/co_motion/src/skeleton.rs` — `Skeleton::new(&Proportions)`: bone lengths measured on BODY's `co_body::BodyDims` +
  `co_body::rest_pose`, so MOTION poses and the rig meshes share every bone length. Foot joints = BODY's sole-sphere centres.
- `crates/co_motion/src/gait.rs` — `Gait`, `Stance`, `GaitMode`, `MotionParams::from_skeleton(sk, mass, bulk)`, stride/cadence,
  speed-continuous gait shape (`shape(vn, sneak, crouch)`), `classify`.
- `crates/co_motion/src/locomotion.rs` — `MotionInput`, `MotionState`, `FootState`, `step()`:
  world-locked planted feet, swing arcs, start/landing phase alignment, idle corrective steps (turn in place), plant height +
  slope pitch + step-edge rule, pelvis spring (takeoff crouch, landing compression, step-up smoothing), pelvis reach limit +
  automatic heel rise, two-bone leg IK (knee pole forward), spine twist/lean/roll toward aim, head look, two-bone arm IK to the
  weapon grips (low-ready / ADS / sprint-lowered), prone crawl pose blend, additive hit springs, `foot_contact`/`balance` outputs.
- `crates/co_motion/src/hit.rs` — `HitReactions::apply(part, dir_local, energy)`: per-part joint sets (head snap, shoulder/torso
  twist, arm flinch, knee buckle -> pelvis drop, stagger -> balance).
- `crates/co_motion/src/ragdoll.rs` — `Ragdoll::from_world`, `impulse`, `step` (fixed 1/120 s substeps, 14 iterations), bracing,
  min-distance cones, knee hinge, ground + AABB collision with inelastic contact + static/dynamic friction, settle detection,
  `go_limp` death collapse, `max_bone_error`, `worst_bone`.
- `crates/co_motion/src/ik.rs` — `two_bone`.
- `crates/co_game/src/plugins/animation.rs` — `attach_motion` (MotionC + PoseC on every `Kinematics` actor, proportions via
  `co_body::Archetype::derive` = BODY's rule) and `animate` (CoSet::Animation): BodyHit -> springs, live pose -> `PoseC`,
  death -> ragdoll (world joints, `PoseC.ragdoll = true`, impulse of the last BodyHit, nearby solids as colliders),
  `Kinematics.foot_contact/balance` for player AND bots, telemetry `motion.*`.
- `crates/co_game/src/plugins/player.rs` — controller with `MotionParams` (speed/accel/jump by loadout), crouch + prone toggles
  with headroom check, jump wind-up `co_motion::JUMP_WINDUP` (0.07 s, mirrored by the animation as `jump_charge`), strafe/back
  speed multipliers, stance collision heights, stealth noise/visibility by stance + load, `ProportionsC` on the player.

## Formulas / parameters (game-tuned)
- load = 0.75*min(mass/50 kg, 1) + 0.25*bulk. Speeds x sqrt(leg/0.9) x (1-0.35 load) (sprint 1-0.42 load): sneak 1.5, walk 2.6,
  run 4.6, sprint 6.8, crouch 1.9, crawl 0.65 m/s. accel 14(1-0.4 load); jump 4.6(1-0.3 load) m/s.
- Stride (full cycle) L = leg(1+1.5 min(vn,2.3))(1-0.22 load)(0.8 sneak)(1-0.25 crouch)(1-0.4 lateral-0.15 backward), vn = v/sqrt(g leg);
  cadence = v/L. Duty 0.68 -> 0.62 walk -> 0.33 run -> 0.27 sprint (continuous in vn). Clearance 5..22 cm, heel rise 0.35..1.0 rad.
- Swing target = rest ball + v (t_swing_remaining + t_stance/2); arc = quadratic in y with apex max(start,end)+clearance.
- Pelvis spring: w = 13 sqrt(1-0.3 load) rad/s, zeta = 0.42+0.12 load; landing injects -v_land * 0.6(1+0.8 load) m/s;
  take-off: kinematic dip -0.12 leg * smoothstep(jump_charge) during the 0.07 s wind-up, handed to the spring at launch (+1.5 m/s);
  clamp [-0.38 leg, +0.4 leg]. Pelvis = min(spring + dip, reach limit of weighted feet).
- Hit springs: w 15, zeta 0.45, impulse sqrt(E)*0.025 m/s (<= 1.6), offset <= 14 cm. Ragdoll dv = E*0.0015 m/s clamped 0.6..4.
- balance = 1 - 0.32 (v/v_sprint)^1.5 - 0.45 compression - 0.55 stagger - 0.12 load - 0.12 |lean| + 0.06 crouch, x(0.75+0.25 contact);
  airborne 0.25-0.1 load; prone >= 0.92-0.3 v. foot_contact = mean over feet of planted*(1-0.35 heel_rise).

## How to see it
- `./target/debug/combat_operation --scenario motion_gaits --shots artifacts/shots/w1-motion/gaits` (side cam: idle, sneak, walk,
  run, sprint, crouch walk, jump take-off/air/landing, strafe, backward, lean). Regenerate cams: `python3 artifacts/motion/gen_gaits.py <metrics.jsonl>`.
- `./target/debug/combat_operation --scenario motion_ragdoll --shots artifacts/shots/w1-motion/ragdoll` (fire at nearest bot;
  telephoto from the shooter's eye, then elevated 3/4 cam on the body).
- In game: crouch / prone / jump / lean through the INPUT lane's bindings (`PlayerIntent.crouch_toggle/prone_toggle/jump_pressed/lean`).
- Feet crop boxes for any run: `python3 artifacts/motion/feet_region.py <scenario.json> <metrics.jsonl>`.

## Measured
- `CARGO_TARGET_DIR=target-motion cargo test -p co_motion` -> 17 passed (2 unit + 11 locomotion + 4 ragdoll). Planted drift 0.0000 m all gaits (meter read 0.45 m/0.076 m
  before the strafe/start fixes, so it does detect slip); clearance >= 0 on flat and 0.5 m step; landing 1..8 m/s -> 2.6..20.9 cm;
  5 m/s light 11.9 vs heavy 17.8 cm; stride @3 m/s 2.23 vs 1.90 m; sprint 6.63 vs 4.73 m/s; ragdoll bone error <= 0.67 %, rest 3.2 s.
- Take-off dip 10.8 cm (test) / 10.0 cm (game); landing in game 10.4 cm; landing while running keeps >= 1 foot planted.
- Game: player sole clearance min 4.0 cm (= sole_y) in every grounded gaits shot; ragdoll in game bone error 0.21-0.25 %, at rest ~1.8-2.9 s after death.
- Lean (roll 0.32 rad) is implemented but not visually verified (side cam looks along the roll axis).
- motion_ragdoll kill time/position vary with patrol timing (fires until 6 s; wide overhead cam for the rest pose).
- Perf: `motion.anim_ms` 0.02–0.10 ms/frame (6 actors). tour p50 18.75 / 22.09 ms on a machine at load avg ~22 (baseline 18.6).

## Known gaps
- Strafing lets the feet cross over (stance stays centred under each hip); no dedicated side-step gait.
- Landing while running: one stance then normal run cycle; no roll/stumble locomotion for big drops (root is the controller's).
- Prone pose assumes flat ground under the body; crawl over steps is not adapted.
- Hit stagger lowers balance but does not push the root (controller doesn't take impulses yet).
- Ragdoll: no self-collision between limbs; head may micro-jitter against a box edge (settles via the slow-sleep rule).
- Bots never jump (no shared jump_charge); harness has no `prone` key (requests-MOTION.md R1).

## Requests to PARENT
- R1 harness `prone` key; R2 optional `Kinematics.jump_charge` (comms/requests-MOTION.md).
