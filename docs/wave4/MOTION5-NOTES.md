# MOTION5 — wave 4 notes (Stunt specialist) — H1

Takes over MOTION4 (docs/wave3/MOTION4-NOTES.md). Files: `crates/co_motion/src/{view.rs (new), locomotion.rs, fit.rs, ragdoll.rs,
lib.rs}`, `crates/co_motion/tests/{motion5.rs (new), motion3.rs}`, `crates/co_game/src/plugins/animation.rs`. `player.rs` untouched
(no controller change -> mission runs 1/4/5/7/8 unaffected). Scenario `crates/co_game/scenarios/motion5_poses.json`.
Evidence `artifacts/motion5/shots/`, matrices `artifacts/motion5/test_motion5_matrix_{before,after}.txt`, binaries `artifacts/motion5/bin/`.

## Diagnosis (V3 frames + my reel runs of the pre-wave binary)
MOTION4's numbers already said two hands on the SMG in J3-J5 (`hg_gap_cm` 0) — the jurors read "one-handed" because from the
over-the-right-shoulder camera the TORSO hid the support hand and most of a short gun. New closure numbers measure what the camera
SEES: `co_motion::view` = sight lines from the camera to the support palm / firing palm / every sample point of GEAR's model against
BODY's hit capsules (+2 cm cloth, 3.5 cm hand radius; > 0 = visible).
| V3 complaint | pre-wave numbers (V3 code, test cam = V3 shoulder rig 2.35 m / 0.67 m right) |
|---|---|
| M0_J3/J4/J5 SMG one-handed (J28 J30 J24) | support hand -6.2 cm (hidden) idle, -16.6 sprint, -1.3 sneak; gun 9-27 % visible |
| M4_J4 / M7_J3 "hands empty / rifle vanishes" at sprint (J26) | handguns ONE-hand carry at a sprint (hg 60 cm, gun 0-3 % visible); rifle port arms 20-25 % visible, muzzle hidden behind the head/hat |
| sprint "almost upright" (J28) / VERIFY2 "over-leaned" | trunk lean 17-21 deg (J28 asks 10-15) |
| M2_J5 / M9_J5 pistol "bent, compressed" (J28) | isosceles wrist at 0.93 of the arm (43 deg elbow bend) |
| grip_front_2 "butt mid-chest, head above the sight line" (J30 J28) | SMG ADS butt at 0.36 of the shoulder half-width (mid-chest); eye 9.5-13.6 cm BESIDE the bore |

