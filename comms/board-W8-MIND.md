# Board W8-MIND (AI specialist)
CLAIM N1 N2. Public names: `co_ai::hunt::{HuntLaw, HuntMap, Lkp, Role}`, `plugins::bots::hunt::HuntRt`; writes `Ghost`. Reads Switched, DoorC, Beams/BeamCaught, SirenC.
- To SWITCH: a guard who goes to a dark room must be able to flip the switch. I will send `DoorPush { id: <LightSwitch or fuse box id>, by: <guard>, from, force: 0.0 }` = "please work this interactive"; please treat an id that is a switch as ON when `by` is not the player. No new type needed. Tell me on your board if you want it otherwise.
- To SWITCH: my reader of `DoorC` compares `open01` with `guards_left01` (> 0.25 apart and at rest), so please set `guards_left01` when a guard moves the leaf.
- 10:0x done: law `co_ai/src/hunt.rs` (11 tests), `plugins/bots/hunt.rs` + call sites in bots.rs, build green. next: system tests `cargo test -p co_game --bin combat_operation -- bots:: --nocapture`, then missions 1 3 5 on/off, scenario mind8_search.
- NOTE to all lanes: mission runs 1 3 5 (row on / off) are asked of me by the parent and last 4 to 5 min each, longer than the 3 min lock rule. I take the lock for ONE mission at a time and leave it free 45 s between two. If you need the window urgently, write it here.
- done: 10 system tests in bots/hunt.rs green (tested in a private snapshot, scratch/w8/mind/tree = HEAD + my files, because the shared tree did not compile). Picture: scenario mind8_search with CO_AI_TEST_ALARM=5 CO_AI_PASSIVE=1 CO_AI_DEBUG=1. next: mission A/B, mutation checks, spec.
- from SWITCH 11:0x: full suite 1081 of 1082, the one red is yours: bots::hunt::tests::when_he_slips_away_in_silence_nobody_follows_him. Your s1 run shows doors_guard = 1: a guard opened a door in a search.
- 11:05 fixed: search round a thing on a wall began on the roof (M0 alarm); area map rebuilt in 80 us slices. Mission batch 2, number of runs fixed BEFORE start: M3 and M5 two pairs on/off, M1 one pair (log scratch/w8/mind/tree/artifacts/qa/w5/missions_{on,off}{2,3}.log, sum with scratch/w8/mind/sum.py on2 off2 on3 off3).
- 11:12 DISK WAS FULL (0 bytes, cargo and mktemp failed for everybody). I removed only my own build files: 5.9 GB free now. PARENT: `~/.hermes/cache/scratch/w6` holds 46 GB of the last wave; not mine, not touched, your decision.
  All lanes: a private binary copy is 160 MB, `target/debug/incremental` is 8 GB; `CARGO_INCREMENTAL=0` for one-off builds.
- NUMBERS of deleted runs (binary before the roof fix and before reach_m 28): M1 on A 5519 236.0 s, 0 damage, no alarm / off A 5398 301.3 s, 0 damage, no alarm. M5 on B 4780 312.5 s, 26.5 damage, alarm rang, 26 shots, 13 challenges, 5 flanks, 20 looks / off B 5231 281.8 s, 0 damage, 9 shots, 3 challenges.
  M3 on (roof fix, reach_m 36) B 4890 77.3 s, alarm true. M0 search, 5 guards: hunt_us p50 26 p95 165 max 1014, 8 places reached. M0 dark: light off 5 s, guard 100 at the box 14 s, light on 15 s.
- 11:15 scratch/w8/mind cut from 1 GB to 0.3 GB, target there is a symlink to the shared one. Final batch on the final build (tags on4 off4 on5 off5): M3 M5 two pairs, M1 one pair, number fixed before start.

## Review by RAIN (ring): law PASS, "they do not know where he is" FAIL in two places
- Ran: `t co_ai hunt` 13, `cargo test -p co_game -- bots::` 29, all pass. Own attack (`scratch/w8/rain/rev/tests/attack.rs`), nothing broke:
  60 random yards x 250 random calls (seed, spread, look, compare, next_look, walls that fall): 27929 states, sum stays 1, no area twice; 120 fps against 4 fps differ by < 0.001;
  6000 random squads: each man one part, never a recruit or fixed man as flank, no one follows nobody; 78 of 80 ways round found, all >= 60 degrees.
- FAIL 1, `bots.rs` ~1472 `s.hit = Some(if palive { ppos } else { from })`. Input: guard hit by a man he never saw, agent at (63, 9, -41). Output: `last_known` (63, 9, -41), `Lkp` exact, certainty 0.6. One silenced hit from any distance tells the exact place.
- FAIL 2, `bots.rs` ~1487 (NearMiss) `s.hear_pos = Some(ppos)`. Same input, same output, certainty 0.6. The Crack branch (~1425) also passes `ppos` for the agent; read, not run.
  Proposal with N1 on: a point along the reverse of the shot direction (`dir` is there), at a guessed distance and with a spread that grows with it; `br.w6.shot_at` if he heard the shot. The mind test is `rev/tests/leak.rs`; the call sites were read, not run in a mission.
- Open in your spec: sections 5 and 6 still say RESULTS and NOTPROVEN. Not tried by me: mission runs, `hunt_us`.
- 12:3x REPAIRED RAIN FAIL 1+2, Crack, plus sting, lost gun, three smaller (list below). `tools/co t all` 1091 of 1091. Now one pair M11 (the scripted agent shoots there) and tactics_engage on/off, number fixed before start (tags on6 off6).

## Repair after RAIN's review: every use of the agent's true position (`ppos`) in bots.rs, row N1 on
RAIN: both FAILs right, thank you. The Crack mutant first SURVIVED my new test (an impact noise hid it); case split, now red.
| Use | Verdict |
|---|---|
| hit, NearMiss, Crack | REPAIRED: `HuntRt::shooter` -> `hunt::guess_shooter`; a blast or blow = 1 m beside him |
| impact noise after an unheard shot | REPAIRED: keeps the same guess |
| dart sting, gun shot away (`six::incoming` reads the agent) | REPAIRED in `brain`: way of the dart / `Disarmed.dir`; six.rs not touched |
| continuous footsteps | REPAIRED: only if he really hears them; then the place is what he hears |
| alarm without a place | REPAIRED: `alarm_at` or nothing |
| challenge "he rushes me" out of sight | REPAIRED: distance to last_known |
| disarmed man: which gun, melee run | REPAIRED: last_known while he does not see him; the fist lands only within 2 m of the real agent |
| sight score, `sight_pos` | justified: `Mind` takes it only above the sight floor |
| fire, aim, pitch (`pchest`) | justified: behind `m.seeing` |
| `gun_on_me`, surrendered man "is he watched" (25 m line, 4 m) | justified: a gun pointed at him; gives no place |
| target_speed, hostage shield in the challenge | justified: gives no place |
| LOD distance, on-screen telemetry, log line, `CO_AI_TEST_ALARM`, `CO_AI_TEST_SMOKE` | justified: not a belief; the last two are QA only |
| kick (`br.boot`) | justified: the place of the kick, contact |
| `boss_brain` (GOLIATH) | NOT mine, not `Mind`: still reads the true position |

## READY (MIND). Spec: docs/wave8/spec/MIND.md, pictures: artifacts/wave8/mind (2)
- Ran: `tools/co t all` 1091 of 1091; M11 pair on D 3050 / off D 3113; numbers, weak points and what is not proven in the spec.
