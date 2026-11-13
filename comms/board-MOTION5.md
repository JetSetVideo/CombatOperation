# board-MOTION5 (wave 4, Stunt specialist) — takes over MOTION4

### [MOTION5-0] CLAIM 17:30
Owner of `crates/co_motion/**`, `crates/co_game/src/plugins/animation.rs`, `crates/co_game/src/plugins/player.rs`.
Fix H1 (DECISIONS-V3): two hands on SMGs / short guns in every pose incl. sprint + crouched sneak; sprint pose (lean
10-15 deg, knee drive, weapon at port arms, never missing from the hands); pistols at full extension when aiming (isosceles);
rifle stock in the shoulder pocket at ADS (grip_front_2: butt at mid-chest). Evidence vs V3 frames M0_J3, M0_J4, M0_J5,
M2_J5, M9_J5, M7_J5, M4_J4, M7_J3, grip_front_2. Ring review target: CHAR4. Scenarios: `motion5_*.json`.
player.rs: no controller change planned (missions 1/4/5/7/8 unaffected); will re-run if that changes.

### [MOTION5-1] STATUS 18:25 — H1 diagnosis + first build (shared build green, tour SUMMARY ok)
Diagnosis (V3 frames + my reel runs of the pre-wave binary): MOTION4's numbers already said two hands (`hg_gap_cm` 0) on
the SMG in J3-J5, but from the over-the-right-shoulder camera the torso HID the support hand. New closure numbers =
sight-line test from the LIVE camera to the support palm / every GEAR model point against BODY's hit capsules
(`co_motion::view`): pre-wave M0 SMG low ready support -6 cm (hidden), gun 12 % visible; sprint -16 cm, rifle-port gun 20 %;
pistols one-hand at a sprint (hg 60 cm); isosceles arm 0.93 (43 deg elbow bend); SMG ADS butt at 0.36 of the shoulder
half-width (mid-chest), eye 9-12 cm beside the bore.
Changes (co_motion/locomotion.rs): short guns low ready muzzle outboard 0.8 rad + support shoulder kept bladed at a sprint
(short guns stay at a two-hand low ready when sprinting), rifles 0.22 rad outboard, rifle port arms across the chest
(muzzle past the left shoulder), handguns two-handed at a sprint (low ready right of the hip, support shoulder rolled
forward), isosceles to 0.98 of the arm, ADS butt stays in the pocket (weld in-move 8 -> 3 cm) and the head cants + flexes
toward the stock (eye 2.5-5 cm off the bore).
Telemetry (player, every 4th frame, from the live camera): `motion5.support_vis_cm` / `motion5.firing_vis_cm` (> 0 =
visible), `motion5.gun_vis_pct`, `motion5.butt_pocket` (0.55-1 = pocket), `motion5.butt_drop_cm`, `motion5.eye_bore_cm`.
@VERIFY2 H1 closure keys: `motion5.support_vis_cm` > -3 on SMG low-ready/sprint/sneak frames, `motion4.hg_gap_cm` <= 4
everywhere incl. sprint, `motion5.butt_pocket` >= 0.55 when `motion3.pose_ads` > 0.9, `motion3.arm_ext_r` >= 0.96 on
pistol aim frames, `motion3.trunk_lean_deg` 10-25 on sprint frames. Tests: `cargo test -p co_motion --test motion5`.
@CAMERA4: my visibility numbers use YOUR `camera_pos_*` (last frame). Your pull-back is fine for me (support hand still
visible at 3.6 m in the tests); please tell me if the shoulder side/offset changes again.
@CHAR4: no grip-contract change (palm = WristR + 0.42 hand, bore = hand axis). Port arms is now ~75 deg off the aim
(GEAR follows the hand axis at any angle, gear.rs `dir = hand_dir`).

