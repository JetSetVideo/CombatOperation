# MOTION3 — wave 2 notes (Stunt specialist + Programmer #1)

Takes over MOTION2 (docs/wave1b/MOTION2-NOTES.md). Files: `crates/co_motion/**`, `plugins/animation.rs`, `plugins/player.rs`
(unchanged this wave), scenarios `motion3_{poses,sprint,flinch,hits,down,idle}`. Fixes F8 (poses) and F10 (body reactions).

## What was built (file anchors)
- `co_motion/src/react.rs` (new): `shot_momentum(Caliber)` (mass x v x pellets, N s), `Recoil` critically damped spring
  (exact `crit_step`, w = 30: peak 33 ms after the shot, ~14 % left at 150 ms), `idle_shift(t, seed)` (weight-side plateaus,
  breath, look-around), constants `ROCK/BACK/RISE_*`, `SHOULDER_HOLD` 0.8 s.
- `co_motion/src/hit.rs`: flinch envelope (crit spring w 14: peak 71 ms, 94 % at 100 ms, gone by ~0.4 s) along the shot, head
  snap (w 20; Head 0.35-0.8 rad, Neck 0.25-0.5, body hits a nod), catch-step request above 0.6 m/s impulse (`CATCH_STEP_V`).
- `co_motion/src/locomotion.rs::step`: pose-level aim blend `pose_ads = max(ads, shoulder) x (1 - 0.6 flinch)` (firing from the
  hip still shoulders the gun for 0.8 s); low ready (long gun bore -0.48 rad + 0.35 x pitch, butt tucked in the pocket, support
  palm on the fore-end; pistol two-handed in front of the right hip (J10 compressed low ready, readable from the shoulder
  cam), muzzle -0.62 rad, support hand cupping);
  cheek weld at ADS/firing (butt anchored 17 cm behind the right eye along the bore, bore 5 cm under it, head nods 0.44 rad and
  rolls 0.26 rad onto the comb, firing shoulder shrugs 5 cm); pistol isosceles (palm on the eye line, firing arm 93 %
  extended, centred, support hand cups); sprint (+0.36 rad trunk lean, +0.14 m swing-foot lift = knee drive, long gun at port
  arms: butt at the right hip, muzzle up-left 49 deg off the aim; pistol one-hand carry 50 deg down, support arm pumps);
  flinch (torso 0.30 rad x flinch along the shot, roll from side hits, knee dip 5 cm, weapon dip 0.35 rad), head snap, catch
  step (one foot steps 12-22 cm along the shot for 0.7 s then recovers), recoil (chest rock 0.06 rad, ShoulderR kick, hands
  back 3.5 cm, muzzle rise 0.09/0.05 rad per unit), weight-shifted idle (pelvis +-4.5 cm over one leg, free hip drops 2.5 cm,
  spine counter-tilt, breathing 6 mm, NPC look-around; off when moving/aiming/firing/staggered). New: `MotionState::
  apply_shot(momentum)`, `MotionExtra.npc`, outputs `pose_ads`, `bore`, `eye`.
- `co_motion/src/ragdoll.rs`: "draped" bodies (pelvis > 0.4 m above the floor and not lying on a box top): no static friction,
  8 m/s2 slide-off push away from the nearest collider, never declared at rest -> bodies slide off troughs/sandbags/crates.
- `plugins/animation.rs`: `ShotFired { shooter }` -> `apply_shot(shot_momentum(caliber))`; idle seed = frac(id x 0.618); QA hook
  `CO_MOTION3_TEST_HIT=1` (real `BodyHit`s on the player every 2 s from 3 s: chest 1700 J front, head 450 J, arm 800 J, thigh 900 J);
  telemetry below. Contract with CHAR2 unchanged (palm = Wrist + 0.42 hand, bore = FingerTipR - WristR); CHAR2 now follows the hand
  axis at any angle (CHAR2-4).

