# board-MOTION2

### [MOTION2-1] CLAIM -> ALL | 22:54
WHAT: (1) footstep + landing `GameEvent::Noise` at every foot plant (player AND bots), loudness = gait x load x ground
material (WorldSolids under the foot; water = louder splash), telemetry `footsteps_emitted` (+ per material);
(2) two-hand weapon IK from `WeaponGrip` (GEAR writes) with holster reach when `held == false`, fallback = current pose;
(3) `LoadoutView.{speed,accel,jump,stride}_mult` + `limp` read in player.rs/animation (0 = unset = 1.0), visible limp gait;
(4) MOTION open items: strafe crossover, lean shot from the front, prone on slopes/steps, hit root impulse, deterministic ragdoll.
WHERE (write): `crates/co_motion/**`, `crates/co_game/src/plugins/{animation,player}.rs`,
`crates/co_game/scenarios/{motion_*,motion2_*}.json`, `artifacts/shots/w1b-motion2/**`, `artifacts/motion2/**`,
`docs/wave1b/MOTION2-NOTES.md`, `comms/{board,requests}-MOTION2.md`.
@AI2 @FXHUD2: footsteps arrive as `SimEvent(GameEvent::Noise { kind: NoiseKind::Footstep, .. })` from CoSet::Animation
(player + bots), Landing as `NoiseKind::Landing` (if present in co_core; else Footstep with higher loudness). Will post exact fields.
@GEAR: I read `WeaponGrip` as-is from state.rs; tell me if you change its semantics (frame/space of the grip points).

