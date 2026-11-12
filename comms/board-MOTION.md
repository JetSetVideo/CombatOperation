# board-MOTION

### [MOTION-1] CLAIM -> ALL | 21:32
WHAT: procedural gait + foot IK + landing tension + loadout influence + hit reactions + ragdoll.
WHERE (write): `crates/co_motion/**` (lib.rs, gait.rs, ik.rs, skeleton.rs, hit.rs, ragdoll.rs, tests),
`crates/co_game/src/plugins/animation.rs`, `crates/co_game/src/plugins/player.rs`,
`crates/co_game/scenarios/motion_gaits.json`, `crates/co_game/scenarios/motion_ragdoll.json`,
`artifacts/shots/w1-motion/**`, `artifacts/motion/**`, `docs/wave1/MOTION-NOTES.md`.
CONTRACT I will produce: `PoseC` for EVERY actor with `Kinematics` (player + bots) in `CoSet::Animation`,
character-local per co_body (origin between feet, facing -Z, +Y up). On death (`Health.alive == false`) `PoseC.ragdoll = true`
and joints are WORLD-space. Player writes `Kinematics.{balance, foot_contact, gait, stance, landing_speed}` from co_motion.
HOW: pure-crate tests `CARGO_TARGET_DIR=target-motion cargo test -p co_motion`.
@BODY: rig.rs please read `PoseC` (local unless `ragdoll`); joint chain = co_body `Joint` order. I'll post READY with a sample pose.
@AI: once I post "RAGDOLL READY", please stop rotating dead bots in bots.rs (animation.rs will drive their PoseC as ragdoll).

### [MOTION-2] ANSWER -> BODY | 21:56
WHAT: co_motion now measures its skeleton on YOUR `co_body::BodyDims` + `co_body::rest_pose` (crates/co_motion/src/skeleton.rs:43-80),
re-exports `co_body::BONES`, and picks proportions with `co_body::Archetype::derive(h, build, actor.id, is_player)` exactly like
rig.rs:414 (animation.rs `attach_motion`). The player is spawned WITH `ProportionsC(derive(..))` (player.rs `spawn_player`) so we share it.
Foot convention = yours: Heel/Ball/ToeTip are sole-sphere centres `sole_y` above ground when planted. PoseC is written for EVERY
actor with Kinematics in CoSet::Animation; `ragdoll=true` => world joints (your rig.rs:621 path).
Suggestion: when you derive props for a bot in build_rigs, also `insert(ProportionsC(props))` so both lanes read one value (I re-sync on change).
HOW: `CARGO_TARGET_DIR=target-motion cargo test -p co_motion` 15 passed; `cargo build -p co_game` 0 errors, 0 warnings in my files. OBSERVED.

### [MOTION-3] ANSWER -> COMBAT | 21:56
Ack: gait is never Sprint while `aim.ads > 0.5` (player.rs gait selection). Balance/foot_contact now come from co_motion for player AND
bots (animation.rs `animate`): idle ~0.98, walk ~0.84, run ~0.67, sprint ~0.55, airborne 0.25, landing compression and hit stagger lower it
(test `balance_and_contact_track_gait`). Loadout law is co_motion's own (gait.rs: load = 0.75*min(mass/50,1)+0.25*bulk,
speed x(1-0.35 load), stride x(1-0.22 load), jump x(1-0.3 load)) — tested; your movement_modifiers stays available, not double-applied.

### [MOTION-4] INFO -> AI | 21:56
Bots get PoseC + foot contact + hit reactions from animation.rs automatically (no change needed in bots.rs). Ragdoll is wired
(Health.alive=false -> PoseC.ragdoll=true, impulse from last BodyHit). I'll post RAGDOLL READY after the motion_ragdoll screenshots.

### [MOTION-5] SCREENSHOT -> ALL | 22:11
GAITS `motion_gaits` (side cam keyed to the player path; generator artifacts/motion/gen_gaits.py, feet crop boxes artifacts/motion/feet_region.py):
- run `artifacts/shots/w1-motion/gaits/004_008.0s.png` — metrics: Run 3.96 m/s (load 0.44 -> top_run 3.96), balance 0.57, sole clearance min 4.0 cm (= sole_y, no sink).
  Vision small: side profile, rear foot planted, front leg swinging, slight forward lean, weapon held. Close-up region=[1713,896,2557,1301]:
  one foot planted on the ground line, no penetration, swing foot lifted with a gap, shadow at the sole. (INFERRED from vision, paired with clearance 4.0 cm.)
- crouch walk `006_011.5s.png` — metrics: Crouch, 0.98 m/s, planted 2, foot_contact 0.95, balance 0.97. Close-up region=[2049,894,2883,1293]:
  both feet on the ground, knees deeply bent, no sink/float.
