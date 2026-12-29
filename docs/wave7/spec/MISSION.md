# Wave 7 spec MISSION: H1 clocks, H2 hostage, H3 secrets, B6 the big sheet, B9 a map that may be wrong

Marks: [read] in the code 28-29 Dec, [ran] in `lab/co_law`, [guess]. Law and proposal table: `lab/co_law/src/mission.rs`.
Sheets: `cargo run --offline --example mission_sheet` -> `artifacts/wave7/mission/{hostage,map}.svg`, `stakes.txt`.

## 1. What the player sees
- **H1.** A small pocket watch is drawn beside an objective. Its white part shrinks. Half: thicker rim. Quarter: thicker again. Last 10 s: red, loud. Miss it and the page says what changed, not "failed": the safe is somewhere else, the helicopter is gone.
- **H2.** A captor holds somebody. Get loud or late and he acts, one step at a time: he hauls him to his knees and barks; he draws the slide, KLIK; muzzle to the head, he counts down. Then the shot. Hide long enough and he eases off.
- **H3.** No marker, no radar dot. Close to a hidden thing a small chalk sign shows on a wall. A place found is inked on the sheet.
- **B9.** The briefing sketch is pencil. Doubtful things shake, have gaps and a "?". Go there: empty. A red pen crosses it out, a search circle appears, and when you see the true place it is inked thick.
- **B6.** One key unfolds the sheet: the same map with your corrections, clocks, objectives, notes.

