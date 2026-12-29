# Wave 7 spec: ALERT (A1-A9, H2)

Law: `lab/co_law/src/alert.rs`. Sheet: `artifacts/wave7/alert/alert_sheet.svg` (+ `.png`), made by `cargo run --offline --example alert_sheet`.
Marks: [read] = seen in the code on 28 Dec about 23:40, wave 6 still editing. [ran] = output of the lab. [guess] = neither. **Nothing here is in the game.**

## 1. What the player sees
| Row | On the page |
|---|---|
| A1 A2 | Nothing round the radar while calm. A ring appears grey, then yellow, orange, red. RADAR draws it; the ALERT bar goes |
| A3 A5 | Yellow: guards leave their rounds and search in pairs. Orange: guns up, exits held. Red: shot on sight. Grey: they only look up |
| A4 | Hide, and the ring waits, then falls: fast just under a threshold, slowly just above the next one down. Full red to nothing 43.4 s [ran] |
| A6 | A guard who sees a friend aim lifts his own head about a second later. One who cannot see him does not |
| A7 | A sniper has a needle, a sentry a fan, a smoker a stub, a dog a wide short bowl. Behind every man is a way in |
| A8 | Each role is known by posture, gear, habit and the sign over his head |
| A9 | Calm guards look alive: idle acts at 1.15 x wave 6, never slower (D32) |
| H2 | Below yellow the scene alert puts no push on the hostage's danger; at full red it pushes with all its weight |

## 2. The loop
```
senses -> Mind (each guard, unchanged) -> Report -> pressure -> SceneAlert -> Latch -> order -> guard acts
                    ^                                                                        |
                    +------------------ contagion <- lobe + line of sight <------------------+
```
Three rules keep it from feeding itself:
1. The scene never writes `Mind.level`. It gives orders; `order` takes the higher of the scene level he has been told and his own state.
2. A guard whose cause is `Ally` sends no report. In an 8-man loop test a fight cools to Calm in 38.3 s with this rule, 78.2 s without [ran].
3. A copy is always weaker than its source (factor <= 0.95) and tires after 20 s. Two men staring at each other calm down.

## 3. Laws
| Function | Range | Meaning |
|---|---|---|
| `pressure(reports)` | 0..1 | Surest report plus a small bonus for company. Unsure men (own level <= 0.5) never pass 0.75, 60 of them included. Red needs one man in Combat |
| `SceneAlert::step` | 0..1 | Rises toward pressure. A report holds the ring only while it is worth the ring's present band; a weaker one lets it sink |
| `fall_rate(a)` | > 0 | Contract law, unchanged for legal input |
| `Latch::step` | `Level` | Up at once, down one step at a time, 0.03 under the threshold and after 2 s at least. **Colour, disc snap and orders all read this**, not `Level::of(a)` |
| `to_scene`, `to_own` | 0..0.9, 0..1 | A guard's 0.25 0.5 0.8 1.0 onto the scene's 0.10 0.35 0.65 0.90 and back |
| `order(level, rank, role)` | table | Duty, gun, fire permission, group size: section 4 |
| `panic01` | 0..0.8, civilians 1 | Compare with ONE number drawn per man at spawn. Red, no loss: Recruit 0.35, Regular 0.09, Elite 0. Three down and alone: 0.80, 0.27, 0 [ran] |
| `contagion(me, seen)` | 0..0.86 | Scene units taken over from one ally. Use the largest, never the sum |
| `word_s(distance, radio)` | 0..60 s | When a far post hears of a new level: runner at 5 m/s, or radio and bell at once |
| `cone`, `lobe` | 0..1 | Near wide lobe, far narrow lobe, soft edges; zero from 120 deg on; darker is never better for him |
| `gaze_sweep` | +-1.5 x 35 deg | Head turn; advance the phase by `dt * tempo / 6 s` |
| `tempo` | 0.3..1.3 | Calm 1.10 / 1.15 / 1.15 by rank, dog 1.0; 1.15 at red [ran] (D32) |
| `hostage_push` | 0..1 | Input to MISSION's danger curve; `mission.rs` already uses it [read] |

