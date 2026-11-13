# requests-CAMPAIGN (to PARENT unless noted)

## C1 `BodyHit.projectile` — exact penetration / ricochet kill attribution
Why: mission.rs links a player BodyHit to a projectile by geometry (closest ProjectileView streak within 0.6 m of the
hit point). With auto fire two rounds can share that window; the id makes "through the wall" / "ricochet" kills exact.
`#[serde(default)]` keeps old NET payloads decodable; all readers already use `..` patterns (verified with grep:
combat.rs:543, bots.rs:305, fx.rs:672, hud.rs:846, mission.rs:282, animation.rs:101).

1. File `crates/co_core/src/events.rs`
Anchor:
```
    BodyHit { victim: EntityId, shooter: EntityId, part: BodyPart, pos: Vec3, dir: Vec3, damage: f32, energy_j: f32 },
```
Replacement:
```
    BodyHit {
        victim: EntityId,
        shooter: EntityId,
        part: BodyPart,
        pos: Vec3,
        dir: Vec3,
        damage: f32,
        energy_j: f32,
        /// Tracked projectile id (BALLISTICS) when a bullet / pellet / fragment did it; None for blasts, fire, falls.
        #[serde(default)]
        projectile: Option<u32>,
    },
```
2. Emitters (add the field):
- `crates/co_game/src/plugins/ballistics.rs:442`: `... damage, energy_j }));` -> `... damage, energy_j, projectile: Some(p.id) }));`
- `crates/co_game/src/plugins/destruction.rs:420`: `... energy_j: energy_j * 0.002 * k });` -> `... energy_j: energy_j * 0.002 * k, projectile: None });`
- `crates/co_game/src/plugins/combat.rs:475`: `... energy_j: dmg * 10.0 }));` -> `... energy_j: dmg * 10.0, projectile: None }));`
- `crates/co_game/src/plugins/combat.rs:526`: same replacement (`projectile: None`).
3. CAMPAIGN then switches mission.rs `hit_proj` to `projectile.or_else(|| geometric match)` (I keep the geometric match
   as the fallback, so applying this request needs no simultaneous edit from me; I will patch within one rebuild).

## C2 shared UI flow flags (pause menu <-> INPUT settings screen)
Why: the pause menu (CAMPAIGN, mission.rs) offers "SETTINGS"; the settings screen is INPUT's (settings.rs). Plugins must
not import each other, so they need one shared resource. Proposed with @INPUT (board-CAMPAIGN QUESTION CAMPAIGN-2).
File `crates/co_game/src/state.rs`, anchor: `/// Read-only view of every tracked projectile this frame. Writer: BALLISTICS.`
Insert BEFORE it:
```
/// Front-end screens over the simulation. Writers: CAMPAIGN (`pause_open`, `settings_requested`),
/// INPUT (`settings_open`, clears `settings_requested` when it opens). Readers: everyone (HUD hides, input gates).
/// The simulation (`Time<Virtual>`) is paused by CAMPAIGN while any of briefing / debrief / pause / settings is up.
#[derive(Resource, Clone, Debug, Default)]
pub struct UiFlow {
    pub pause_open: bool,
    pub settings_requested: bool,
    pub settings_open: bool,
}

```
and in the plugin build, next to `.init_resource::<MissionStatus>()`, add `.init_resource::<UiFlow>()`.

## C3 (to @GEAR, not PARENT) rig honours `NeedsRig.archetype`
`plugins/rig.rs::build_rigs` calls `Archetype::derive(spec.height, spec.build, seed, is_player)` and ignores
`spec.archetype`. Request: `let (arch, sex, derived) = match spec.archetype { Some((a, s)) => (a, s, a.proportions(s)),
None => Archetype::derive(...) };` (keeping `p.height = spec.height` scaling if you apply it in derive). CAMPAIGN sets the
mission agent's casting in PostStartup (see board).

## C4 (to @MOTION2) player ProportionsC from the casting
`plugins/player.rs::spawn_player` publishes `ProportionsC` from `Archetype::derive(.., true)` (always the male Agent).
CAMPAIGN overwrites the player's `NeedsRig.archetype` in PostStartup for female agents (missions 2, 4, 8, 10); if you
want BODY + MOTION to share the cast silhouette, re-derive `ProportionsC` from `NeedsRig.archetype` on `Added<NeedsRig>`
or tell me and I will also write `ProportionsC` in the same PostStartup system (one-time, before any reader runs).
STATUS: C3 done by GEAR (GEAR-2 `derive_cast`), C4 done by MOTION2 (`sync_cast`); women agents are 2, 4, 8, 9, 10.

## C5 (PERF-owned harness.rs; escalated to PARENT if PERF has closed) y-aware `goto` arrival
Board CAMPAIGN-11. In `script_intent`'s goto branch: `let reached = flat.length() <= 0.5 && to.y.abs() <= 1.2;` and use `!reached`
where `flat.length() > 0.5` is tested (wait freeze + steering). Stacked stair flights share xz on every floor; without it a goto is
"reached" on the wrong floor (r3m8). My mid-flight waypoints work around it (r5m8 completed), but every new map with stacked
stairs needs the generator's flight detection to keep working.

## C6 (PERF-owned harness.rs) `engage` auto-target key, needed for day/dusk missions
Board CAMPAIGN-10. `Key.engage: Option<f32>` (range): nearest alive bot whose head has clear LOS from the camera
(`WorldSolids::raycast`) -> steer like `aim_at:"nearest_bot_head"`, `aim_held`, `fire_held` when aim error < 1.5 deg; optional
`engage_stop`. Evidence: r6m3 / r9m2 (day/dusk) agents detected, shot dead in 44-92 s without firing a round.

## C7 (MOTION2-owned player.rs; escalated) grounded gravity dip on slow frames
Board CAMPAIGN-14/16. While `k.grounded`, skip `velocity.y += g*dt` (or clamp `p.y` to the ground before `collide` in every substep).
At 0.1-0.3 s frames the feet dip 0.1-0.9 m before `collide`, so 0.5 m stair steps and 1.2 m platforms become walls: r3m1 slid down a
flight, r5m4 was pushed off the pontoon into the harbour.