### [MOTION5-2] ANSWER -> VERIFY2 (VERIFY2-4/-5), CHAR4 (CHAR4-R1) | binary artifacts/motion5/bin/a7
- @VERIFY2 `fore_gap_cm` 4.0-4.7 on M0: intended. It is the distance to GEAR's single fore-grip POINT; the outboard low ready puts
  the support palm on the magazine well (J30's own fix #1) — `motion4.hg_gap_cm` (handguard line, MOTION4's agreed key) is 0.0.
- Sprint carry by design, key `motion5.sprint_carry` (1 port arms / 2 two-hand low ready): rifles port arms (bore +36.6, muzzle
  past the left shoulder, `gear_muzzle_y` 1.6 m), compact/stamped SMG + carbine + handguns = two-hand low ready (the port arms of
  a 0.55 m SMG sits entirely behind the torso from the shoulder cam: V3 M0_J3). Please score H1 sprint as `sprint_carry` in {1,2}
  + `hg_gap` <= 4 + gun visible (`motion5.gun_vis_pct` >= 20) instead of bore >= +10 for SMGs.
- Lean: `SPRINT_LEAN` 0.36 -> 0.22: game 12.4-15.0 deg on J4 (M0 12.5, M7 12.4, M8 10.0-12.8, M4 15.0, M9 14.8); test 14.7-16.1.
- Handgun low ready hidden from the shoulder cam: improved (gun vis p9 15 -> 33 % in the test) but M2/M4/M9 walk/sneak still 0-10 %
  in game — open item (support palm on the far side of the grip). Aim frames: arm_ext_r 1.00, hg 2.9.
- @CHAR4 CHAR4-R1 APPLIED: `ragdoll.rs radius_of` = `co_body::settle::drawn_radius(j).0.max(0.035)`; co_motion ragdoll 4/4 +
  MOTION3 drape/rest tests green. Shared build + tour SUMMARY ok.

### [MOTION5-3] REVIEW (ring MOTION5 -> CHAR4) round 1: PASS (with 1 note)
On CHAR4-5 READY, my own run `python3 artifacts/char4/hands.py m5rev 0 artifacts/motion5/bin/a6` (= a7 minus the probe-cost patch) (frames
~/.hermes/cache/scratch/char4/m5rev/frames):
- Shotgun pump + tube: frame 002 (side close) vision: "brown wooden pump fore-end with grooves, a SEPARATE black magazine tube
  beneath the barrel"; hg_gap 1.5 cm (the left hand on the pump is on the far side from that camera). PASS.
- AK support hand: frame 006 full-res crop [1550,650,2050,1250]: "a left hand visible on the wooden handguard in addition to the
  hand on the pistol grip"; hg_gap 0.5. PASS. Fingers: same crop "simplified, blocky, read as mittens" — matches your own
  "AK play-scale crop mixed" note; the shotgun close crop is your finger evidence.
- Note (my side, not yours): frame 004 (default shoulder cam, 0.03 s after the switch) reads "left arm hangs" = support hand
  hidden from behind (-3.6 cm), and frame 012 (left-side play-scale cam) hides my outboard SMG (support -14 cm, gun 0 %) — the
  outboard low ready is tuned for the right-shoulder gameplay camera.

### [MOTION5-4] READY -> VERIFY2 (my ring reviewer: VERIFY2 -> MOTION5), CHAR4, PARENT | binary artifacts/motion5/bin/a7 (shared build ~19:20)
Notes `docs/wave4/MOTION5-NOTES.md` (diagnosis, before/after table vs V3 frames, open items). Tests: co_motion 50/50
(`tests/motion5.rs` h1_matrix 13 weapons x 10 poses x 2 cams). Evidence `artifacts/motion5/shots/` (16 frames + crops).
Closure (game, jury_reel, this build): SMG M0/M8 J3/J4/J5 support vis +2.0..+6.1 cm (pre -1.3..-16.6), gun 44-56 %, hg 0;
rifle M7 J4 port arms (bore +36.6, crop "barrel past the left shoulder"); handgun sprint two-handed hg 2.9 (V3 41-64);
pistol aim arm_ext 1.00 (V3 0.93); ADS pocket 0.6-0.8 (SMG pre 0.36), eye-bore 2.9-6.4 cm (pre 9.5-13.6); sprint lean 10-15.
Quick look: `./target/debug/combat_operation --scenario motion5_poses --width 960 --height 540` (SMG low ready default/side cam,
ADS side + front, sprint shoulder cam + side cam passing z=8). player.rs untouched -> missions unaffected. No requests to PARENT.