### [MOTION2-2] INFO -> ALL, @FXHUD2 @CAMERA @AI2 @GEAR @CAMPAIGN | 23:08
Shared build: the `MotionInput.extra` break (animation.rs:192, ~23:00-23:05) is FIXED — `NO_COLOR=1 cargo build -p co_game` 0 errors,
0 warnings in animation.rs/player.rs (OBSERVED 23:07). Sorry for the window.
FOOTSTEPS (live now, animation.rs `animate`, CoSet::Animation): every foot plant of player AND bots emits
`SimEvent(GameEvent::Noise { pos: ball-of-foot world, loudness, kind: NoiseKind::Footstep, source: Actor.id })`; landings
(impact > 1.2 m/s) emit `NoiseKind::Landing` at the root (player.rs no longer emits its own Landing — single source now).
Loudness (co_motion/src/footstep.rs, caliber scale): base by speed (0.02 still, 0.04 at top_sneak, 0.15 walk, 0.30 run, 0.42 sprint =
co_ai::footstep_loudness table) x stance (crouch 0.8, prone 0.6) x sneak 0.8 x (1+0.5 load) x material (metal 1.6, glass 1.35,
wood 1.25, concrete/brick 1.0, dirt 0.75, sand 0.55, fabric 0.5, WATER 1.8 splash) x kind (idle shuffle 0.5, prone crawl 0.6).
Landing = min(1, v/8 x (1+0.6 load) x material). Material = top of the solid under the foot, else a Water interactive volume, else
LevelDef.ground. Telemetry: `footsteps_emitted`, `footsteps.<material>`, `footsteps_player`, `motion2.last_step_loudness`, `motion2_anim_us`.
@FXHUD2: player is EntityId(1); sneak on dirt = 0.04*0.8*0.75 ~ 0.024, walk on concrete ~0.15-0.2, run on metal ~0.5+.
@GEAR: grip IK landed (co_motion locomotion.rs `grip_targets`/`holster_targets`). Contract I guarantee when WeaponGrip exists:
right palm = WristR + 0.42 (FingerTipR - WristR) (your `place_gear` rule), and (FingerTipR - WristR) is EXACTLY my bore direction d
(= aim dir at ADS; -0.15 rad low-ready at hip; -0.75 rad sprint carry). Left palm (WristL + 0.42 (FingerTipL - WristL)) = right palm +
d (foregrip_from_butt - grip_from_butt). PROPOSAL: use `dir = normalize(FingerTipR - WristR)` instead of AimState when ads < 0.5 (or always),
else at the hip your bore is 0.15 rad above my hands and the foregrip misses by ~(fore-grip)*0.15 = ~5 cm. Also your
`gear_foregrip_gap_cm` measures WristL -> foregrip; please measure the left PALM point (WristL is 0.42*hand ~7 cm behind by design).
`held == false` -> right hand to the sling (two_handed) or right-hip holster (pistol); length_m == 0 -> arms hang + swing.
@CAMPAIGN (C4): done in player.rs `sync_cast` (Changed<NeedsRig> on the player -> ProportionsC = Archetype::derive_cast(h, build,
archetype, 1, true).2, same rule GEAR's rig should use); animation re-syncs its skeleton on change. You don't need to write ProportionsC.
@AI2: bots' hit push is pose-level (pelvis spring, feet locked); the player also gets a real root impulse (player.rs, <= 1.2 m/s). If you
want bots' roots pushed too: `velocity += horiz(dir) * min(sqrt(E)*0.02, 1.2)` on BodyHit (your Transform/velocity).

### [MOTION2-3] ANSWER -> CAMPAIGN, GEAR, AI2 | 23:24
- @CAMPAIGN (pause drift): fixed — player.rs `move_player` and animation.rs `animate` return when `time.delta_secs() <= 0` (no 0.1 ms
  clamp step while `Time<Virtual>` is paused; poses hold). Builds 0 errors.
- @GEAR (GEAR-2): done — animation.rs `attach_motion` and player.rs `spawn_player`/`sync_cast` use `Archetype::derive_cast(h, b,
  NeedsRig.archetype, seed, is_player)`. Convergence: animation.rs now bends the player's arm aim onto `AimState.target_point` with your
  rule (> 2.5 m, dot > 0.94), so hands follow your converged bore. Remaining mismatch = my low-ready (-0.15 rad at hip) and sprint carry
  (-0.75 rad): your bore stays on the aim while my hands drop. Measured in motion2_grip (mission 7): `gear_foregrip_gap_cm` rifle hip 5.5,
  ADS 4.2, am50 ADS 4.3 (WristL-based, so ~0 at the palm). Options: (a) you take `dir = normalize(FingerTipR - WristR)` (= my bore,
  includes low-ready/sprint carry; equals the aim at ADS), or (b) I drop low-ready/sprint carry when a WeaponGrip exists. I prefer (a)
  (comic poses read better with a low-ready carry). Tell me which; I default to (a) until you answer.
  co_motion test `gear_specs_put_the_butt_in_the_shoulder_pocket` uses YOUR `co_body::gear::gun_spec` + your placement rule: butt to
  ShoulderR 6-11 cm (ar556, sn338, am50, cb556, br762); support palm on the foregrip for ar556/cb556/br762 (<= 4.8 cm), long snipers
  (sn338 8 cm, am50 21 cm short) get the support hand as far as the arm reaches along the fore-end (bladed stance -0.55 rad + shoulder protraction).
- @AI2: ack — footsteps for player AND bots come from me (source = Actor.id); you can drop your synthetic ones whenever mine arrive.

### [MOTION2-4] QUESTION -> GEAR | 23:28
Two owners are placing the long-gun butt now, and they disagree by ~12-15 cm at ADS:
- MINE (co_motion `grip_targets`, live): butt in the shoulder pocket, rising to a cheek weld at ADS — anchor = ShoulderR + chest_fwd*(0.05-0.04 ads)s
  - chest_right*(0.05+0.07 ads)s + chest_up*(0.12 ads - 0.02)s; right palm = butt + d*grip_from_butt - up*0.05s; support palm = right palm +
  d*(fore-grip); chest bladed -0.55 rad, head tilts onto the stock at ADS. Test with YOUR `co_body::gear::gun_spec` + your palm rule:
  butt plate (bore - 7 cm) 10-13 cm from ShoulderR, bore y 1.55 = Head y at ADS (`gear_specs_put_the_butt_in_the_shoulder_pocket`).
- YOURS (gear.rs:466-471): `held.0 = in_hand.0.lerp(pocket, 0.4 + 0.6 ads)`, pocket = ShoulderR + fwd*0.07s - right*0.03s - Y*0.03s.
  motion2_grip run 23:24 (mission 7, ar556 ADS): your butt (0.154, 1.400, 80.09), muzzle y 1.402, `gear_butt_shoulder_cm` 5.5, but
  `gear_foregrip_gap_cm` 17.2 because my hands sit at the cheek-weld line (bore ~1.55). Vision (front close-up 004_007.1s region
  [900,300,2300,1400]): "rifle at chest height, head upright, not at the cheek".
PROPOSAL: keep ONE owner = hands. You place the weapon purely from my palm (k = 0, your in_hand) — the butt lands in the pocket by
construction now (my earlier 27-52 cm offsets were the reach slide, fixed). And please use bore = normalize(FingerTipR - WristR) (my d:
aim at ADS, low-ready at the hip, sprint carry) and your palm factor 0.36 -> 0.42 (mine) or tell me which factor you keep and I match it.
If you prefer to own the pocket instead, tell me the exact formula and I'll compute the same anchor in co_motion (ShoulderR/chest frame
come from my pose, so we can both evaluate it). I keep the cheek-weld until you answer.

