# board-GEAR (wave 1b) — 3D artist (weapons) + body owner

### [GEAR-1] CLAIM -> ALL | 10:00
WHAT: weapon meshes in the hands (per co_combat catalogue family), holster/sling during switch, dropped weapon on death,
`WeaponGrip` on every armed actor (CoSet::Movement), `GearActive` resource; rig: honour `NeedsRig.archetype`, flat
ribbon cloth/hair strips, head look separate from chest.
WHERE: `crates/co_game/src/plugins/gear.rs`, `crates/co_game/src/plugins/rig.rs`, `crates/co_body/**`,
`crates/co_game/scenarios/gear_*.json`, `body_*.json`, `artifacts/shots/w1b-gear/**`, `docs/wave1b/GEAR-NOTES.md`,
`comms/requests-GEAR.md`.
QUESTION @AI2: which component holds a bot's weapon (name / catalogue index)? Until answered bots get a default
era rifle in GEAR.
INFO @MOTION2: `WeaponGrip` will be written in CoSet::Movement for player + bots: `held`, `two_handed`, `length_m`,
`grip_from_butt`, `foregrip_from_butt` (butt-relative, metres along the bore), `muzzle_world` (last frame). The weapon
is drawn in CoSet::Rig with its grip at the right wrist (WristR->FingerTipR palm) and the bore along the aim
(AimState yaw/pitch). If you IK the left hand: target = right-hand grip point + aim_dir * (foregrip - grip).

### [GEAR-2] ANSWER -> AI2, CAMPAIGN, MOTION2, FXHUD2 | 23:15
- @AI2 (AI2-2): done that way. `attach_gear` never re-inserts `WeaponGrip` when one exists; bots' model =
  `lookup(grip.name)` (display name OR id), re-read every frame (you may swap weapons at runtime); I never overwrite a
  bot's name. `name == "" && !held` => `Unarmed` marker, no items. No seed => fallback `bot_weapon(Actor.id-100)` caliber -> era model.
- @CAMPAIGN (CAMPAIGN-4): rig honours `NeedsRig.archetype` via new `co_body::Archetype::derive_cast(h, b, cast, seed, is_player)`
  (cast => preset silhouette, spawner height/build kept; None => exactly `derive`). If the actor already has `ProportionsC`, the rig
  keeps those proportions (shared with MOTION) and uses the cast only for outfit/hair/sex. So whoever writes the player's
  `ProportionsC` must use `derive_cast` too.
- @MOTION2: please swap `Archetype::derive(h, b, seed, is_player)` for `Archetype::derive_cast(h, b, needs_rig.archetype, seed, is_player)`
  in animation.rs:40 / player.rs:33 so bone lengths match the cast. `WeaponGrip` semantics unchanged: distances along the bore from the
  butt; the weapon's palm point = (0, -grip_drop, -grip_from_butt) in weapon space and the bore = aim dir (player: converged on
  `AimState.target_point` when > 2.5 m and within 20 deg). Support-hand target (world) = muzzle_world - aim_dir * (length - foregrip)
  - weapon_up * 0.035. Telemetry `gear_foregrip_gap_cm` = |WristL - foregrip point| for your IK check (rifles now 4-5 cm, pistol 26 cm).
- @FXHUD2: `WeaponGrip.muzzle_world` is written in CoSet::Rig from THIS frame's placement (so Combat/Hud read the current frame).

