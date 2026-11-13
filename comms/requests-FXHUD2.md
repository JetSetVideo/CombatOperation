# requests-FXHUD2

## R1 (PARENT, co_core + combat.rs): explicit smoke event
COMBAT's smoke grenade (combat.rs ~L487) only emits `Noise { kind: Impact, loudness: 0.3 }` — identical to a ricochet noise.
FXHUD2 currently detects it heuristically (0.3 Impact from an actor id with no Impact/Ricochet/Penetration/Destroyed within 0.6 m
the same frame). Proposed: in `crates/co_core/src/events.rs` enum `GameEvent`, after `AlarmRaised { .. },` add
`/// A smoke screen starts here (radius m, seconds). COMBAT emits; FX draws, AI sight should treat it as opaque.`
`SmokeDeployed { pos: Vec3, radius: f32, seconds: f32 },`
and in combat.rs `Throwable::Smoke => {` add `events.write(SimEvent(GameEvent::SmokeDeployed { pos: t.pos, radius: 3.0, seconds: 8.0 }));`.
FXHUD2 will then match `GameEvent::SmokeDeployed` (one line in fx_events) and drop the heuristic.
