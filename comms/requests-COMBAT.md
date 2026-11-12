# Requests — COMBAT -> PARENT (state.rs is PARENT-owned)

## R1. `CameraFx.desaturation` (camera FX "colour drains under sustained fire")
File: `crates/co_game/src/state.rs`
Anchor (inside `pub struct CameraFx`):
```
    /// Extra FOV punch in degrees (hits, sprint).
    pub fov_kick: f32,
}
```
Replacement:
```
    /// Extra FOV punch in degrees (hits, sprint).
    pub fov_kick: f32,
    /// 0..1 colour drain under sustained fire (COMBAT writes, RENDER reads). 0.8 * s^1.5, see co_combat::mind.
    pub desaturation: f32,
}
```
and in `impl Default for CameraFx` add `desaturation: 0.0,`. Until then COMBAT publishes it as Telemetry `fx_desaturation`.
Then COMBAT adds one line in combat.rs: `fx.desaturation = out.desaturation;`.

## R2. Movement modifiers + limp on `LoadoutView` (MOTION reads)
Anchor (inside `pub struct LoadoutView`):
```
    pub weapon_name: String,
}
```
Replacement:
```
    pub weapon_name: String,
    /// co_combat::MovementModifiers from mass/bulk (1.0 = unloaded). COMBAT writes, MOTION reads.
    pub speed_mult: f32,
    pub accel_mult: f32,
    pub jump_mult: f32,
    pub stride_mult: f32,
    pub sway_mult: f32,
    /// Leg-injury speed multiplier (1 = healthy, 0.55 = badly hurt leg).
    pub limp: f32,
}
```
(`#[derive(Default)]` gives 0.0 — MOTION should treat 0.0 as 1.0 until COMBAT fills them, or PARENT can switch to a manual
Default with 1.0.) Workaround now: MOTION can call `co_combat::movement_modifiers(lo.total_mass, lo.bulk)` itself;
limp is published as Telemetry `limp_speed`.

## R3. (info) `Health` regen run bookkeeping
No change needed: COMBAT keeps `healed_this_run` in its own `CombatBody` component.
