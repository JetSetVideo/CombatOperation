# MOTION4 — wave 3 notes (Stunt specialist) — G2

Takes over MOTION3 (docs/wave2/MOTION3-NOTES.md). Files: `crates/co_motion/src/{fit.rs (new), locomotion.rs, hit.rs, react.rs,
lib.rs}`, `crates/co_motion/tests/{motion4.rs (new), motion2.rs, motion3.rs}`, `crates/co_game/src/plugins/animation.rs`.
`player.rs` untouched (no controller change -> mission runs 1/4/5/7/8 unaffected by this lane).
Scenarios `motion4_{poses,hits,hits_tower,bothit}.json`. Evidence `artifacts/shots/w3-motion4/`, `artifacts/motion4/`.

## Diagnosis of the V2 frames (measured on the pre-wave binary)
| V2 frame (juror) | cause (numbers) |
|---|---|
| M6_J6 revolver one-handed, M10_J7 pistol one-handed, M7_J6/J7 rifle not shouldered (J14 J18 J20) | frames 0.8-1.5 s after a shot: MOTION3's `SHOULDER_HOLD` 0.8 s had already dropped the gun to low ready (reel M6 J6 `pose_ads` 0.36-0.44 between shots) |
| M0_J4 / M8_J5 "hands empty, SMG slung" (J14 J18) | the compact SMG WAS held (`motion2.grip` 1) but centred in front of the chest = hidden by the torso from the shoulder cam (vision crop: "no gun near the hands"); the slung long gun is G1 (CHAR3) |
| M7_J6 "stock through cheek/helmet", M7_J7 "stock in the vest" | capsule test on GEAR's real models vs BODY's hit capsules: ADS 3.3-6.3 cm INTO the head capsule (butt hung 17 cm behind the eye = inside the skull), low ready 2-6 cm into ShoulderR/Chest |
| revolver/pistol cup grip 4.8 cm, long-gun support palm 3-3.5 cm under GEAR's fore-grip point | cup offset; support palm on the grip's drop line (6.5 cm) instead of the fore-grip height (3.5 cm) |
| bots "never flinch in the main view" (J18) | flinch envelope peaked at 71 ms and was gone by 0.4 s, torso 0.30 rad x flinch, no step for light rounds |

## What changed (file anchors)
- `react.rs` `SHOULDER_HOLD` 0.8 -> 2.5 s (weapon stays shouldered / isosceles between aimed shots, incl. crouched).
- `locomotion.rs`: low ready 32 deg muzzle-down (`low` -0.56) + `LOW_READY_OUTBOARD` 0.30 rad yaw (short long-guns, handguns
  half, long rifles 0 for support reach) so the gun clears the torso silhouette from the shoulder cam; support elbow flares
  out (pole); `FORE_LIFT` 3 cm (support palm = GEAR's fore-grip height); 9 cm support-shoulder protraction (set before the
  capsules); ADS butt stays in the shoulder POCKET (in front of the shoulder) and only rises/moves in toward the face (was
  "17 cm behind the eye"); head comes 5 cm forward over the stock (60 % less when crouched) and crouched ADS keeps the trunk
  more upright; recoil kick applied BEFORE the clearance; handguns: thumbs-forward two-hand grip (support palm 2.6 cm left of
  the grip, J20), low ready a hand higher (+10 cm crouched) so it clears the thighs; sprint blend decays 9/s.
- `fit.rs` (new): `body_caps` (BODY's hit capsules: head, neck, torso, shoulders, thighs, knees), `clear_points` = relaxation
  solver that translates the weapon out of the capsules on GEAR's REAL model points (1.5 cm contact allowance = cloth/cheek
  compression, warm-started from last frame, ~22-33 us player), `clear_gun` = 3-capsule stock model for bots;
  `gun_fit[_pts]` = closure measurement (penetration + part, clip, fore-grip gap, handguard gap, butt contact).
  `MotionState::set_gun(Option<&GunSpec>)` hands GEAR's model to co_motion (animation.rs builds it from co_combat's catalogue
  with GEAR's family/can rule).
