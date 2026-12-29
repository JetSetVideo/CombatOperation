# Wave 8 spec: MIND (N1 N2). Signed: AI specialist

Marks: [ran] = output of a test or a run, [read] = seen in code, [guess] = neither.

## 1. What the player sees
| Row | On the page |
|---|---|
| N1 | Guards go to the place where they last knew him, not to him. From there one leads and looks where he could have run to, one walks behind him and looks back, one holds a door |
| N1 | They talk: one word and the others know the place. Two never look at the same place |
| N1 | Alerted, with a place where they SAW him: one goes round, at least 60 degrees aside. Never a recruit, one at a time |
| N1 | After a search they look over the shoulder now and then for a minute |
| N2 | A room goes dark: the nearest guard under that lamp walks to the switch and turns it on. The second time he is suspicious |
| N2 | A door is not as they left it, a siren dies while it rings, a friend is gone from his post for 40 s, a searchlight holds the agent: somebody comes to look |

## 2. The loop
`Mind` (evidence, now with source, last SEEN place and movement) -> `Lkp` (certainty) -> `HuntMap` (suspicion) -> next look -> walk -> look wipes the map.
`think` runs between `snapshot_bots` and `brain`. It has no query for the player.

## 3. Parameters (`co_ai::hunt::HuntLaw`)
| Name | Default | Bounds | Up means |
|---|---|---|---|
| `sight0 beam0 sound0 word0 odd0` | 1, 0.9, 0.6, 0.5, 0.3 | 0..1 | surer at first |
| `tau_sight_s`, `tau_other_s` | 12, 6 s | 4..40, 2..20 | surer for longer |
| `run_v` | 4.6 m/s | 1..7 | suspicion spreads faster |
| `move01` | 0.75 | 0.2..0.95 | thinner in the middle |
| `k_drift`, `drift_s` | 1.0, 3 s | 0..3, 0.5..10 | follows the way he was seen to go |
| `reach_m` | 28 m | 10..60 | wider search |
| `clears01`, `look_m`, `look_half_deg` | 0.85, 13 m, 50 | 0.3..0.99, 5..25, 20..80 | one look settles more |
| `walk_v`, `walk_half_s` | 2 m/s, 4 s | 1..4, 1..20 | far places are worth more |
| `apart_m` | 4 m | 2..10 | men spread wider |
| `flank_deg` | 60 | 45..120 | wider way round |
| `voice_m` | 18 m | 5..30 | bigger groups |
| `after_s` | 4 s | 1..15 | they stay in cover longer |
| `doubt_s`, `doubt_every_s` | 60, 6 s | 0..180, 2..20 | doubt lasts longer, shows less often |
| `missing_s` | 40 s | 10..120 | later alarm for a missing friend |
| `guess_m`, `guess_deg`, `guess0` | 14 m, 12, 0.35 | 5..30, 3..30, 0.05..0.5 | unheard shot: thinks him further off, errs wider, is surer |

Voice: 18 m and not a floor apart. Radio: officers and elite men, any distance.

## 4. Files and seams
| File | What |
|---|---|
| `co_ai/src/hunt.rs` | law, areas, map, parts, flank way |
| `co_ai/src/mind.rs` | `known_by seen_at seen_v seen_age step_at`; `Stimuli.odd`, `Stimuli.word`; causes beam dark door siren missing |
| `plugins/bots/hunt.rs` | `think`, `walk`, `go_round`, `run_errand`, `debug_draw` (`CO_AI_DEBUG=1`), tests |
| `plugins/bots.rs` | call sites only; `NavRes.region` |

- Areas: 2 m blocks over `NavGrid`, up to 4 separate floors per block. Built at load, then only where a solid changed.
- Reads `Switched DoorC Beams BeamCaught`. Writes `Ghost` and `DoorPush { force: 0 }` (light on, door back).
- `Ghost.sure` is 0 while any guard sees the agent, and with N1 off.
- Two leaks of wave 6 closed when N1 is on: a heard footstep gave the TRUE position for 0.5 s after it; an alarm squad was told where he is.
  Now: where the step fell; where the alarm hangs.
- Leaks found by RAIN, closed with N1 on: hit, near miss, crack (and dart, gun shot away) named the agent's TRUE position.
  Now `hunt::guess_shooter`: the shot's place if he heard it, else back along the round, 9..19 m, up to 12 degrees off, certainty 0.35.
  All remaining uses of the true position in `bots.rs` are listed on the board, each with its reason.

## 5. Proof
Unit and system tests [ran]: `tools/co t co_ai` 160 of 160, `cargo test -p co_game --bin combat_operation -- bots::` 30 of 30, `tools/co t all` 1091 of 1091.

| Claim | Evidence [ran] |
|---|---|
| Nobody follows a silent agent | `when_he_slips_away_in_silence..`: two worlds, agent 200 m apart, 30 s, 3 guards: positions equal to the bit |
| Unheard shots do not tell | `a_silenced_shot_does_not_tell..`: 7 cases x 3 agent places: same belief, same walk for 8 s; believes 18.9 m, truth 90 m; row off = the true place |
| They spread | 6 men 24 s: 14 places chosen, 4 reached, 8 seen empty, never nearer than 4.0 m |
| Lines broken on purpose, seen red | hit, near, crack, hole, sting+gun, footstep, `threat = ppos`, apart, sum, recruit flank, dark twice, roof |
| A broken line NOT seen | `ground_continuous` between areas: taking it out breaks no test, so it is unproven or not needed |
| Cost | 14 men, M1: p50 60..95, p95 94..529, max 330..5290 us in 3 runs at load 13; M0 in the game p50 22, p95 84 us |
| Pictures | `artifacts/wave8/mind/search.jpg` (`mind8_search`), `dark_fuse.jpg` (`mind8_dark`) |

