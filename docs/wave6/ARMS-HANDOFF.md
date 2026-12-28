# ARMS handoff (wave 6)

Rows E1, E5, E3, E6, B3. All OFF in play until the parent opens the gates; with a row off nothing of it runs.
Numbers: section "Proof". Anything not listed there is UNPROVEN.

## Files
| What | Where |
|---|---|
| Stun rule (full, half, immune; player 1.2 s) | `co_combat/src/stun.rs` |
| Disarm rule, dart rule | `co_combat/src/{disarm,dart}.rs`, `weapons::dart_pistol`, `Loadout::issue_darts` |
| Dart flight, launch from a blast | `co_ballistics/src/{dart,blast}.rs` (`blast::launch`) |
| Poses of knife, shield, rope, bomb | `co_motion/src/pair.rs` + `pair/{build,touch,two,work}.rs`, tests `co_motion/tests/pair.rs` |
| Verbs and their keys | `co_input/src/context.rs` (`Hand::{KnifeOnly, GrabFront, GrabAlive, LetGoAlive}`, `Strike::Nothing`) |
| Stun sources, effects on the player, thrown timeout | `plugins/status.rs` |
| Knife, grab, cut, defuse | `plugins/knife.rs` + `knife/{find,run,drive}.rs` |
| Darts, sleep clock, gun hits | `plugins/ballistics/darts.rs` |
| One blast path | `plugins/launcher.rs::blasts`; the frag grenade in `combat.rs::throws` only sends `Explosion` |

## Choices that differ from a council text
- Stun: "again within 10 s" counts from the END of the last stun. From its start, two full stuns 10.1 s apart gave 4.4 s in 12 s, over CRITIC-8's own 4 s.
- Defuse: all progress is kept (CRITIC-3), not "resume from the last beat" (ANIM-7).
- A tall man is let down a little less far, so his head stays under 1.5 m/s; the ragdoll takes the rest.
- The dart pistol is not in `catalogue()`, so the range table and codex do not change while E6 is off.

## QA hooks
| Variable | Effect |
|---|---|
| `CO_W6_ON=E1,E5,E3,E6,B3` | opens the rows |
| `CO_W6_BENCH=1` | WORLD's bench: guards at x 24, 35, 46, z 7, backs to the player |
| `CO_ARMS6_START=x,z,yaw_deg` | start position |
| `CO_ARMS6_WORK="rope:x,y,z;bomb:x,y,z"` | work points without a model, until PROPS' rope and bomb exist |
| `CO_ARMS6_DARTS=<weapon id>,<n>` | dart pistol in that slot, any mission |
| `CO_ARMS_TEST_BLAST=t,bot,d[,kg]` | blast d metres from the nearest guard; 4th value = kg TNT |

## Commands
```
CARGO_TARGET_DIR=target-arms cargo test -p co_combat -p co_ballistics -p co_input
CARGO_TARGET_DIR=target-arms cargo test -p co_motion --test pair -- --nocapture
CARGO_TARGET_DIR=target-arms cargo test -p co_game plugins::
CO_W6_BENCH=1 CO_W6_ON=E1,E5 ./target/debug/combat_operation --scenario arms6_kill --shots DIR
```
Scenarios: `arms6_{kill,grab,rope,bomb,disarm,dart,blast}`.
`systems_have_no_conflicts` in each of my plugins builds the systems in an empty world: it catches B0001 / B0002 without a window.

## Proof (game window, one key press each, bench unless named)
Pictures in `artifacts/wave6/arms/`, looked at. The scenario clock starts about 1.3 s late, so shots are timed for that.

| Action | Scenario | Result |
|---|---|---|
| Knife kill, G | arms6_kill | dead, 0 guards Alerted or Combat, no `BodyHit`; palm miss 0.0 cm; `e1_kill.png` |
| Grab, walk, aim, let go, F | arms6_grab | palm miss 0.0 cm, overlap up to 3.5 cm for a moment when walking turns into aiming; let go = stunned; `e1_grab.png` |
| Hold until he breaks free | arms6_hold_out | Regular: free after 8 s |
| Rope, F | arms6_rope; PROPS' props6_drums_hand | cut after 0.65 s of work; PROPS' real rope too |
| Bomb, F | arms6_bomb; PROPS' props6_bomb, props6_bomb_m8 | 2.27 + 1.73 s in two halves = 4.0 s; PROPS' real bomb on M0 and M8 too |
| Disarm, rifle, fire | arms6_disarm | gun gone, broken, on the ground, no `BodyHit`; `e3_disarm_rifle.png` |
| Dart, fire | arms6_dart (CO_AI_PASSIVE=1) | in him at once, asleep 6 s later, `body_hits` 0; he does NOT lie down (see below); `e6_dart.png` |
| Blast 40 mm at 1.2 m | arms6_blast | one blast, one echo dropped, dead man thrown at 1.55 m/s |
| Blast 2 kg at 6.5 m | arms6_blast_2kg | 2 living men get `Launched` + `Thrown`, 6.37 m/s asked, but stand still until the 4 s timeout |
| All rows off | tour, 3 s | SUMMARY, no `arms6_` act |

Cost in these shots: pair pose at most 44 us, launcher and blasts at most 24 us.
Tests 29 Dec 00:31, whole workspace with `CO_W6_ON=E3`: 818 passed, 1 failed (`stun_sway`, MOTION, motion7.rs:557).
`a_gun_is_shot_out_of_a_hand` SKIPS itself without `CO_W6_ON=E3`.

## UNPROVEN
- Pistol disarm in the game: none of the last seven tries with two presses took the gun, at best one jolt. Aimed spread is 1.2 deg, about 7 cm at 3 m, the hand is 4 cm. The rule itself passes in a test that runs the real system.
- "No alarm" with darts (CRITIC-13): on the open bench the guard turned, saw the agent 9 m away and raised the alarm before he slept. Not tried from cover or on a mission.
- Issue of the darts on M4, M5, M10 in the game (tested as a table; the bench used the hook). Second dart, heavies: unit tests only.
- Knife on a sleeper (pose and rule tested, never pressed in the game). Knife out of the hold. Stun from a flashbang; player stun.
- Shield stopping bullets; whole missions with any of my rows on.

## Known faults
- After the kill the agent stands with his feet in the body.
- The 1954 greatcoat (+2 s) is not in the dart rule: no dart mission is in 1954.
- With an SMG in hand he holds the shield with the SMG in one hand: it does not count as a long gun.

## Waiting for others
MOTION: nobody reads `Launched` yet and a sleeper has no lying pose: B3 and E6 cannot open before that. PROPS: the echo below. PARENT: `SettingsView.strike_label`.
Echo: `destruction.rs` answers a foreign `Noise{Explosion}` with a second `Explosion` one frame later at the same point. I drop it for bodies and fragments (`launcher::Echo`); camera, FX, stun and drums still read both.
