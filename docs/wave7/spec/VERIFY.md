# Wave 7 VERIFY: what holds, what contradicts, what nobody has shown

Rows I1 I2 I4. Tests `lab/co_law/tests/`, tool `lab/co_law/src/param.rs`, paint-over `artifacts/wave7/verify/`.
[RAN] = a command printed it on 28-29 Dec 2026. [READ] = read in a spec or board, not checked by me. **Nothing of wave 7 has run in the game.**

## 1. Result [RAN]
`cd lab/co_law && NO_COLOR=1 cargo test --offline --no-fail-fast`: **141 passed, 0 failed, 1 ignored.**
The ignored one is contradiction 1 below. It fails when switched on.

- **Audit:** 26 `tunable!` structs, 288 numbers, 33 of them coefficients, all coefficients at 1.0, no id twice, none unregistered. A struct missing from `all()` in `tests/audit.rs` now fails the test.
- **`sweep`** checks the shipped values first (label "default"), then the bounds. No law failed when that was added.
- **`storm`** moves all parameters at once, a third of them exactly on a bound. `HOSTILE` = NaN, infinities, largest floats, zeros, negatives.
- **My tests can fail:** 31 of 31 deliberate breaks in a private copy were caught. In the first round 21 of 28: one break did not apply, two WORDS breaks met a red
  baseline, four showed weak tests (ALERT, GROUND, JOINTS, MISSION), which I tightened. The seam tests were not broken on purpose.

## 2. Contradictions between specs
"Decide" = my proposal. PARENT settles them in `DECISIONS.md`.

| # | Who | Contradiction | Decide |
|---|---|---|---|
| 1 | HAZARD, ALERT | HAZARD lets the dog off the leash from Hunt on. ALERT's table orders the dog to Search at Hunt and to Assault only at OpenFire [RAN] | Assault for the dog at Hunt when he has found the man, or release at OpenFire only |
| 2 | HAZARD, MISSION, ALERT | "A blast is one sure report", "a blast is an alarm". Without a man in Combat `pressure` stops at 0.89 = Hunt [RAN] | Keep Hunt. Correct the two sentences |
| 3 | MISSION, WORDS | Bark, KLIK and three numerals "may not be dropped by the director". `Cause::tell` protects only Click and Wire, and `Cause` has no bark or numeral | Add a cause for the captor's words and count it as a tell. Needed before H2 |
| 4 | HAZARD, VITALS | A ripple is capped at 85 hp so that it is no sudden death. VITALS multiplies by `k_damage`: a healthy man dies from 1.18 on [RAN]; the bound is 3 | Traps ignore `k_damage`, or cap after it |
| 5 | HAZARD, VITALS | Mines hit "at the legs". VITALS builds on blasts reporting the abdomen, so that nothing returns | Legs are fine: 65 hp is no light hit, so no sting. Correct VITALS' sentence |
| 6 | GROUND, FIRE | 1.5 m round solids stays flat. 200 L of oil has a mean radius of 2.50 m [RAN], farthest rim 3.26 m [READ]. Their boards say 3.5 m round the drum lane | Write 3.5 m into both specs' rules |
| 7 | GROUND, WORDS | Two enums `Ground`, 13 and 14 kinds. No function maps one to the other, so gravel, ballast, flagstone and grass would sound alike | One `sounds_like(ground::Ground) -> words::Ground`, owner WORDS |
| 8 | RADAR, MISSION | One key, two names: action `Map` and action `Sheet`. Both agree that TAB is taken by `ShoulderSwap` | One name. The owner decides on TAB |
| 9 | all | Off switches in four styles: `CO_W7_OFF=A3`; `CO_W7_RADAR=0`, `CO_W7_FOG=0`; `CO_W7_WELD=0`; `W7_C1` | `CO_W7_OFF=<rows>` everywhere |
| 10 | STYLE, PLAN | STYLE wants colours, radar print and health segments in 7.1. PLAN has G4 in 7.6 | 7.1 for those three, else the radar is drawn twice |
| 11 | VITALS, PLAN | C1 stands in 7.1. VITALS: never without packs (29 places, none checked). PLAN does not name them | Add packs to 7.1, or move C1 to 7.2 |
| 12 | PROMPT, WORDS, RADAR | "Crouched boots are silent". They write no word but are heard: a walking step reaches 5.72 m, crouched 3.37 m [RAN] | PROMPT: "crouched boots write no word" |
| 13 | DECODE, PROMPT, STYLE, MISSION, VITALS | "Twelve levels". The code has 13 (0 to 12). MISSION has stakes for 11, VITALS packs for 0 to 11 | Say 13: 11 missions and 2 ranges |
| 14 | INK, STYLE | Tone in px at 1800 rows against 1080 rows | Known to both, factor 1.67. One unit in the game |
| 15 | ALERT, RADAR | A sniper's far lobe is 1.5 x 55 m. At red the disc ends at 26 m, so the man who shoots can be off the map | RADAR: read whether its new `Disc::rim` covers a SEEN man outside |

