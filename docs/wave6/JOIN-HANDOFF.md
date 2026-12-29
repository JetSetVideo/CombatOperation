# JOIN handoff (wave 6, round two)

Status words: SEEN = a picture I looked at. TEST = a test that runs the real system. UNPROVEN = not run.
Everything needs `CO_W6_ON=ALL` (or the row named). No git writes.

## Built
| # | What | Where | Row |
|---|---|---|---|
| 1a | A hostage hit by a blast leaves the agent's hands and gets his own mind back; so does everybody if the agent himself is knocked down | `knife/run.rs::blown_away` | E1 |
| 1b | The nearest thing on the line decides: a man in front covers the gun behind him | `ballistics/darts.rs::gun_hits` | E3 |
| 2 | One `Explosion` per blast. `destruction.rs` no longer answers a foreign one; `launcher::Echo` is gone | `destruction.rs`, `co_destruction/sim.rs::apply_foreign_explosion` | B3 |
| 3 | Dart puts the dog to sleep (3 s); a roll throws it off and cannot be bitten; the whole dog lies along a slope | `darts.rs::DOG_IDS`, `dogs.rs`, `co_motion/quad.rs` | E6, E7 |
| 4 | An unarmed guard shoves: 0.45 s warning, 8 hp, 0.7 s stagger, never the last 25 hp | `co_ai/disarm.rs::Blow`, `co_motion/pair/work.rs::shove`, `bots.rs` `Plan::Melee` | E3 |
| 5 | Careful shot: reticle on the gun or its hand, sights up, still, 0.35 s = cone 0.30 deg. The reticle closes when it is ready. A long gun still needs two pistol hits in 2 s; the first now stings him for 1.2 s (uses a step of the stun ladder) | `co_combat/disarm.rs::Careful`, `combat.rs::fire` | E3 |
| 6 | After a kill the agent steps out of the body by himself, never against the stick, a wall or an edge | `knife/run.rs::{gap, way_out}` | E1 |
| 7 | Scenarios with keys only, see below | `scenarios/join6_*.json` | |
| + | Wind table H2 (M1 to M11); tag shows the bound STRIKE key | `state/wave6.rs::wind_of_place`, `settings.rs::StrikeLabel` | H2 |

## Found while playing, fixed
- The leash stretched by 66 cm when a searching handler turned round and left. Now the dog is dragged (`co_ai/dog.rs::LINE_M`), and heels up to 5.5 m/s (was 3.8) beside a running man.
  `STRAIN_M` 1.25 -> 1.0 m: at 1.25 the line was too short for his hand.
- The dog was hit by a round during the unclip, most likely a guard's (the shooter was not logged). Guards hold fire while a dog is on the line (`AiWorld.dogs`, telemetry `ai_dog_holds`).
- A dog hurt on the leash limped off with the line still in the man's hand, 9.6 m too long.

- A round at a closed reticle hit the end of the forearm first and only wounded him: within 8 cm it counts as the hand (`WRIST_M`).
- A guard who sets off as the shot breaks: the closed reticle holds for 0.12 s and the round goes to the gun if it is within 10 cm (`Careful`, `CAREFUL_NEAR_M`).

## Seen in the window (`CO_W6_ON=ALL`, keys only)
| Scenario | Result |
|---|---|
| join6_dart_cover (M5) | 1 dart, asleep, 0 guards Alerted or Combat, 0 BodyHit |
| join6_dog_alarm (M5) | guard sees the agent, 1 release, bites, F shakes it off; leash 0 cm over |
| join6_dog_roll (M5) | 2 bites, 2 thrown off by rolls, leash 1 cm over |
| join6_pistol (bench) | two careful shots take the rifle |
| join6_pistol_officer (M5) | standing guard with a pistol: 6 of 6 places, one press each |
| join6_unarmed (bench) | 100 -> 92 per shove; the second stagger is refused by the stun immunity (CRITIC-8) |
| arms6_kill | 45 cm of floor between stance and body |
| join6_hostage_blast | thrown at 6.37 m/s, 3.2 m, up again, walks |

## Open
- NOT RUN: any full mission with these rows on. The balance of shove, dog and careful shot is untested there.
- NOT RUN in the window: dart on the dog, dog on the banks of M1, M3, M7 (tests only), M7 with the longer guard step.
- A guard who WALKS away hides his gun hand: earlier runs against a guard setting off took the gun in 1 of 6.
- `guard_dt`: guards step 0.1 s at most while I3 is on (0.05 off). The dog still steps 0.05.
- While a dog hangs on the agent (4 s at most) nobody shoots at him. Deliberate.
- BRAIN's question (does `LetGoAlive` on a surrendered man send him to the alarm?) is unanswered.
- For the parent: a guard goes to the bullet hole, not the shooter (`messages-JOIN.md` item 2).

## Telemetry
`arms6_shot_careful01` (at the moment of fire), `arms6_blown_away`, `arms6_dogs_darted`, `arms6_careful01`, `arms6_feet_gap_cm`, `ai_blows`, `ai_blows_hit`, `ai_dog_holds`.

## Commands
```
CO_W6_ON=ALL cargo test -p co_game plugins::        # tests of a closed row print SKIPPED without CO_W6_ON
CO_W6_ON=ALL ./target/debug/combat_operation --scenario join6_dart_cover | join6_dog_alarm | join6_dog_roll | join6_pistol_officer
CO_W6_ON=ALL CO_W6_BENCH=1 CO_ARMS6_START=38.2,6.4,90 ... --scenario join6_pistol
CO_W6_ON=ALL CO_W6_BENCH=1 CO_ARMS6_START=36.9,6.4,90 ... --scenario join6_unarmed
CO_W6_ON=ALL CO_W6_BENCH=1 CO_ARMS6_START=35,8,0 CO_ARMS_TEST_BLAST=5.0,bot,6.5,2 ... --scenario join6_hostage_blast
```
`join6_pistol_officer` (a guard with a pistol, one press) starts with `CO_ARMS6_START=26.4,-21.0,-90`; five more places: `24.5,-21.5,-90` `25.5,-24.0,-90` `27.0,-18.6,-90` `28.0,-18.0,-40` `23.0,-22.5,-90`.
