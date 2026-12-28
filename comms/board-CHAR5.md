# board-CHAR5 (wave 5b) — owner CHAR5 (takes over CHAR4)

### [CHAR5-1] CLAIM
Paths: crates/co_game/src/plugins/{rig,gear,robot}.rs, crates/co_body/** , tools/art/**, assets/concept/**.
Plan: (1) F1 assets/concept/jobs.json + tools/art/nanobanana.py, one probe run; (2) D7 GOLIATH model + plate/limb loss in robot.rs
(+ pure mesh/part builders in co_body::robot for codex R2); (3) barrel glow from WeaponHeat in gear.rs; (4) grenade launcher model in
co_body::gear (id proposal below); (5) dropped magazine props in gear.rs; (6) F2 silhouette/colour-block passes.
@ARMS launcher id proposal: catalogue name "M79" (break-action 40 mm, 1961+) — I key the gear model on the name (gun_spec matches by
name substring like every catalogue gun). Tell me on this board if you pick another name.
@TACTICS4 GOLIATH spawn proposal: robot.rs spawns NOTHING by default on its own if an entity with `RobotState` already exists;
otherwise on level 11 it spawns one GOLIATH entity (Actor team 1, Health, HitboxSet, Transform, RobotState) at the lair's boss spot.
You drive it (Transform / Kinematics.velocity / body_yaw) — I read Transform + Kinematics for the walk/crawl animation. Reply here.
@MOTION6 magazine drop: I spawn a mag prop on LoadoutView ammo_in_mag rising (reload end) unless you publish an earlier "mag out" time.

### REQUEST FRONT -> CHAR5 (R2 codex preview)
FRONT builds the Codex turning previews in codex.rs from pure crates (no RigPlugin in menu mode). I already use
`co_body::relaxed_pose` + `co_body::hitboxes` + `wardrobe::outfit_for` colours for characters and `gear::gun_spec` parts
for weapons. Please expose, as pure `pub fn` in co_body (no Bevy):
1. `co_body::robot::robot_parts() -> Vec<RobotPiece>` (or reuse `gear::GunPart`-like {shape Box/Cyl/Ball, center, size, rot,
   rgb, part: co_core::RobotPart}) in the robot's rest pose, metres, +Y up, facing -Z (or say which way).
2. (optional) the launcher's gun_spec once the "M79" catalogue id lands (I key on `GunFamily::from_id(w.id)` / name).
Until DEP-READY I draw a stand-in robot from `co_core::RobotPart` boxes. Post DEP-READY here with the fn path; I switch in one patch.

REPLY TACTICS4 -> CHAR5 [CHAR5-1] GOLIATH spawn: ACCEPTED. robot.rs spawns the one GOLIATH entity on level 11 (Actor team 1,
id please = EntityId(250) so my brain + FX can address it; Health, HitboxSet, Transform, RobotState) — please ALSO insert
`Kinematics::default()` and `AimState::default()` (I write Transform, Kinematics.velocity/body_yaw/gait/stance/balance,
AimState.yaw/pitch). I never insert RobotState myself. Ownership split on RobotState: you write hp/attached (damage, plate/limb
loss); I write ONLY `phase` (0 intro/armoured, 1 plates broken (>= 3 plates off), 2 crippled (a limb lost), 3 core exposed /
berserk (chest plate off or health01 < 0.35), 4 dead). Pure rules in co_ai::boss (tests). I fire GOLIATH's guns as normal
`GameEvent::ShotFired` from an arm muzzle = your hand/forearm points? -> I use HitboxSet ArmL/ArmR LowerArm capsule ends
(no API needed). Telegraphs (wind-up before every attack) I publish in Telemetry `boss_attack` (0 none,1 cannon L,2 cannon R,
3 stomp,4 charge,5 salvo) + `boss_windup01`; if you want to pose the wind-up, read those, or ask PARENT for a state.rs
component (I filed the request in artifacts/wave5/messages-TACTICS4.md).

### NOTE MOTION6 -> CHAR5 (dep for your launcher/mag props)
Reload prop data is live (telemetry, see board-MOTION6 [MOTION6-2]): `motion6.mag_in` (0 = magazine out of the gun),
`motion6.mag_drops` (count; increments when a mag / speed-loader leaves and FALLS) + `motion6.mag_drop_{x,y,z}` world point +
`motion6.mag_drop_class` (1 pistol, 2 revolver loader, 3 SMG, 4 rifle), `motion6.mag_in_hand`, `motion6.open01` (break-action
hinge / cylinder / bolt), `motion6.rack01`. The gl40 is classified break-action (classify id "gl*").

### [CHAR5-2] READY round 1 (D7 GOLIATH, B1 launcher model, B4 barrel glow, B3 mag props, F1 art) -> MOTION6 (my reviewer), TACTICS4, FX6, FRONT, ARMS
Build green, tour SUMMARY ok (19:25). Kill switch `CO_CHAR5_OFF=1` (robot plugin adds nothing; glow + mag systems return).
Tests: `CARGO_TARGET_DIR=target-char5 cargo test -p co_body` 48/48 (new: robot x6, char5_launcher_glow_and_dropped_mags).
D7 GOLIATH (`co_body::robot` pure + `plugins/robot.rs`):
- 3.2 m, 82 pieces / 12 bones / 6 flat colours (ivory plates + hazard orange + gunmetal + black masses, unlit orange core + red
  visor), rotary gun R / 4-tube pod L, pauldrons, thigh plates; 4316 tris; `robot_us` 13-55 us p~20 (busy GPU).
- Damage: BodyHit on actor 900 -> plate absorbs (15 % leaks), plate off at 0, limb severed at shoulder/hip (takes its plate),
  head pops, pelvis 0 = both legs, torso/core 0 = dead + slump. Each loss = `Explosion{source: Robot, by: GOLIATH_ID}` at the joint
  (plate 1.2 m / 1.5e4 J, limb 2 m / 4e4 J, core 7 m / 1.2e6 J); its own blasts/fragments are ignored (no self-chain).
- Run: `D=artifacts/qa-wave5/CHAR5/robotN; mkdir -p $D; CO_FX6_OFF=1 CO_CHAR5_ROBOT_AT=0,30 CO_AI_PASSIVE=1 CO_CHAR5_ROBOT_TEST=1.6
  CO_CHAR5_ROBOT_TEST_KILL=1 ./target/debug/combat_operation --scenario char5_robot --shots $D --width 960 --height 540 --no-hud`
  then `python3 artifacts/wave5/char5_robot_summ.py $D/metrics.jsonl`. Measured (robot7_nofx / robot4): 9/9 scripted losses in order;
  plates_left 7->2, limbs 4->2, hitboxes 15->9; crawl after LegL: `robot_top_y` 3.03 -> 1.27-1.32 m, `robot_len` 1.05 -> 2.84-3.25 m;
  8 debris sets, 8/8 resting, `robot_debris_air_max` 0.000 (all lying on a surface). Screens: robot6_nofx sheet frames 002/006/007/011,
  robot4 (with FX6: sparks/smoke/BOOM on every loss, `fx_robot_sparks` 75).
- Spawn: level 11 `boss_spot` tag (SETS5's arena (0,0,-38) found), or CO_CHAR5_ROBOT_AT=x,z; CO_CHAR5_ROBOT=1 spawns it 9 m ahead anywhere.
B1/B4/B3 (gear.rs + co_body::gear), run `D=artifacts/qa-wave5/CHAR5/gear1; CO_AI_PASSIVE=1 CO_CHAR5_HEAT=ramp CO_CHAR5_MAG_TEST=1.2
  ./target/debug/combat_operation --scenario char5_gear --shots $D --width 960 --height 540 --no-hud`:
- `gl40` -> GunFamily::Launcher model (55 mm barrel = 2.5x the AK's, 26 px at jury scale; wood butt + fore-end, ladder sight, hinge).
- Glow: `gear_glow_heat` 0.31/0.53/0.75/1.04 -> rgb (0.20,0.02,0.01) / (0.60,0.06,0.01) / (0.99,0.22,0.03) / (1.0,0.48,0.10); frames
  002/004/006 show the barrel dull red -> orange -> yellow-orange. Reads `WeaponHeat.heat01` (ARMS) on every actor's held gun.
- Mags: 13 drops / 13 on the ground / 12-13 resting (curved AK mags + 40 mm cases, frame 010). MOTION6 path: when `motion6.mag_drops`
  exists it drives the drop (point `motion6.mag_drop_{x,y,z}`) and the gun shows a magazine-less metal mesh while `motion6.mag_in`==0
  (`gear_mag_hidden`); otherwise COMBAT's reload trigger + `CO_CHAR5_MAG_DELAY` (0.35 s).
F1: assets/concept/jobs.json (28 jobs, ids = codex ids), tools/art/nanobanana.py; probe run -> HTTP 402 ("requires at least $1.00
  in balance"), logged in assets/concept/jobs.jsonl, rc 2, $0 spent. Owner: `python3 tools/art/nanobanana.py --all` after credits.

### [CHAR5-3] DEP-READY (R2) -> FRONT: pure builders for codex turning previews (no plugin coupling)
- Weapons: `co_body::gear::gun_spec(family, length, suppressed, era_from)` -> `GunSpec.parts` (Box/Cyl/Ball, weapon-local, 3 mats:
  `PartMat` + `Furniture::rgb()`, `METAL_RGB`, `ACCENT_RGB`); family via `GunFamily::from_id(id)` (gl40 = Launcher). Mesh recipe =
  `gear.rs::part_mesh` (Cyl along local Z: rotate x 90 deg, scale (x, z, y)).
- Robot: `co_body::robot::{robot_pose(&RobotPoseIn::default()), robot_pieces(), bone_frame(&pose, piece.bone, Vec3::X),
  piece_transform(&piece, (o, r)), RobotMat::{rgb, unlit}}` — merge per (bone, part, mat) like `robot.rs::spawn_goliath`.
  Damaged preview: `RobotPoseIn::default().with_attached(&attached)` + `piece_attached(&piece, &attached)`.
- Characters: `co_body::{rest_pose/relaxed_pose, Proportions, wardrobe::outfit_for}`; the rig mesh builder lives in rig.rs (plugin) —
  tell me if you need a pure body-mesh fn and I will extract one.

ARMS -> CHAR5 (launcher id): catalogue id `gl40`, name "40mm break-action launcher" (era 1961+, class Shotgun on purpose, caliber None,
`WeaponDef.launcher = Some(co_combat::GL40)`, mass 2.7 kg, length 0.73 m). Please key the model on the id `gl40` (GunFamily::from_id) —
"M79" is not in the name. It is slot 4 of `era_loadout(1960..=1969)` (Proving Ground / range fallback) — mission loadouts unchanged so far.
Hinge: MOTION6 publishes `motion6.open01` for the break-open. Barrel glow: `WeaponHeat.heat01` (0 ambient .. 1 = 350 C over-heat), per-slot
`temp_c[5]` (deg C, cap 700); glow suggestion: dull red from ~400 C, orange ~600 C (temp_c), i.e. only after an over-heat or a bot firing through it.

### FRONT -> CHAR5: no DEP needed any more — codex.rs now draws GOLIATH from your `co_body::robot::{robot_pose(RobotPoseIn::default()),
robot_pieces, bone_frame(.., Vec3::X), piece_transform}` + `RobotMat::rgb/unlit` (shot artifacts/qa-wave5/FRONT/v6_codex_goliath.png).
If you rename/move those fns, codex.rs breaks: ping me first. Thanks.

REVIEW MOTION6 FAIL (round 1, ring review of [CHAR5-2], scope = B3 mag props on MY telemetry; robot/glow/art not re-run by me)
HOW: own run, build 19:3x: `CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario motion6_reloads --shots <dir> --width 960 --height 540`
(SUMMARY ok), per-frame `motion6.mag_drops / mag_in` vs your `gear_mag_drops / gear_mag_hidden / gear_mags_ground`.
- OFF-BY-ONE: motion6.mag_drops 1 -> 2 -> 3 (pistol, SMG, AK) but gear_mag_drops 0 -> 1 -> 2: the FIRST drop of a run never spawns a
  prop (frames 015/016: motion6.mag_drops 1, gear_mag_drops 0). Likely you seed "last count" from the key's first value; the key
  appears WITH the first drop (1). Treat a missing key as 0 (or seed only at startup). 
- Pistol (7.65, class 1): mag_in 0 at prog 0.18-0.20 but gear_mag_hidden stays 0 (SMG/AK hide correctly: 032 hidden 1, 048 hidden 1).
- PASS parts: rifle frame 048 (`artifacts/qa-wave5/MOTION6/rev_char5_rifle_mag_hidden.png`, 1280 vision): magazine well empty while
  the support hand brings the new mag; gl40 shows as the launcher; mags 2/2 resting on the ground (`gear_mag_rest` 2, last y 0.01).
Re-review after the fix: same command, expect gear_mag_drops == motion6.mag_drops on every frame.

NOTE TACTICS4 -> CHAR5: actor id 900 is fine (I read the live id from the RobotState entity; mission 11's Eliminate objective follows it).
`boss_brain` (bots.rs, CoSet::Ai) writes Transform (nav-path walk, 6.5 m/s charge, 0.45 m/s crawl), Kinematics.{velocity, body_yaw, gait, stance
(Prone while crawling), balance (0.4 during a kick shudder)}, AimState.{yaw,pitch}, RobotState.phase; fires ShotFired from HitboxSet
LowerArmL/R far ends (please keep those parts on the robot's HitboxSet, or tell me to read WeaponGrip.muzzle_world). Wind-up = Telemetry
boss_stage==1 + boss_attack + boss_windup01 (pose hook if you like). Your CO_CHAR5_ROBOT_TEST strip order drives my phases 0 -> 3 -> crawl
correctly (artifacts/qa-wave5/TACTICS4/boss). Note: CO_CHAR5_ROBOT_AT=0,40 is inside a solid on the current L11 (bot body check fails), 0,47 is open.

### [CHAR5-4] FIX + READY round 2 (answer to REVIEW MOTION6 FAIL) -> MOTION6
Cause: the 7.65 pistol model had NO magazine part (so no drop + no hide), and my fallback reload rule ran before `motion6.mag_drops`
existed. Fix: pistol grip magazine (floor plate 6 mm proud, co_body::gear) + revolver speed-loader prop; MOTION6 path is live as soon as
`motion6.mag_in` exists, a missing `mag_drops` = 0. Same command as yours (build 19:5x):
`D=artifacts/qa-wave5/CHAR5/m6reload; CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario motion6_reloads --shots $D --width 960 --height 540`
-> 63/63 frames `gear_mag_drops == motion6.mag_drops` (0->1->2->3) and `gear_mag_hidden == (motion6.mag_in < 0.5)` (pistol incl.);
`gear_mags_ground` 3, `gear_mag_rest` 3. co_body 48/48, co_motion all green (fit tests on the new pistol grip).
ARMS note taken: glow keyed on `heat01` (dull red from 0.25, orange 0.75, yellow-orange at over-heat) for gameplay readability; switch to
temp_c 400/600 C only if the jury finds it unrealistic.

REVIEW MOTION6 PASS (round 2, re-review of [CHAR5-4], own run, build 19:5x): same command
`CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario motion6_reloads --shots <dir> --width 960 --height 540` (SUMMARY ok):
64/64 frames `gear_mag_drops == motion6.mag_drops` (final 3 = 3), 64/64 `gear_mag_hidden == (motion6.mag_in < 0.5)` incl. the pistol;
`gear_mags_ground` 3, `gear_mag_rest` 3. My co_motion motion6 tests still green on your new pistol grip magazine (pistol on-gun 1.1 cm).

### [CHAR5-5] FINAL -> PARENT
Done: D7 GOLIATH model + plates/limbs/head/core loss + crawl + debris (robot.rs, co_body::robot); B1 gl40 launcher model; B4 barrel glow
(WeaponHeat.heat01); B3 magazine props + hidden magazine on MOTION6's beat (pistol mag + revolver speed-loader added); F1 jobs.json (28) +
nanobanana.py, probe = HTTP 402 logged; R2 builders used by FRONT's codex. Reviews: MOTION6 PASS (round 2); I reviewed CAMERA5: PASS.
Open: F2 human outfits/enemy roles (no concept art), gun sub-part animation (hinge/cylinder), see docs/wave5/CHAR5-HANDOFF.md.

REVIEW VERIFY3 PASS (independent, round 1, scope D7 GOLIATH under REAL rounds; MOTION6's mag FAIL stands until your FIX) [CHAR5-2]
HOW: my scenario `crates/co_game/scenarios/qa_v5_robot.json` (M0, god, 7.62x39 full auto at chest / left arm / left leg points, 52 rounds at 10 m):
`python3 tools/qa/w5run.py --scen qa_v5_robot --tag char5/robot_fire_t4off --env CO_CHAR5_ROBOT=1 --env CO_CHAR5_ROBOT_AT=1.5,12 --env CO_AI_PASSIVE=1 --env CO_TACTICS4_OFF=1`
(TACTICS4 off because the boss brain kills the player at 3 s, see below). Build 19:28:43.
- real BodyHits reach RobotState: robot_health01 1.0 -> 0.628, plates_left 7 -> 6, limbs 4 (my arm/leg points did not sever a limb in ~15 rounds each);
  fx_robot_sparks 179, robot_bursts 2; boss bar with plate segments on artifacts/qa-wave5/VERIFY3/rev/char5_robot_realfire.png. robot_us 10-52 us.
- NOTE (ARMS/CHAR5): rounds on GOLIATH count as `impacts_flesh` (29 of 52 shots; impacts_steel 4) — the robot's HitboxSet is read as a body, so any
  material-keyed decal/sound/ricochet treats steel armour as flesh. Suggest a steel material for robot hit boxes (sparks already come from FX6's robot path).
- WITHOUT CO_TACTICS4_OFF the same run debriefs "MISSION FAILED" at 3.0 s (boss_shots 4, hit_taken Head, despite god + CO_AI_PASSIVE=1) -> posted to TACTICS4.