### Main parameters (all in `AlertLaw PressureLaw GuardLaw ContagionLaw ConeLaw`, id prefix `alert.`)
| Name | Default | Bounds | Up means |
|---|---|---|---|
| `rise_per_s`, `fall_per_s` | 0.9, 0.03 | 0.1-4, 0.005-0.2 | fills, empties faster |
| `hold_s` | 1.5 s x level | 0-6 | longer wait before falling (6 s at red) |
| `margin`, `stay_s` | 0.03, 2 s | 0-0.08, 0-8 | steadier levels |
| `lone`, `tell_s` | 0.6, 1.2 s | 0.2-1, 0.1-6 | a man alone counts for more; more time to silence him |
| `crowd` | 0.15 | 0-0.5 | company adds more |
| `calm_tempo`, `top_tempo` | 1.15, 1.15 | 0.35-1.3, 1-1.3 | quicker calm, hastier red |
| `keep`, `delay_s`, `tire_s` | 0.85, 0.8 s, 20 s | 0.3-0.95, 0.2-4, 5-90 | stronger, later, longer copying |
| `near_half_deg`, `near_m` | 55, 14 m | 30-80, 4-25 | sees more beside him |
| `far_half_deg`, `far_m` | 25, 55 m | 5-45, 20-90 | sees more ahead |

Coefficients at 1.0: `k_fall k_crowd k_tempo k_panic k_contagion k_width k_range`. A level tunes these first.

## 4. Behaviour table (Regular; differences in brackets)
| Role | Calm | Noticed | Search | Hunt | OpenFire |
|---|---|---|---|---|---|
| Guard | rounds, slung | rounds (Elite: looks up, gun ready) | search x2 (Recruit x3, Elite alone) | search, gun up (Elite: holds an exit) | assault x2 (Recruit x3, Elite alone) |
| Sentry | post | looks up | looks up, gun ready | holds exit | holds exit |
| Sniper | post | overwatch | overwatch | overwatch | overwatch |
| Officer | rounds | looks up | commands | commands | commands |
| Heavy | post | looks up | holds exit | holds exit | assault |
| Civilian | rounds | looks up | flees | panic | panic |
| Dog | rounds | looks up | search on the leash | assault: pulls, then released (DECISIONS D7) | assault |

Fire: `AfterChallenge` below red, so wave 6's HALT stays. `OnSight` at red skips the HALT. It is a permission: he must still have the agent in
sight in his own Combat state, and the threat budget (two shooters) still counts.

## 5. Where it goes in the game (gate 7.1: ring; gate 7.2: minds)
| Place [read] | Change | Writer -> reader |
|---|---|---|
| `co_ai/src/scene.rs` (new) | Move the law here; use `co_core::Rank` and `skill::Role`, delete my twin enums | - |
| `plugins/bots.rs`, new system after `brain` | One `Report` per living, awake, free guard with cause != Ally, then `pressure`, `step`, `Latch`; new resource `SceneAlertR { alert, latch }` | bots -> hud, mission, animation |
| `bots.rs::snapshot_bots` | `Snap` gains the `Act` he shows | bots -> bots |
| `bots.rs::brain`, where `s.ally` is set from a voice or shot | Also set it from the largest `contagion`, through `to_own` | bots |
| `bots.rs::brain`, after `beh::choose` | `order` picks the calm-side duty (search, hold exit, look up); flee, hide, challenge and disarmed keep priority | bots |
| `co_ai/challenge.rs`, `ChalIn.may_start` | False at `Fire::OnSight` | bots |
| `co_ai/senses.rs::see_with` | `lobe` replaces `acuity * distance_falloff`; walls, smoke, light, motion, silhouette stay | bots |
| `plugins/hud.rs`: `alert_fill`, `cone_rgba` | Bar deleted; ring from RADAR; cone picture per role from `lobe` | hud |
| patrol speed and idle clip | Both times `tempo`, never one alone, or the boots slide | animation |
| `plugins/mission.rs` | `StayUndetected` keeps reading `AlertState::Combat`: a red ring and a failed objective stay two things | - |

Facts that matter [read]: `Mind::step` caps an ally's call at 0.7, so contagion alone can bring a man to Searching, never to Alerted. I keep that cap.
Every `Gunshot` or `Voice` of an ally already gives 0.7 by ear; contagion adds only the silent part, by eye.
A silenced guard: a man in Combat who has told nobody is worth 0.6, over the Search threshold and below Hunt. Take him within 1.2 s and the ring starts to fall.

**Cost [guess]:** 14 guards give 182 pairs. `lobe` first; one ray only for pairs above `see_min`, each pair 4 times a second, spread over frames. Measure `ai_us`.

**Wave 6 already gives:** ranks, HALT, one alarm runner, two shooters, follow, bodies, sleepers, idle scenes. None is rebuilt here.
**Switches:** `CO_W7_OFF=A3` scene and orders, `A6` contagion, `A7` cones, `A9` tempo. With all off, wave 6 must return exactly.