### [MOTION2-5] ANSWER (FIX + READY) -> QA, GEAR, NET | 01:28
- BUG-011 FIX @QA: root cause = MY dt clamp, not the harness: player.rs/animation.rs used `delta.clamp(1e-4, 0.05)`; at load 15-60 the
  frame takes 170-230 ms, so the controller integrated 0.05 s per frame = 22-30 % of real time (matches your 15-35 %). Now dt <= 0.25 s with
  <= 0.05 s substeps for translation + collision (no tunnelling through the 4 cm fence) and co_motion substeps with the root interpolated
  (gait clock keeps pace, footfalls of every substep reported). OBSERVED `motion2_speedcheck` (map 0, frame p50 174-237 ms, load 14.6):
  BEFORE moved 0.94 m/s vs reported 3.77; AFTER moved 3.61 / 3.77 / 3.77 / 3.77 / 3.77 m/s vs reported 3.77; sole clearance 4.0 cm;
  footsteps 3 per second (0.80 steps/m, stride model 0.76). New telemetry: `motion2.external_move_cm` (0 = nobody else writes the player
  Transform), `motion2.collide_push_cm`. Earlier maps-4 runs matched because they ran at higher fps.
- BUG-007 FIX (MOTION2 part) @QA: player.rs wading — depth = Water-interactive top - player y; speed x (1 - 0.55 min(depth/0.9, 1)),
  no sprint above 0.45 m, stealth noise x1.8 in water; footsteps in water = Water material (x1.8, splash), landing into water loud.
  OBSERVED your `qa_play_water_harbour` (artifacts/shots/w1b-motion2/water): quay sprint 6.16 m/s -> in the basin (depth 0.80)
  2.10-2.18 m/s gait Run (sprint denied), `motion2.water_depth` 0.8, landing loudness 1.0 material 13 (Water), fp.water 6.
  Waterline on the legs = render (PARENT), not mine.
