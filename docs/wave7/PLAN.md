# Wave 7 PLAN

Changed at every step. Newest log line at the bottom. State words: todo, running, done (with proof), blocked (by what).

## Why it starts in a separate folder
Wave 6 is still being built by ten other agents in the same files (HUD, guards, shaders, motion). Two swarms in one file destroy each other's
work. So gate 7.0 writes laws and specs beside the game. They go into the game when wave 6 is tested and saved.

## Gates
| Gate | What | Opens when | Passes when | State |
|---|---|---|---|---|
| 7.0 Laws | 12 lanes: law, sheet, spec, review, vote | now | `lab/co_law` green, every law swept, 12 reviews, contradictions settled in `DECISIONS.md` | done: 142 tests passed, 0 failed, 0 ignored |
| 7.1 Page | E4 A1-A4 B1-B8 C1-C3 C6 D5, B9 on M6, colours per level. Brief: `GATE71.md` | wave 6 committed (done, 8805deb) | a player reads health, alert and noise in 1 s from a screenshot; all missions still complete | todo |
| 7.2 Minds | A5-A9 C5 H4: behaviour table, contagion, cones, calm tempo, guards' limbs, leash | 7.1 | the same mission run shows rounds → search → hunt → rounds | todo |
| 7.3 Bodies | C10 with the butt first, then C4 C7-C9 C11: marks, magazines, coupled joints, ragdoll | 7.1 | no joint outside its limits in 10 minutes of play; head pose judged on close-ups | todo |
| 7.4 Ink | E1-E7 G1-G3: shapes, borders, sky, pools, grounds, flags, quiet zones | 7.1 | frame limit kept; jury prefers it blind | todo |
| 7.5 Sound and fire | D1-D6 F1-F6 | 7.4 | a stranger points at the source of each word | todo |
| 7.6 Stakes | H1-H3 H5 H6 B9 G4: clocks, hostage, secrets, mines, thirteen identities | 7.2, 7.3 | each level named from one screenshot without text; mine deaths always had a visible tell | todo |
| 7.7 Paint-over | I4 | image credit | differences listed, coded, photographed again | blocked: no image credit |

E4 (night sky) is a bug, not a feature: it goes in at the first moment `grade.wgsl` is free.

## At each gate
Tests and build → 3 s start-up run → scenario of each row with its switch on and off → screenshots looked at in full size → mission runs → jury → commit → this file.

## Log
- 28 Dec, gate 7.0 prepared: request decoded, contracts `param.rs` and `alert.rs` written and tested (3 tests), prompt draft 1.
- 28 Dec 23:38, twelve lanes started. Wave 6 still live, so nothing in `crates/`.
- 29 Dec 00:21, eleven lanes finished: law, sheet, spec, review. My own full run: 141 tests passed, 0 failed, 1 ignored (dog at Hunt, settled as D7).
  I looked at the radar, TAB, sky and level-radar sheets. Contradictions: `DECISIONS.md`. Gate 7.1 written: `GATE71.md`.
- Waiting for: wave 6 (ARMS, LIGHT, WORLD still working at 00:21, 280 files not committed), then 7.1 step 1.
- 29 Dec 00:25, VERIFY and STYLE finished: 26 structs, 288 numbers audited, all 33 coefficients at 1.0; 31 of 31 deliberate breaks caught. Its 15 contradictions are ruled (D7, D21-D31). **Gate 7.0 closed.**
- 29 Dec 00:51, wave 6 saved as 341a52a (its message: 818 tests pass, 1 fails, `stun_sway`), but its session still works on gate 6.1: frame times on all levels, E4 star fix applied by it and
  not yet committed. Gate 7.1 step 1 starts on its `W6 RELEASE` line in `comms/board-W7-PARENT.md`, or when a newer commit exists, `crates/` is clean and nothing has run there for 15 minutes.
- 29 Dec, second owner brief filed (`REQUEST-2.md`) by a third Hermes session. D32-D37 ruled. A9 was backwards: law corrected, 142 tests passed, 0 failed. D34 (flanking) joins 7.2, D33 (stakes meter) joins 7.6. Nothing in `crates/`.
- 29 Dec 17:05, `W6 RELEASE and W8 RELEASE` seen: base 8805deb, wave 8 (light moon, doors, switches, searchlights, last known position) is in. My own runs before starting: 1138 game tests and 142 law tests pass.
  Owner's rule: no game windows. `GATE71.md` amended. **Gate 7.1 open, step 1 (CORE7) running.**
- 29 Dec 17:40, gate 7.1 step 1 done (CORE7): `co_law` in the workspace, `hud.rs` split without change of behaviour, shared types, start-up test without a window, TAB = map, B or middle mouse = shoulder.
  My own run: 1303 passed, 0 failed; `CO_W7_OFF=ALL` 357 of 357 in co_game. Not seen on a screen. Step 2 opens: eight builders, `LANES71.md`. VERIFY7 follows when they are done.