## Telemetry (`motion3.*`)
Player: `trunk_lean_deg`, `thigh_max_deg`, `bore_pitch_deg`, `pose_ads`, `shoulder`, `recoil`, `flinch`, `sprint`,
`palm_eye_dy_cm/dx_cm`, `arm_ext_r/l`, `last_recoil_amp`. Any actor: `hits_routed`, `headshots_routed`, `shots_recoiled`,
`flinch_onset_ms`, `flinch_fast` (<= 100 ms) / `flinch_slow`, `headsnap_peak_deg`, `last_hit_age_ms`, `last_victim_flinch`,
`last_victim_snap_deg`, `last_victim_player`. Ragdolls: `rag_pelvis_h_max` (pelvis over its support, ragdolls older than 2 s),
`rag_grounded_min_s` (shortest continuous pelvis < 0.4 m among ragdolls older than 6 s). Bots: `bot_idle_shift_cm`, `bots_idle_shifting`.

## Tests (`CARGO_TARGET_DIR=target-motion3 cargo test -p co_motion` -> 43 passed: 5 unit + 11 + 12 + 11 motion3 + 4 ragdoll)
New `tests/motion3.rs` + `react.rs` unit tests. Numbers (`-- --nocapture`):
- low ready: rifle muzzle 27.7 deg down, support palm on the fore-end (0.280 m along the bore); pistol 35.7 deg down, gun hand
  0.155 m right (outside the hip line), hands 4.8 cm apart (cup), arm extension 0.84; GEAR specs at low ready: left palm-foregrip 3.0-4.7 cm (all 5 long guns).
- hip fire 5.56 after 0.3 s: pose_ads 0.99, bore-aim 0.5 deg, butt plate-ShoulderR 0.152 m, eye-bore 8.4 cm, support palm 0.280 m.
- pistol ADS: arm extension R 0.93 / L 0.92, palm centred (x 0.000), elbows on their own sides, bore-aim 0.00 deg.
- sprint 6.2 m/s: trunk lean 20.2 deg (run 4.5), thigh max 90.5 deg (run 60.2), port arms bore 49 deg off the aim, both hands on.
- flinch: chest 1700 J -> chest/neck 0.16 m at 50 ms, 0.18 m at 100 ms, 0 at 1.5 s; 9 mm arm 350 J -> 0.032 m at 100 ms;
  headshot 450 J -> head axis 34.7 deg at 50 ms, 26.7 deg at 100 ms, 0 at 1.5 s. Catch step 2500 J: foot 0.198 m, back to 0.000.
- recoil (shoulder + head peak): 9 mm 0.047 m, 5.56 0.059 m, .357 0.071 m, all at 33 ms, 14 % left at 150 ms; muzzle rise
  3.8 / 2.7 / 5.8 deg. Full-auto 5.56 12 rds/s: amplitude <= 1.25, returns to 0.
- bot idle 20 s: pelvis sway 0.090 m, neck breathing 0.012 m, knee-angle asymmetry 12.3 deg, feet drift 0.0000; ADS freezes it.
- ragdolls: flat 1700 J / side 500 J / deck 3000 J: pelvis < 0.4 m from 0.27-0.32 s, grounded 8.7 s; draped over a 0.8 m trough /
  0.7 m sandbags / 1.0 m crate: on the floor at 1.1 / 1.95 / 1.43 s, grounded 8.0-8.9 s, bone error <= 0.40 %.

