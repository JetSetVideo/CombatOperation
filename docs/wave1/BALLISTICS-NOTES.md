# BALLISTICS — wave 1 notes (Special-forces specialist + Mathematician)

## What was built
Pure crate `crates/co_ballistics` (no Bevy, deterministic):
| File | What |
|---|---|
| `src/projectile.rs` | `Projectile` (pos, vel, mass, Ø, drag k, `Construction` Fmj/Expanding/Shot/Bolt, `deform` 0..1, own `Rng` seeded from (seed, id), inline `IdSet`s for actors already hit / already whizzed — no heap). `Projectile::fragment` = spall. |
| `src/world.rs` | `trait BallisticWorld { raycast_solids, raycast_bodies, raycast_bodies_into (alloc-free hot path, default forwards), near_actors (default no-op) }`, `SolidRef`, `BodyCandidate` (part, capsule, RayHit, armour), `NearCandidate`. |
| `src/step.rs` | `step(&mut Projectile, dt, &impl BallisticWorld, &mut Rng) -> Vec<BallisticEvent>` and allocation-free `step_into(.., &mut Vec)`. Events: Impact, Penetration, Ricochet, Stopped, BodyHit, NearMiss, Crack, Spall, Expired. |
| `src/solid.rs` | `penetrate`, `ricochet_chance`, `deform_gain`, `bend_toward` (pure, used by the table). |
| `src/body.rs` | layered tissue + armour per part, `traverse_body`, `wound_damage`, `Armour::{VEST, HELMET}`. |
| `src/history.rs` | `HitboxHistory` ring buffer (default 64 ticks, slots reused), `HitboxFrame` (actors + parts, bounding-sphere broad phase), `trace_at(tick, ray, max_t, exclude)`. |
| `src/mock.rs` | `MockWorld` + `humanoid(feet)` for tests/experiments. |
| `src/table.rs` + `examples/penetration_table.rs` | generator of `artifacts/ballistics/penetration_table.md`. |

Client `crates/co_game/src/plugins/ballistics.rs` (all in `CoSet::Ballistics`, chained):
`assign_armour` → `record_hitboxes` (HitboxSet → HitboxHistory every frame) → `range_rig` → `spawn_from_shots`
(ShotFired → projectiles, 9 pellets for 12ga) → `step_projectiles` (`step_into` over `ClientWorld` = WorldSolids +
latest hit-box frame + implicit ground plane y=0 as Dirt; translates to `GameEvent`s; telemetry) → `publish_view`
(fills `ProjectileView` every frame) → `draw_gizmo_tracers` (only with `CO_GIZMO_TRACERS=1`).

## Formulas (game-tuned)
- Flight: semi-implicit Euler, sub-steps ≤ 1/120 s: `v += (g − k·deform_factor·|v|·v)·h; x += v·h` with an exact
  segment test (solids + capsules) per sub-step; every interaction consumes its share of the sub-step time.
- Solid: path `L = t_exit − t_enter` (effective thickness along the path, so oblique = thicker);
  `cost = L · R_material · A₀ · mean_deform_factor · (1 + 0.35·(1 − cos exit_angle))`; pass if cost < E, residual E − cost.
  `deform_factor = (1 + d·(max_expansion − 1))²`, d grows linearly along the path (soft/medium/hard rates per construction),
  averaged with Simpson's rule → a solid split into abutting boxes costs the same as the whole solid.
- Ricochet: `p = ((θ − θ_r)/(90 − θ_r))^0.6 · (0.35 + 0.65·R/(R+300))`; if the round cannot get through, `p += (1−p)·0.6·x`.
  Bounce keeps `E·(0.3 + 0.5·elasticity)·sin θ`, leaves flatter than it came, roll from the projectile's own RNG.
