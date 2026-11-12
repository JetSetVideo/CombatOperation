# DESTRUCTION — wave 1 notes (Engineer + Programmer #3)

## What was built
Pure crate `co_destruction` (no Bevy) + client plugin `crates/co_game/src/plugins/destruction.rs`.

| Piece | Where |
|---|---|
| Cells per destructible solid (~0.5 m, cap 512/solid; HP = structural_strength x volume, x0.2 for thick wood = hollow crates) | `co_destruction/src/world.rs:293` (`add_solid_inner`) |
| Greedy box re-cover (6 axis orders, keep smallest; only pieces that contained a dead cell are replaced) | `merge.rs:19,73`, `world.rs:678` `recover_solid` |
| Cover checker (every live cell in exactly one box, no dead cell covered) | `merge.rs:87` |
| Bullet impact (0.5 dmg/J; 60 % to the nearest cell, 40 % spread over r = 0.45 m), concrete chips only | `world.rs:586` `apply_impact`, `:376` `apply_impact_at` |
| Structural support: BFS from roots (cells touching ground y=0, indestructible solids, solids floating at load = anchored) through face-contact links (also across solids); unsupported cells fall as debris | `world.rs:466` `supported`, `world.rs:642` `finalize` |
| Debris: sphere-approx boxes, restitution = material elasticity, Coulomb friction, sleep after 0.35 s < 0.18 m/s, pool 256, life 45 s | `debris.rs:94` |
| Heat: lumped cells, exact pairwise exchange (any dt stable, energy conserved), Newton air cooling, ignition at `ignition_temp`, flames hold 1100 K and lick neighbours (5 MW/m^3 game), burn-through 14 s, water quenches | `thermal.rs:16`, `sim.rs:252` |
| Explosions: I(r) = E / (4 pi max(r, 0.6)^2) J/m^2; cell damage = I x face area x 0.5; flash heat dT = 0.02 K per J/m^2; occlusion x0.5 per destructible / x0.12 per indestructible box in between; debris impulse; chain reactions (0.15 s stagger) | `sim.rs:11,126` |
| Explosives: barrel (600 HP, 1.6 MJ), gas canister (250 HP, 0.7 MJ). Bullets add pressure (0.12 dmg/J); pressure >= 1 -> puncture + fuse (0.9 / 0.6 s); HP <= 0 -> instant; heat > 373 K cooks them off | `world.rs:101`, `sim.rs:86` `damage_explosives_of`, `sim.rs:224` `run_fuses` |
| Power graph: undirected wires, generators -> cables/switches -> lamps/alarms; sinks never wired to a generator are on mains; water touching a live cable/switch shorts it (spark heats cells within 0.8 m); cut/wrecked node -> downstream dark | `power.rs:209` |
| Client: build in PostStartup from `WorldSolids`; consume Impact / Penetration / external Noise{Explosion >= 1.4}; apply Diff (dead `alive=false` + despawn, new boxes APPENDED, unit-cube mesh scaled, parent material handle reused); `Destroyed`/`Ignited`/`Noise`/`Flash`/`BodyHit` (blast on actors) events; `InteractiveC.on/hp`; `WorldLights.on` + matching Point/SpotLight intensity; pooled debris, cone flames, smoke, fireball | `destruction.rs:156,264,310,398,423,445,585` |
| Test bed (env `CO_DESTRUCTION_TESTBED=1`): barrel on a crate 6 m ahead of spawn, gas canister, wooden shed + fabric curtain, generator -> cable A -> lamp A, generator -> cable C -> lamp B | `destruction.rs:658` |
| A/B switch `CO_DESTRUCTION_OFF=1` (lane fully off) for perf comparisons | `destruction.rs` plugin build |

