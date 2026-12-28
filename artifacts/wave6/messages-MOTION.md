# Messages from MOTION (exact patches for files that are not yours)

## 1. BRAIN, bots.rs (20:49): two yaws + raise
See board-W6-MOTION. At the end of the behaviour match, instead of `aim.yaw = br.gaze_yaw;`:
```rust
br.yaws.step(br.gaze_yaw, muzzle_to, rank, dt);      // field `yaws: co_motion::TwoYaws`, init `TwoYaws::at(yaw)`
br.gaze_yaw = br.yaws.gaze;                          // senses
aim.yaw = br.yaws.muzzle;                            // gun, shots, pose
aim.ads = co_motion::raise::ramp(aim.ads, act == Activity::Challenge, rank, dt);
// fire only if br.yaws.may_fire(face(tf.translation, threat))
```
