# Wave 8 SECRETS (Scenarist, Game designer): row E2, one hidden place in each level 0 to 11

Marks: [ran] test or run on this tree, [seen] looked at in a picture, [read] from code, [guess].

## What the player sees
- A wall that is not quite right. Somewhere on ordinary ground two or three things say so. A chalk mark (two strokes and a dot, the Directorate's hand, the same in every year) sits
  beside the one thing a hand can work. F: the panel swings, slides, lifts or falls, a lamp lights the room.
- On the desk: TAKE. A paper slip tells the find in three short lines and pays +300. The debrief lists `SECRET: <title> x1 +300` under STYLE. Never on the radar, never needed.
- **One thread through sixty years:** in every find somebody who signs "A.V." has bought what others stole. Frame 13 is missing from Snowdrop's film in 1954. It hangs in Voss's archive
  in 2014.

## The twelve
| M | Place | Hand | Panel | Clues on open ground | Find |
|---|---|---|---|---|---|
| 0 | closet in the brick house | RING BELL | swings out | light through the bullet holes; arc on the floor | YOUR OWN FACE |
| 1 | Snowdrop's room, Pension Edelweiss * | PULL HOOK (third coat hook) | swings out | light under the coats; arc; a candle flame leans | SNOWDROP'S SUITCASE |
| 2 | the cat's store in the pump house * | LIGHTS OFF: the door hangs on a magnet on the lamp's wire | swings in | a lamp burns for nobody; its red cable, 8 cm thick, runs over switch and ceiling into a blank wall; wet feet end at the wall | THE CAT'S TAKE |
| 3 | flooded post behind the seaplane * | TURN WHEEL | lifts | water runs out of a DRY STORE; a dry store with a flood wheel | BEAM LOG, BOOK TWO |
| 4 | harbour office, upstairs * | TURN CLOCK | slides | a lit tide clock where no tide is, under its own lamp; a groove that runs on; light line | THE SECOND LOG |
| 5 | lamp hut beside the signal box * | PULL LEVER 7, upstairs | swings out, green lamp on its roof | six rusty levers and a polished one with a large 7; its wire goes out of the window to a mast at the hut; the 7 again on mast, wall and door; a steel door without a handle | DEAD DROP 7 |
| 6 | press behind the ventilator, warehouse 12 * | PULL GRILLE | falls, loud | paper strips blow outwards; blue shoe prints, spoiled bonds | PROOF SHEET |
| 7 | corner of the barracks * | PULL ROPE | cloth lifts | a corner of the hem is folded up: dark gap, a boot; the hem moves in still air; dark boot prints go in, none come out | LOST PATROL'S KIT |
| 8 | behind the plant room, roof (*) | PULL FUSE | mirror swings | one yellow telephone cable on a black mat, over the parapet and across the roof into the fuse box; light line; arc | TAPE ROOM |
| 9 | behind the red screen * | PULL LANTERN | slides | three pairs of shoes before a wall; groove; light line | THE BRUSH LEDGER |
| 10 | walled court, west * | TURN TAP | swings out | a channel runs into a wall; tea for two before a blank wall; arc | NINE PASSPORTS |
| 11 | beside the archive safe * | TURN DIAL: the safe is the handle | lifts | a lamp over the dial; two hydraulic hoses from the safe over the floor to a ram above the panel; light under concrete | FRAME 13 |

`*` = place named by wave 7's `STAKES`. (*) M8: `STAKES` says ON the plant room; two cooling units fill that roof, so the room leans on its east wall, one storey lower.
STAKES' "dragon" of M3 is left out: it echoes another work.

## Numbers
| Name | Value | Bounds | Where |
|---|---|---|---|
| gap | 1.4 x 2.2 m | at least 1.3 wide for the walk grid | `secrets8::GAP` |
| bonus | 300 | 100..500, less than any required objective | `PTS_SECRET` |
| panel | 1.1 s, blocks below 60 % | 0.6..2 s | `Panel.seconds`, `BLOCKS_01` |
| noise | latch 0.04, panel 0.10, M6's grille 0.25 (gunshot = 1) | 0..0.3 | `secrets.rs::work` |
| lamp inside | 32 000 lm, 6 m, behind the lintel | more prints a halo over the room | `Dress::new` |
| slip on the page | 9 s, 500 px at 1280 | | `CARD_S` |
| words | title 22, text 130, tag 12 characters, ASCII | tested | `secrets8/tests.rs` |

## Files and seams
- Pure: `co_world/src/maps/secrets8.rs` (types, builder), `secrets8/levels.rs` (the twelve), `secrets8/tests.rs`. `level(id)` is unchanged.
- `plugins/secrets.rs`: spawns it, offers latch and find to `switches.rs`'s hand (`HandJob`), hears the contact as a `DoorPush` with id 81000 or 81001. With S1 and S2 off the key itself works.
- Walls join `WorldSolids` in the first frame with `chunk = u32::MAX - 2`, no entity: feet, sight, rounds and guards' routes stop there; destruction never cuts them. A blast at the panel opens it.
- Lamps are own entries in `WorldLights` (`powered_by: None`), written only here: guards, light moon and picture agree.
- `mission.rs::track_mission`: one parameter and `SecretLog::pay`. The card is made new each frame, so the bonus cannot add up. `scoring.rs` is untouched; the par file does not know secrets,
  so grade S is possible without them.
- Off: `CO_W8_OFF=E2`: nothing is spawned. Telemetry: `secret8_here`, `_open`, `_found`, `_points`.

## Proof
| What | Command | Result |
|---|---|---|
| shut: nobody inside; open: at least 4 places to stand, find in reach; clues of 2+ kinds, each seen from 6+ places on open ground; 0.8 m off every route and patrol leg; free air; budgets | `tools/co t co_world secrets8` | 13 of 13 with the three below, one of them controls: a missing wall, a hidden clue and a room on a route are each caught [ran] |
| latch, panel, find, bonus once, a guard cannot open it, blast, lamp swap, no query conflict | `tools/co t co_game secrets::` | 4 of 4, all twelve levels [ran] |
| the real game, real key: open, walk in, take, slip, debrief | `bash artifacts/wave8/secrets/shoot.sh take <ids>`, then `read.py take <ids>` | 12 of 12 `secret8_found=1`, 300 points [ran] |
| pictures: clue, closed, open, slip | `shoot.sh look <ids>`, `proof.sh` | `artifacts/wave8/secrets/proof_{a,b,c,d}.jpg` [seen] |
| row off | `bash artifacts/wave8/secrets/control.sh off` | nothing there [ran] |
| whole missions with the rooms in the level | R-SETS's runs, binary of 13:00 that holds this row (`scratch/w8/sets82/result_s82on.txt`) | M1 235 s grade A, M10 180 s B, M11 167 s C: all completed; one run each, no run beside it with the row off. 2 5 6 8 9 were still to come [read] |

Scenarios: `secret8_m<id>`, `secret8_take_m<id>`, written by `cargo run -p co_world --example secret8_cams`. Floor plans: `--example secret_map -- <id> x0 x1 z0 z1 y`.

## Gate 8.3, lane CLUES: what changed and what was looked at
- Chalk on all twelve: two strokes 36 x 7 cm leaning the same way and a dot of 10 cm, white on a rubbed soot patch, no glow. M2, M4, M5, M7, M8, M11: see the table above.
- Lamps that go out with the latch (`lamp_before`) are new in M4, M5 and M11; guards see by them too.
- New tests: `marks_stand_out` (flat colours against what is behind: chalk and figures at least 4.5, cables 2, floor traces 1.8; chalk free from 3 or more places 3.5 to 5 m away),
  `cables_join_both_ends` (M2 M5 M8 M11; M5 with one piece cut out as control), `the_safe_and_the_panel_are_seen_together` (M11). They compare paint, not light, hatching or halo.
- **The final clues were NOT looked at as a set.** The owner stopped all game windows at about 16:46. Two rounds of pictures from walking positions, F tag not shown, were taken before that.
  Second round (16:44), looked at: 2 4 5 8 read well; 1 dim but readable; 9 10 readable; in 0 3 6 the agent stood before the mark; in 7 the gun hid part of the boots.
- M11 was changed after that round (lamp higher and weaker, dial and mark larger): **not looked at**. Frames of a third round (0 3 6 7 11 11b, 16:46) lie in `scratch/w8/secrets/clue_m*`, unopened.
- The proof sheets `proof_{a,b,c,d}.jpg` still show the OLD clues in every column. Nobody outside the lane has judged the new ones.
- When windows are allowed again: `bash artifacts/wave8/secrets/shoot.sh clue <0..11, 5b, 5c, 11b>`; spawns come from `cargo run -p co_world --example secret8_cams`.

## NOT proven
- **That a player finds them.** The agent was put before the latch by script, the debrief was forced. No stranger has read the clues. That is the test that counts: five people, each level once.
- Frame cost: 32 to 135 pieces (most in M5) and one or two lamps without shadow per level, not measured.
- The walls carry no trim of `kit_f` (skirting, cornice). In a trimmed room that is one more honest clue; it was not planned.

## Known
- In a fight the tag wants the reticle within 15 deg (wave 6): in M11 a guard in the bunker delays the TAKE.
- M5: a guard who hears the hut open may come and look. Wanted.
- The slip covers the weapon box in windows narrower than about 1200 px, because the HUD boxes do not shrink.

## What I would cut
M0's painted face, the leaning flame.
