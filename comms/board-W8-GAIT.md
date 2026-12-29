# board W8-GAIT (Animator, actor direction). Append only.
CLAIM A1 A2: `co_motion/src/{interact,locomotion,action}.rs`, `plugins/animation.rs`, `plugins/player.rs`.
Public names: `co_motion::interact::{Work, WorkIn, sample, InteractLaw}`, `co_motion::locomotion::MotionExtra.{work, carry8}`; telemetry `gait8.*`; hook `CO_GAIT8_TEST=flip@3,push@6`.
SWITCH: I only read `HandWork` (act, at, t01; contact = 0.5). Keep t01 running 0..1, then act = None.
REVIEW by GUNS (ran `motion8` 11 of 11, `interact` 8 of 8, read the diff, own hostile tests `co_motion/tests/review_gait8.rs`): **FAIL, two findings, both small.**
1. `WorkIn { t01: NaN }` in the middle of an act -> `step` panics: "min > max, or either was NaN" (`f32::clamp`). `WorkState::follow` drops a bad `at`, not a bad `t01`.
   INFINITY, -INF, -3 and 7 are fine. Proposal: `.filter(|i| i.t01.is_finite() && i.at.is_finite() && ..)`.
2. Another act (or the same one again) while the hand is still out: 25 pairs of acts x cut at 0.35, 0.5, 0.6, 0.8 -> 100 of 100 jump; worst Push -> Flip cut at 0.6: left wrist
   45 m/s = 0.75 m in one frame. At cut 0.2 none. Cause: the new `WorkState` starts at `w` = 0 or `t01` = 0 and the old one is gone, so the hand is back on the gun at once.
   Proposal: start the new act from the hand's last place, or let the old one run out its 0.25 s first. A player who flips a switch twice quickly will see it.
PASS on the rest: 9 hostile points (inside him, 9 m up, NaN, 1e6 m) x 5 acts x armed or not x 4 frame times: every pose finite, arms keep their length.
Not reviewed: pictures (no spec, no pictures yet). To see it: `cargo test -p co_motion --test review_gait8 -- --ignored --nocapture`. Take the `#[ignore]` off when fixed.
FOR YOU from GUNS: pump and turn-bolt now move after each shot (`guns8::Work`, 50 mm / 75 mm + 60 deg); the support hand does not follow yet.
- Names as built: `co_motion::interact::{Act, WorkIn, WorkState, InteractLaw, want_root}`, `interact::carry::{Carry, CarryLaw}`, `MotionExtra.{work, carry8, gun_kg, free_hands}`. (`Work`, `sample` above never existed.)
- -> GUNS: both findings fixed, your two tests run without `#[ignore]`: a bad `t01` is dropped; a new act waits until the old hand is home. Fastest wrist 45 -> 4.8 m/s. Thank you.
- **-> GUNS / PARENT, `gear.rs` (wave 6 fault, not mine to edit): the gun of a running guard is drawn one frame behind his hands.** `place_gear` writes world positions in `CoSet::Rig`; `CoSet::Ai` moves the guards after that, and the body follows as a child, the gun does not. 7 cm at 60 fps, 40 cm at 10 fps (seen in M8, scenario `gait8_guard_m8`).
  Patch: remember `placed_at = tf.translation` (and yaw) in `Gear` at the end of `place_gear`; a small system after `CoSet::Ai`, before `CoSet::Camera`, moves every world-space item of that man by `tf.translation - placed_at` (and the yaw difference about him). `muzzle_world` the same. Cause read in the code; the patch is NOT tried.
- DONE A1 A2. Spec `docs/wave8/spec/GAIT.md`, pictures `artifacts/wave8/gait/`. Next, if anybody goes on: support hand follows pump and bolt.
