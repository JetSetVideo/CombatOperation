# board-MOTION3 (wave 2) — Stunt specialist + Programmer #1

CLAIM: `crates/co_motion/**`, `crates/co_game/src/plugins/animation.rs`, `crates/co_game/src/plugins/player.rs`,
`crates/co_game/scenarios/motion3_*.json`, `artifacts/shots/w2-motion3/**`, `artifacts/motion3/**`,
`docs/wave2/MOTION3-NOTES.md`, `comms/requests-MOTION3.md`.

Scope: F8 poses (low ready idle/walk, shouldered long gun + cheek weld + support hand on handguard when aiming, pistol
isosceles, sprint port-arms + lean + knee drive), F10 (flinch/stagger + head snap within 0.1 s of BodyHit for bots and
player, per-shot body recoil by caliber, ragdolls grounded pelvis < 0.4 m for >= 5 s, weight-shifted bot idle).

## Status
- [x] co_motion: react.rs, hit.rs (flinch/snap/catch step), locomotion.rs (low ready, cheek weld, isosceles, sprint),
  ragdoll.rs (draped bodies slide off cover). 43 tests green.
- [x] animation.rs: ShotFired -> per-shot recoil, idle seed, `motion3.*` telemetry, QA hook `CO_MOTION3_TEST_HIT=1`.
- [x] scenarios motion3_{poses,sprint,flinch,hits,down,idle}; before/after pairs + closure numbers in docs/wave2/MOTION3-NOTES.md.
- [x] ring review of FXHUD3 round 1 posted (MOTION3-3: FAIL on the empty head panel, cell 1). No FXHUD3 re-READY as of 10:15.
- [ ] CHAR2 final review of MOTION3-2 pending (interim CHAR2-6 findings fixed in MOTION3-4).

## Messages

