# Wave 8 spec: RAIN (R1 R2 R3). Signed: Weather and water

Marks: [ran] = output of a test or a run, [looked] = seen in a picture, [read] = seen in code, [guess] = none of these.

## 1. What the player sees
| Row | On the page |
|---|---|
| R1 | Under a roof no rain falls in the room; through a door, a window or under the eave it still falls outside. The change slides through the doorway |
| R1 | Indoors: no splash crowns, no wet step puffs on a dry floor, no breath (except under bare sheet metal). Now and then a small "shhhhh" from the roof, "TATATATA" under tin |
| R2 | Beads hang at roof edges, grow, stretch, let go. They land in the same place each time: ring in a puddle, small crown on dry ground, wet strip under the line. Large roofs pour a thread that breaks into drops |
| R3 | Puddles under long drip lines and in hollows fill while it rains. Rings from drops, rain, feet, landings, bullets; they come back weaker from the edge. A wading man leaves a chain of rings |

## 2. The loop
Load: level solids and props -> roof pieces -> edges open to the sky -> beads, landing places, puddles, strips, dry volumes.
Frame: after `CoSet::Camera`, before `CoSet::Hud`: `enclose` -> `hits` -> `draw`. Fixed pools (110 beads, 240 drops, 50 crowns, 48 rings), buffers reserved at load.

## 3. Parameters
`co_core::enclosure::EnclosureLaw`
| Name | Default | Bounds | Up means |
|---|---|---|---|
| `roof_w` | 0.6 | 0.3..0.8 | the roof counts more, the walls less |
| `from`, `span` | 0.25, 0.5 | 0.05..0.45, 0.2..0.8 | "inside" begins later, changes slower |
| `lean` | 0.6 rad | 0.2..0.9 | a roof is felt from farther away |
| `roof_far` | 25 m | 10..40 | higher roofs count |
| `wall_near`, `wall_far` | 6, 20 m | 2..8, near + 2..30 | farther walls count |
| `ease_s` | 0.35 s | 0.05..1 | softer change |

`co_core::water::WaterLaw`
| Name | Default | Bounds | Up means |
|---|---|---|---|
| `drop_cm3` | 8 | 1..20 | larger, rarer drops |
| `period` | 0.15, 4 s | fixed | shortest and longest time between two drops |
| `spacing` | 0.55 m | 0.25..1.5 | fewer beads |
| `wave_v` | 0.35 m/s | 0.1..1 | rings run faster |
| `ring_tau` | 0.5 s | 0.1..2 | rings live longer |
| `echo` | 0.55 | 0..0.9 | stronger ring back from the edge |
| `fill_tau` | 240 s | 30..900 | puddles fill slower |
| `fill0` | 0.55 | 0.2..1 | fuller at the start |

Rain, mm/h (`find.rs::rain_of`): M7 45, M9 60, M11 15, fog 0.8 and snow melt 0.6 on 35 % of the beads.
QA: `CO_RAIN_MMH`, `CO_RAIN_FILL`. Off: `CO_W8_OFF=R1,R2,R3`.

## 4. Files and seams
| File | What |
|---|---|
| `co_core/src/enclosure.rs`, `water.rs` | laws, tests |
| `plugins/water.rs`, `plugins/water/find.rs` | systems; survey at load |
| `assets/shaders/water/water.wgsl` | flat water, rings, beads, crowns in ink |
| `plugins/fx/world5.rs` | crowns, breath, wet steps |

- Writes `Enclosure { agent, camera, roof_m }` and `DryBoxes` (6 volumes that fill most of the view). PAINT's `flash.wgsl::dry_exit` reads the second.
- Reads FRAME's roof edges as props (`eave`, `edge`, `roof`, `gutter`). A fascia or gutter feeds drips but keeps nothing dry.
- `Enclosure` also sees roofs that are only drawn (`tents`): the M7 shed, the two M11 halls.

## 5. Proof
| What | Result |
|---|---|
| `tools/co t all` | 1089 passed, 11 skipped [ran] |
| `t co_core water`, `t co_core enclosure`, `t co_game water` | 7, 5, 10 passed [ran] |
| 11 lines of the two laws broken on purpose, one at a time | 11 caught, control clean [ran] |
| `enclosure_us` p50 / p95 | 20..29 / 26..66 us, over M1 M7 M9 M11 [ran] |
| `water_us` p50 / p95 | 8..16 / 11..34 us [ran] |
| Highest single frame | 396 us enclosure (M7), 96 us water (M9), machine shared with other lanes [ran] |
| 314 places 3 m outside doors and windows | highest 0.21 (was 0.89) [ran] |
| Bullets in a puddle | shots 2, 7, 19 -> rings 2, 7, 19 [ran] |
| Wading | 7, 13, 19 rings at 2.2, 3.2, 4.2 s [ran] |
| Walk through the M9 doors | camera 0 -> 0.48 -> 0.75 -> 0.87 -> 0.93 at 0.4 s steps, back the same way [ran] |
| All rows off, M7 | 0 beads, pools, strips, rings, dry volumes [ran] |

Pictures, `artifacts/wave8/rain/`: `m7_eave m7_dripline m7_shed_out m7_hut_out m7_puddle m7_wake m7_bullets m9_canopy m9_dripline m9_door_out
m9_mall_deep m9_mall_out m9_roof_word m11_dripline m1_melt`. Scenarios `rain8_{m1,m7,m9,m11,mall,door,roof,wade,puddle_shot}`.

Two faults found late and repaired:
1. Rain fell deep inside the mall: thin gutter volumes used up the six dry boxes. With R1 off the same camera shows the streaks, with R1 on none [looked]. Test `water_dry_places_are_dry_and_only_they`.
2. Narrow courts of M1, M6, M9 read up to 0.89 "inside" with nothing overhead: leaning rays took the wall for a roof. Test `enclosure_a_narrow_court_is_outside`.

## 6. Not proven
- The roof word is mostly refused by the letter engine ("no room"): 1 of 4 drawn in the M9 hall, small and at the top edge. "TATATATA" was never seen.
- M5 fog drip: numbers from the survey test only, no picture.
- Breath under a roof: unit test only. Puddles that fill over minutes: law test only.
- "Off = wave 6 exactly": the counters are zero, but no pixel comparison was made.
- Rings of a wader are weak from 8 m away [looked].
- FPS: not measured, by rule.

## 7. What I would cut
The roof word first (rarely drawn), then the rings of rain on open water.

**PARENT, 29 Dec 11:45: the roof word is CUT** (code removed). Drawn 1 time in 4, small, at the edge. Rain on a roof comes back with wave 7's WORDS, which owns word priority.

Gate 8.2: puddles are smaller and calm, water writes the light band, cost measured: `SETS82.md`.
