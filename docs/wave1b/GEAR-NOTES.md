# GEAR — wave 1b notes (3D artist: weapons + body owner)

## What was built
### `co_body::gear` (pure, `crates/co_body/src/gear.rs`, 7 tests)
- `GunFamily` (17 silhouettes) + `GunFamily::from_id` for all 22 co_combat catalogue ids (p22s..smoke).
- `gun_spec(family, length, suppressed, era_from) -> GunSpec`: parts (box / cylinder along Z / ball) in 3 flat material groups
  (`Metal` blued steel, `Furniture` = era wood / polymer / olive / steel, `Accent` bright steel). Weapon space: origin = butt on the
  bore, -Z to the muzzle, +Y sights, +X bolt side. Every model is built from fractions of the catalogue length:
  stock 0.30-0.34 L, receiver 0.24-0.27 L, handguard 0.22-0.24 L, barrel to L; pistol grip raked 0.28-0.6 rad; magazines curved per family
  (AK 0.38 rad, M16 0.12, MP5 0.28, drum on X axis); snipers: scope tube + bell + eyepiece + rings + bolt knob; suppressor can when
  `suppressed` (p22s); crossbow: swept limbs + string; grenades: frag ball / flash + smoke cans with spoon + pin ring.
- Grip distances (= `WeaponGrip`): rifles grip = stock + 0.22 recv, stock capped at `MAX_STOCK` 0.31 m (pull 0.33-0.40 m for every
  long gun, tested), foregrip = mid handguard (heavy sniper: magwell, inside arm reach);
  pistols grip 0.045 m, foregrip = grip (support hand cups); grenades one-handed.
- `furniture_for`: wood before 1975 (FAL, AK, Thompson, revolver, crossbow, sawn double), polymer after (M16, carbine, MP5, .50).
- `held_transform(spec, palm, dir, up, cant)`, `look_rot`, `carry_spot` (HipR pistol / Back + BackCross long guns / Belt grenade),
  `carry_local(spec, spot, s, half_w, depth)` in body-frame space, `blend_placement` (smoothstep + lift arc), `blend_via`
  (gun centre on a quadratic Bezier through an out-of-body control point, rotation slerped), `held_in_switch`.
- `DropBody`: point mass + spin, 1/120 s sub-steps, bounce 0.25, friction 0.55, settles lying on its right side, NaN guard, 6 s cap.
- `Archetype::derive_cast(h, b, cast, seed, is_player)` (archetype.rs): honours `NeedsRig.archetype` (MOTION2 uses it too).

