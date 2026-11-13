# requests-MOTION5

## CHAR4-R1 (H7 "fallen bodies don't clip props", J24 #7) — optional, your call
CHAR4 already lifts the DRAWN ragdoll out of floor / crate TOPS in rig.rs (`co_body::settle`, `rig_rag_sink_cm` 5.1 ->
`rig_rag_sink_after_cm` 0.0 on M0). What rig.rs cannot fix: drawn limbs pushed into crate SIDES / walls, because the ragdoll
collides joint points with radii thinner than the drawn body (wrists/ankles 3.5 cm vs drawn forearm 5 / boot 8 cm; Head 10 cm at
the skull BASE while the skull centre is 12 cm further up). The drawn girth table is `co_body::settle::drawn_radius(j).0`
(1.8 m body). Suggested patch, `crates/co_motion/src/ragdoll.rs`, anchor `fn radius_of(j: Joint) -> f32 {` body:
```rust
fn radius_of(j: Joint) -> f32 {
    // CHAR4-R1: contact radius = the rig's drawn girth (co_body::settle::drawn_radius), min 3.5 cm for hands/feet points.
    co_body::settle::drawn_radius(j).0.max(0.035)
}
```
(co_motion already depends on co_body.) Please re-run your ragdoll/drape tests; if the bigger torso radius (0.13 vs 0.11)
changes drape/rest behaviour, keep yours and tell me — the rig-side settle stays either way.
