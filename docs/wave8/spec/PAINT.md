# Wave 8 PAINT: P1 P2 P3

Law `co_core/src/brush.rs`. Hand-over to the shaders `plugins/render/hand.rs`. Shaders `render/{ink_post,ink_pre,grade,flash,cel}.wgsl`. Blow `plugins/fx/comic.rs`, `plugins/render/echo.rs`.
RAN = a command printed it. SEEN = looked at in a picture. READ = in code. GUESS = nobody checked.

## 1. What the player sees
- **Shadows have a drawn edge.** Width, swelling and dryness come from the brush of the level: a sable on M1, a dry flat on M7, a reed pen on M10. Form shadow gets no border, only cast shadow.
- **The half tone changes from level to level:** dots, hatch, wash or clean paper.
- **Indoors:** no rain or snow in front of the lens, no fog, tone 0.62 x as coarse, lamp pools lean warm, corners go dark in two flat steps. Everything follows `Enclosure.camera`, so the doorway is a slide, not a cut.
- **Searchlights:** a flat core, a rim of strokes that run from the lamp outward, a few dust marks. Cut by walls, ground and men.
- **Colour script:** one temperature and one accent per level. Alarm moves the temperature a little and drains everything but the accent.
- **A blow:** thin lines gather at the rim of the page in the wind-up; the page turns to its printed negative for 1 or 2 pictures; lines run to the contact and leave it free; ink lines draw back while the border breathes; pale copies of the leg hang where it was.

## 2. Parameters (all clamped; the bounds are in the doc lines)
| Struct | Fields | Default |
|---|---|---|
| `Brush` (8) | width 1..5 px, taper 0..0.8, dryness 0..0.85, wobble 0..2 px, opacity 0.3..1, spacing 0.6..2 | table `BRUSHES`, `hand_of(level)` |
| `ScriptLaw` | temp 0..0.5, drain 0..0.5, lift 0..0.5, rise_s, fall_s 0.1..20 | 0.16, 0.25, 0.20, 0.7, 5 |
| `RoomLaw` | tone 0.5..1, fog 0..1, warm 0..1, corner 0..0.5, corner_m 0.3..3 | 0.62, 0, 0.45, 0.16, 1.4 |
| `BeamLaw` | core 0..0.6, rim 0..0.6, strokes 1..8, dust 0..0.3 | 0.30, 0.24, 4, 0.10 |
| `BlowLaw` | full_ns 10..500, hole 0.12..0.4, picture_ms 16..40, follow_ms 60..300, pause 50..110 ms | 120, 0.15, 22, 150, 50 to 110 |

Ported from wave 7, not invented again: `Op` OR AND NOT XOR NOR and `combine` (`ink.rs`), the dry border (`dry_brush`), the tone families (`style.rs`).
`Layer`, `Blend` and `combine` are law and tests only: the passes keep that order by hand, no shader calls them.

## 3. Seams
- Reads `Enclosure`, `Beams`, `water::DryBoxes`, `MissionStatus`, telemetry `ai_states_*`, `ai_max_awareness`, `motion6.kick_t`. Writes only telemetry `paint8_*`.
- Uniforms: `InkPostSettings.k .l`; `GradeSettings` tail `dry room mood accent script beam_law beams`; `CelParams.p4.w`.
- Off: `CO_W8_OFF=P1` brush, room, script; `P2` beams; `P3` blow and echoes; `R1` dry places and eased sky.
- QA: `CO_PAINT8_IN=0..1`, `CO_PAINT8_DANGER=0..1`, `CO_PAINT8_BEAM=x,y,z,tx,ty,tz` (picture only). Scenarios `paint8_m{1,5,7,9,10}`, `paint8_beam1`, `paint8_kick*`.
- Shader check: `python3 artifacts/wave8/paint/wgsl_check.py <file> [NIGHT|VISION]`.

## 4. Proof
| Claim | Evidence |
|---|---|
| Laws | RAN 12 tests in `co_core`, 6 in `co_game`; whole suite 1086 of 1086. 6 lines broken on purpose, 6 red |
| The script keeps contrast | RAN: luminance of 216 colours x 13 levels x 5 dangers x 3 laws kept, worst pair 1.0000 x before |
| Man against ground, same binary, P1 off / on | RAN: M1 1.29 / 1.30, M7 1.80 and 1.87 / 1.76, M9 1.10 / 1.14, M10 1.74 / 1.74. The same build against itself moves by about 0.1, so: equal within noise |
| Ink pass cost | RAN on a loaded machine, 10 dumps, 3200x1800: median -0.05 to +0.36 ms (M8), limit +0.6 |
| P1 off = wave 6 ink | RAN on 4 dumps: at most 9 of 5.76 million pixels differ, by 1 of 255 |
| Blow at full speed | RAN: pause 95 ms, blow on the page 193 ms, toes 10.8 m/s, echoes 21 to 25 frames. SEEN `kick_sheet.jpg`, `kick_echo.jpg` |
| Flash limit | RAN: second blow after 0.5 s and REDUCE FLASHES give lines without the negative |
| Beams | SEEN `beam_m1_light.jpg` (LIGHT's lamp on a wall), `beam_m5_qa.jpg` (QA lamp on sky and ground) |
| Before / after | SEEN `ba_m1 m5 m7 m9 m10.jpg` (top before, bottom after). The "before" binary lacks the other lanes' work too |

## 5. NOT proven
- **M1's inn is still half wrong:** flakes on the far wall and a false dark band across the ceiling. The house is more than 6 slabs and RAIN hands over the nearest 6. The patch for `water/find.rs dry_volumes` is on my board; `paint8_a_house_is_one_room` shows that it works on the real maps.
- GPU cost of `grade.wgsl` and `flash.wgsl` (corners, script, up to 4 beams). The bench replays the ink pass only.
- The ink timing is from before the last change (night wash and clean paper, a few operations). The bench is deleted, the disk was full.
- LIGHT's own beam against open sky. Dust marks are hard to find.
- Only a kick was looked at. Headshot, explosion and robot part use the same path (READ).
- Rows off were compared for the ink pass only, not grade, flash or cel.
- The doorway: the law has no jump, nobody walked through one with a camera.
- Colour blind eyes. The accent is colour only; no meaning hangs on it.

## 6. What I would cut
First the dust, then the leg echoes. Never the border: it is what makes a shadow drawn.
