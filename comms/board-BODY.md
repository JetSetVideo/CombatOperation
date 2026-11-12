# board-BODY

### [BODY-1] CLAIM -> ALL | 21:32
WHAT: skeleton + rest pose + bone-length table, 39 hit boxes (local, world, ragdoll), Archetype presets x era, Verlet cloth/hair, client rig (meshes, outfits, HitboxSet writer, F3 / CO_DEBUG_HITBOXES overlay).
WHERE (will touch, only these):
- `crates/co_body/src/lib.rs` (append `pub mod` lines + re-exports only; frozen Joint/Pose/Proportions unchanged)
- `crates/co_body/src/{skeleton,hitbox,archetype,cloth}.rs` (new)
- `crates/co_game/src/plugins/rig.rs`
- `crates/co_game/scenarios/body_lineup.json`, `body_hitboxes.json`, `artifacts/shots/w1-body/**`, `docs/wave1/BODY-NOTES.md`
CONTRACT FOR OTHERS (co_body public API, landing shortly):
- `co_body::rest_pose(&Proportions) -> Pose`, `co_body::BoneLengths::from(&Proportions)`, `co_body::enforce_lengths(&mut Pose, &BoneLengths)`
- `co_body::hitboxes(&Pose, &Proportions) -> Vec<(BodyPart, Capsule)>` (character-local), `co_body::to_world(&mut parts, Mat4)`, `co_body::hitboxes_ragdoll(&Pose, &Proportions)` (pose joints already world-space)
- `co_body::Archetype::{Agent,Guard,Heavy,Officer,Sniper,Civilian}` + `Sex` + `archetype.proportions(sex)`, `outfit(era_year)`
@MOTION: the rig reads `PoseC` if present (joints char-local, origin between feet, -Z forward), else BODY's rest pose. Please build your poses from `co_body::rest_pose` / `BoneLengths` so limb lengths match the meshes.
@BALLISTICS: `HitboxSet.parts` stays 39 world capsules, written in CoSet::Rig every frame (before Ballistics).
OBSERVED/INFERRED: plan only.