- Exit deviation: bend toward the entry normal `0.25·sin θ·L/(L+0.15)` rad, tumble `(cost/E)·(0.02 + 0.1·sin exit)` rad.
- Spall: Glass 4 × 0.6 g, SheetMetal 3 × 1 g, Steel 2 × 1.5 g fragments, ≤ 0.5 × absorbed energy in total, 0.8 s life.
- Body (per actor along the path, never the same actor twice): front armour → bone shell (skull 7 mm, ribs 10 mm,
  pelvis 12 mm, hands/feet 6 mm) → flesh (resistance × clamp(v/350, 0.6, 2.5)) with a long bone chord when the
  path passes within 0.3·r of the limb axis → bone shell → back panel (vest). Heart wins over Chest/UpperBack/MiddleBack
  when on the same path. `damage = (1.5·√E + 6·min(1, E/50)) · part.damage_multiplier()`, `E = tissue J + 0.25·armour J`.
- Near miss: head within 1.5 m of a segment → `NearMiss`; if supersonic (> 343 m/s) also a crack
  `Noise{Gunshot, 0.5·caliber loudness}` at the passing point.

## How to see it
- `./target/debug/combat_operation --scenario ballistics_range --shots artifacts/shots/w1-ballistics/<run>`:
  player fires slots 0..3 at the bot behind the plywood fence (aim_at), selects slot 4, then the range rig
  (`RIG_SHOOTER = EntityId(9000)`, only in this scenario, on the harness clock) fires each Proving Ground piece
  with side-view cams: plywood→range dummy (`RANGE_DUMMY = EntityId(9001)`, hit-box-only humanoid at (1.5,0,−9) with
  one-off capsule meshes, this scenario only) and plywood→nearest bot (falls back to the dummy, counter `rig_dummy_fallback`), glass (spall), sheet metal (square + oblique), concrete (square + grazing),
  wood crate (9 mm / 7.62 / 12ga). Add `CO_BAL_DEBUG=1` for a per-event stderr log, `CO_GIZMO_TRACERS=1` for debug lines.
- Telemetry: `projectiles_live/_max_live/_fired`, `penetrations`, `ricochets`, `near_misses`, `supersonic_cracks`,
  `spall_fragments`, `body_hits`, `body_hits_<head|torso|pelvis|arm|leg>`, `impacts_<material>`, `armour_stops`,
  `player_impact_{x,y,z,material,energy_j}`, `rig_shots`, `ballistics_cpu_ms(_max)`.

## Measured
- `CARGO_TARGET_DIR=target-ballistics cargo test -p co_ballistics` → 18 unit + 12 integration = 30 passed.
  Mutation check: reverting the abutting-box rule makes `abutting_boxes_cost_the_same_as_one_solid` fail (1636 J vs 2497 J).
- run7 (`artifacts/shots/w1-ballistics/run7/`): 9 mm plywood 534→419 J → dummy Heart dmg 97 exit (005_008.3s.png: ink star + "WHAK!");
  7.62 plywood 3318→3232 J → bot Chest dmg 52 exit.
- run6 (`artifacts/shots/w1-ballistics/run6/rounds.txt`, from `events.log`): 9 mm plywood→Abdomen dmg 30 exit;
  7.62 plywood→Chest dmg 50 exit; glass 9 mm pass 534→503 J + 4 spall; sheet metal 9 mm stop, 5.56 pass 1744→900 J (+3 spall),
  7.62 at ~80° ricochet 3296→1869 J; concrete 0.3 m stops 9 mm/7.62/.50 (16540 J), 5.56 grazing ricochet 1721→641 J;
  wood crate 9 mm stop, 7.62 pass 3320→420 J then stops in the concrete wall behind.
- Perf (debug build): tour p50 18.45 ms vs 18.57 ms baseline probe (noise; other lanes building concurrently gave
  21–22 ms runs); `ballistics_cpu_ms` ≤ 0.081 ms in tour, ≤ 0.6 ms peak in the range scenario with the debug log on.

## Known gaps / requests (comms/requests-BALLISTICS.md)
- R1 shared armour field (today: local `BallisticArmour`, env `CO_BOT_ARMOUR=1` gives even-id bots vest+helmet).
- R2 move `HitboxHistory` into state.rs for NET lag compensation (today `plugins::ballistics::BallisticHistory`).
- R3 optional `NoiseKind::Crack`.
- Dead actors are not recorded in the hit-box history (corpses do not stop rounds).
- The glass pane breaks (DESTRUCTION) on the first round, so the 7.62/.50 glass shots then fly through the hole.