## 2. Rules
1. **Failing changes the mission, it does not end it.** Only the agent's death or giving up ends it. A lost objective is never still required, so the exit can always open. Tested for all levels, all mixes and both orders.
2. **A clock is walkable.** Way on the scripted route / pace + work, x 1.4. Pace 2 m/s for sneaking, 4 m/s if the alarm starts the clock. Never under 90 s. If the map lies about that same objective, the detour is added.
3. **A tie is won.** Work finished in the step the clock runs out counts. Too late is final.
4. **Three warnings, always.** Whatever happens, each step of danger lasts at least 4 s, so at least 12 s lie between the first warning and the shot. A burst of gunfire quickens him, it cannot skip a warning.
5. **Hiding well is not punished, until the clock is late.** In a quiet scene with more than half the clock left, danger rests under the first warning. A warning is taken back only after 12 s of real quiet. No captor on his feet: it ebbs to zero.
   A silent agent whose clock has run out still loses the captive 77 s later (GROUND's figure). The briefing must say so. A clock that was kept, or never started, presses nobody (`Clock::used01`).
6. **A wrong mark always looks doubtful** (printed certainty 0.45, "?" below 0.7). A lie that costs over 40 m has its search circle on the briefing already, faint. The circle never has the true place in its middle, and it lies on a different side from level to level. The player is never told "this is a lie", only how sure the source was.
7. **The page corrects itself by looking, not by waiting:** 0.6 s of clear sight within 18 m, or standing within 2.5 m, or a paper or an overheard guard.
8. **Secrets give points and story, never a needed key.**

## 3. Definitions
| Name | Range | Meaning |
|---|---|---|
| `Clock.left01` / `beat` | 0..1 / 0-4 | White part of the watch / how loud it is drawn |
| `danger` | 0..1 | Warnings at 0.40, 0.65, 0.88, shot at 1 |
| `danger_rate(alert, clock01)` | >= 0 per s | `k_danger x (calm + clock x c^3 + alert x hostage_push(a))`. `hostage_push` is ALERT's: 0 below Search, 1 at full red |
| `fright` | 0..1 | Shock from shots nearby, paid out slowly into danger |
| `Mark {drawn, real, trust}` | trust 0..1 | One thing on the sketch. `checked` / `found` = looked at the drawn / real place |
| `Mark::shown` | Drawn, Circle, Real | The ONLY place radar, sheet and floating marker may point at |
| `pencil` | px, 0..0.5, yes/no | Shake, gaps, question mark |
| `chalk(dist, sees)` | 0..1 | Strength of the sign beside a secret |
| `Change` | Moves, Promotes, Adds, Costs | What a miss or a death does |

## 4. Numbers to tune first (28 in all, every `k_` ships at 1.0)
| Parameter | Value | Bounds | Goes up: |
|---|---|---|---|
| clock.slack / k_time | 1.4 / 1.0 | 1.1-3 / 0.8-2 | more time |
| clock.min_s / max_s | 90 / 300 s | 45-120 / 120-900 | |
| hostage.alert_per_s | 0.035 /s | 0.01-0.10 | a loud scene kills him sooner |
| hostage.clock_per_s | 0.012 /s | 0-0.05 | the end of the clock presses harder |
| hostage.shock / shock_max | 0.10 / 0.30 | 0-0.30 / 0-0.50 | one shot / a whole gunfight counts for more |
| hostage.gap_s | 4 s | 2.5-12 | longer warnings |
| hostage.fall_per_s / ease_s | 0.02 /s / 12 s | 0-0.10 / 5-30 | eases sooner / stays on edge longer |
| intel.see_m / look_s | 18 m / 0.6 s | 6-40 / 0.2-2 | |
| intel.circle_m | 14 m | 6-30 | wider search |
| secret.chalk_m | 7 m | 3.5-15 | easier to find |

## 5. The proposal, level by level
Coordinates are (x, y, z) from today's map files. The sheet looks up all 41 quoted map lines: 41 found [ran]. Seconds with default numbers.

| M | Clock: what, starts, time | Missed | The map is wrong about | Secrets |
|---|---|---|---|---|
| 1 | 12 microfilm; the bells ring; 127 s | Moves: safe in the keep (-25.5, 6, -60) | tower door drawn west, is south (15, 6, -52) | Snowdrop's room in Pension Edelweiss (23, 0, 54); radio room, tower 1st floor (17.5, 9.2, -61) |
| 2 | 22 necklace; over the garden wall; 191 s | Moves: buyer's case on the jetty (35, 0.6, -63) | study drawn east, is west (-12, 3, -45) | the cat's cache under the pergola (15.5, 9.8, -45.5); films in the pool house (27, 1.5, 6.5) |
| 3 | 32 transmitter; mangrove path; 104 s | Adds: cut the generator (12, 0, -50.4) first | surveyor "in the decon block"; sits in the hut (-65, 0, -6) | the "dragon" at the east boardwalk (41, 0.5, 33); behind the seaplane (33, 0, -72.5) |
| 4 | 42 ledger; mission start; 174 s | Moves: bridge above the cabin (1, 6, -47.5) | gangway drawn at the stern, is at the pontoon (12, 1.2, -40) | harbour log, office upstairs (-49, 4.9, -14); Varga's table, casino upstairs (-12, 5.1, 80) |
| 5 | 53 Kestrel; papers leave wagon 7; 90 s | Moves: checkpoint booth (7, 0, -72) | crate "in wagon 7"; stands in the west warehouse (-47, 0, -55.5) | lever 7 in the signal box (44.5, 3.2, -7.8); water tower (-43, 8, 28) |
| 6 | 62 case; mission start; 185 s. Jamming the crane (64) stops it | Moves: freighter deck (63, 6, 0) | case "in warehouse 14"; office, 3rd storey (23, 6.4, 39.5) | printing press, warehouse 12 (-62.5, 0, -35); freighter bow (63, 6, -36) |
| 7 | exit; the depot goes up; 214 s | Adds: keys on the map table (4, 3.2, -46.2), fly his gunship | Dr Ruiz in the command hut; stilt hut (-46, 2.4, -27) | the watcher's perch, south ridge (-40, 4, 37.5); lost patrol's kit, barracks (-50, 0, -64) |
| 8 | wave 6's bomb, 90 s, unchanged | Costs: east half of the party floor | brochure hides the hole over the lobby (11.5, 3.6, -14.5) | plant room roof (12, 21, -13); van papers, dock (29, 1.2, -36) |
| 9 | 92 disk; the alarm; 90 s | Promotes: Cheung (93) must be caught | "only way up is the atrium"; the podium door (10.6, 5, 30) is missing | counting room behind the red screen (-1, 5, -45.5); empty shop, 2nd floor (-30, 10, -34) |
| 10 | 102 drive; mission start; 191 s | Promotes: Hollis (103) has it | safe house door drawn north, is south (31, 0, -25.6) | walled court (-43.5, 0, -18.5); foot of the minaret (39.5, 0, -53) |
| 11 | 112 archive; the sirens; 90 s | Adds: uplink hut on the plateau (29.5, 4.8, 5) first | control room drawn at yard level; is a cellar (-17.5, 0, -8) | wrecked catcher (17, 0, 54.5); the oldest file, archive safe (-20.2, 0, -2.5) |

**Four of these lies are in the game already, by accident [read].** The dossiers of M3, M5, M6 and M7 name a place the map does not have it in. B9 turns four errors into a feature. The other seven are new.
**Hostages:** M3 surveyor, M7 Dr Ruiz, M8 guests, M9 shop staff. Not M5: Kestrel sits in a closed crate, nobody holds a gun to it. If he or she dies: M7 the codebook (74) becomes required; M3, M8, M9 lose the points and a line in the debrief.
M0 and M12: nothing. M12 may show one watch and one wrong mark as a lesson.

## 6. What changes in the game
| Where [read] | What | Writer -> reader |
|---|---|---|
| `co_world/def.rs` | `LevelDef.stakes: Option<StakesDef>`, serde default; data = `STAKES` | WORLD -> mission |
| `mission.rs` `ObjRt` | `lost`, `required` beside `optional`; `ObjRt.pos` may move | mission |
| `mission.rs::track_mission` | step `Clock`, `Hostage`, `apply(Change)`; `required_done` reads `required` | mission -> `MissionStatus` |
| `mission.rs::finish_state` | unchanged: death and abort | |
| `mission.rs::submit_objectives` | FREE is offered while the captor stands only if he does not look | mission -> context |
| `state.rs MissionStatus` | `clocks`, `hostage stage`, `marks` | mission -> hud, menu |
| **three places draw the true position today:** `MapSketch::from_world`, `objective_markers` (mission.rs), `obj_marks` in hud.rs `radar` | read `Mark::shown()` | mission -> hud |
| `scoring.rs::ObjectiveResult` | `lost`, and secrets as style lines; S grade must stay possible without them | mission -> debrief |
| `bots.rs` | a captor stays with his captive, faces him, plays the three acts; a second man takes over when he falls | BRAIN |
| `co_input/bindings.rs` | **TAB is taken: it is ShoulderSwap.** New action `Sheet` on TAB, shoulder swap stays on the middle mouse button. Old saves need a `SETTINGS_VERSION` step | INPUT |
| `context.rs::submit_documents` | secrets are taken like documents. `Safe` has no hand action today: four places need one | context |

**Bodies that are missing [read]:** M3 and M7 have no captive in the bot list, only a point. M8 and M9 have a civilian there. M7's nearest guard (index 8) walks on the ground under the hut, not inside.
**Wave 6 gives:** the bomb with its tick (`CueId::Tick`, `Shout`), the knife, the human shield (which the code also calls "hostage": call ours `Captive`), entrances, documents.
**Watch for:** M5 and M7 start their clock with the same event as a wave 5 entrance (objective 52: van, 72: parachutes). Good drama, but it is one page: let the entrance's panel speak first, the watch 1.5 s later.

**The sheet (B6).** Places come from RADAR's `tab_layout`. Contents: map = walls by `sketch`, marks by `shown` and `pencil`, struck marks stay visible; clocks = at most 2 watches, nearest end first; objectives = open, lost (struck, with the reason), done (stamp);
notes = papers and overheard lines, newest first; legend = pencil, cross, ink, circle. The game runs on while the sheet is open [guess: ask the owner]; secrets appear only once found, as "1 of 2".

## 7. Seams
- ALERT: I read `SceneAlert.a` through `hostage_push`. `HoldExit` needs exits: use `LevelDef.end_zone` first; the other doors must come from WORLD, I have not listed them.
- RADAR: agreed on both boards, `Mark::shown()` only. VERIFY: `hostile_mission` 3 of 3 pass.
- HAZARD: a blast near the captor is one shock. His M7 claymore guards my perch once he turns it.
- WORDS: bark (Warn1), KLIK (Warn2), three numerals (Warn3), language of the level. These four may not be dropped by the director.
- STYLE: the watch in each level's own hand. INK: a red cross is also a shape, so colour is not the only sign.

## 8. Proof in the game
Switches: `H1`, `H2`, `H3`, `B6`, `B9`, each alone. All off = today.
| Row | Scenario | Pass |
|---|---|---|
| H1 | `mission_<id>_run` for 1-11, clock on; again with the clock set to 5 s | same objectives done; all 11 also finish after a miss |
| H1 fair | five people new to the level | 40-80 % make each clock. Outside: change `k_time` |
| H2 | `w7_hostage` on M8: loud, quiet, captor shot, captor asleep | telemetry `hostage_stage` 1, 2, 3 at least 4 s apart; three pictures a stranger puts in the right order |
| H2 | 10 minutes, all guards hunting elsewhere | never a shot without three warnings |
| H3 | each secret walked to from the spawn | reached; sign visible at 3 m by day and night |
| B9 | M6 as on the sheet | shots: pencil, cross, circle, ink; no marker at (23, 6.4, 39.5) before it is found |
| B6 | sheet at 1280x720, 1600x900, 1920x1080 | read in 3 s: where am I, what next, how long |

## 9. What is proven and what is not
[ran] 7 tests of my own, 3 hostile ones by VERIFY. 18 breaks on purpose: 16 caught. The other 2 remove a second safety net, the speed limit per band already does the work.
[ran] GROUND's review broke the law twice: a promoted objective that was already lost locked the exit; a shot every 10 s changed the captive's stage 172 times in 15 minutes. Both repaired, both now in the tests.
[ran] One break that slipped through showed a third fault: fright from gunshots piled up without limit, so 20 shots followed by silence still killed the captive at 16 s. Now capped (`shock_max`): one warning, and he is at rest again at 17.5 s.
[ran] Story C on the sheet: alarm at 20 s, shots, first warning 26.6 s, dead at 39.5 s. Story B: hides after the third warning, he eases at 57.0 s, freed at 105 s.
**Not proven:**
- That each place is open floor and can be reached. I compared them with about 95 boxes that are written with plain numbers; boxes built in loops and all props are unchecked. WORLD: walk grid (`SETS5_FREE`) before anything is placed.
- `detour_m` is an estimate from the plan. `way_m` is measured on the scripted routes, except M8's 30 m.
- That the clocks feel right. The formula says walkable, not fun. M9 and M11 are the tightest: the alarm can ring while the player is far away or in a fight.
- The look of the last sheet change (faint circle in panel 1) was checked by its coordinates, not by eye.
- `mission.rs` has 697 lines, more than 450 (limit of LANES), because the table and its tests live in it. Offer: a file of its own if PARENT adds it.

## 10. Risks
- **The captor's acts are not seen**: behind a wall, or the player looks away. Biggest risk of H2. The word is drawn at the source through walls, and a watch-sized portrait of the captive on the page edge shows the stage.
- A wrong map annoys whoever wants to be told the truth. Hence the "?", the circle, one lie per level.
- Moving objectives break the scripted runs. Runs use the true places and make the clocks; run the missed branch apart.
- An execution of a tied person is hard to look at: cut to the word and the captor's shadow, no wound shown.

## 11. What I would refuse or cut, and why
- **"Mission failed" for a missed clock**: refuse. The owner asked for change.
- **Two clocks at once**: refuse, except M8 where the bomb is the clock.
- **A lie about where a guard, a mine or the exit is**: refuse. That wounds or strands the player.
- **Random secrets or lies per run**: refuse. Fairness and scripted runs need fixed ones.
- **A radar ping for secrets**: refuse. Then they are errands.
- **Bargaining with the captor**: refuse for wave 7, as wave 6's critic did.
- If time is short, cut M4's and M8's lies (weakest) and all second secrets. Ship B9 on M6 alone first: the text is already wrong there.

## 12. Vote
| Row | Worth | Risk | Gate |
|---|---|---|---|
| H1 | 4 | 3 | 7.6 |
| H2 | 5 | 4 | 7.6, after 7.2 (needs captors that act) |
| H3 | 3 | 2 | 7.6 |
| B6 | 4 | 2 | 7.1 |
| B9 | 5 | 2 | M6 in 7.1 with B6, the rest in 7.6 |
