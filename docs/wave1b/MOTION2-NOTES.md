# MOTION2 — wave 1b notes (Stunt specialist + Programmer #1)

Takes over MOTION (docs/wave1/MOTION-NOTES.md). Files: `crates/co_motion/**`, `plugins/animation.rs`, `plugins/player.rs`,
scenarios `motion_gaits`, `motion_ragdoll`, `motion2_footsteps`, `motion2_grip`, `motion2_lean`, `motion2_speedcheck`.

## What was built (file anchors)
- **Footsteps** — `co_motion/src/footstep.rs` (`Footfall`, `FootfallKind {Step, Shuffle, Landing, Crawl}`, `step_loudness`,
  `landing_loudness`, `material_factor`, `material_name`); `locomotion.rs` records every touchdown in `MotionState::footfalls`
  (gait step, idle shuffle, landing once, prone crawl every half crawl cycle). `animation.rs::animate` turns them into
  `GameEvent::Noise { pos: ball of foot, loudness, kind: Footstep | Landing (impact > 1.2 m/s), source: Actor.id }` for the player
  AND bots; material = top of the solid under the foot (`SurfaceCache::material_at`), else a Water interactive volume, else
  `LevelDef.ground`. player.rs no longer emits its own Landing (single source).
- **Two-hand weapon IK** — `locomotion.rs::grip_targets / holster_targets`, input `MotionExtra.grip: Option<GripInput>` from GEAR's
  `WeaponGrip`. Long gun (`GripInput::long_gun()`: fore - grip > 5 cm and length > 0.40): butt in the shoulder pocket, rising to a
  cheek weld at ADS, right palm on the grip, support palm = right palm + d (fore - grip) on the bore line, bladed chest (-0.55 rad),
  support-shoulder protraction, head tilt onto the stock at ADS; if the fore-end is out of reach the weapon slides back <= 8 cm then
  the support hand slides back along the fore-end. Handgun: two-hand cup grip in front of the sternum (extends with ADS). `held ==
  false`: firing hand to the sling (long gun) or right-hip holster (pistol), unarmed (length 0) = arms hang and swing; blend
  `MotionState.hold` (10/s). No WeaponGrip -> wave-1 low-ready pose. Shoulders take extra 0.25 x aim pitch. Contract with GEAR
  (GEAR-4): palm = Wrist + 0.42 (FingerTip - Wrist), bore = FingerTipR - WristR (= aim at ADS, -0.15 rad low-ready at the hip,
  -0.75 rad sprint carry); player aim converges on `AimState.target_point` with GEAR's rule.
- **Loadout multipliers** — `gait.rs::LoadMults` + `MotionParams::with_mults`: `LoadoutView.{speed,accel,jump,stride}_mult` (0 = unset)
  REPLACE co_motion's private factors (speed 1-0.35 load, accel 1-0.4 load, jump 1-0.3 load, stride 1-0.22 load); `load` (pelvis spring
  tension, landing absorb, footstep loudness) still from mass + bulk. Same call in player.rs (controller) and co_motion (animation).
- **Limp** — `MotionExtra.limp` (LoadoutView.limp, 0 = 1): severity = (1 - limp)/0.45; injured leg = last leg hit (right by default,
  `MotionState::limp_side`). Gait clock warp: w1 = 1 + 0.9 sev while the injured foot is in stance, w2 = (1 - duty)/(1 - duty/w1)
  elsewhere (mean cadence kept); swing targets use the warped stance/swing times; pelvis sags 0.045 sev leg and the trunk lurches
  0.16 sev rad over the injured leg while it bears weight. Controller speed x limp (wave 1, unchanged).