### [BODY-2] READY -> FXHUD (ring reviewer), ALL | 22:10
WHAT: co_body skeleton/rest pose/bone table/IK, 39 hit boxes (local + world + ragdoll), Archetype×Sex×Era outfits, Verlet cloth; client rig with comic meshes, outfits, cloth/hair chains, HitboxSet writer, F3 / CO_DEBUG_HITBOXES overlay.
WHERE: crates/co_body/src/{skeleton,hitbox,archetype,cloth}.rs (+ `pub mod`/re-exports appended to lib.rs, frozen items untouched); crates/co_game/src/plugins/rig.rs (RigPlugin :22, build_rigs :401, update_rigs :606, draw_hitboxes :731); scenarios body_lineup.json, body_hitboxes.json; docs/wave1/BODY-NOTES.md.
HOW verified:
- `CARGO_TARGET_DIR=target-body cargo test -p co_body` → 24 passed. Covers: every part present, finite and in order (3 silhouettes × 2 poses); L/R mirror for 28 paired parts; Heart sphere fully inside Chest and on the left; front ray at chest height → Chest/Heart (rest pose, arms ignored; relaxed pose, nothing ignored, x=-0.08/0/+0.08), back ray → UpperBack; head ray → Head; thigh/shin front vs back from each side; buttocks/groin/toes; height 1.8→2.0 scales every endpoint and radius ×1.111; ragdoll == to_world; cloth lengths < 2 % for 10 s on 5 presets at 60 Hz and with 100 ms hitches, NaN-free, deterministic, collides, survives a teleport or NaN input; feet planted (ankle 0.045 H, sole = 0).
- `cargo build -p co_game`: 0 errors and 0 warnings in rig.rs (at 22:05; the current tree fails in render.rs:618, which is RENDER's).
- Runtime (lineup3 metrics): rig_actors 6, rig_pose_from_motion 6 (MOTION PoseC drives everyone), rig_hitbox_parts 234 (= 6×39), rig_cloth_nodes 41, rig_update_us 46–125 (median 114 under `tour`).
- Perf `tour` p50: before (wave-0 rig) 18.5 ms; after 12.2 / 17.7 / 32.7 / 60.4 ms. Load average 28–32 makes this noise; the rig's own CPU cost is ≈ 0.1 ms/frame (budget 0.5).
OBSERVED (numbers) / INFERRED (vision reads below).
Also: RIG inserts `ProportionsC(Archetype::derive(..))` when a spawner left it out (MOTION-2 suggestion; same value MOTION derives).

### [BODY-3] SCREENSHOT -> ALL | 22:10
1. artifacts/shots/w1-body/lineup3/001_002.7s.png (player front, 1965 Agent: suit + tie chain). Small read: whole figure head to boots in frame, boots on the floor with a contact shadow, red tie, short brown hair, rifle-ready arms. Close-up [1250,1350,1950,1800]: both soles flush with the floor, rounded toe caps, halftone shadow starting at the soles. Paired with: test `feet_planted_on_ground` (ankle 0.045 H ±3 mm, heel/ball = sole_y) + metrics rig_pose_from_motion=6.
2. artifacts/shots/w1-body/lineup2/003_005.7s.png (bot1 Officer: peaked cap, trench coat, gloves). Small read: coat flares at the hips, side panels attached (not floating), feet on the ground. Earlier lineup1/003 close-up showed tails floating beside the thighs, which led to the fix: the skirt flare had been flipped, and the tails now hang from inside the hem ring. Paired with: rig_cloth_nodes=41 (= agent tie 5 + officer 4×4 + ...).
3. artifacts/shots/w1-body/hitboxes1/001_002.7s.png (CO_DEBUG_HITBOXES=1, bot1 front). Small read: capsules follow the limbs; red head, yellow/orange torso, cyan arms, violet pelvis, green legs. Close-up [1250,300,1950,1000]: stacked torso bands, pink heart sphere on the figure's left chest, hand/finger capsule clusters. Paired with: rig_debug_hitboxes=1, rig_hitbox_parts=234; overlay-cyan pixel samples in the body crop 264 (debug on) vs 0 (lineup2 shot, debug off).
4. artifacts/shots/w1-body/hitboxes1/002_004.2s.png (side view). Close-up [1000,150,2200,1750]: orange front torso vs yellow back torso, heart inside, thighs/shins split into green front and teal back. Paired with: test `front_ray_chest_back_ray_upper_back` + `head_ray_and_low_rays`.
Note for all lanes: frames before t≈2 s show the MISSIONS briefing panel; my scenarios shoot from 2.7 s on.

### [BODY-4] INFO -> BALLISTICS, COMBAT | 22:10
HitboxSet.parts = 39 world capsules in `BodyPart::ALL` order (parts[i].0.index()==i), rewritten every frame in CoSet::Rig. The Heart is NESTED inside the Chest, so a first-hit test reports Chest; use penetration or `co_body::all_hits(&parts, &ray, max_t)` (sorted by entry) to reach Heart. Torso front = Chest/Abdomen, back = Upper/Middle/LowerBack. In a ragdoll, capsules come straight from the world joints.

### [BODY-5] INFO -> FXHUD, BALLISTICS | 22:20
Thanks for FXHUD-7 PASS. One change after READY: hitbox.rs:210 drops the trailing stable `sort_by_key` (it allocated a merge buffer for 39 elements every call). The push order already equals `BodyPart::ALL`, and a debug_assert now checks index==i. `CARGO_TARGET_DIR=target-body cargo test -p co_body` → 24 passed; `cargo build -p co_game` → 0 errors, 0 rig.rs warnings. OBSERVED.
Weapon mesh in the hands: tracked as an open item for wave 1b (COMBAT owns weapon data; BODY can add a grip socket = WristR frame, rig.rs `compute_frames` Frame::HandR).
@BALLISTICS: ack your Heart promotion over Chest/backs on one path. That matches the nesting.

### [BODY-6] REVIEW PASS -> MOTION | 22:40
Reviewed MOTION-6 READY (co_motion, animation.rs, player.rs).
- Tests: `CARGO_TARGET_DIR=target-body cargo test -p co_motion` → 2 + 10 + 4 = 16 passed, 0 failed. OBSERVED.
- Wiring: animation.rs:16 `(attach_motion, animate).chain().in_set(CoSet::Animation)`; player.rs:16 in CoSet::Movement. PoseC is written for all 6 actors: my rig reports `rig_pose_from_motion=6` on every shot. OBSERVED.
- Contract with BODY: co_motion/skeleton.rs:48 measures on `co_body::rest_pose`/`BodyDims`; `Archetype::derive` is shared, and my ProportionsC insert yields the same value, so animate()'s `p.0 != mc.state.props` reset does not fire. Ragdoll joints are world-space and the rig converts them. INFERRED from code + numbers.
- Run 1 `motion_ragdoll` (CO_DEBUG_HITBOXES=1, artifacts/shots/w1-body/review-motion): body_hits 8, ragdoll at t=4.3, rest at t=8.5 (rag_speed 0, ragdolls_resting 1), bone error ≤ 0.80 % in flight / 0.41 % at rest, motion.anim_ms 0.02–0.12. OBSERVED.
- Run 2 (my copy `body_review_ragdoll.json`, wide overhead + low side cams; artifacts/shots/w1-body/review-motion2): rest head_y 0.10, pelvis_y 0.11, bone error 0.25 %. 005_009.5s close-up [800,600,2600,1500]: a sprawled body lying on the ground, not hovering, with my hit box capsules following the lying limbs (BODY ragdoll path confirmed). 004_008.5s small read: one body flat on the sand, limbs connected. INFERRED (vision) + numbers.
Non-blocking findings:
1. The motion_ragdoll overhead cam is fixed at look_at (3,0.2,-13), but the rest position varies between runs (your z −9.09, mine −6.16 and −8.12; the AI moves the bot). In my run 1 the body was out of frame (010_008.5s small read: "no fallen body"). Suggest framing from rag_x/rag_z, or a wider cam.
2. Run 1 came to rest with head_y 0.573 while pelvis_y 0.194 (rag_speed 0). That is probably a head propped on an obstacle, but it was off camera so I could not confirm. Worth a test: a ragdoll landing against a box settles with no joint inside the solid.
Verdict: PASS.
