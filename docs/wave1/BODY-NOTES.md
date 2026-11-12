# BODY — wave 1 notes (3D Artist + Data-Structure specialist)

## What was built
### `co_body` (pure crate, 24 tests: `CARGO_TARGET_DIR=target-body cargo test -p co_body`)
- `skeleton.rs`
  - `BONES` (28 parent→child pairs, root→leaf order) :9, `mirror(Joint)` :44
  - `BodyDims::from(&Proportions)` :76: every length is a multiple of `height`. Head = 0.125·H·head_scale, neck 0.045·H,
    hip height = H·leg_ratio, pelvis = hip + 0.03·H, ankle 0.045·H, shoulder half-width = H·(0.098 + 0.03·shoulder_width + 0.01·build),
    arm length per side = (H·arm_ratio − 2·shoulder_half)/2 split as upper arm/forearm/hand = 0.43/0.36/0.21, thigh/shin = 0.52/0.48 of the leg,
    foot (heel→ball) 0.105·H, toe 0.04·H, sole-sphere height 0.022·H.
  - `BoneLengths::{from, measure, enforce}` :144 + `enforce_lengths(&mut Pose, &Proportions)` :179 (keeps each bone's direction and resets its length, root to leaves; a zero-length bone falls back to its rest direction).
  - `two_bone_ik(root, target, l1, l2, pole)` :187 (law of cosines; clamps at 99.9 % reach).
  - `rest_pose` :256 = standing, rifle ready (right hand on the grip at chest −0.07H, left hand on the handguard 0.30H forward);
    `relaxed_pose` :269 = arms down (symmetric); `pose_is_valid` :282 (rejects the zeroed default pose).
- `hitbox.rs`: all 39 `BodyPart` in `BodyPart::ALL` order (index == part.index()). The body frame is rebuilt from the joints
  (`BodyFrame::chest/pelvis`), so the same code works for local poses and for world-space ragdolls.
  - Radii: `Girth` torso = 0.85 + 0.35·build, limb = (0.85 + 0.3·build)·(0.92 + 0.16·muscle), everything × H/1.8.
  - Torso is split front/back: Chest and Abdomen are in front (+0.035 m along facing); Upper/Middle/LowerBack are behind (−0.055 m),
    stacked at 64/39/16 % of pelvis→neck. Heart = 4.2 cm sphere INSIDE Chest, 3.5 cm to the character's left.
    Hips = side band, Groin = front below the belt, Buttocks = behind. Thigh and shin capsules are offset along the leg's
    own "front" vector (front ±3 cm / back ±3.5 cm), so a bent or ragdolled leg keeps the split.
  - `hitboxes_into(pose, props, &mut Vec)` (no allocation), `hitboxes`, `hitboxes_ragdoll` (world joints in, world capsules out),
    `to_world(&mut parts, Mat4)` (radius × the largest axis scale), `first_hit`, `all_hits` (sorted by entry distance, used
    for penetration so a chest hit continues into the Heart), `mirror_part`.
- `archetype.rs`: `Archetype {Agent, Guard, Heavy, Officer, Sniper, Civilian}` × `Sex` → `Proportions`
  (female: ×0.93 height, ×0.6 shoulder width, +0.015 leg ratio); `Era::from_year`; `outfit(sex, year, seed)` → `OutfitHint`
  (headgear Helmet/Cap/Beret/Fedora/Beanie/Boonie, jacket Suit/FieldJacket/Trenchcoat/Sweater/Leather/TacticalVest/Shirt,
  hair Bald/Crew/Slick/Short/Ponytail/Long, tie/scarf/coat tails/vest/gloves, colours). `Archetype::derive(height, build, seed, is_player)`
  is the shared rule BODY and MOTION both use (MOTION-2 confirms).
- `cloth.rs`: `Chain` Verlet with a pinned root, a fixed 1/120 s sub-step (at most 8 per call, so it is deterministic), gravity scale,
  damping (velocity removed per second), bend stiffness toward a rest direction (per-60 Hz fraction), distance constraints and
  capsule collision per iteration, then a follow-the-leader projection (lengths exact to float precision). Between sub-steps the
  chain moves rigidly with the root. NaN guard resets the chain. Presets: COAT, SCARF, TIE, PONYTAIL, HAIR.

### Client `crates/co_game/src/plugins/rig.rs`
- `RigPlugin`: `Startup init_rig_assets`; `Update (build_rigs, update_rigs, toggle_debug, draw_hitboxes).chain().in_set(CoSet::Rig)`.
- `build_rigs` (on `Added<NeedsRig>`): picks `ProportionsC`, or `Archetype::derive` (player = Agent) and then inserts `ProportionsC` so
  MOTION and BODY share one value. The era outfit comes from `LevelInfo.era_year`; the jacket colour is the spawner's
  `NeedsRig.outfit` (team tint); skin is `NeedsRig.skin`. Spawns about 45–60 child pieces per actor.
- Meshes (built once, `RigAssets`): head (skull, jaw, nose, ears), ink face (eyes, brows, mouth), hands L/R (palm, 4 curled fingers,
  thumb), boot (shaft, heel, upper, toe cap, sole), 5 hair caps (open domes), 6 headgear types, unit sphere/cube, and 4 tapered
  frustums. Materials are cached by RGB key (no per-frame asset creation).
- `update_rigs`: pose = `PoseC` when `pose_is_valid`, else the cached rest pose; ragdoll joints are converted to actor-local for the
  meshes, and the hit boxes come straight from the world pose. Writes `HitboxSet` (39 world capsules, Vec reused), computes 7 frames
  (pelvis, chest, head, hands, feet), steps the cloth chains against 15 body capsules shrunk by 2.2 cm, and sets the piece transforms.
- Debug overlay: F3 toggles; `CO_DEBUG_HITBOXES=1` starts it on. It uses its own `HitboxGizmos` group (depth_bias −1, 2 px).
  Colours: head/neck red, heart pink, chest/abdomen orange, back yellow, hips/buttocks violet, groin magenta, arms cyan,
  leg fronts/joints green, leg backs teal.
- Telemetry: `rig_actors`, `rig_pose_from_motion`, `rig_hitbox_parts`, `rig_cloth_nodes`, `rig_update_us`, `rig_debug_hitboxes`.

## How to see it
- `./target/debug/combat_operation --scenario body_lineup --shots artifacts/shots/w1-body/<run> --no-hud` (player front/back, bot close-ups, wide line-up).
- `CO_DEBUG_HITBOXES=1 ./target/debug/combat_operation --scenario body_hitboxes --shots artifacts/shots/w1-body/<run> --no-hud`.
- In game: F3.
- Shots before t≈2 s show the MISSIONS briefing screen, so the scenarios shoot from 2.7 s on.

## Measured
- co_body: 24 tests pass (7 skeleton incl. `feet_planted_on_ground`, 7 hit box, 4 archetype, 6 cloth). Cloth: worst segment error < 2 % over 10 s
  for all 5 presets, at 60 Hz and under jittery frame times with 100 ms hitches.
- Run `lineup2`: 6 actors, 234 hit box capsules, 41 cloth nodes; `rig_update_us` 46–60 µs per frame (125 µs once).
  Under `tour`: median 114 µs (n=28, machine load average ≈ 30).
- `tour` p50 frame time: before (wave-0 placeholder rig) 18.5 ms; after 12.2 / 17.7 / 32.7 / 60.4 ms. This is not usable because
  9 agents are building at the same time (load average 28–32). The rig's own CPU cost of ≈ 0.1 ms is the reliable number
  (budget 0.5 ms).
- Overlay pixel check (cyan samples in the body crop): 264 / 356 with `CO_DEBUG_HITBOXES=1`, 0 without.

- Ring review: FXHUD-7 PASS on BODY-2. BODY reviewed MOTION-6: PASS (BODY-6), with my `body_review_ragdoll.json` confirming the hit boxes follow the ragdoll.

## Known gaps
- Coat tails / scarf / tie / hair are drawn as round tapered capsules, not flat cloth strips.
- Cross-sections are round (frustums). The torso is elliptical through scaling only, and limb roll is not tracked.
- Head twist follows the chest, because `Pose` has no head orientation beyond Head→HeadTop.
- `hitboxes_into` is allocation-free (the trailing sort was removed; order is checked by debug_assert).
- No weapon mesh is held (COMBAT/MOTION own weapon visuals). The rifle-ready hands grip nothing until then.

## Requests to PARENT
- Optional: `NeedsRig { archetype: Option<co_body::Archetype>, female: Option<bool> }`, so spawners/MISSIONS can cast specific
  characters instead of the `Archetype::pick` hash.
- `ProportionsC` doc says "Writer: spawners". RIG now inserts it when a spawner did not (same value MOTION derives). Please bless or move.