- Hit reactions: `hit.rs` `FLINCH_OMEGA` 14 -> 9 (peak 111 ms, ~60 % left at 0.3 s), min amplitude 0.42; bots
  (`NPC_FLINCH_GAIN` 2.2): slow-release envelope (`react_hold`), torso throw/roll x2.2, knees buckle 11 cm x flinch, muzzle
  knocked down, support hand released, a half step along the shot on every body hit, shoulder spin (+-9 rad/s kick).
- `animation.rs`: GEAR model cache (`GunModels`), telemetry below, QA hook `CO_MOTION4_TEST_BOTHIT=<period s>` (real 350 J
  chest `BodyHit` on the nearest living bot every period from 3 s; damage 0).

## Telemetry (player unless noted; every 2nd frame for the fit numbers)
`motion4.stock_clip_cm` (beyond the 1.5 cm allowance; PASS = 0), `motion4.stock_pen_cm`, `motion4.clip_part` (BodyPart
index), `motion4.stock_clip_max_cm` (run max), `motion4.hg_gap_cm` (support palm to the model's handguard line; handguns: to the
grip), `motion4.fore_gap_cm` (to GEAR's fore-grip POINT), `motion4.butt_contact_cm` (butt plate to Chest/ShoulderR surface),
`motion4.gun_push_cm`, `motion4.long_gun`; bots: `motion4.bots_reacting` (react >= 0.25), `motion4.bot_flinch_max`; hook:
`motion4.test_bot_x/z`, `motion4.test_bothit_n`. MOTION3's `motion3.*` unchanged.

## Tests — `CARGO_TARGET_DIR=target-motion4 cargo test -p co_motion` -> 48 passed (5 unit + 11 + 12 + 11 + 5 motion4 + 4)
`tests/motion4.rs` on GEAR's REAL models (10 weapons: smg9c r357 p9 p22s ar556 ar762 cb556 smg9s sg12p sn762) x 10 poses (idle,
walk, run, sneak-crouch, crouch, ADS, fire, crouch-ADS, crouch-fire, walk-ADS) x 5 conditions (level, aim -14 deg, aim 0.6 /
-0.5 rad off the body yaw, recoil peak 33 ms) = 500 cases: clip <= 0.3 cm (0 failures; V2 code: 146 failures, 2-6 cm),
support hand <= 4 cm from the handguard, butt <= 5 cm from the shoulder when shouldered; weapon raised 1.5 s after the last
shot (20/20); low ready 20-50 deg muzzle-down with both hands at idle/walk/run/sneak/crouch; bot 9 mm chest hit: neck thrown
0.175 m within 0.2 s, 0.103 m at 0.35 s, half step 0.130 m (player twin: 0.083 / 0.024 / 0). Full matrix:
`artifacts/motion4/test_motion4_matrix.txt`. Updated MOTION2/3 asserts for FORE_LIFT, 2.5 s hold, pocket weld (documented inline).

