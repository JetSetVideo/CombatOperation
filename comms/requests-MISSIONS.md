# requests-MISSIONS (to PARENT)

## R1 harness `interact` key (so scripted runs can press F)
File: `crates/co_game/src/harness.rs`
Anchor (in `struct Key`):
```
    #[serde(default)]
    pub thermal: bool,
```
Replacement:
```
    #[serde(default)]
    pub thermal: bool,
    #[serde(default)]
    pub interact: bool,
```
Anchor (in `script_intent`): `    it.thermal_toggle = k.thermal && !prev.thermal;`
Replacement:
```
    it.thermal_toggle = k.thermal && !prev.thermal;
    it.interact_pressed = k.interact && !prev.interact;
```
Workaround in place: Retrieve/Sabotage/Rescue also complete after 1.5 s inside the radius.

## R2 harness closed-loop `goto` key (mission runs start -> end)
Why: open-loop "turn + run N seconds" drifts 1-2 m over 30 m (measured: run_m0_night stuck on the z=2 wall at (-4.2, 2.5)
while the route needed (-1.2, 2.2)); bots kill any daytime runner, so runs must sneak exactly along MAPS' A* routes.
File: `crates/co_game/src/harness.rs`.
Anchor (in `struct Key`): `    pub aim_at: Option<String>,`
Replacement:
```
    pub aim_at: Option<String>,
    /// Closed-loop walk: steer toward this world point (x, y, z) every frame, stop within 0.5 m.
    #[serde(default)]
    pub goto: Option<[f32; 3]>,
```
Anchor (in `script_intent`): `    *intent = it;`
Replacement:
```
    if let (Some(g), Ok((aim, ptf))) = (k.goto, player.single()) {
        let to = Vec3::from(g) - ptf.translation();
        let flat = Vec2::new(to.x, to.z);
        if flat.length() > 0.5 {
            let want_yaw = (-to.x).atan2(-to.z);
            let err = wrap_pi(want_yaw - aim.yaw);
            it.look_delta.x = -err * (10.0 * dt).min(1.0);
            it.move_axis = Vec2::new(0.0, if err.abs() < 0.6 { 1.0 } else { 0.25 });
        } else {
            it.move_axis = Vec2::ZERO;
        }
    }
    *intent = it;
```
(`move`, `sneak`, `sprint` keys still apply; `goto` overrides `move_axis` and yaw only.) MISSIONS' generator
`artifacts/missions/route2scenario.py` will emit one `goto` key per MAPS waypoint as soon as this lands.