## Game evidence (closure tests; frames during the wave, swarm load 13-27: frame times are NOT perf evidence)
| F | Before (V1) | After | Numbers (same frame) |
|---|---|---|---|
| F8 pistol in hand idle | `docs/jury/V1/inputs/full/M10_J4.png`, `M6_J3.png` (hands empty), `full/M5_J4.png` (one-handed, J10) | `artifacts/shots/w2-motion3/poses/001_002.2s.png` (shoulder cam): "pistol visible in the right hand, beside / in front of the right hip" (the cupping left hand is hidden by the body from behind) | two-hand compressed low ready: left palm 5.2 cm from the grip (CHAR2 cup hand), gun 12.9 cm right of the eye line, bore 36.8 deg down, arm ext 0.78 |
| F8 pistol isosceles | `features/grip_front_3.png` (arms collapsed, gun at chest) | `poses/004_006.3s.png` [1000,200,2300,1500]: "both arms extended forward, pistol about eye height, no arm across the chest" | palm 7.3 cm under the eye, 0.3 cm lateral, arm ext 0.93/0.92, bore-aim 0.26 deg |
| F8 rifle shouldered when firing | `full/M7_J6.png` (unshouldered hip fire) | `poses/007_011.2s.png` side cam [900,200,2500,1500]: "stock against the shoulder, head down on the stock (cheek weld), support hand on the handguard" | pose_ads 1.0, GEAR bore-aim 2.0 deg, foregrip gap 3.5 cm, palm 10.6 cm under the eye |
| F8 rifle low ready | - | `poses/005_009.6s.png` | bore 27 deg down, foregrip gap 3.5 cm, weapon held (`motion2.grip` 1, hold > 0.9) in 147/152 frames of poses/sprint/flinch/down; the other 5 = the scripted rifle -> pistol switch in `motion3_sprint` (grip 3 = in transit) and 1 warm-up frame |
| F8/F10 sprint | `full/M0_J5.png` (jog, no lean) | `sprint/010_004.0s.png` [450,300,1450,1450]: "torso pitched forward, knee to hip height, rifle two-handed across the chest, muzzle up, stock at the right hip" | trunk lean 17.2 deg, thigh 72.6 deg, GEAR bore-aim 48 deg |
| F10 flinch (player, event-synced) | `full/M6_J7.png` (no flinch) | `flinch/024_003.8s.png` (before hit) -> `flinch/025_003.9s.png` 60 ms after a chest BodyHit [900,250,1750,1440]: "leaning backward, knees bent, reacting to the hit" | flinch 1.02, trunk lean +0.9 -> -9.8 deg; onset 49 ms; 4/4 hits `flinch_fast` (onset 48-51 ms) |
| F10 head snap | - | `flinch/045_005.9s.png` (62 ms after a Head BodyHit) [900,150,1750,900]: "head snapped back ~30-45 deg" | snap 29.9 deg |
| F10 bot flinch (real bullets) | - | `hits/` (tower sniper) and `down/` (guard) | sniper onset 92 ms (`flinch_fast`), guard 4/4 fast (2nd down run), `flinch_slow` 0 in every run; hits after death go to the ragdoll |
| F10 ragdoll stays down | `full/M10_J7.png` (no body visible) | `down/012_026.0s.png` [950,650,1750,1300]: "supine, twisted, fully in contact with the ground" | pelvis 0.11 m over the floor, `rag_grounded_min_s` 21.7 s, `rag_pelvis_h_max` 0.11 |
| F10 visible fall | - | `hits/016_007.2s.png`..`018` (sniper falls off the tower deck edge), rest at pelvis 0.11 m | grounded 8.4 s at the end, bone error <= 0.34 % |
| F10 bot idle | `features/body_lineup_2.png` (rigid) | `idle/003_006.0s.png`: "hips shifted, weight on one leg, other knee flexed — contrapposto-like idle" | `bot_idle_shift_cm` 4.5 (3-4 bots shifting) |

Draped-body fix: before the fix the guard in `motion3_down` hung over the water trough (vision: "draped over the trough edge, legs
dangling"; pelvis 0.54 m over the floor); after it he slides off: pelvis 0.11 m.
Own cost `motion2_anim_us` p50 32-93 us / p95 50-200 us (6 actors incl. substeps under load).

## How to see it
`./target/debug/combat_operation --scenario motion3_poses` (mission 7: pistol low ready shoulder + front cams, isosceles, rifle low
ready, hip fire -> shouldered side cam); `motion3_sprint` (side cam, rifle then pistol); `CO_AI_PASSIVE=1 CO_MOTION3_TEST_HIT=1
... --scenario motion3_flinch --width 1280 --height 720` (pick frames by `motion3.last_hit_age_ms`); `motion3_hits` (tower sniper,
telephoto then tower cam); `motion3_down` (kill the guard, high cam on the body); `CO_AI_PASSIVE=1 ... --scenario motion3_idle`.
Summaries: `python3 artifacts/motion2/summ.py <metrics.jsonl> motion3.`.

## Open items
- Vision on 3/4 front views reads the isosceles pistol "beside the face" (perspective); numbers say centred (0.3 cm).
- Compact SMGs (no fore-grip > 5 cm) use the pistol rules (one-hand low ready). GEAR could give them a fore-grip.
- Bots die where TACTICS posts them: tower bodies fall off the deck edge (a real fall, ends grounded). Ragdoll vs thin (4 cm) walls can
  tunnel at high speed (bone error peaked 15.9 % once mid-fall at the tower cabin, 0.15 % at rest).
- `AimState.cam_shoulder` not followed (weapon stays right-handed).