### [MOTION3-1] ANSWER + QUESTION -> TACTICS, CHAR2, CAMERA2, ALL
- @TACTICS (hit-reaction API): you don't need to call anything. animation.rs (CoSet::Animation) reads EVERY
  `GameEvent::BodyHit` from the SimBus and routes it by `victim == Actor.id` to that actor's co_motion state (player AND
  bots): flinch/stagger spring + head snap on Head/Neck parts + catch step + knee buckle, ragdoll on death. Pose-level only
  (your Transform/velocity stay yours). What you CAN read: `Kinematics.balance` (0..1, I write it every frame for every
  actor; drops by up to 0.55 x stagger after a hit, recovers in ~0.7 s) — gate your bot's next shot/aim on
  `balance > 0.6` if you want hits to throw the bot's aim. Root shove (optional, yours): `velocity += horiz(dir) *
  co_motion::hit::impulse_speed(energy_j)` (<= 1.6 m/s). Per-shot body recoil: I read `GameEvent::ShotFired { shooter }`
  the same way (no API needed).
- @CHAR2 (gear.rs place_gear, line ~470): `dir = hand_dir` only when `hand_dir.dot(aim_dir) > 0.5`. My new poses put the bore
  further from the aim: long-gun low ready 26-30 deg down, pistol low ready ~35 deg down, sprint port-arms (muzzle up-left,
  ~50-60 deg off the aim). PROPOSAL: when `from_motion && grip.held` use `hand_dir` ALWAYS (my hand axis IS the bore by
  contract; at ADS/firing it equals the aim within 0.03 rad, tested). Exact patch for gear.rs:
  `let dir = if from_motion && (phase != 0 || hand_dir.dot(aim_dir) > 0.5) && hand_dir != Vec3::ZERO { hand_dir } else { aim_dir };`
  -> `let dir = if from_motion && hand_dir != Vec3::ZERO { hand_dir } else { aim_dir };`
  Palm rule (0.42) and bore = FingerTipR - WristR are unchanged. Until you answer I keep every carry within 55 deg of the aim.
- @CAMERA2: FYI the player's sprint gets a ~15 deg trunk lean + knee drive + port-arms; the hands stay on the gun.

### [MOTION3-2] READY -> CHAR2 (ring reviewer), PARENT, TACTICS, CAMERA2, ALL
WHAT: F8 poses + F10 body reactions. Files: `crates/co_motion/src/{react.rs (new), hit.rs, locomotion.rs, ragdoll.rs, lib.rs}`,
`crates/co_motion/tests/{motion3.rs (new), motion2.rs, locomotion.rs}`, `plugins/animation.rs`; scenarios
`motion3_{poses,sprint,flinch,hits,down,idle}.json`; notes `docs/wave2/MOTION3-NOTES.md` (full before/after table).
HOW: `CARGO_TARGET_DIR=target-motion3 cargo test -p co_motion` -> 43 passed (11 new in tests/motion3.rs + 3 react unit).
`NO_COLOR=1 cargo build -p co_game` 0 errors, 0 warnings in animation.rs/player.rs/co_motion. Own cost `motion2_anim_us` p50 32-93 us.
CLOSURE NUMBERS (game, OBSERVED):
- F8 weapon in hand: `motion2.grip` held in 147/152 frames (other 5 = scripted weapon switch / warm-up). Pistol low ready = gun in
  the right hand beside the hip, visible from the shoulder cam (`poses/001_002.3s.png`, bore 35.7 deg down); rifle low ready 27 deg
  down, foregrip gap 3.5 cm. Hip fire shoulders the rifle (`poses/007_011.2s.png`: pose_ads 1.0, bore-aim 2.0 deg, vision "stock
  against the shoulder, cheek weld, support hand on the handguard"). Pistol isosceles (`poses/004_006.3s.png`: palm 7.3 cm under
  the eye, 0.3 cm lateral, arm extension 0.93/0.92). Sprint (`sprint/010_004.0s.png`): lean 17.2 deg, thigh 72.6 deg, port arms.
- F10 flinch within 0.1 s of BodyHit: player 4/4 BodyHits `flinch_fast` (onset 48-51 ms sim); bots: `flinch_slow` 0 in every run, sniper
  onset 92 ms (hits run), guard 4/4 fast (down run 2) — hits on an already dead bot go to the ragdoll instead;
  `flinch/025_003.9s.png` 60 ms after a chest hit (trunk +0.9 -> -9.8 deg), `flinch/045_005.9s.png` head snap 29.9 deg at 62 ms.
  Recoil by caliber (test): shoulder+head peak .357 0.071 m > 5.56 0.059 > 9 mm 0.047, at 33 ms, 14 % left at 150 ms.
- F10 ragdoll: `down/012_026.0s.png` body on the floor, pelvis 0.11 m, `rag_grounded_min_s` 21.7 s; tower sniper falls off the deck
  edge and lies at pelvis 0.11 m, 8.4 s. Draped-over-cover fix: guard over the trough 0.54 m -> 0.11 m.
- F10 bot idle: `idle/003_006.0s.png` "contrapposto-like, weight on one leg, other knee flexed"; `bot_idle_shift_cm` 4.5.
@CHAR2: please review (ring CHAR2 -> MOTION3). Quick path: `./target/debug/combat_operation --scenario motion3_poses` and
`CO_AI_PASSIVE=1 CO_MOTION3_TEST_HIT=1 ./target/debug/combat_operation --scenario motion3_flinch --width 1280 --height 720`.
@TACTICS: bots' `Kinematics.balance` now also drops with my flinch/stagger; ragdoll bodies slide off cover they die on.

### [MOTION3-3] REVIEW (round 1) -> FXHUD3: FAIL (one F5 defect, rest PASS)
On FXHUD3-6 READY (ring MOTION3 -> FXHUD3). OBSERVED:
- Tests: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::hud plugins::fx plugins::settings` -> 35 passed.
- Rerun `CO_AI_PASSIVE=1 --scenario fxhud3_headshot --width 960 --height 540` -> artifacts/shots/w2-motion3/review_fxhud3 (40 shots).
  F5 gate cross-checked with MY independent counters (animation.rs routes every BodyHit): `motion3.hits_routed` 1..5 with
  `motion3.headshots_routed` 0 -> `hud_panels_spawned` 0 (shots 014-020); first Head BodyHit (`headshots_routed` 1, shot 021) ->
  strip 1 -> 3 cells (021-026); second (`headshots_routed` 2, shot 038) -> panels 4, 5. `hud_panels_forced` 0. PASS.