### Client `crates/co_game/src/plugins/gear.rs`
- Startup `init_gear_assets`: 22 models, meshes merged per material group once (5012 triangles total), 6 materials total.
- `CoSet::Movement`: `attach_gear` (every `Actor`: player = 5-slot loadout with COMBAT's rule (mission loadout else
  `era_loadout`), bots / RemotePlayer = model from AI2/NET's seeded `WeaponGrip.name`, `name=="" && !held` = `Unarmed`, no seed =
  `bot_weapon(Actor.id-100)` caliber -> era model); `write_grips` fills `WeaponGrip` (held = alive && `held_in_switch(phase,
  progress)`, two_handed, length, grip, foregrip, display name; bots' names are never overwritten).
- `CoSet::Rig`: `place_gear` — world pose (stack copy), palm = WristR + 0.42 (FingerTipR - WristR) and bore = hand axis
  (MOTION2's contract: aim at ADS, low-ready at the hip, sprint carry; fallback = AimState aim, player converged on `target_point`);
  switch: the gun rides MOTION2's right palm while `held` (first half of the holster phase, second half of the draw), then
  `blend_via` to / from the carry spot (control point over the right shoulder for slings, beside the hip for the holster);
  weapon from `LoadoutView.weapon_name`; other slots parked on the body;
  death (Health.alive false or ragdoll) -> `DropBody`; writes `WeaponGrip.muzzle_world` (this frame).
- `GearActive` inserted at build: COMBAT's placeholder bar hides.
- RENDER swaps every `StandardMaterial` for a cel material on `Added`: items have fixed-material children (metal, accent, 4 furniture
  kinds) and only swap meshes / visibility on a model change.
- Telemetry: `gear_us`, `gear_items`, `gear_held`, `gear_dropped`, `gear_models`, `gear_model_tris`, `gear_player_model`,
  `gear_foregrip_gap_cm` (left palm -> foregrip), `gear_palm_gap_cm`, `gear_butt_shoulder_cm`, `gear_bore_aim_deg`,
  `gear_muzzle_{x,y,z}`, `gear_butt_{x,y,z}`, `gear_drop_{x,y,z,ground,rest}`.
- QA hook: `CO_GEAR_TEST_DROP=<s>` drops the player's weapon after s seconds (visual only).

### Client `crates/co_game/src/plugins/rig.rs` (BODY's code, now GEAR's)
- `build_rigs`: `Archetype::derive_cast(.., spec.archetype, ..)` (casting preset honoured; existing `ProportionsC` still wins for
  bone lengths, the cast drives outfit / hair / sex).
- Cloth: `Attach::Cloth { r, w }`; `w > 0` = flat ribbon (unit cube, width along the chain's `side` axis made perpendicular to the
  strip, `ribbon_tf`). Coat tails 0.17 s wide x 1.6 cm (side = hem tangent), tie 5 cm x 0.9 cm, scarf 7.5 cm x 1.2 cm, long-hair
  locks 7 cm x 1.4 cm (side = around the skull); ponytail stays round.
- Head look: `head_look(head_rot, look)` turns the head frame toward `AimState` (yaw clamp +-1.1 rad about actor up, then pitch
  +-0.52 rad about the new head right); chest keeps MOTION's pose; skipped for ragdolls. Telemetry `rig_head_look`.
- Hands: fingers are two segments (1.0 rad + 2.1 rad curl) so the hand reads closed on a grip.

## How to see it
- `./target/debug/combat_operation --scenario gear_weapons --shots artifacts/shots/w1b-gear/<run> --no-hud` (5 slots: switch side
  view, hands close-up at the hip, ADS side, ADS over-shoulder).
- `--scenario gear_lineup` (bots armed, rifle kill, wide shots), `CO_GEAR_TEST_DROP=4 ... --scenario gear_drop` (deterministic drop),
  `--scenario body_cloth` (mission 7 officer: trenchcoat ribbons + tie), `--scenario body_lineup`.

## Measured (OBSERVED)
- `CARGO_TARGET_DIR=target-gear cargo test -p co_body`: 31 passed (24 wave-1 + 6 gear + 1 derive_cast).
- run5 (gear_weapons, 1965 kit p765 / smg9c / ar762 / sg12p / flash): ADS foregrip gap ar762 3.5 cm, sg12p 1.5 cm, smg9c 3.0 cm,
  flash 1.9 cm; bore vs aim 0.2 deg at ADS, 9.0 deg at the hip (MOTION2 low-ready); pistol 30 cm (MOTION2 pistol pose question open).
- drop1: weapon falls from y 1.15 to rest at y 0.025 (= ground 0 + half thickness) within 0.75 s, `gear_drop_rest` 1; vision on
  the low close-up: "flat on its side, resting on the ground, contact shadow, wood stock, black receiver".
- lineup4/5: real kill -> `bots_alive` 5 -> 4, `gear_dropped` 1, rest at ground + 0.025 after ~2 s (kill-cam slow-mo).
- cloth1 (mission 7, 13 actors): 48 cloth nodes; vision close-up: "coat tails are flat thin panels with edges, not cylinders", "flat
  red ribbon-style tie".
- Cost (tour, load ~17-23, 6 other game instances, `valid_perf: false`): `gear_us` p50 14.2 µs / p95 31 µs; `rig_update_us` p50 58 µs
  (wave 1: 46-60 µs). Tour frame p50 157 ms on that machine state (not usable; PERF's contention flag is false).

## Known gaps
- Pistols: support hand not on the gun (MOTION2 pose); reload / bolt-cycle / pump animations not modelled (static parts).
- Dropped weapons stay forever (one per dead actor); no pickup.
- Slung guns have no visible strap; the hip holster is the pistol itself (no leather holster mesh).
- Head look rotates the skull/face/hair/headgear frame only; the head hit box follows the neck line (sphere-ish, fine for hits).
- Scenario timing: keys run on sim time (kill-cam slow-mo / load), so post-kill cam keys can miss; use `gear_drop` for determinism.

## Requests to PARENT
- Bless in `state.rs` docs: `WeaponGrip.name` is seeded by AI2 (bots) / NET (RemotePlayer) at spawn; GEAR fills geometry and
  `muzzle_world` (written in CoSet::Rig, this frame) and only writes the name for the player.

## Ring review
- GEAR reviewed MOTION2-7: PASS (GEAR-7): co_motion 29/29, motion2_grip reproduced (ar556 ADS fg 3.5 cm, bore 0.21 deg; pistol 4.8;
  am50 16.4 -> 3.0 cm after the GEAR spec fix). Non-blocking: pistol ADS held 0.34 m from the chest, no cheek weld.
- GEAR READY: GEAR-6, GEAR-8 (reviewer PERF).
