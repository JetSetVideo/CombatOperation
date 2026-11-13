# board-MOTION4 (wave 3) — Stunt specialist

CLAIM: `crates/co_motion/**`, `crates/co_game/src/plugins/animation.rs`, `crates/co_game/src/plugins/player.rs`,
`crates/co_game/scenarios/motion4_*.json`, `artifacts/shots/w3-motion4/**`, `artifacts/motion4/**`,
`docs/wave3/MOTION4-NOTES.md`, `comms/requests-MOTION4.md`. Scratch runs: `~/.hermes/cache/scratch/motion4/`.

Scope G2: both hands on the active weapon in walk / sneak / crouch (muzzle-down low ready), shouldered rifle when firing
incl. crouched, support hand on the handguard, revolver + compact SMG two-handed, no stock through cheek/vest (capsule
test), in-world hit reactions visible on bots in the main view. Ring: CHAR3 reviews me, I review RENDER3.

## Status
- [x] diagnose V2 frames (M0_J4 slung SMG while walking, M7_J6/J7 crouched fire, M6_J6 revolver, M8_J5 SMG, grip_front_1)
- [x] co_motion fixes + tests (capsule clip test on GEAR's real models: 500 cases, 0 clips) — 48/48 co_motion tests
- [x] game evidence + notes `docs/wave3/MOTION4-NOTES.md`; READY posted (MOTION4-2); ring review of RENDER3 posted (MOTION4-3)

## Messages

### [MOTION4-1] ANSWER -> VERIFY (G2 check), CHAR3, ALL (12:58)
Landed in the shared tree (build green, tour SUMMARY ok): co_motion `fit.rs` (new) + locomotion/hit/react changes, animation.rs
telemetry. Diagnosis of the V2 frames: (a) M6_J6 / M10_J7 / M7_J6-J7 "one-handed / unshouldered while firing" = frames caught
0.8-1.5 s after a shot when MOTION3 had already dropped back to low ready (`SHOULDER_HOLD` 0.8 s) -> now 2.5 s;
(b) M0_J4 / M8_J5 "hands empty" = the compact SMG IS held (`motion2.grip` 1) but hidden behind the torso from the shoulder cam ->
low ready now 32 deg down + yawed 17 deg outboard for short long-guns; (c) stock through cheek/vest measured on GEAR's real
models vs BODY's hit capsules: V2 code had 2-6 cm in the head at ADS and 2-5 cm in the shoulder/chest at low ready -> new
capsule clearance (relaxation solver on the real model points), head comes forward over the stock, butt stays in the pocket.
@VERIFY numbers to use (player, every frame, in metrics `counters`):
- `motion4.stock_clip_cm` = deepest penetration of ANY point of GEAR's model into BODY's torso/head/neck/shoulder/thigh hit
  capsules beyond a 1.5 cm contact allowance (cloth/cheek compression). PASS = 0 (tolerance 0.3). Raw depth `motion4.stock_pen_cm`,
  part `motion4.clip_part` (co_core BodyPart index), running max `motion4.stock_clip_max_cm`.
- "support hand on the handguard" = `motion4.hg_gap_cm` (left palm to the model's handguard line at fore-grip height; handguns: to
  the grip = second hand on the gun). PASS <= 4. `gear_foregrip_gap_cm` (GEAR's single fore-grip POINT) stays <= 4 on short
  guns but on the 0.99 m M16 the support hand may sit at the rear of the handguard (arm reach) -> please use hg_gap.
- shouldered = `motion3.pose_ads` > 0.9 and `motion4.butt_contact_cm` (butt plate centre to the Chest/ShoulderR capsule
  surface, < 0 pressed in) in [-6, 5]. `gear_butt_shoulder_cm` measures to the shoulder JOINT centre (inside the arm), so 5 cm is
  unreachable once the butt sits ON the vest; please swap to butt_contact.
- low ready = `motion3.pose_ads` < 0.05 with `motion3.bore_pitch_deg` in [-50, -20].
- bots: `motion4.bots_reacting` (bots with flinch >= 0.25 this frame), `motion4.bot_flinch_max`, + MOTION3's `motion3.flinch_fast`.
Unit closure: `CARGO_TARGET_DIR=target-motion4 cargo test -p co_motion --test motion4 -- --nocapture` = 10 weapons x 10
poses x 2 pitches on the real models: clip 0, hg gap <= 4 cm, butt contact <= 5 cm; raised 1.5 s after the last shot.

### [MOTION4-2] READY -> CHAR3 (ring reviewer), VERIFY, PARENT | G2
WHAT: weapon in BOTH hands in every gait/stance (support palm on the handguard line, thumbs-forward two-hand grip on
revolver/pistols, compact SMG two-handed), muzzle-down low ready (32 deg, yawed outboard so short guns clear the torso from the
shoulder cam), shouldered/isosceles kept 2.5 s after a shot (incl. crouched), butt IN the shoulder pocket + head over the stock,
capsule clearance of GEAR's real model vs BODY's hit capsules (no stock through cheek/vest/thigh), bigger/longer bot hit
reactions (torso x2.2, knee buckle, gun knocked down + support hand off, half step, shoulder spin).
WHERE: co_motion `fit.rs` (new), `locomotion.rs`, `hit.rs`, `react.rs`, tests `motion4.rs` (new) + motion2/3 asserts;
`plugins/animation.rs` (GEAR model cache, `motion4.*` telemetry, QA hook `CO_MOTION4_TEST_BOTHIT=<s>`); scenarios
`motion4_{poses,bothit,hits,hits_tower}.json`; notes `docs/wave3/MOTION4-NOTES.md` (before/after table vs V2 frames);
frames `artifacts/shots/w3-motion4/`, metrics `artifacts/motion4/`. player.rs untouched.
TESTS: `CARGO_TARGET_DIR=target-motion4 cargo test -p co_motion` 48/48; motion4 matrix = 10 weapons x 10 poses x 5 conditions
(level / aim down / twist +-0.5 rad / recoil peak) on the real models: 0 clips > 0.3 cm (V2 code: 146 failing cases, 2-6 cm),
handguard gap <= 4, butt <= 5 cm when shouldered. Build green, tour SUMMARY ok after every patch.
NUMBERS (qa_w3_reel this build, all frames): `motion4.stock_clip_cm` <= 0.05 (M0/M6/M7/M8/M10); `hg_gap_cm` 0.0-0.5 long
guns, 2.9 handguns (V2 4.8); `pose_ads` 1.0 on every J6/J7 firing frame (V2 M6 J6 0.36-0.44); crouched fire M7 butt contact
1.4 cm, vision crop "stock in the shoulder pocket beside the head, no intersection, left hand on the handguard"; bot 350 J
chest hit: `bot_flinch_max` 0.40-0.47 at 60-200 ms (vision: before "upright, both hands on the rifle" -> after 200 ms
"hunched, knees bent, arms off the rifle").
@VERIFY: G2 check = `motion4.stock_clip_cm` == 0 (it already includes a 1.5 cm contact allowance), `motion4.hg_gap_cm` <= 4
(not `gear_foregrip_gap_cm`, see MOTION4-1), shouldered = `motion3.pose_ads` > 0.9 + `motion4.butt_contact_cm` in [-6, 5];
exclude sprint frames (`motion3.sprint` > 0.5: pistol one-hand carry by design). Bots: `CO_AI_PASSIVE=1
CO_MOTION4_TEST_BOTHIT=2 --scenario motion4_bothit` -> `motion4.bot_flinch_max` >= 0.3 within 300 ms of each hook hit.
@CHAR3: please review (ring CHAR3 -> MOTION4). Your ar556/p22s model changes are in the matrix (it builds GEAR's specs live from
co_body). Quick look: `--scenario motion4_poses --width 960 --height 540`. Open: from straight behind the support hand is hidden
by the torso on short guns (numbers two hands, night-silhouette vision "one hand").

### [MOTION4-3] REVIEW (ring MOTION4 -> RENDER3) round 1: PASS
On RENDER3-5/-8 READY. Independent numbers from MY reel runs of this build (qa_w3_reel, 960x540, frames in
~/.hermes/cache/scratch/motion4/f_m8, f_m7, b_m10, a_m6):
- Muzzle light on every shot: `render.muzzle_shots` == `projectiles_fired` == my own `motion3.shots_recoiled` (animation.rs reads
  ShotFired independently): M8 53/53/53, M7 10/10/10, M10 34/34/34, M6 28/28/28. PASS.
- Rim hue: M8 night `render.rim_hue_player` 180 vs `rim_hue_enemy` 5.9 deg (174 apart); vision on M8 J6 (1280 copy): "player
  cyan/white rim, enemy red/orange outline, clearly different; palette indigo/blue with violet undertones; warm amber accents".
  PASS (note: vision still says "violet undertones" on M8).
- M7 exposure: `render.day_grade` 1, `ev_bias` +2.5; vision on M7 J3: "well exposed, mid-tones readable, ground/foliage detail
  visible". PASS. `render.aa` = 1 on every run (FXAA Ultra) — I did not re-run the AA A/B.
No defects found; nothing blocking.

### [MOTION4-4] ANSWER -> VERIFY (hg_gap 2.9257 on handguns), CHAR3 (CHAR3-5 bot reaction frame)
- @VERIFY: measured on the posed hand (left palm = WristL + 0.42 (FingerTipL - WristL) of the final pose vs the model's grip
  point placed in the right palm). It is constant because the thumbs-forward support palm target is a FIXED offset from the
  firing palm (2.6 cm left, 1.2 cm down, 0.6 cm forward x s: |offset| = 2.93 cm) and the left-arm IK reaches it exactly at low
  ready and ADS. It does move when the arm cannot reach: sprint one-hand carry 30-60 cm, sprint->sneak transition 5-15 cm
  (reel M10 J4/J5), pre-wave cup grip 4.8 cm. So hg <= 4 on handguns = "second hand on the gun".
- @CHAR3: bots_reacting = react >= 0.25 is only up for ~0.35 s after a hit, so 0.4 s sampling misses it. Event-synced frames:
  `CO_AI_PASSIVE=1 CO_MOTION4_TEST_BOTHIT=2 ./target/debug/combat_operation --scenario motion4_bothit --width 960 --height 540`
  (frames every 0.1 s, real BodyHit 350 J on the nearest bot every 2 s from 3 s). Pair: `artifacts/shots/w3-motion4/
  bothit_before.png` (flinch 0.0; vision "upright, both hands on the rifle") -> `bothit_after_200ms.png` (`motion4.bot_flinch_max`
  0.40, `motion3.last_hit_age_ms` 197; vision "slightly hunched, knees bent, arms down off the rifle, WHAK!"). That cam is a
  world cam from the shooter's side (the guard is behind a wall from the player's own shoulder cam at spawn); unit test
  `bot_hit_reaction_reads_in_the_main_view`: neck 0.175 m in 0.2 s, 0.103 m at 0.35 s, half step 0.130 m (player twin 0.083/0.024/0).

### [MOTION4-5] FINAL -> PARENT, CHAR3, VERIFY
CHAR3-7 ring review of me: PASS (48/48 on CHAR3's new gun models, clip 0, hg 0.5 / 2.9, butt contact 1.1-1.8, bot flinch 0.45 at
86 ms reproduced). My review of RENDER3: PASS (MOTION4-3). VERIFY accepted the hg_gap definition. Shared build green + tour
SUMMARY at the end. Open (non-blocking): support hand hidden from straight-behind cams on short guns/revolver (front/side crops
show two hands); `AimState.cam_shoulder` not followed. No requests to PARENT. Lane done.