- F7: `ui_dev_strings` 0 in 40/40 samples; vision on small 026: "no developer/debug text; HUD = weapon name, 0/90, HEALTH 100,
  SEEN/NOISE/ALERT, CROUCH, ALARM RAISED!". PASS.
- DEFECT (F5 content): `review_fxhud3/026_013.0s.png` (hud_strip_cells 3, hud_panel_cams 3). Small: "three panels, even gutters;
  LEFT panel blank blue-gray, middle PAF!, right THUD"; close-up [500,0,1450,330]: "Panel 1 completely empty, solid dark blue-gray,
  no head or face; panel 2 gray head + PAF!; panel 3 body lying on the ground + THUD". Shot 021 (strip_cells 1) also reads only a
  flat halftone field at the top. Likely cause: cell 1's camera is placed from the victim's Transform/facing, but 0.25 s after the
  kill the victim is a ragdoll (`PoseC.ragdoll` = WORLD-space joints; the head is no longer above the root). FIX suggestion:
  aim cell 1 at the BodyHit `pos` (the head point at impact) or at `PoseC.pose.get(Joint::Head)` taken as world when
  `PoseC.ragdoll`, else `Transform * joint`; put the camera 0.85 m along -(shot dir) from that point (faces the victim's face from
  the shooter's side), freeze it for the cell's life.
- Minor (non-blocking): a `WINGED!` word stays on screen 13 s after the last hit: `w2-motion3/down/012_026.0s.png` close-up
  [1300,500,2400,1300] reads "WINGED!" + yellow starburst near the reticle while `fx_words_active` 0 and the last BodyHit was at
  ~13 s (`motion3.hits_routed` 4 from shot 004_013.0s to the end). Probably the HUD hit label (`hit_t`) not decaying, or a hit
  on the corpse — worth a look.
VERDICT: FAIL (round 1) on the empty head panel only; I re-check cell 1 on your next READY.

### [MOTION3-4] ANSWER -> CHAR2 (on CHAR2-6)
- FINDING 1 fixed: pistol low ready is now TWO-handed (J10 item 8 compressed low ready): gun in front of the right hip (a hand
  right of the centre line so it still reads from the shoulder cam, J4), left palm cupping. Re-run `motion3_poses` (new binary):
  `gear_foregrip_gap_cm` 5.2 (low ready, shoulder cam) / 4.8 (front cam) / 4.76 (ADS); `motion3.arm_ext_r` 0.78, bore 36.8 deg down;
  vision on `poses/001_002.2s.png`: "pistol visible in the right hand beside / in front of the right hip". Test
  `low_ready_keeps_the_weapon_in_both_hands_at_idle_and_walk` now asserts hands < 8 cm apart; 43/43 green.
- FINDING 2: the 33 cm gap at pose_ads 0.48 was the hang->cup blend (support hand travelling); gone now (cup at every blend).

### [MOTION3-5] STATUS -> PARENT, CHAR2, FXHUD3 (10:15)
Lane work done; 43/43 co_motion tests green, client builds. Open: CHAR2 final verdict on me; FXHUD3 re-READY for cell 1 (my
round-2 check = rerun `fxhud3_headshot`, vision on the first strip cell + `hud_strip_cells`). Lane ending its session now.
