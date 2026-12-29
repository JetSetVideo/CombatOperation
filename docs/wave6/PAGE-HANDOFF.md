# PAGE handoff (wave 6, second round, 29 Dec)

Takes over FX's and LIGHT's files. SEEN = a picture I looked at. TEST = a unit test. UNPROVEN = not run or not measured.
Everything is in the shared tree, no git writes, no uniform struct grew. Pictures and logs: `artifacts/wave6/page/`.

| # | What | Where | Row | State |
|---|---|---|---|---|
| 1 | Muzzle star from the weapon table: 13 shapes, ink + colour + core. FX's star and its two muzzle puffs are silent while C1 / C2 are on | `fx/flash.rs`, `fx.rs` | C1, C2 | SEEN by day on p9, r357, ar762, sg12p, am50, at night (M5, M1) on ar762; whole table on one sheet; `fx_shot_puffs` 0 |
| 2 | Long frames: pipelines were compiled in the middle of play. One speck of each kind is drawn far under the map while the level boots | `fx/warm.rs`, a speck each in `render/smoke.rs`, `render/muzzle.rs` | always on | measured, below |
| 3 | One word per broken thing | `fx/letters.rs::ask` | G1 | TEST, and in the game: 1 drawn, 2 merged |
| 4 | Wander, second line, crossed shadows on a rich page (`ink_post.wgsl`, `ink_pre.wgsl`); lines past the corner and the lavish page (`fx/hand.rs`) | | I4 | SEEN, TEST |
| 5 | Prints at night: the hollow is one dark shape with a bright edge, 1.2 x larger | `letters.wgsl::print`, `fx/ground.rs` | G2 | SEEN on M1 |
| 6 | Night rim for everybody with `team != 0` and for `DogSkin` | `render.rs::swap_materials` | always on | SEEN on M5: dog as green as his handler |

## 2: the long frame
Cold runs (`CO_COLD=<number never used>` changes every shader constant by millionths, so macOS has nothing cached), M0, 800x450, blast at 9 s, other lanes running.

| Pair | Worst frame without | with | Game pipelines built in play, without / with |
|---|---|---|---|
| 1 | 495 ms | 112 ms | 8 / 0 |
| 2 | 440 ms | 130 ms | 8 / 0 |
| 3 | 478 ms | 66 ms | 8 / 0 |

- Which one costs what (ms, the 3 runs without): scorch mark after the blast 495 440 478, first tracer or dart line 367 323 332, alarm dots 123 132 152, box shadow 202 196 193.
- The frame of the first explosion and the one after it, with the warm-up: 71 82, 67 52, 24 24 ms. The reported 592 ms frame was not caught again as such; an earlier cold run had 619 ms on the line pipelines.
- **Landed build, every row on, cold, machine quieter (load 6), 2 runs: worst frame 58 and 57 ms, first shot 9, first impact 9 and 10, first blast 10 and 15 ms, 0 game pipelines in play.** No run without the warm-up at that load.
- The harness builds one more pipeline for its own first screenshot. That is not in the game.
- Price: the boot frames together 12.7 s instead of 12.2 s on a cold cache (means of 3, spread 11.8 to 13.7).
- **A new kind of material (alpha, cull side, unlit, own shader) that first shows in play needs a line in `warm.rs::specks`.** Check: `CO_FRAME_LOG=<file> CO_COLD=<new number>`, then `python3 artifacts/wave6/page/fl.py <file>`.

## 4: the ink
- I4 off: the picture of the old shader (largest difference 1 of 255, 5 views).
- Cost of the new strokes at 3200x1800, replay bench, medians, machine shared: +0.19 (M0), +0.13 (M2), +0.02 ms (M1 night) over the old I4. By minima +0.20, +0.33, +0.03. The first version cost up to 0.70 and was thrown out.
- LETTER-16 a, deviation of a straight edge: near walls 1.0-1.1 -> 1.4-1.5 px and 1.6-2.0 -> 2.3-2.7 px; **a far wall 0.7 px, under the 1.0 asked for.**
- LETTER-16 c, still camera, changed pixels: 1.67 % clean, 1.64 % hand.
- Lavish: 5 moments, 2.0 s, one per 45 s, never with a danger word (TEST). Seen only for "first view of the level". The other four read `boss_phase`, `drums_rope`, `bomb_state` and the objectives: UNPROVEN in the game.
- Lines past the corner: 42 on M0, 81 on M1, only on boxes that cannot break.

## Unproven
Blind reader for the lavish pair. GPU cost of the stars, the corner lines, `LetterPass`. Stars in fast bursts. Fireballs (rare by the table) were not looked at. Prints of guards and in falling snow after minutes.
Cost of the rich page itself (first version: about 0.1 to 0.6 ms over the hand page). No mission was replayed for this lane.

## Not built
Lift-off, plate shift, missed corner, pencil lines. Drag marks, dog prints. W7's night sky patch (left to gate 7.1).

## Open, for others
- BODY2: a guard's GUN keeps the player's cream rim at night, `messages-PAGE.md` item 1.

## Switches
`CO_W6_ON=C1,C2,G2,E5,I4`. `CO_PAGE_STARS=1` with `page6_stars` = the table. `CO_FX_LAVISH=<s>`. `CO_WARM=0`. `CO_COLD=<n>`. `CO_FRAME_LOG=<file>`.
Telemetry: `page_stars`, `page_fireballs`, `fx_shot_puffs`, `ink_hand`, `lavish_count`, `lavish_moment`, `overruns`.

## Review of WORLD2, by running it (shared build)
- **PASS M11**: 2 of 2 runs complete (number fixed beforehand), 166.7 and 167.0 s, health lost 31 and 0. With their 5 of 5 that is 7 of 7.
- **PASS hills**: `one_sight` M2 M4 M7 M11: 0 lines cut by a backdrop piece. `co_world` + `co_ai`: 201 tests, 0 failed.
- **PASS bench digits**: 0, 1, 2 read on their picture; I did not run the bench. **PASS scenes M2, M7** (run): both men touch what they lean on. The other ten scenes I did not run.
- **NOT reviewed**: the M7 alarm (their cause, the time-step clamp in `bots.rs`, was not repeated), the boss fight.
