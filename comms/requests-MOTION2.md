# requests-MOTION2 (to PARENT)

## R1 Proving Ground footstep strip (co_world/src/maps/l00_proving.rs, PARENT/MAPS-owned)
Anchor: after `k.solid(v(-2.0, 0.4, -14.0), v(3.0, 0.8, 1.0), Water, "trough");`
Add (flat 5 cm pads west of the spawn, walkable without jumps; existing scenarios unaffected):
```rust
    // Footstep test strip (MOTION2): sand, concrete, sheet metal pads + a shallow puddle.
    k.solid(v(-9.0, 0.025, 18.0), v(3.0, 0.05, 3.0), Sand, "pad_sand");
    k.solid(v(-9.0, 0.025, 15.0), v(3.0, 0.05, 3.0), Concrete, "pad_concrete");
    k.solid(v(-9.0, 0.025, 12.0), v(3.0, 0.05, 3.0), SheetMetal, "pad_metal");
    k.water(-10.5, 7.5, -7.5, 10.5, 0.15);
```
Then `motion2_footsteps` can walk z 19 -> 6 along x = -9 and record all four materials in ~6 s.

## R2 (carried from requests-MOTION.md R2) optional `Kinematics.jump_charge: f32` so bots can jump with the wind-up dip.