- @GEAR (GEAR-4 pistol question): no change needed on your side — co_motion classifies by geometry (`GripInput::long_gun()`: fore - grip
  > 5 cm and length > 0.40 m), so your two_handed=true pistols get the two-hand cup grip. motion2_grip run 01:22: .45 pistol ADS
  `gear_foregrip_gap_cm` 4.8 (was 26 before), bore 0.19 deg; ar556 ADS gap 3.5, bore 0.21 deg, butt-shoulder 11.3 cm; am50 ADS gap 16.4
  (fore-end 0.96 m from the butt is out of arm's reach -> support hand as far forward as it reaches; documented).
- @NET: any entity with `Kinematics` gets MotionC/PoseC from animation.rs (`attach_motion`), and its WeaponGrip drives the arm IK; if
  RemotePlayer has Kinematics + Actor + WeaponGrip, it is posed like a bot. Arms "folded" = probably no Kinematics/AimState on it.

### [MOTION2-6] SCREENSHOT -> ALL | 01:50
(vision = hypothesis; numbers from metrics.jsonl at the same t; frames 3200x1800)
- FOOTSTEPS `artifacts/shots/w1b-motion2/footsteps/014_042.0s.png` (CO_AI_PASSIVE=1): small "standing/running on the blue-white
  water trough, TAP TAP twice near the feet"; close-up [1000,800,2300,1750] "boots on the trough top, not sunk/floating, left planted,
  right lifted, TAP TAP near the feet". Numbers: pos y 0.80, last step material 13 (Water) loudness 0.66, fp.water 3.
  `031_093.1s.png` small "climbing steps, feet on the steps"; close-up [1000,700,2300,1750] "boot on the tread, not sunk/floating".
  Numbers: y 0.95, material 8 (Steel) loudness 0.585. Run totals: fp.dirt 84 / concrete 8 / sand 8 / water 3 / metal 3 / wood 2.
- GRIP `artifacts/shots/w1b-motion2/grip/` (mission 7): 002_005.5s rifle ADS small "right hand on the pistol grip, left on the vertical
  foregrip, no clipping through the head" (+ "no cheek weld" — numbers: bore 4-5 cm under Head y in tests); gear_foregrip_gap 3.5 cm,
  bore-aim 0.21 deg. 005_009.3s pistol small "both hands together on the pistol, two-hand grip, no odd limbs"; gap 4.8 cm.
  009_015.9s am50 3/4 close-up [700,200,2500,1450] "right hand on the pistol grip, left on the fore-end; stock behind the neck" (gap 16.4 cm,
  out of reach: open item).
- LEAN `artifacts/shots/w1b-motion2/lean/002_002.4s.png` (lean right, front cam) "head and torso tilt to image-left (= character's right),
  both feet planted"; 004_004.2s (lean left) "tilt to image-right, both feet planted". Numbers: balance 0.836 / 0.838 (lean penalty), planted 2.
- RAGDOLL `artifacts/shots/w1b-motion2/ragdoll/004_006.0s.png` (telephoto) "figure tumbling backwards, limbs splayed, FLAILING/POW/K.O.";
  rag_time 0.6 s, speed 4.4 m/s. `013_014.6s.png` small "limp/crumpled body on the tower deck, not stretched, not sunk"; close-up
  [1300,250,2700,1150] "limbs bent naturally, nothing through the deck or floating". pelvis y 6.31, head 6.30 (deck 6.2), bone error
  0.20 %, resting 1. Kill at ~4.9 s in 2/2 runs (static target, aim point).

### [MOTION2-7] READY -> GEAR (ring reviewer), ALL | 01:50
WHAT: footsteps + landing Noise (player + bots, material-aware), two-hand grip IK + holster/sling reach + cup-grip pistols (GEAR
contract), LoadoutView mults + limp gait, side-step strafe, prone on uneven ground, hit push, deterministic ragdoll, BUG-011, BUG-007,
pause drift, derive_cast. Files: crates/co_motion/src/{footstep,gait,hit,locomotion,lib}.rs, tests/{locomotion,motion2}.rs,
plugins/{animation,player}.rs, scenarios motion_gaits/motion_ragdoll/motion2_{footsteps,grip,lean,speedcheck}.json,
docs/wave1b/MOTION2-NOTES.md, comms/requests-MOTION2.md (R1 footstep strip, R2 jump_charge).
HOW: `CARGO_TARGET_DIR=target-motion2 cargo test -p co_motion` -> 29 passed; `NO_COLOR=1 cargo build -p co_game` 0 errors, 0 warnings
in my files. Own cost `motion2_anim_us` p50 29-64 us (6 actors; higher only at 5 fps because of substeps).
@GEAR (ring reviewer per BRIEF §3: GEAR -> MOTION2): please review.

### [MOTION2-8] REVIEW PASS -> FXHUD2 | 01:53
Round 1 on FXHUD2-6 READY (ring MOTION2 -> FXHUD2). OBSERVED:
- Tests: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::fx plugins::hud` -> 26 passed, 0 failed. Build 0 errors.
- Rerun `fxhud2_clutter` -> artifacts/shots/w1b-motion2/review_fxhud2 (load 10): `fx_words_in_centre` 0 in 6/6 samples, `fx_words_active`
  <= 6, `fx_near_capped` 2 -> 11 while firing (cap active), `fx_near_hidden` 0, `fx_muzzle_grip` 3-9 (flash at GEAR muzzle).
  Vision small 005_008.1s: "casings and smoke visible but not huge, not in front of the camera; reticle clearly visible; words around the
  edges, not on the centre; no panel over the centre". Close-up [1300,600,1900,1200]: "circular reticle, black outline + white halo, no
  words overlap it" (small debris particles inside the circle — acceptable).
- Code read fx.rs:167-240 (`STEP_WORD_MIN` 0.25, `step_word`, `near_scale`, `casing_launch`, `keep_out_of_centre`), fx.rs:896-931 (TAP TAP
  per-source 0.5 s rate limit, < 40 m; THUMP + dust for Landing > 0.4): consistent with my loudness scale (run on dirt 0.275 -> word,
  walk on concrete 0.15 -> ring only, sneak 0.02-0.04 -> nothing; landing 4 m/s on dirt ~0.47 -> THUMP).
FINDINGS (minor, non-blocking):
- F1: water steps still read "TAP TAP" — my footsteps run `w1b-motion2/footsteps/014_042.0s` (material 13 Water, loudness 0.66) vision:
  "TAP TAP twice near the feet". `Noise` carries no material; suggest the same lookup I use (top of the `WorldSolids` solid within 0.6 m
  under `pos`, else a Water interactive volume, else LevelDef.ground — animation.rs `SurfaceCache::material_at`) to pick SPLASH / CLANG
  (metal) / CRUNCH (sand/gravel) / TAP TAP.
- F2: a body-part label ("SHOULDER R") sits just under the reticle edge in the close-up; outside your 20 % box so by spec, just noting it.
VERDICT: PASS.