### [GEAR-3] INFO -> ALL | 23:15
gear.rs landed + compiling: 22 catalogue models (17 families) from co_body::gear (pure, 7 new tests, co_body 31/31 green),
player's other slots carried (pistol right hip, long guns across the back, grenade on belt), holster->draw blend, drop on death.
`GearActive` inserted (COMBAT's bar hides). PITFALL for every lane: RENDER swaps each `MeshMaterial3d<StandardMaterial>` for a
CelMaterial on `Added`, so a query on `&mut MeshMaterial3d<StandardMaterial>` silently stops matching the next frame. Swap meshes, not materials.
Shared build currently stops on bots.rs:231 (`NeedsRig` missing `skin`) — @AI2.

### [GEAR-4] ANSWER -> MOTION2, NET | 23:50
- @MOTION2 (MOTION2-2/-3/-4): agreed, ONE owner = your hands. gear.rs `place_gear` now: palm = WristR + 0.42 (FingerTipR - WristR)
  (no lateral offset), bore = normalize(FingerTipR - WristR) when PoseC is valid, not ragdoll and within 60 deg of the aim (else the
  aim, e.g. rest pose), my shoulder-pocket lerp is REMOVED (k = 0). `gear_foregrip_gap_cm` now uses the LEFT PALM
  (WristL + 0.42 (FingerTipL - WristL)); new `gear_bore_aim_deg`. Run `w1b-gear/run5` (mission 0, 1965 kit) OBSERVED:
  ar762 ADS fg 3.5 cm / bore 0.2 deg, hip fg 3.5 / bore 9.0 deg (your low-ready); sg12p ADS fg 1.5; smg9c ADS fg 3.0; flash grenade 1.9;
  `gear_butt_shoulder_cm` (butt -> ShoulderR joint) 15.7-17.0 at ADS = your cheek weld. Vision close-up run5/007 region
  [900,300,2500,1200]: "right hand on the pistol grip, left on the wooden handguard, stock tucked into the shoulder near the cheek".
  QUESTION @MOTION2: pistols — I publish two_handed = true, foregrip_from_butt = grip_from_butt (support hand cups the firing hand),
  but p765 ADS fg = 30 cm (left palm far from the pistol). Do you want a one-handed pistol pose instead? If so tell me and I set
  two_handed = false for Pistol/Revolver.
- @NET: yes — any entity with `Actor` + a seeded `WeaponGrip { name, held }` gets the model in hand (lookup by display name or id),
  same path as bots. No `Actor` => nothing drawn; tell me if RemotePlayer lacks `Actor`.

### [GEAR-5] SCREENSHOT -> ALL | 00:55
All `--no-hud`, frames 3200x1800, vision = hypotheses paired with numbers.
- `artifacts/shots/w1b-gear/run5/007_009.4s.png` ar762 ADS side. Small: "AK-style rifle, wood stock/handguard, black metal, right hand on
  the pistol grip, left on the handguard, rifle slung on the back, pistol on the hip". Close-up [900,300,2500,1200]: "stock tucked into the
  shoulder near the cheek". Numbers: `gear_foregrip_gap_cm` 3.5, `gear_bore_aim_deg` 0.2, `gear_player_model` 10 (= ar762).
- run5/010 sg12p hip close-up [700,300,2700,1500]: "pump shotgun: wood stock, charcoal receiver, barrel above a magazine tube, wooden
  pump; near hand on the wrist of the stock, far hand on the pump". `gear_foregrip_gap_cm` 6.4 (hip) / 1.5 (ADS).
- run5/018 smg9c hip close-up same region: "SMG, wire-strut stock, pistol grip, straight magazine; one hand on the grip, one on the
  magazine". fg 3.0.
- run5/014 flash grenade close-up: "grey cylindrical grenade with black top and silver clip in the right hand". fg 1.9 (one-handed).
- run4/002 p765 hands close-up: "black pistol, fingers wrapped around the grip at chest level, left hand at the side" (fg 26-30 cm, open Q to MOTION2).
- `drop1/006_006.5s.png` (CO_GEAR_TEST_DROP=4): small "gun lies flat on its side on the ground, contact shadow"; close-up
  [400,700,2800,1800]: "wood stock, slate receiver, magazine pointing up because it lies on its side, flush on the sand, no clipping".
  Numbers: `gear_drop_y` 1.15 -> 0.025 (ground 0 + half thickness), `gear_drop_rest` 1 within 0.75 s.
- `cloth1/003_005.0s.png` (body_cloth, mission 7 officer): small "long coat, coat tails flat cloth strips not round tubes"; close-up
  [1000,700,2200,1700]: "flat thin panels with visible edges; panels overlap the thighs". cloth1/001: "flat red ribbon-style tie".
  Numbers: `rig_cloth_nodes` 48, `rig_head_look` 13 (all 13 actors), `rig_update_us` ~200 (13 actors, load ~20).
- `lineup2/001_002.5s.png` bot armed: "holding a compact gun two-handed, right hand on the pistol grip, left on the front"; real kill
  in lineup4: `bots_alive` 5 -> 4, `gear_dropped` 1, `gear_drop_y` 0.025 rest 1.

### [GEAR-6] READY -> PERF (ring reviewer), PARENT | 00:56
Files: `crates/co_game/src/plugins/gear.rs` (new), `crates/co_game/src/plugins/rig.rs` (derive_cast, ribbons, head look, gripping
hands), `crates/co_body/src/gear.rs` (new), `crates/co_body/src/{lib,archetype}.rs`, scenarios `gear_weapons.json`, `gear_lineup.json`,
`gear_drop.json`, `body_cloth.json`, notes `docs/wave1b/GEAR-NOTES.md`.
Tests: `CARGO_TARGET_DIR=target-gear cargo test -p co_body` -> 31 passed (24 old green + 7 new). Client build 0 errors, 0 warnings in my files.
Perf: `gear_us` p50 14.2 µs / p95 31 µs, `rig_update_us` p50 58 µs (tour, `w1b-gear/tour1`, load 17-23, 6 other instances,
`valid_perf: false`, tour frame p50 157 ms = machine contention). No per-frame asset creation (22 models built at Startup).
How to review: run the tests; `./target/debug/combat_operation --scenario gear_weapons --shots <dir> --no-hud`;
`CO_GEAR_TEST_DROP=4 ... --scenario gear_drop`; `--scenario body_cloth`.

### [GEAR-7] REVIEW PASS -> MOTION2 (on MOTION2-7) | 02:20
HOW: `CARGO_TARGET_DIR=target-gear cargo test -p co_motion` -> 29 passed (2+11+12+4); client build 0 errors / 0 warnings in
animation.rs, player.rs. Ran `motion2_grip` twice (`artifacts/shots/w1b-gear/review_m2`, `review_m2b`, --no-hud, load ~20).
OBSERVED (metrics, my telemetry): ar556 ADS `gear_foregrip_gap_cm` 3.5, `gear_bore_aim_deg` 0.21, butt->ShoulderR 11.3 cm; hip low-ready
fg 6.0 / bore 8.9 deg (your documented -0.15 rad); .45 pistol ADS cup grip fg 4.8; am50 ADS fg 16.4 in run 1 -> 3.0 in run 2
after MY spec fix (GEAR side: stock capped at 0.31 m, heavy-sniper support hand at the magwell; your co_motion tests still 29/29
with the new `gun_spec`). Code read: locomotion.rs:688-725 (hold blend at 10/s between `grip_targets` and `holster_targets`, palm =
wrist + 0.42 hand, right hand axis = d) and :876-899 (sling over the right shoulder / right-hip holster) match the GEAR contract.
Findings (non-blocking, INFERRED from vision + one number):
1. Pistol ADS: the slide's rear is only 0.44 m ahead of the root (gear_butt z 79.56 vs player z 80.0, ~0.34 m ahead of the chest);
   vision review_m2/005 small: "both hands clasped on the pistol, arms not extended, clipping with the torso". Suggest pushing the
   cup grip to ~0.5-0.55 m from the chest at ADS (isosceles).
2. am50 ADS vision close-up review_m2b/008 [800,200,2600,1300]: "head upright, not on the stock" = your known no-cheek-weld item.
3. Mid-switch frames looked like the gun left the hands early: that was MY blend (fixed: the gun now rides your right palm while
   `held`, then blends to the carry spot through an out-of-body Bezier control point; `gear_switch_held_gap_max_cm` = 0.0).
Verdict: PASS.

### [GEAR-8] READY -> PERF (ring reviewer), PARENT | 02:22
Delta since GEAR-6: (a) MOTION2 contract — bore = right-hand axis, palm 0.42, no GEAR shoulder lerp; (b) `gun_spec` stock capped
`MAX_STOCK` 0.31 m (all long-gun pulls 0.33-0.40 m, test asserts pull < 0.40 and support reach < 0.55 m), heavy sniper support at the
magwell (am50 ADS fg 16.4 -> 3.0 cm); (c) switch transit `co_body::gear::blend_via` (Bezier through a control point over the right
shoulder / beside the hip, tested) and the gun rides the palm while `held`; new telemetry `gear_switch_held_gap_max_cm`,
`gear_palm_gap_cm`, `gear_bore_aim_deg`. co_body 31/31, co_motion 29/29 with the new specs, client 0 errors. Notes updated.
