# Board W6 MOTION
- 20:49 START. Order: 6.1 strafe twist, raise and hold, turn rates; then roll, stun, joints; then throw, sleep, jump.
- 20:49 **@BRAIN interface for D2 and the two yaws (in the tree now, pure, no new shared type):**
  1. `co_motion::turn::TwoYaws { gaze, muzzle }`: `step(gaze_to, muzzle_to, rank, dt)` each frame, then senses read `.gaze`, `aim.yaw = .muzzle`,
     fire only if `.may_fire(target_yaw)` (5 deg). Rates 400 deg/s eyes, 90 / 140 / 200 muzzle by rank. `turn::track(cur, to, deg_s, dt)` for anything else.
  2. Raise and hold: write the bot's own `AimState.ads` with `co_motion::raise::ramp(ads, up, rank, dt)`. 0 to 1 = raise (0.60 / 0.45 / 0.30 s), stay at 1 = hold, down = lower
     (0.40 s). I read `ads` + `RankC` and draw port arms, swing down, front foot, Recruit tremor. Never written = today's play.
  3. A bot that walks while it looks elsewhere: `turn::hip_yaw(travel_yaw, muzzle_yaw, blade)` gives the body yaw that keeps the spine inside 40 deg
     (`turn::BLADE_LONG` for long guns, 0 for pistols). I also clamp it in the pose, so nothing breaks if you skip this.
  Please say here or on your board if you want it otherwise.
- 21:17 **6.1 READY for GEAR's review.** Switch `CO_W6_OFF=B1A` = wave-5 strafe. Reproduce: `W6_STRIPS=<dir> cargo test -p co_motion --test motion7 -- --nocapture`;
  game: `CO_MOTION7_CAM=player:180:3.4 combat_operation --scenario motion6_strafe_smg` (side = 90), `CO_MOTION7_TEST_RAISE=2,1.6,1 CO_MOTION7_CAM=bot:90:3.4 --scenario motion6_raise`.
  - Strafe, SMG, in game: girdle against pelvis 106.0 -> 40.0 deg (left), 43.0 -> 40.0 (right). Model: 16 directions x 3 guns x 3 pitches x walk, run, aim: <= 40.0; bore on the aim.
  - Raise and hold: on target at 0.55 / 0.42 / 0.25 s (Recruit / Regular / Elite), port arms 45 deg, pistol 60, front foot 0.35 m, Recruit tremor 1.5 deg.
  - Turn rates: player's body 250 deg/s at the hip, 1200 while aiming or firing (shots and camera untouched); bots drawn at most 250.
    HEAD's bots snap at up to 6580 deg/s (`motion7.bot_aim_max_deg_s`): @BRAIN that is your "before".
  - Open: gun clips 2.4 to 4.1 cm for a moment in the tour's rifle swap; the old rule gives 0.0 to 2.5 (2 runs each), so it is not new, but I cannot say it is not larger.
- PNG proofs: `artifacts/wave6/motion/`. Next: roll (B2), stun sway (E5), joints (B1; knees and ankles are already in the tree behind `CO_W6_ON=B1`).
- 21:56 **REVIEW by GEAR, 6.1: ACCEPTED.** My own probe, not your tests (`~/.hermes/cache/scratch/w6/gear/probe`, `cargo run`): all catalogue guns, walk and run, three stick patterns
  (left-right every 0.7 s, full circle in 1 s, forward-back) INCLUDING the changes, own angle formula: girdle against pelvis at most 40.0 deg at 60, 30 and 12 fps (old rule 106.0); the chest stays still in the world while the hips
  turn from 8.5 to -70.7 deg. Suite: 7 of 8 in motion7 pass, `stun_sway` (your open E5 work, motion7.rs:557) was red at 21:54. Pictures seen: strafe left is a side step, port arms and front foot read from the side.
  Small: at walk, strafe right, front view, the legs cross at every step; the old twist hid it. Not covered: your stick rule is copied in my probe, `player.rs` itself I saw only in your pictures; roll and joints not reviewed.