**Settled during the gate:** idle tempo (JOINTS uses ALERT's), quiet zone (GROUND owns it), health arc (RADAR place, VITALS fill), objective marks (only `Mark::shown`),
fireball (FIRE's function, used by WORDS), limb wounds in poses (`POSE_MAX` 0.35), ground per level (STYLE reads GROUND's, tested).

## 3. Numbers per lane [RAN]
Own = tests in the module. Hostile = mine. All pass.

| Lane | Numbers / k_ | Own | Hostile | What the hostile tests showed |
|---|---|---|---|---|
| ALERT | 34 / 7 | 14 | 11 | Full to calm 43.4 s. 6 s seen + 12 s hidden: 0.6511 at 20 fps, 0.6532 at 144. 60 unsure men: 0.89, Hunt |
| RADAR | 24 / 0 | 8 | 3 | Unseen man never shows a cone. Marks fade. TAB sheet: no overlap at 3 sizes for 300 random laws |
| VITALS + ammo | 33 / 2 | 11 | 5 | 400 random fights: no segment came back. 3000 random guns: no round made or lost |
| JOINTS | 19 / 1 | 5 | 4 | Second projection moves 0.0000 deg. No single joint could come nearer to the wanted pose |
| WORDS | 20 / 2 | 11 | 5 | 57 222 words on the page, all left to right. At most 7 words, never the same spelling twice in a row |
| INK | 20 / 3 | 7 | 4 | 754 star samples across north: all lit at 52 and at 26 deg. No light above a lamp |
| FIRE | 43 / 3 | 4 | 3 | A leak never loses more than it had. No breath at 30 C |
| GROUND | 17 / 5 | 5 | 3 | Steepest 13.5 deg over 150 random laws and 13 levels, ramps beside paths included |
| MISSION | 28 / 3 | 7 | 3 | Worst case 7.75 s from first warning to the shot. Every level can be finished after a miss and a death, both orders |
| HAZARD | 42 / 3 | 7 | 4 | Unnoticed trap: 0 hp, alone and in a ripple. Behind a claymore never more than the knock |
| STYLE | 8 / 4 | 7 | 2 | Least distance of two levels 0.377 (0 and 5, green-blind, random weights). The file does not cover `legible` (STYLE's review) |

The 7.75 s is at the lowest bounds. At the shipped 4 s per step MISSION promises 12 s.

**Faults found and fixed by their owners:** ALERT: a whisper of 0.001 held red for ever; NaN state stayed NaN; `fall_rate(NaN)`; two unsure men gave red. WORDS: on walls
seen nearly edge-on a word ran backward (313 of 12187 at 30-45 deg camera pitch). INK: `tone` with NaN coverage; `lamp_pool` at 3e38 m.
**JOINTS cost:** 9 of 2000 extreme poses reached the 2000-sweep cap (default numbers, up to 360 deg, some with a wounded leg). There the answer is allowed but not
the nearest. Healthy body within 90 deg: 0 of 4000. Measured before JOINTS' last edits.

## 4. DECODE rows
All 58 rows A to H stand in the vote of at least one spec. So no row was dropped, but these are thinner than their text:

| Row | Missing |
|---|---|
| A8 | Signs and habits are words in tables. Nobody has drawn a guard's mark |
| B8 | Skins and borders are data. No picture shows arcs, skin, cartridges and TAB as one page |
| C4 | The place of a mark is a law. How blood and torn cloth look is not designed |
| C9 | Single toes refused: one toe bone |
| C10 | Left-shoulder shooting is only a mirrored pose. The butt must move first (JOINTS) |
| D4 | Order of letters refused (BMOO). FLAG for the owner |
| E7 | Cut to streaks, no mirrored shapes |
| H4 H5 H6 | No trap place has been checked on the walk grid |
| I3 | Reviews were run round the ring. Mine of ALERT is on its board, STYLE's of me is answered below |
| I4 | Prepared, not run |

## 5. Paint-over (I4)
`paintover.json`: 10 jobs on existing screenshots, each with prompt, rows, lanes and 3 to 4 comparison lines. `python3 artifacts/wave7/verify/paintover.py` checks
the file and sends nothing. `--go` reads the balance first.
[RAN] `--go` on 29 Dec: "REFUSED: balance -0.08 USD, needed 2.50 USD. No image was asked for", exit code 2. The part that sends pictures has therefore never run.
About 1.50 USD for all ten; the price per picture is wave 5's estimate.
The sources are from waves 3, 5 and 6, before the new radar. After gate 7.1 take new ones for `page_calm` and `page_red`.

| Job | Rows | Asks |
|---|---|---|
| page_calm, page_red | A1 A2 B1-B5 B7 B8 C3 C4 C6 | health, alert and rounds read in 1 s |
| night_sky | E2 E4 E5 E6 | even stars, calm areas, nothing lit above the lamp |
| ground_sand, signs_flags | G1-G4 E1 E3 D5 | man stays strongest, signs read at 640 px |
| boom, oil_fire | D1 D3 D6 F1 F2 F4 F5 | source of the word, roots of the flames |
| leash, cheek_weld, idle_guards | H4 A8 A9 C9 C10 E6 F6 G1 | tight line, level eyes, calm men told apart |

A paint-over is a drawing to argue from. It is no evidence about the game.

## 6. Answer to STYLE's review
1 `sweep` and `storm` check the defaults first. 2 the scanner reads other brackets and spaces, skips strings and block comments; its odd cases are a test.
3 strict. 4 `trim()`. 5 noted in section 3. 7 the prompts name crimson for health and vermilion for alert. 8 test counts are quoted.

## 7. Unproven
- Everything in the game: feel, frame cost, whether signs are seen, whether places are open floor.
- Random tests are samples. They show no fault in what they tried, no more.
- The specs' facts about `crates/` were read by their lanes while wave 6 was editing. I did not check them again. Check each place before gate 7.1.
- Specs changed until about 00:22. Section 2 follows the text I read up to then.

## 8. What I would refuse
- Calling a row done because its law is green.
- Starting 7.1 before contradictions 8 to 11 are settled: they decide what is built first.

## Vote
| Row | Worth 1-5 | Risk 1-5 | Gate |
|---|---|---|---|
| I1 | 4 | 1 | now; keep the audit when laws move into `crates/` |
| I2 | 5 | 1 | now; move the hostile tests with their laws |
| I4 | 3 | 2 | 7.7, after new pictures from 7.1 |