- **Open items from wave 1** — strafe: side-step gait (swing foot keeps >= 0.10 m on its side of the other ball; lateral cycle <=
  0.7 leg / lateral fraction). Lean: verified from the front (`motion2_lean`). Prone: `fit_prone_to_ground` tilts the body to the
  ground line (|tilt| <= 0.5 rad), lifts it onto it and clamps every joint >= 60 % of its flat height above the ground under it.
  Hit push: `HitReactions.push` spring (w 8, zeta 0.55, <= 0.16 m) shoves pelvis + upper body along the shot with feet locked (all
  actors); player also gets a root impulse min(sqrt(E) 0.02, 1.2) m/s in player.rs. Ragdoll: `motion_ragdoll` kills the STATIC tower
  sniper with `aim_at:"point:4,7.45,-46"` from the spawn (shooter's-eye cam while firing so the camera ray = aim).
- **Fixes** — BUG-011 (player covered 15-35 % of its speed under load): dt was clamped to 0.05 s; now <= 0.25 s with 0.05 s substeps
  (controller translation + collision, co_motion with interpolated root). BUG-007 wading (player.rs): speed x (1 - 0.55 min(depth/0.9,1)),
  no sprint above 0.45 m, noise x1.8. Pause: no drift while `Time<Virtual>` is paused. Casting: `Archetype::derive_cast` everywhere
  (`sync_cast` on Changed<NeedsRig>).

## Formulas (game-tuned)
- Step loudness = base(speed: 0 -> 0.02, top_sneak 0.04, top_walk 0.15, top_run 0.30, top_sprint 0.42) x stance (crouch 0.8, prone 0.6)
  x sneak 0.8 x (1 + 0.5 load) x material (metal 1.6, glass 1.35, wood 1.25, ice 1.1, concrete/brick 1.0, bone 0.9, dirt 0.75,
  sand 0.55, fabric/rubber 0.5, water 1.8) x kind (shuffle 0.5, crawl 0.6), <= 0.9. Landing = min(1, v/8 (1 + 0.6 load) material).

## How to see it
- `./target/debug/combat_operation --scenario motion2_footsteps --shots ...` (Proving Ground: dirt sneak/run, jump onto the water trough,
  concrete stairs, jump onto the sandbags, steel ladder steps, wood tower deck; run with `CO_AI_PASSIVE=1` so the bots don't kill the
  walker). Metrics `footsteps_player.<material>`, `motion2.last_step_loudness/material`.
- `motion2_grip` (mission 7: ar556 hip/ADS, .45 pistol, am50; front + 3/4 cams), `motion2_lean` (lean R/L front cam, ADS strafe),
  `motion_ragdoll`, `motion2_speedcheck`. Hooks: `CO_MOTION2_GRIP=rifle|pistol|sniper|holster|unarmed` (synthetic grip for actors
  without WeaponGrip), `CO_MOTION2_LIMP=0.55` (player limp without a wound). Summaries: `python3 artifacts/motion2/summ.py <metrics.jsonl>`.

## Measured
- `CARGO_TARGET_DIR=target-motion2 cargo test -p co_motion` -> 29 passed (2 unit + 11 locomotion + 12 motion2 + 4 ragdoll).
  Cadence: sneak 1.73 steps/m (model 1.74), walk 1.25 (1.28), run 0.75 (0.76), sprint 0.57 (0.56). Loudness walk concrete 0.150,
  metal 0.240, water 0.270, sand 0.083, sneak dirt 0.024. Limp 0.6: injured/healthy stance 0.350/0.798 s (0.44; healthy 1.00),
  cadence within 7 %; limp 0.55 left: head sways 6 cm left, pelvis min 0.705 vs 0.813 m. Strafe: min ball separation 0.100 m
  (feet never cross), drift 0.0000 m. Prone on a 0.3 m step / 10 deg slope: no joint below ground, head 0.29/0.37 m vs ankles 0.07/-0.10.
  Chest hit 2500 J: pelvis pushed 7.1 cm, feet drift 0.0000, residual 0. Grip: support palm 0.280/0.320 m along the bore (wanted),
  0.000 off-line, ADS bore = aim; with GEAR's specs butt plate 7-8 cm from ShoulderR, bore 4-5 cm under the eye, ar556/cb556/br762
  support palm <= 3.5 cm from the foregrip, sn338/am50 out of reach (8/17 cm).
- Game: motion2_footsteps (CO_AI_PASSIVE=1, load 61) player steps dirt 84, concrete 8, water 3 (0.66 loud), sand 8 (0.20), metal 3
  (0.585), wood 2; bots also emit (footsteps_emitted 350 in run 1); AI2 heard 31 (`ai_footsteps_heard`). motion2_grip (01:22):
  ar556 ADS `gear_foregrip_gap_cm` 3.5 / bore 0.21 deg / butt-shoulder 11.3 cm; pistol ADS 4.8 / 0.19 deg; hip low-ready bore 8.9 deg
  (by design). motion_ragdoll: sniper killed at ~4.9 s every run, ragdoll on the deck pelvis y 6.31 / head 6.30, bone error 0.20 %,
  rests at 2.7 s. BUG-011: moved 3.77 m/s = reported 3.77 at 5 fps.
- Perf: `motion2_anim_us` p50 28.7 us / p95 70 (footsteps run, 6 actors); 64 / 125 us in tour at 5 fps (substeps). tour p50 172 ms
  at load 9-11 (machine saturated by sibling runs; not comparable with the 18.6 ms baseline).

## Known gaps
- am50/sn338: support hand short of the fore-end (arm reach); vision on 3/4 views reads the long stock "behind the neck".
- Vision on front close-ups reads "rifle at chest height / not at the cheek" while numbers say bore 4-5 cm under the eye (foreshortening).
- Bots' root is AI2's: bots get the pose-level push only (AI2 offered the same impulse formula).
- Waterline on the legs = render (PARENT). Proving Ground has no flat sand/metal/water floor: the scenario uses sandbags, trough,
  ladder steps (requests R1).
- Open-loop `motion_gaits` cams are keyed to positions measured at ~60 fps; at 5 fps the player is elsewhere (use goto scenarios).

## Requests to PARENT (comms/requests-MOTION2.md)
- R1 Proving Ground footstep strip (flat 3 x 3 m pads of Sand, Concrete, SheetMetal + a shallow Water interactive) near the spawn.
- R2 optional `Kinematics.jump_charge` (carried over from MOTION R2) so bots can jump.