## Game evidence (qa_w3_reel = jury_reel J1-J9 + crouched ADS; 960x540 window = 1920x1080 PNGs; swarm load, NOT perf evidence)
| G2 item | Before (V2) | After | Numbers (same frame) |
|---|---|---|---|
| SMG in the hands while walking | `docs/jury/V2/inputs/full/M0_J4.png` [800,250,1450,1300]: "no SMG near the hands" | `w3-motion4/m0_J3_walk_smg.png` (reel M0 J3) whole: "SMG visible in the right hand, waist level, forward"; crop [500,200,950,900]: "muzzle pointing down, no clipping" | bore -32 deg, hg gap 0.0 cm, clip 0, pose_ads 0 |
| crouched sneak, compact SMG | `full/M8_J5.png` (J14/J18 slung / one-handed) | `w3-motion4/m8_J5_sneak_smg.png`: "held in the hand, muzzle down, not slung"; left hand NOT seen on the night silhouette (vision, crop [520,250,860,780]) | bore -39 deg, hg gap 0.0, clip 0.04 cm (allowance) |
| both hands + low ready (side view) | `features/grip_front_1.png` "muzzle UP = port arms" (J18) | `w3-motion4/poses_smg_lowready_side.png`: "right hand on the grip, left on the handguard, no clipping" (vision reads the 33 deg muzzle as "horizontal") | bore -33 deg, hg 0.0, butt contact 1.8 cm |
| rifle shouldered when firing, crouched, support hand on the handguard, no stock clip | `full/M7_J6.png` / `M7_J7.png` | `w3-motion4/m7_J7_crouch_fire.png` (reel M7 J7) whole: "stock at the right shoulder, left hand on the handguard"; crop [500,280,900,700]: "no intersection, stock in the shoulder pocket beside the head, gloved left hand on the handguard" | pose_ads 1.0, hg 0.5, butt contact 1.4 cm, clip 0; whole run max clip 0.05 cm (pre-fix build of this wave: 2.4 cm on recoil frames) |
| revolver two-handed between shots | `full/M6_J6.png` (one-handed, J18) | `w3-motion4/m6_J6_revolver_between_shots.png`: "held with two hands" (whole frame); crop [780,450,1150,1080] sees only the right arm (left arm behind the torso from this cam) | pose_ads 1.0 on 8/8 J6-J8 frames (V2 build 0.36-0.44), grip gap 2.9 cm (V2 4.8) |
| compact SMG crouched fire | — | `w3-motion4/poses_smg_crouch_fire_front.png` crop [650,200,1300,950]: "rear of the gun touching the front of the right shoulder, not sunk in the vest; head tilted down toward the gun" | pose_ads 1.0, butt contact 1.4 cm, clip 0 |
| bot hit reaction in the world view | J18: reactions only in the insets | `w3-motion4/bothit_before.png` (vision: "upright, both hands on the rifle") -> `bothit_after_200ms.png` 200 ms after a 350 J chest hit (vision: "slightly hunched, knees a bit bent, WHAK!, arms down off the rifle") | `motion4.bot_flinch_max` 0.40-0.47 at 60-200 ms, `bots_reacting` 1, still 0.33 at 300 ms |

Reel M7/M8/M10/M6/M0 (this build): `stock_clip_cm` <= 0.05 on every frame, `hg_gap_cm` 0.0-0.5 on long guns and 2.9 on
handguns (sprint J4 excepted: pistol one-hand carry by design, `motion3.sprint` > 0.5), shouldered (`pose_ads` 1.0) on every
J6/J7 frame where the reel fired. Own cost `motion2_anim_us` p50 rose from 36-80 us to ~170-230 us under swarm load (dense
clearance + fit for the player; bots use the 3-capsule model). Clean bench (min of 8 batches): player step 22-33 us with the
model vs 4 us without; fit 20-28 us every 2nd frame.

## How to see it
`./target/debug/combat_operation --scenario motion4_poses --width 960 --height 540` (M0 compact SMG: low ready default/side/
front cams, crouched low ready, crouched ADS, crouched fire, 1.2 s after firing); `CO_AI_PASSIVE=1 CO_MOTION4_TEST_BOTHIT=2
... --scenario motion4_bothit` (world cam on the M0 guard; pick frames by `motion3.last_hit_age_ms` 60-300 ms);
`--scenario qa_w3_reel --mission N` + `python3 artifacts/motion2/summ.py <metrics.jsonl> motion4. motion3.pose_ads`.

## Open items
- From directly behind (the default cam) the support hand is hidden by the torso on short guns: numbers say two hands, vision on
  night silhouettes (M8) says "one hand". The outboard yaw + flared support elbow help in day frames only partly.
- `gear_foregrip_gap_cm` (GEAR's single point) reads 1.5-6 cm on the 0.99 m M16 because the support hand sits on the REAR of
  the handguard (arm reach after the body clearance); `motion4.hg_gap_cm` = 0.5. Asked VERIFY to use hg_gap.
- `motion4_hits` / `motion4_hits_tower` (real bullets) mostly missed under load or the guard was occluded; the hook scenario is
  the reliable one. Bot reaction is visible but vision still calls the pose "standing" on some frames; a hit-direction-aware
  side twist would read better from the shooter's camera.
- `AimState.cam_shoulder` still not followed (weapon stays right-handed).