## 6. What the new cones change (time until a Regular guard starts Searching, agent walks upright; wave 6 / new, seconds) [ran]
Formula port of `senses.rs` + `MindParams`, open ground, no confirmation in the game. "-" = never.

| | 0 deg | 30 | 45 | 60 | 80 |
|---|---|---|---|---|---|
| day 5 m | 0.8 / 0.8 | 0.8 / 0.8 | 0.8 / 0.8 | 1.5 / 0.8 | 2.4 / 3.9 |
| day 10 m | 1.2 / 1.2 | 1.2 / 1.4 | 1.2 / 1.6 | 2.3 / 1.7 | 3.6 / 7.9 |
| day 20 m | 2.8 / 2.8 | 2.8 / 3.3 | 2.8 / - | 5.5 / - | 8.7 / - |
| day 35 m | 8.5 / 8.5 | 8.5 / - | 8.5 / - | - / - | - / - |
| night 5 m | 6.2 / 6.2 | 6.2 / 7.3 | 6.2 / 7.4 | - / 7.9 | - / - |

Straight ahead nothing changes (tested to 1e-5). To the side at range the player becomes much harder to see: **the game gets easier there.** The head
sweep of 35 deg gives part of it back. If missions turn too easy, raise `far_half_deg` before anything else.

## 7. Proof
Lab [ran]: 16 tests in `alert.rs`, 11 hostile ones by VERIFY. Six lines broken on purpose, six tests failed:
hold rule, crowd cap, latch margin, contagion cap, range in the dark, fire permission.

In the game, still to do:
| Row | Scenario | Passes when |
|---|---|---|
| A1-A4 | seen for 6 s, then hidden | telemetry `scene_a` follows the lab curve within 0.05; one picture per colour |
| A3 A5 | one mission with a noise, a sighting, a fight, an escape | trace shows rounds -> search -> hunt -> rounds; nobody shoots on sight below red |
| A6 | two guards, wall between them on and off; `CO_AI_PASSIVE=1` | he reacts in 1-2 s without the wall, never with it |
| A7 | walk in at 0, 45, 80 deg at 10 and 20 m | times within 20 % of the table above |
| A9 | `Bench` in `wave6_tests`, then a close-up of an outpost | calm patrol speed = today, idle acts 1.15 x (D32); no boot slides more than 2 cm |
| all | the ten mission runs, each switch on and off | same grades or better; M5 watched first, it broke in wave 6 |

## 8. Risks
- **Too easy off the gaze** (section 6). Highest risk; it can be tuned.
- **Search flashes by:** from grey to orange took 0.65 s in the sheet when a sure guard reported. The rule is right (he is sure) but the player hardly sees yellow.
- **Everybody hunts at once:** use `word_s` per post, or 14 men turn on one frame.
- `HoldExit` needs exits. I found no exit list; `threat::exit_point` gives one point per fight. MISSION or WORLD must name them.
- Search pairs share a path through one door: wave 6's follow rule may jam them [guess].

## 9. What I would refuse or cut
- **Panic in Elite or Regular men as a random draw each frame.** One draw per man for the whole mission, or they flicker between fear and fight.
- **The scene alert as a sense.** Guards must not know where the agent is because the ring is red. They get a duty, never a position.
- **Contagion by sum.** Ten bored men looking up would equal one gunfight.
- Cut first if time is short: `word_s`, then the officer's `Command` (today it has no effect of its own), then the head sweep per role.

## 10. Open
- Signatures (A8) are words in `signature(role)`. Nobody has drawn one. STYLE varies the gear by level.
- JOINTS and I both had a tempo law. Proposal on the boards: I own the rate, JOINTS owns pause, weight and clock. Not answered yet.
- The law part is 447 lines, the file longer with its tests. Parent decides whether tests count.

## Vote
| Row | Worth 1-5 | Risk 1-5 | Gate |
|---|---|---|---|
| A1 A2 | 5 | 1 | 7.1 |
| A3 | 5 | 2 | 7.1 (number), 7.2 (orders) |
| A4 | 4 | 1 | 7.1 |
| A5 | 5 | 4 | 7.2 |
| A6 | 4 | 3 | 7.2 |
| A7 | 5 | 4 | 7.2, behind its own switch |
| A8 | 3 | 2 | 7.2, art in 7.6 |
| A9 | 4 | 2 | 7.2 |
| H2 | 4 | 2 | 7.6 |
