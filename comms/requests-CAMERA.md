# requests-CAMERA (wave 1b) — to PARENT

## R1 · shared "cinematic" flag so the HUD hides during the intro / death cam (state.rs)
Anchor (state.rs, `pub struct CameraFx`), after `pub desaturation: f32,` add:
```rust
    /// 0..1 cinematic camera active (mission intro fly-over, death orbit, kill-cam beat).
    /// Writer: CAMERA. Readers: FXHUD (fade the HUD out), RENDER (optional letterbox/grade).
    pub cinematic: f32,
```
and in `impl Default for CameraFx` add `cinematic: 0.0`. CAMERA would then write it in `follow` (camera.rs, end of the
system: 1.0 while `out.mode` is 2 intro / 3 death, `killcam_env` during the kill-cam). Today the HUD stays drawn over the
intro shots (observed: `artifacts/shots/w1b-camera/intro_m8/004_004.6s.png`, objectives panel under my letterbox bar).
Local workaround: telemetry `camera_intro` (shot 1..3, 0 = off) and `camera_mode` (0 rig, 1 override, 2 intro, 3 death,
4 kill-cam) are published every frame.

## R2 · CameraFx / AimState: the camera's EFFECTIVE shoulder (state.rs)
CAMERA auto-swaps the shoulder when the near side is blocked, but `AimState.shoulder` is MOTION's (Tab). COMBAT builds the
reticle ray from the camera position (correct either way) but places the muzzle with `aim.shoulder`. Proposal: add to
`AimState` `pub cam_shoulder: f32` (writer CAMERA, +1/-1, smoothed value in -1..1) so GEAR/MOTION can swap the weapon hand
with the camera if they want. Until then the camera swap is purely visual (telemetry `camera_shoulder`).

## R3 · harness: none required. Notes for PERF (owner of harness.rs)
The kill-cam sets `Time<Virtual>::relative_speed = 0.35` for 1.2 s REAL time and restores 1.0 (verified
`camera_killcam` run: `camera_time_speed` 0.35 at t=10.1/11.0, 1.0 at t=12.2; harness `t` keeps real-time pace because
`record_and_capture` integrates `Time<Real>`). `script_intent` uses virtual `Time` for `look` rates, which slows scripted
look during the beat (intended).
