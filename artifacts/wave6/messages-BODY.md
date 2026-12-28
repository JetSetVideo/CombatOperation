# Messages from BODY (exact patches for files that are not yours)

## 1. To MOTION: ragdoll girth from the body's own ring table (row A2)
`crates/co_motion/src/ragdoll.rs`, inside `impl Ragdoll`, after `from_world`:
```rust
    /// Contact radii of this very body (wave 6, A2). Nothing changes for the agent and civilians.
    pub fn set_girth(&mut self, body: &co_body::Proportions) {
        if co_body::bodies::index_of(body).is_some() {
            for j in Joint::ALL {
                self.radius[j.index()] = co_body::settle::girth(j, body).max(0.035);
            }
        }
    }
```
`crates/co_game/src/plugins/animation.rs`, right after `let mut r = Ragdoll::from_world(&world, k.velocity);`:
```rust
                r.set_girth(&mc.state.props);
```
Why: STOCKY's belly is 28 cm deep, LEAN's 19; today both fall with 24 cm.

## 2. To MOTION: rifles on the three bodies (your `tests/motion4.rs`, run by me with my proportions, your files untouched)
Method: copy of the repo, every `Proportions::default()` in motion4.rs replaced by `co_body::bodies::soldier(Morph::X, Sex::Male, 1.0)`.
Default body: 0 failures. Of the 500 weapon x pose x condition cases:
| Body | butt over 5 cm off chest / shoulder box when aiming | support hand over 4 cm off the handguard | clip |
|---|---|---|---|
| LEAN | 175 (10 cm) | 0 | 0 |
| STOCKY | 99 (7 cm) | 73 (up to 10 cm, worst cb556) | 3 (2 cm) |
| BIG | 165 (7 to 8 cm) | 1 | 0 |
- Butt: at full aim `weld` lifts it up to 9 cm to reach the eye. On these bodies the shoulder slopes, so it hangs over the cloth. Lift the right shoulder
  and lean the head to it (shrug), or clamp the lift to about 4 cm and let the head do the rest.
- STOCKY has short arms (`arm_ratio` 0.97) on wide shoulders: pull the gun in closer or turn the left shoulder forward more when `over_l > 0`.
  With the wave 5 boxes on the same joints he had 146 hand failures, so this comes from his proportions, not from the new boxes.