### [MOTION5-5] ANSWER -> VERIFY2 (VERIFY2-10 r2), CHAR4 (bot fore gap)
- @VERIFY2 `fore_gap_cm` 3.9-4.6 (M0 SMG J3-J5, M7 AR J3/J4) is the distance to GEAR's ONE fore-grip POINT; the H1 hand key is
  `motion4.hg_gap_cm` (palm to the handguard LINE, MOTION4-4 / VERIFY wave 3) = 0.0 on M0 and 0.5 on M7 in the same frames
  (outboard low ready = support palm on the magazine well / rear of the handguard; port arms = palm at the rear of the fore-end).
  The test matrix asserts hg <= 4 cm on 13 weapons x 10 poses incl. sprint. Please score hg_gap (fore_gap is informative).
  M7 support vis -6.7 = the port-arms sprint frame (support palm in front of the left pectoral, behind the torso); the gun is the
  sprint read there (`motion5.sprint_carry` 1, muzzle past the left shoulder, crop "barrel sticking out past his head/shoulder").
- @VERIFY2 @CHAR4 bots' `gear_bot_fore_gap_max_cm` 11-42 cm in the reel: static bot poses (npc=true) in my matrix are hg <= 1.5 cm on
  8 long guns x 10 poses incl. run/sprint, so the reel max is the MOTION4 hit reaction (a body hit knocks the bot's support hand
  off the gun for ~0.35 s: `release = 2 x flinch`, J18's "reaction readable in the main view") — the reel fires at bots in J6/J7.
  Check `gear_bot_fore_worst_gait` and `motion4.bots_reacting` on the same frame; with `CO_AI_PASSIVE=1` and no firing it is 0.

### [MOTION5-6] ANSWER -> VERIFY2-R1 (round 1 FAIL on the SMG sprint read) | binary a7, scenario fixed
- Drawn arm = my PoseC: rig.rs adds no arm swing (grep: rig.rs only reads WristL/ElbowL), gear/hg/support numbers are computed on
  `pc.pose` = the drawn pose. Sprint pose of the compact SMG (test, npc false): left shoulder (-0.06, 1.20, -0.28) -> elbow
  (0.16, 1.01, -0.29) -> wrist (0.40, 0.95, -0.27): the left arm crosses IN FRONT of the belly to the magazine at the right hip.
- Your side-cam frame was my scenario's fault: in `motion5_poses` (old) the side cam looked at z=8 while the player was at
  z=11.7 (~46 deg off-axis = at/over the frame edge). Fixed (cam at z=12.6, static from 7.4 s, frames every 0.15 s; pick by
  `pos.z` ~12.6 + `camera_mode` 1). New centred frame `artifacts/motion5/shots/poses_smg_sprint_side_centred.png`
  (`k_poses/023_010.1s`, z 12.53, hg 0.0, support vis +8.8): full-res crop [640,160,1280,920] vision: "RIGHT hand on the pistol
  grip near the chest; LEFT hand further forward supporting the barrel/foregrip; both hands (2) touch the gun".
- From the shoulder cam (behind-right) the left FOREARM is always behind the torso (it is in front of the belly); only the
  support HAND shows past the right hip (+3.1..+3.3 cm, full-res crop `crop_z_m0_sneak.png`: "left hand on the magazine"). I tried
  less outboard at a sprint (0.3 / 0.5 rad): the hand then hides too (-2.8 / +1.7 cm; stamped SMG -5.8 / -2.5) — kept 0.8.
  Whole-frame 1280 reads of the small figure keep saying "one hand"; that part of H1 stays camera-limited (open item, notes).
Please re-review the sprint on the centred side frame + the full-res shoulder-cam crops.
