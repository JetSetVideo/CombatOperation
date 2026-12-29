# Wave 8 GAUGE: U1 U2

Law `co_core/src/gauge.rs`, ink `assets/shaders/gauge8.wgsl`, system `plugins/gauges.rs`, hand-over to wave 7 `FOR-DISC7.md`. RAN = a command printed it. READ = in code. GUESS = nobody checked.

## 1. What the player sees
| Sign | Picture |
|---|---|
| Light moon | Lower left on the ring. Black disc = hidden, waxes to a full paper disc. Five ticks, one more long tick per step. In a searchlight a ring of yellow rags stands round it |
| Arrow | Same share of ink and paper as the moon. Tall = standing, low = crouched, flat = prone |
| Seen-from | Dotted circle while he stands still or crouches; strokes at the rim when it reaches past the map; nothing when it is smaller than the arrow |
| Searchlight | The true footprint, yellow and hatched, from the moment he has seen the lamp burn. The hatching closes as the operator gets sure. Lamp: paper dot = burning, ink dot = out |
| Ghost, map | Hatched bust with a torn edge, scraps missing as certainty falls |
| Ghost, world | A running paper cut-out with a white margin, hatched, turned to the camera. 9 sheets, each with 10 % less paper. Not drawn within 3 m of him or 4 m of the lens |
| Indoors | Walls of this floor as pen lines (32 nearest) |
| Switch | Stitches from the tagged switch to its lamps, paper bulb = burning, ink bulb = dark |

## 2. Parameters (`GaugeLaw`; LOW, default, HIGH are all tested)
| Field | Default | Bounds |
|---|---|---|
| moon_px | 16 | 15.3 to 20 (26 px across at 720 rows is the floor) |
| tick_px, tick_w_px | 6, 2.6 | 5 to 8, 2.36 to 3.5 |
| rag | 0.28 of the radius | 0.2 to 0.35 |
| air_px | 1 | 0.5 to 4 |
| hang_deg | 209 | 205 to 228 |
| dot_px | 2 | 1.77 to 3 |
| still_mps | 0.3 | 0.1 to 0.6 |
| k_ghost | 1 | 0.5 to 1.5 |

Seen-from and wedge have no coefficient: they are the truth or nothing.

## 3. Seams
Reads Exposure, Beams, Ghost, Enclosure, ContextAction, telemetry `hud_radar_scale` and `camera_mode`. Writes telemetry `gauge8.*` and `gauge8_us` only. Runs after `CoSet::Hud`, before `CoSet::Harness`.
While LIGHT is silent the moon shows `StealthSignature.light_level`. `CO_W8_OFF=U2` removes the quad (moon, arrow, map signs); `U1` removes ghost, seen-from, wedges and thread.
Test hook: `CO_GAUGE8_TEST=lit:0,0.5;beam:0,1;sure:1,0.3;ghost:3,14;seen:20;lamp:-8,2;lampon:1;indoor:1;thread:1;every:1`, scenarios `gauge8_states`, `gauge8_stance`.

## 4. Proof
| Claim | Evidence (RAN) |
|---|---|
| Lit area = exposure | Law: 201 values, two countings. Picture: 30 captures, worst difference 0.032 |
| Reads without a label | Blind, crops at 1x pixels of 1280x720, day, night, snow: first set 28 of 29, second set 30 of 30 (step, beam, hidden or lit all right). Readings are on the board, keys and sheets in `artifacts/wave8/gauge/` |
| Covers nothing | 4 windows, wave 6 and wave 7 ring at 11 sizes, 3 laws: cards, reticle, agent on both shoulders, arcs |
| Wedge is true | Against the cone itself, 4 lamps, every 10 cm to 60 m |
| Real data | M0 night, `CO_BEAM_AIM=0,0,22`: LIGHT's lamp, no hook: wedge, rags, half moon |
| Cost | `gauge8_us` p50 7 to 13, p95 up to 26 in the runs (limit 150) |
| Tests can fail | 8 deliberate breaks, 8 red |

Tests: 10 in `co_core`, 4 in `co_game` (query conflicts, hook, wire search, paper left).

## 5. NOT proven
- The raw blind captures are deleted (my clean-up script): sheets, keys and readings remain, the 0.032 measurement cannot be repeated on the same pictures.
- The blind reader was me, who drew it. A stranger has not read it.
- Seen-from, ghost, wedge, stance and floor plan were looked at, not blind tested.
- Wave 7's ring: only through a port of its formulas. Windows above 1600x900 only in the law, not on a picture.
- The thread on a real switch tag: picture made with the hook, wire search tested, no run with SWITCH's switches.
- GPU cost of the quad. Colour-blind eyes (each sign has a shape, but nobody measured it).
- Exact wave 6 picture with the rows off: looked at once, not compared pixel by pixel. In that state the parked ghost mesh still exists, 480 m under the map.

## 6. Not built
Blushing cartridges (`blush`) and the ear on the door tag (`ear`): law and test only. The weapon row is wave 7's, the tag is `context.rs`.
Clean paper indoors: this quad lies over wave 6's disc and would hide his men. DISC7 can do it (FOR-DISC7, 7).

## 7. What I would cut
First the floor plan (DISC7's sketch is better), then the stance outlines. Never the ticks: they decided every close case of the blind test.
