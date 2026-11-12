# Requests from DESTRUCTION to PARENT

## R1 — harness: aim at a world point (scenarios that shoot props, not bots)
File: `crates/co_game/src/harness.rs`, inside `if let Some(target) = &k.aim_at {` (around line 204).
Anchor:
```rust
            if let Some((_, p)) = best {
```
Replacement (adds a `"point:x,y,z"` target that bypasses the bot search):
```rust
            if let Some(rest) = target.strip_prefix("point:") {
                let v: Vec<f32> = rest.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if v.len() == 3 {
                    best = Some((0.0, Vec3::new(v[0], v[1], v[2])));
                }
            }
            if let Some((_, p)) = best {
```
Why: `destruction_range` / `destruction_testbed` must hit a crate / barrel / cable deterministically; today I steer with
`look` rates, which drift with recoil and the over-shoulder offset (probe run: 2/35 rifle rounds hit the fence at 28 m).

## R2 — (optional) `InteractiveC.aabb: Option<Aabb>`
`crates/co_game/src/state.rs`, struct `InteractiveC`: add `pub aabb: Option<co_core::Aabb>,` (WORLD fills it from
`InteractiveDef.center/size`). Workaround in place: DESTRUCTION uses the smallest live `WorldSolids` box containing the
entity's `GlobalTransform`, else a 0.5 m cube.

## Contract notes (no change needed)
- Explosions from DESTRUCTION (barrels, gas canisters) emit `Noise{kind: Explosion, source: EntityId(u32::MAX-7)}`,
  `Flash{intensity 1.0}` and per-actor `BodyHit{part: Abdomen, shooter: EntityId(u32::MAX-7)}` (cover-blocked, same rule
  as COMBAT's frag) — so COMBAT damage + MOTION ragdoll impulses (`dir`, `energy_j`) need no new event.
- External `Noise{Explosion, loudness >= 1.4}` (COMBAT frag = 1.5) blasts the destruction world with E = 6e5 J * loudness.