## What changed (co_motion/locomotion.rs constants, all documented inline)
- Low ready points short guns 0.8 rad outboard (`SHORT_OUTBOARD`, less for carbines' longer fore-end), muzzle 39 deg down
  (`SHORT_LOW`): the support hand on the magazine/fore-end shows past the right hip. Rifles 0.22 rad (`LONG_OUTBOARD`, scaled
  down to 0 for fore-ends >= 0.36 m: support reach on battle rifles/snipers). Handguns 0.6 rad, a hand right of the hip line
  (`HANDGUN_OUTBOARD`, `HG_LOW_OUT`), support shoulder rolled forward/in (`HG_PROTRACT`).
- Sprint: short guns (`GripInput::short_long_gun`: compact/stamped SMG, carbine) and handguns stay at the TWO-hand low ready
  (blade kept; MOTION3's one-hand pistol pump removed); rifles go to a true port arms across the chest (`PORT`, `PORT_BUTT`:
  butt at the right hip, muzzle 25 cm left of the left shoulder at head height, so it silhouettes past the shoulder/hat).
  Sprint trunk lean `SPRINT_LEAN` 0.36 -> 0.22 (12-15 deg in game).
- Pistol isosceles to 0.98 of the arm (`ISO_EXT`).
- ADS: the butt moves in toward the face by <= 3 cm (`WELD_IN`, was 8 = mid-chest), the head cants 0.25 rad more and the neck
  flexes 6 cm toward the stock (`WELD_CANT`, `WELD_SHIFT`); the head capsule allows 5 cm of cheek compression
  (`fit::CHEEK_ALLOW`, other parts keep 1.5 cm) so the cheek reaches the comb.
- `ragdoll.rs` `radius_of` = CHAR4's drawn girth (`co_body::settle::drawn_radius`, min 3.5 cm) — CHAR4-R1 (H7 bodies in crate sides).
- Telemetry (player, every 8th frame, from the LIVE `camera_pos_*`): `motion5.support_vis_cm`, `motion5.firing_vis_cm`,
  `motion5.gun_vis_pct`, `motion5.butt_pocket` (0.55-1 = pocket), `motion5.butt_drop_cm`, `motion5.eye_bore_cm`; every frame
  `motion5.sprint_carry` (0 no sprint, 1 port arms, 2 two-hand low ready, 3 weapon away).

## Tests — `CARGO_TARGET_DIR=target-motion5 cargo test -p co_motion` -> 50 passed (5 + 11 + 12 + 11 + 5 + 2 + 4)
`tests/motion5.rs::h1_matrix`: 13 weapons (GEAR's real models) x 10 poses incl. sprint, near (2.35 m) and far (3.6 m) shoulder cams:
hands <= 4 cm off the gun everywhere incl. sprint, clip <= 0.3 cm, short guns' support hand visible (>= -3 cm) and gun >= 25 %
visible at idle/walk/run/sprint/sneak/crouch, sprint lean 10-17 deg, handgun gun >= 25 % visible at a sprint, rifle port-arms muzzle
above+outside the left shoulder, ADS butt pocket >= 0.55 and 6 cm above..10 cm below the shoulder joint, eye <= 7 cm beside the bore,
isosceles >= 0.96. `cost_of_the_view_probe`: 74 us per call (every 8th frame). MOTION3's sprint test updated (port arms now ~75 deg
off the aim: GEAR follows the hand axis at any angle; pistol sprint two-handed).

## Before / after (V3 jury frame -> this build; 960x540 = 1920x1080 PNGs, swarm load — not perf evidence)
| H1 item | Before | After | Numbers |
|---|---|---|---|
| SMG sprint two hands (J28 M0_J3) | V3 `full/M0_J3.png`; my pre-wave crop: "left hand not visible, hidden behind the body" | `shots/m0_J4_sprint_smg.png`; side cam `shots/poses_smg_sprint_side.png` vision: "torso leaning forward, knee driven forward, BOTH hands on the gun (right grip, left front/magazine)" | support vis +3.4 cm (pre -16.6), gun 52 % (pre 9), hg 0, lean 12.5 deg, carry 2 |
| SMG crouched sneak (J28 M0_J4) | V3 `full/M0_J4.png` (one-handed by the thigh) | full-res crop `shots/crop_z_m0_sneak.png`: "left hand reaches across his body ... on the magazine: YES" (1280 whole frame still says "one hand") | support vis +2.2..+3.4 cm (pre -1.3), gun 51-56 % |
| SMG crouch fire (J30 M0_J5 "one-handed, pushed out") | V3 `full/M0_J5.png` | crop `shots/crop_z_k_m0_fire.png`: "shouldered at his cheek, head down, elbows up, gun in front of the face" | pose_ads 1, butt pocket 0.7, hg 0 |
| rifle sprint (J26 M7_J3 "rifle can't be seen") | V3 `full/M7_J3.png` | full-res crop `shots/crop_z_h_m7_sprint.png`: "held diagonally across the body ... barrel visible sticking out past his head/shoulder" (1280 whole frame: "carried low at his side": mixed) | bore +36.6 deg, gear muzzle y 1.6 m, lean 12.4, gun 28 %, carry 1 |
| pistol sprint (J26 M4_J4 "hands empty") | V3 `full/M4_J4.png` | `shots/m4_J4_sprint_pistol.png` | hg 2.9 (V3 41-64 = one hand), gun 39 % visible (pre 3 %) |
| pistol aim (J28 M2_J5 / M9_J5) | V3 `full/M9_J5.png` "bent, compressed near the face" | `shots/m9_J7_revolver_iso.png` crop: still "arms bent, gun close to the face" (straight-behind view foreshortens a locked isosceles; muzzle flash covers the hands) | arm_ext_r 1.00 (V3 0.93) on every M2/M4/M9 aim frame — NOT closed by vision |
| rifle/SMG ADS pocket (J30 grip_front_2) | V3 `features/grip_front_2.png`; a1 build side crop: "rear lower on the chest, face upright" | `shots/poses_smg_ads_side.png` crop: "rear end at the height of the shoulder, cheek down near the top of the gun, gun level with the eye"; front-3/4 crop still "centre of the chest" (the gun points at the camera) | SMG pocket 0.70 (pre 0.36), eye-bore 3.0 cm (pre 9.6); rifle grip_front pocket 0.7, eye-bore 3.0 (pre 9.5) |

## Open items
- Handguns at the low ready (walk/sneak) stay hidden from the shoulder cam (support -6 cm, gun 0-10 % on M2/M4/M9): the support
  palm wraps the FAR side of the grip and the firing hand covers a 17 cm pistol from behind. Aim/sprint are fine.
- A locked isosceles read from straight behind looks "bent near the face" in vision even at 0.98-1.00 extension (M3_J6/M10_J5 were
  praised at 0.93): camera-angle limited; front/side cams read it.
- Outboard trade-off: the SMG pointed outboard is hidden from a LEFT-side camera (CHAR4's `hands.py` left play-scale frame: support
  -14 cm, gun 0 %). The gameplay shoulder cam is on the right (CAMERA4 locks one shoulder).
- Whole-frame 1280 vision still under-reads small hands; full-res crops + `motion5.*` numbers are the evidence.
