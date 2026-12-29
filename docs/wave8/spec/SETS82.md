# Gate 8.2 spec: R-SETS (doors, rounds, trim outside, puddles, cost)

Marks: [ran] test or run, [seen] looked at in a picture, [read] code, [guess].

## What the player sees
- Every door leaf stands in a wall. M0's brick house has a real doorway; its practice door stands in a piece of wall; the 6 m gates of M9 (back of the
  mall) and M11 (north gate of the arena, same fault, found by the test) are steel gates with a man's door in them. [seen]
- One calm guard per mission (M1 to M11) opens a door on his round and pulls it shut behind him. M10's door closes a lane between two houses, as lanes there have. [seen, see Proof]
- Puddles are at most 2 m long, uneven, with an ink line and a pale lip, calm light water without hatching; a neon sign mirrors in five of them as short dashes. [seen]

## Files
| File | What |
|---|---|
| `co_world/src/maps/sets82.rs` | `walls` (row F1), `rounds` and `ROUNDS` (row S2), `switch_rows_off`, called once in `WorldPlugin::build` |
| `maps/switches8.rs` | 5 leaves in `ADDED` (M2 generator house, M5 guard hut, M6 warehouse, M9 shop corridor, M10 lane); `AJAR` / `LOCKED` find a leaf that moved up to 1.25 m along its wall |
| `maps/kit_f.rs` | trim more than `OUTSIDE_M` = 1 m outside the bounds is dropped; a wide gap walled up round a door is no hole |
| `plugins/water/shape.rs` | `tidy` (after `survey`): `HALF_M` = 1 m, lobes, a small one beside a cut one, no overlaps; `is_painted`: discs and neon bars world.rs no longer draws with R3 on |
| `assets/shaders/water/water.wgsl` | water WRITES the light band (`CALM` 0.86, just under "lit"), so neither shadow hatching nor M9's gold runs across it |

New solids go to the end of the list, so no index and no id moves. Gates: the door sits where the scripted route goes through (M9 x -1.2, M11 x 0.7).
M0 has no round: its only house lies on `mission_0_run`; with a round there the agent met the guard in the doorway and died (2 of 2). Taken out.
M0's light switch hangs beside the door now (z -20.6 instead of -22, in the air before); `light8_wire.json` aims there.
M3, M4 and M7 needed no new round: `assign_posts` moves stops up to 6 m to cover, and there the real stops already lie on both sides of a door.
SWITCH's "no patrol uses a doorway" was counted on the authored points.

## Proof
| What | Result |
|---|---|
| `every_leaf_stands_in_a_wall`, `no_trim_outside_the_level`, co_ai `rounds82`, `water_puddles_are_small_and_lie_apart` | the first three failed before the repair (M0 M9 M11; M2 28 pieces up to 84 m outside; 8 levels without a door on a round), pass now [ran] |
| Scripted runs M1 2 5 6 8 9 10 11, one each, rows on | all completed [ran], `artifacts/wave8/sets82/missions.txt` |
| Doors in those runs, guard opens / shuts | M1 3/2, M2 2/2, M5 4/4, M6 5/4, M8 3/3, M9 6/6, M10 1/1, M11 6/4 [ran] |
| M6 grade C, alarm, 11.7 damage | not from the round: S2 off gave C with 54.3 and C with 29.3; a second run with it on B with 0 [ran] |
| M0 script (2 runs each) | never reaches a debrief, with my rows off neither; without a round he survives it, rows on 2 of 2 [ran] |
| Pictures | `doors.jpg`, `round_m9.jpg`, `round_m11.jpg`, `puddle_m9_before_after.jpg`, `puddles.jpg` [seen] |

Frame time p50, 1600x900, still camera, rows on and off alternating, 4 runs each (`cost.py`, `cost.jsonl`) [ran]:
| Level | Rows | on ms (range) | off ms (range) | cost |
|---|---|---|---|---|
| M1 | F1 F2 F3 | 11.21 (11.19..11.23) | 10.96 (10.93..11.01) | +0.25 |
| M8 | F1 F2 F3 | 11.95 (11.90..12.00) | 11.72 (11.69..11.81) | +0.22 |
| M10 | F1 F2 F3 | 9.14 (9.02..9.31) | 9.04 (9.01..9.11) | +0.11 |
| M7 | R2 R3 | 10.71 (10.62..10.74) | 10.66 (10.54..10.88) | not measurable |
| M9 | R2 R3 | 10.55 (10.52..10.64) | 10.61 (10.54..10.63) | not measurable |
No other game window, but load was 4 to 10 and the harness marks every run `valid_perf: false`. The differences rest on the alternation.

## NOT proven
- M3, M4, M7: guards crossing a door is shown by `rounds82` only, not by a run.
- Cost was taken from one camera per level.
- "Row off = wave 6": by construction (rows add at the end, or skip), no comparison with an old build.
- A guard who walks fast can leave his door open: his pull is refused while the leaf still swings (`doors.rs`, one-line patch on my board).