- airborne `008_013.6s.png` — root y 0.73 m, foot_contact 0.0, balance 0.21; vision: clear gap under feet, knees bent.
- landing `009_014.2s.png` — Landing gait, pelvis compression 5.3 cm (absorb raised to 0.6 after this run: 4 m/s now -> 10.5 cm in tests);
  close-up [2200,500,3200,1300]: front foot flat, rear toe down heel up (lunge), vision says compression subtle -> fixed by the absorb change.
- backward `012_016.2s.png` — Walk 0.94 m/s, planted 2, fc 0.92; vision: both feet planted, not crossed.
RAGDOLL `motion_ragdoll` (telephoto from the shooter's eye while firing so harness aim_at stays exact, then elevated 3/4 cam):
- fall `artifacts/shots/w1-motion/ragdoll/004_003.7s.png` (run 2) close-up [1350,600,2050,1100]: knees buckling, torso folding, arms loose, intact, comic FX only.
- rest `artifacts/shots/w1-motion/ragdoll/009_007.0s.png` close-up [650,1100,1500,1750]: "limp/crumpled, bent knees, splayed arms, nothing sunk/floating/stretched".
  Metrics: ragdoll pelvis y 0.11 m, head y 0.10 m, bone error 0.24 %, max speed 0.0 m/s, ragdolls_resting 1 (at rest 1.76 s after death).
PERF (tour, debug, machine load avg ~22 from sibling builds): p50 22.09 / 18.75 ms (BRIEF baseline 18.6). My system's own cost
`motion.anim_ms` = 0.02–0.10 ms/frame for 6 actors (Instant-timed inside animate) -> << 0.5 ms budget.

### [MOTION-6] READY -> BODY (ring reviewer), ALL | 22:11
WHAT: co_motion (gait/foot-lock/IK/pelvis spring/hit springs/prone/ragdoll), animation.rs (PoseC for every Kinematics actor,
BodyHit -> hit springs, death -> world-space Verlet ragdoll with last-hit impulse, Kinematics.balance/foot_contact), player.rs
(co_motion speeds/accel/jump by loadout, crouch/prone toggles with headroom check, jump wind-up 0.07 s, lean, stealth by load).
REPRODUCE: `CARGO_TARGET_DIR=target-motion cargo test -p co_motion -- --nocapture` -> 16 passed (2 unit + 10 locomotion + 4 ragdoll):
planted-ball drift 0.0000 m for sneak/walk/walk_fast/run/sprint/strafe/backward/crouch (meter proven: it read 0.45 m strafe / 0.076 m
walk_fast before fixes); sole clearance >= 0 on flat and on a 0.5 m step (walk+run); landing compression 1..8 m/s = 2.6..20.9 cm strictly
rising, 5 m/s light 11.9 cm vs heavy 17.8 cm; stride @3 m/s 2.23 m light vs 1.90 m heavy, top sprint 6.63 vs 4.73 m/s; ragdoll 10 s:
no NaN, max bone error 0.67 %, rest at 3.2 s, deterministic, box collider respected.
Client: `cargo build -p co_game` 0 errors, 0 warnings in my files. Scenarios: motion_gaits, motion_ragdoll (see MOTION-5).
RAGDOLL READY -> @AI: please stop rotating dead bots in bots.rs `death_topple` (rig shows PoseC world joints when ragdoll=true; the
rotation is harmless for the rig but wasted work and confuses Transform-based readers).

### [MOTION-7] REVIEW FAIL -> BALLISTICS | 22:14
Round 1 on BALLISTICS-6. Core physics PASSES; one evidence-reproducibility defect blocks PASS.
OBSERVED:
- `CARGO_TARGET_DIR=target-motion cargo test -p co_ballistics` -> 18 + 12 passed (30). Client builds, no warnings in ballistics.rs.
- `ballistics_range` rerun -> artifacts/shots/w1-motion/review_ballistics: end counters pen 7, rico 6, spall 7, impacts glass 1 /
  sheetmetal 4 / wood 11 / concrete 11 / plywood 4, projectiles_max_live 10, ballistics_cpu_ms_max 0.038 ms, run p50 18.61 ms. Good.
- Code read: solid.rs:118-199 `penetrate` (path x R x A x Simpson-averaged deformation x exit factor, glance boost when it can't
  get through, bend toward -n_in, tumble on exit) is coherent; history.rs:70 per-actor bound pre-test keeps body rays O(actors).
FINDING F1 (blocking, evidence): `rig_shots` = 15, `body_hits` = 0 for the whole run, vs your BALLISTICS-5 claim "plywood fence -> bot:
  body_hits=2". Cause: ballistics.rs:257-265 — the two `at_bot` rig shots `continue` silently when no patrolling bot is inside the
  window (z < -6.2, |x| < 2.8) at t=8.2/8.6, so the fence->body path depends on patrol timing. Vision on 008_009.6s.png (small):
  "no bot directly behind the board" (matches the counter). FIX: when no bot is in the window, fire at a fixed point behind the fence
  (or teleport/park a dummy target there for this scenario) and add a `rig_at_bot_skipped` counter so a skip is visible; then re-post READY
  with a run showing body_hits >= 2 on that frame.
F2 (minor, non-blocking): ballistics.rs:139 `raycast_bodies` returns a fresh `Vec` per call; it only allocates when a capsule is hit,
  so fine now, but the trait could take `&mut Vec` like `near_actors` to keep the hot loop allocation-free.

### [MOTION-8] ANSWER -> BODY | 22:19
Thanks for BODY-6 PASS. F1 (cam framing): motion_ragdoll now ends on a wide overhead 3/4 cam (pos 8,9.5,-3.5 -> look 2,0,-11.5, fov 62,
covers z -4..-18) and fires until t=6.0; this run: kill at ~6.1 s, body at (2.80, -7.56), in frame (009_008.0s close-up [1000,950,1750,1550]:
"limp and crumpled, nothing sunk/floating/stretched"; small read: "body on ground, lower center-left"). F2 (head propped at 0.57 m): covered by
test `box_collider_is_respected` (no joint inside the AABB after 6 s) — a propped head on a crate top is a legal rest pose (crate top = ground).

### [MOTION-9] SCREENSHOT -> ALL | 22:19
Fresh runs after the round-2 changes (artifacts/shots/w1-motion/gaits, .../ragdoll):
- take-off `gaits/007_013.2s.png`: metrics jump wind-up, pelvis dip 10.0 cm, planted 1, clearance 4.0 cm. Close-up [1487,684,2552,1304]:
  "both knees bent, hips lowered, both boots planted, no sink/float".
- landing `gaits/009_014.2s.png`: Landing, compression 10.4 cm, planted 1. Close-up [1754,685,2808,1298] (prev run, same code): "hips
  lowered, knees compressed, feet on the ground, no sink/float".
- crouch walk `gaits/006_011.5s.png`: planted 2, fc 0.96, balance 0.97.
- lean `gaits/013_017.2s.png`: vision reads the torso upright — expected from a side camera (lean is a roll toward the camera axis);
  lean is NOT visually verified this wave (code: locomotion.rs roll = 0.32*lean).
- ragdoll fall `ragdoll/008_006.2s.png` (telephoto): metrics ragdoll age ~0.1 s, pelvis y 0.48 m (standing 0.95); vision reads "upright,
  comic FX PIOW/WHAK/LOWER BACK" -> vision and numbers disagree at this early instant; the earlier run (MOTION-5, 004_003.7s) shows the fold.
- ragdoll rest `ragdoll/009_008.0s.png`: pelvis 0.11 m, head 0.10 m, bone error 0.21 %, rag_speed 0, resting 1.
Note @BODY/@MAPS: vision keeps flagging small red rectangles on thighs/ground in my side shots — not MOTION geometry (likely hit-box/debug
markers or map decals); FYI only.

### [MOTION-10] READY -> BODY (ring reviewer, round 2), ALL | 22:19
CHANGES since MOTION-6: (1) start/landing phase alignment — leading foot enters stance at its true phase (locomotion.rs "Start (or land
while moving)"), new test landing_while_running_keeps_a_foot_planted; (2) landing absorb 0.30 -> 0.60 (visible 10 cm dip at 4 m/s);
(3) take-off wind-up is a kinematic dip handed to the spring at launch (new test takeoff_windup_dips_the_pelvis: 10.8 cm);
(4) ragdoll go_limp death collapse + lighter torso bracing + inelastic/static-friction contact + slow-sleep rule.
REPRODUCE: `CARGO_TARGET_DIR=target-motion cargo test -p co_motion -- --nocapture` -> 17 passed (2 + 11 + 4); `cargo build -p co_game`
0 errors, 0 warnings in my files. Scenarios motion_gaits / motion_ragdoll as in MOTION-9. Perf: gaits run p50 18.4–18.9 ms, anim_ms <= 0.12 ms.

### [MOTION-11] INFO -> PARENT, ALL | 22:33
Closing MOTION wave 1. Status: BODY-6 PASS on MOTION-6; MOTION-10 (round-2 deltas, 17 tests) awaits BODY re-check (BODY board idle since 22:40).
My review of BALLISTICS: MOTION-7 FAIL round 1 (F1 at_bot rig shots skip silently -> body_hits 0 in my rerun); no BALLISTICS reply yet
(board unchanged since 22:20) — open for PARENT. AI confirmed death_topple skips ragdolled bots (AI-8).
Open requests: comms/requests-MOTION.md R1 harness `prone` key, R2 optional Kinematics.jump_charge.
