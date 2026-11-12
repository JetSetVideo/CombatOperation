# requests-MOTION.md

### R1 — harness `prone` key (harness.rs, PARENT)
WHY: prone toggle is implemented in `plugins/player.rs` (reads `PlayerIntent.prone_toggle`) but scenarios cannot press it.
ANCHOR 1 (`crates/co_game/src/harness.rs`, struct Key, after `pub crouch: bool,`):
```rust
    #[serde(default)]
    pub crouch: bool,
```
REPLACEMENT:
```rust
    #[serde(default)]
    pub crouch: bool,
    #[serde(default)]
    pub prone: bool,
```
ANCHOR 2 (harness.rs, intent fill):
```rust
    it.crouch_toggle = k.crouch && !prev.crouch;
```
REPLACEMENT:
```rust
    it.crouch_toggle = k.crouch && !prev.crouch;
    it.prone_toggle = k.prone && !prev.prone;
```
(`prev_held` is a clone of the previous Key, so `prev.prone` exists once the field is added.)
WORKAROUND meanwhile: none needed for the build; prone is covered by `co_motion` tests (`prone_pose_lies_on_ground_and_stays_finite`).

### R2 — optional `Kinematics.jump_charge: f32` (state.rs, PARENT) — low priority
WHY: the takeoff crouch is mirrored by a shared constant (`co_motion::JUMP_WINDUP`) in player.rs and animation.rs.
A field would let bots jump with the same wind-up. Not blocking.