## Tests — `CARGO_TARGET_DIR=target-destruction cargo test -p co_destruction` -> 15 passed
merge cover exact (300 random masks: 8913 live cells -> 2704 boxes); world cover exact after 400 random impacts
(+ new piece ids appended in diff order); explosion falloff monotonic + damage by distance 330 > 59 > 15 > 4.6 > 1.5,
occlusion behind concrete 82.5 -> 9.9; heat drift <= 1.9e-7 relative for dt = 0.016 .. 1e7 s, temperatures stay inside
the initial range, converges; fire runs the 4 m wood beam (far end lit at 16.5 s), concrete never ignites but warms;
power cut downstream / switch / wrecked generator / mains lamp; water short; table collapse (14 cells fall, cover exact);
barrel chain = 2 explosions + wall ignition; debris bounce apex 0.492 m for e = 0.5 from 2 m (ideal 0.5), sleeps, rests on
a crate; concrete chips only; plywood breaks in 1 rifle hit; crate in 2 rifle hits; blast cuts the near cable but spares
the generator (3.6 m) and lamp B (6.9 m).

## How to see it
- `./target/debug/combat_operation --scenario destruction_range --shots artifacts/shots/w1-destruction/<run>`
  (rifle bursts + shotgun on the plywood fence; run range7: 22 plywood impacts -> 12 cells destroyed, 1 collapsed).
- `./target/debug/combat_operation --scenario destruction_crates --shots ...` (crate stack; crates1: 5 cells, 34 debris).
- `CO_DESTRUCTION_TESTBED=1 ./target/debug/combat_operation --scenario destruction_testbed --shots ...`
  (testbed3: barrel shot at 2.6 s -> 2 explosions, powered_lights 2 -> 1 (lamp A dark, lamp B lit),
  burning_cells 0 -> 7 -> 20 -> 38 -> 56 -> 59 peak -> 10 at 22 s, 171 cells destroyed).
- Digest: `sh artifacts/destruction/summarise.sh <run>`; flame pixels: `uv run --with pillow python artifacts/destruction/pixstat.py <png>`.

## Perf (tour scenario, debug build, machine shared with 9 lanes -> frame times noisy)
| run | p50 ms | lane CPU |
|---|---|---|
| `CO_DESTRUCTION_OFF=1` #1 / #2 | 18.73 / 23.82 | 0 |
| destruction on #1 / #2 | 29.44 / 18.60 | `destruction_sim_us` median 3.1 / 2.8 us; whole chain (incl. scheduler gaps) median 58 / 45 us |
The p50 swing between identical runs (+-5 ms) is load noise; the lane's own measured cost is < 0.06 ms/frame idle.
Thermal pass is skipped while every cell is at ambient (`thermal_idle`). Bursts: a barrel blast frame measured 116 us.

## Telemetry counters
`cells_destroyed`, `cells_collapsed`, `debris_live`, `burning_cells`, `powered_lights`, `explosions`,
`destruction_pieces`, `destruction_sim_us`, `destruction_us`.

## Known gaps
- Scenarios aim with `look` rates: recoil climbs the pitch, so hit counts vary per run (R1 asks for `aim_at:"point:x,y,z"`).
- `CameraOverride` (`cam` key) is not honoured yet (CAMERA lane, wave 1b): the "close-up" frames are gameplay camera.
- `WorldSolids` grows: dead entries are never compacted (index stability). Fine for a mission; compaction needs a remap
  contract with BALLISTICS/AI.
- Debris do not collide with each other or with actors; falling cells become independent debris, not rigid clusters.
- Fire does not yet hurt actors standing in it (needs a COMBAT damage source; could emit BodyHit like blasts).
- Bullet damage uses `Impact.energy_j` on arrival (BALLISTICS-8 N1): big fast rounds chew more cells than they
  physically absorb; switch to `energy_j - Penetration.energy_left_j` per projectile id if a cleaner hole is wanted.
- Body impacts (Flesh/Bone/Kevlar) are ignored by the destruction world (BALLISTICS-8 N2).
- Water shorting needs a Water solid touching the cable; no splashing/rain wetness yet.

## Requests to PARENT
See `comms/requests-DESTRUCTION.md`: R1 harness `aim_at:"point:x,y,z"`; R2 optional `InteractiveC.aabb`.