Missions, `tools/qa/w5mission.py`, on / off [ran]. All completed, no crash. M1 M3 M5: build before the shot repair; M11 (the agent shoots): after it.
| Mission | Score on | off | Damage on | off |
|---|---|---|---|---|
| 1 | B 4521, alarm | A 5521, no alarm | 0 | 0 |
| 3 | B 4890, B 4465 | B 4449, B 4890 | 0, 11.6 | 17.6, 0 |
| 5 | B 4809, B 4772 | B 4799, B 4810 | 22.6, 25.6 | 11.7, 11.3 |
| 11 | D 3050 | D 3113 | 15.5 | 9.1 |

One or two runs each: M5 costs about twice the damage in both pairs; M1's alarm came in one run of two (an earlier build had none), cause not traced.

## 5b. Gate 8.2 (R-MIND) [ran]
| Fault | Shown by | Now |
|---|---|---|
| Guards saw through shut doors whenever any solid changed | `a_shut_leaf_hides_him_also_while_a_drum_rolls..`: 60 of 60 frames | 0; `hide_from_nav` deleted, `bots.rs::walled` skips leaves for feet only |
| A wall that begins inside a pane hid one way only | `a_wall_that_begins_inside_a_pane..` 0.9 / 0 | 0 / 0; one law, `view::through` |
| GOLIATH walked and shot at the true place | 4 tests in `bots/boss_tests.rs`: one hit from nowhere, he walked 41 m to him; blind rounds 28 deg off the seen place, after him | `co_ai::boss::Belief`: eyes, then ears, then a guess or the alarm; blind rounds 2.1 deg; at an empty place he stops and turns |
| A friend's shot or HALT far away told the exact place (M5: 62 m, 31 m) | `a_shot_or_a_shout_far_away..` | beyond `voice_m` or radio only the place of the bang |
| `Areas::place` ended the program when asked during a repair | `the_map_can_be_asked_while_it_is_being_repaired`: index 4294967295 | new floors belong to no ground until counted |
| Long frames of `hunt_us` | `no_frame_of_the_search_is_long`: grounds counted in one frame 250..400 us, 14 maps begun in one frame, 8 rays each against the whole level | count in steps of 256 areas, 2 maps a frame, rays ask near solids only (same answers: 16,000 looks) |
| Grid rebuilt on every frame of M11 (15,303 in 165 s) | the glass of a searchlight moves while it is not solid | `nav::changes` ignores what is solid neither before nor after |

M1's alarm is honest: guard 103 hears running steps on the stairs, goes there and sees him from under 1 m (on and off). Off, he then turns his
back and walks to a random point; on, he keeps looking. `CO_AI_LOG=1` now prints what a guard believes and who told him.

One run each, frozen build of 12:55 (`bin2`), numbers fixed before the start. All completed, no crash:
| Mission | Time | Damage | Alarm | Grade |
|---|---|---|---|---|
| 1 | 238.5 s | 0 | yes | B 4514 |
| 3 | 95.5 s | 28.3 | yes | B 4417 |
| 5 | 293.1 s | 10.3 | yes | B 4812 |
| 5, N1 off | 282.4 s | 0 | yes | B 5230 |
| 11 | 166.6 s | 42 | yes | D 3211 |

M11's 42 are one round of GOLIATH with a clear line at 24 m; the runs before the repair fired the same 24 rounds and missed.
M11 also shows: guards take GOLIATH's own fire for an enemy's (he is not in their list of friends) and hunt the place of his muzzle. Open.

Damage in M5, all three pairs: on 22.6 25.6 10.3, off 11.7 11.3 0. Every hit of these runs falls on a FIRST contact at one fixed place of the script
(guard 109 at 1 m, 156 s; guard 102 once, 67.7 s; M3 always 18.8 s), before any search begins, on and off alike. So the "double damage" is one
round more or less from a man who sees him, not the search. Six runs do not prove the two rows equal.
Load or code: `hunt_cpu_max` (processor time) beside `hunt_us_max` (wall): M1 104 / 1295 us, M5 436 / 610 us, M5 with N1 off (the search does nothing)
60 / 6118 us. The 17 ms frame of M5 had no rebuild in it: long wall times are other programs. The 436 us are not traced.

## 6. Not proven
- In missions no door, siren, missing friend, beam or dark room reaction ever fired (counters 0); these are proven by tests, the dark room also in M0.
- M1 M3 M5 were not repeated after the shot repair. Their scripted agent never shoots.
- Whether a player reads the search as fair, and whether 0.35 / 14 m feels right: nobody has played it. [guess]
- Darts and lost guns: only in the system test, not in a played scene.

## 7. What I would cut
The siren reaction first (it needs a ringing alarm and a hand on the wire), then notes compared between men (`HuntMap::compare`).
