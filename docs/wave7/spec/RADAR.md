# RADAR: B1-B8

Law `lab/co_law/src/radar.rs`, sheet `examples/radar_sheet.rs`, pictures `artifacts/wave7/radar/{radar,tab}.png`.
READ = read in the code on 28-29 Dec (wave 6 is still editing it). RAN = printed by a run. GUESS = nobody has checked.
Nothing here has been drawn by the game yet.

## 1. What the player sees
| Row | Picture |
|---|---|
| B1 | A step sends blue circles from his arrow. They stop where a guard could just hear it, then fade. A dashed circle inside: heard up to there even through a wall. Sneaking draws nothing. A shot reaches past the map: strokes at the rim point outward. The NOISE bar is gone |
| B2 | Cream paper, solid in the middle, nearly clear at the rim. The N is black with a paper edge and never fades |
| B3 | Walls are pen lines. Unknown man: nothing. Heard: a dry-brush smudge, placed inexactly, no direction. Seen: red arrowhead. Out of view: dashed outline where he WAS, fading over 30 s. Indoors: nothing until seen once |
| B4 | An orange wash in front of a seen man, in ALERT's cone shape. It fades within 6 s of losing sight of him |
| B5 | The disc loses rim as the alert grows, with a small jump at each threshold. Metres are cut, the drawing keeps its scale |
| B7 | Red arc under the disc in segments, number at its left end. Alert arc over the top: absent, grey, yellow, orange, red, with 0, 0, 3, 6, 11 ink teeth, so colour is never the only sign |
| B6 | TAB unfolds the sheet: map, clocks, objectives, notes, legend. The radar keeps its corner |
| B8 | Only ink, paper, brush, teeth and nicks. STYLE's `RadarSkin` changes grid and ticks per level, not the geometry |

## 2. Laws
Notation: A = scene alert 0..1, L = latched level 0..4 (`alert::Latch`), r = distance from the middle / disc radius.

**Size (B5).** `size = 1 - shrink * ((1 - snap) * A + snap * L / 4)`. Smooth part from A, jump from L. `follow` eases the shown size, time constant 0.12 s.
`Disc::new`: radius = full * size, floor 52 px; range = 45 m * radius / full, because `cut = 1`.

**Paper (B2).** Full strength up to `core`, smoothstep down to `rim`. While aiming, all of it times 0.55. Ink does not use this alpha.

**Noise (B1).** Game law (READ, `co_ai/senses.rs`): `audible_radius = 70 m * loudness^1.3`, in 3D to the guard's EAR; walls shorten it, never below 0.4 of it.
On the ground: `circle = sqrt(radius^2 - 1.62^2)`, so a guard standing on the circle is exactly at the limit.
`Skill.hearing_mult` scales the strength of what is heard, not the radius (READ, `bots.rs`), so one circle is true for every rank.

| Sound (concrete, standing) | loudness | 3D | circle | walled circle | today's ring |
|---|---|---|---|---|---|
| sneak | 0.04 | 1.07 m | none | none | none |
| walk | 0.15 | 5.94 m | 5.72 m | 1.74 m | 3.75 m |
| run | 0.30 | 14.6 m | 14.5 m | 5.6 m | 7.5 m |
| sprint | 0.42 | 22.66 m | 22.61 m | 8.92 m | 10.5 m |
| rifle shot | 1.0 | 70.0 m | 69.98 m | 27.95 m | 25 m |

(RAN for our columns. Today's column: `loudness * 25`, from READ `hud.rs::hud_events`.) **Today's rings show a sprint at less than half of its true reach.**

**Knowledge (B3, B4).** One `Memory` per man; the drawing reads ONLY the memory.
| From | To | When |
|---|---|---|
| any | Seen | 0.15 s of view gathered; gaps drain it at half speed, so a man behind a fence is noticed |
| Seen | LastSeen | out of view; place and direction freeze |
| Unknown | Heard | he makes a sound the player hears, and he is outdoors or was seen before |
| Heard | Heard | placed again at most once a second, each time at another angle, 0.35-0.9 smudge radii off his true place |
| LastSeen | Heard | he is heard, and the sighting is older than 1.5 s |
| Heard, LastSeen | Unknown | after 4 s, 30 s |
| any | any | a SEEN man beyond the map is a tick on the rim (`Disc::rim`): at red the map ends at 26 m, shooters stand further away |
| any | Unknown | the player SEES him dead. A man who dies unseen keeps his mark |

**Arcs (B7).** One ring round the disc. Degrees clockwise from the top: alert 262 to 458 (= 98), health from the left end down to 108. Band = 14 px, +4 px * (1 - size), never under 11 px;
digits are as tall as the band. VITALS gives the fill (`segment_fill`), RADAR the place (`Arcs::segment`). The box stays in the top right corner, so everything moves toward the corner.

**TAB (B6).** `tab_layout(w, h)`:
| Window | map | radar | clocks | objectives | notes | legend |
|---|---|---|---|---|---|---|
| 1280x720 | 971x581 | 197x197 | 255x82 | 255x373 | 602x85 | 355x85 |
| 1600x900 | 1246x746 | 230x230 | 300x96 | 300x506 | 773x100 | 459x100 |
| 1920x1080 | 1506x906 | 274x274 | 360x115 | 360x623 | 934x120 | 558x120 |

## 3. Parameters
All 24 are in `RadarLaw` with unit, bounds and note. The ones worth tuning by hand:
| id | value | bounds | why this value |
|---|---|---|---|
| `r_full_px` | 96 px | 70-130 | disc + arcs = 230 px, the same box as today at 1600x900 |
| `r_floor_px` | 52 px | 44-64 | below it N, arrow and walls touch |
| `shrink`, `snap` | 0.42, 0.35 | 0-0.6, 0-1 | OpenFire: 56 px and 26 m; a jump is 3.7 % of the size |
| `cut` | 1 | 0-1 | 0 = today's way, everything smaller. GUESS that cutting reads better |
| `paper`, `rim`, `core` | 0.86, 0.12, 0.45 | | rim nearly clear, middle readable on the striped sheet |
| `forget_s`, `heard_s`, `cone_fade_s` | 30, 4, 6 s | | GUESS, need play |
| `smudge_m` | 7 m | 1-15 | GUESS |

## 4. Places in the game
| File, function | Change |
|---|---|
| `hud.rs::spawn_hud` | drop the `stealth_row` NOISE and ALERT; the radar root gets arc and circle nodes; `radar_img` without baked alpha |
| `hud.rs::radar_rgba` | paper from `disc_alpha`. Today the alpha is 240 everywhere and the tone gets DARKER toward the rim: the opposite of B2 |
| `hud.rs::radar` | writer of the disc. `radar_k` (aim shrink) goes; `size` + `follow` come in; aiming only clears the paper. Loop over `Memory`, not over `bots` |
| `hud.rs::radar_shrink` | delete, with its tests |
| `hud.rs::hud_events`, `Noise` arm | player's own sounds: `reach(loudness)`. Other sounds feed `Percept.heard`; no ring at the true place of an unseen man |
| `hud.rs::step_ring`, `STEP_RING_MIN` | delete: `reach` already gives 0 for sneaking |
| **`hud.rs::detection_marks`** | **leak:** draws ? and ! over every guard who is not Unaware, up to 90 m, tests smoke but NOT walls. Must ask `Memory.know == Seen`, else B3 is worthless |
| new `hud/know.rs` | the `Memory` list, one writer, before `radar`. `visible` = `co_ai::view::bot_on_screen` and not smoked; `heard` = `co_ai::hear(player ear, ..)`; `indoor` = ray straight up from him hits a solid |
| `mission.rs::MapSketch::from_world` | the TAB map uses it with `sketch` lines; objective places from MISSION's `Mark::shown()` |
| `hud.rs` `obj_marks` | same: `Mark::shown()` |
| `co_input/bindings.rs`, `action.rs` | new action `Map`. **TAB is taken by `ShoulderSwap`** (it also has the middle mouse button). See 7 |
| `hud.rs::strip_layout_for`, `co_ai/view.rs::HUD_BOXES` | both hold the size of today's radar box; the box is now at most as large, so no conflict (GUESS until run) |
| `co_net/server.rs::visible` | sends every enemy within 45 m "because the radar shows them". After B3 that reason is gone: send by sight and hearing only |

The arcs need a drawn ring sector. Bevy 0.16 UI has none: repaint one small RGBA image (like `radar_rgba`) only when level, size step or hp changes. GUESS under 0.3 ms for 230x230 px; measure it.
`audible_radius` and `DIFFRACTION` in the law are a PORT, because the lab has no `co_ai`. In the game call the originals and delete the port.

## 5. From wave 6, used as it is
`co_ai::senses` (hearing), `co_ai::view::bot_on_screen` (sight), smoke test in `hud.rs`, per-step `Noise` events from `animation.rs`, `MapSketch`.

## 6. Proof in the game
Switches: `CO_W7_RADAR=0` whole row, `CO_W7_FOG=0` knowledge only (shows every man, for testers).
1. Circle truth: passive guard, player sprints toward him on open concrete. Log distance at the first `hear > 0`. Must be 22.6 m +- one step (about 1 m).
2. Fog: scenario behind a wall. Telemetry `radar.drawn_unseen` = men drawn as Seen who fail `bot_on_screen` for more than one frame. Must be 0 in all mission runs, ? and ! included.
3. Five screenshots, one per level, `CO_W7_ALERT=<a>` to hold the alert. A person who has not read this tells health, alert and noise within 1 s.
4. TAB at three window sizes, telemetry counts overlapping rectangles = 0.
5. `hud_us` p50 with the switch on and off, no other window open.

## 7. Risks
- **TAB.** Suggestion: TAB = map, shoulder swap = middle mouse, which it has already. Old saves keep TAB on the swap (`fill_missing` only adds), so migrate untouched slots. A trackpad has no middle button: owner's choice.
- Fog makes the game harder. Mission runs that pass today may fail by surprise shots; compare detections before and after.
- Smudges come from guards' steps. A calm guard who stands still is silent and invisible until seen. That is the wish, but idle guards could cough or talk.
- "Indoor" by one ray calls a man under a tree or awning indoors. Ask for a wall too, or accept it.
- The circle is for a STANDING guard's ear. ALERT computed that a sneak step reaches 0.18 m to a sitting man and 0.88 m to an ear at 0.6 m (a dog, guess). A dog level needs its own ear height.
- One floor only: the noise circle is wrong for a guard above or below. `is_wall` hides other floors' walls.
- The cone wash ignores walls: on the sheet it runs through the house. Clip it with 12 rays per seen man, or leave it as a hint. Not solved here.

## 8. What I would refuse or cut, and why
- **No smudge at the exact place.** An exact mark for an unseen man is today's radar again.
- **No circles for sneaking**, although a tiny one would look nice: it would tell the player he can be heard when he cannot.
- **No shrinking below 52 px.** "Danger takes the map away" stops where the map is unreadable.
- Cut first if time is short: the dashed walled circle, then the rim strokes. Never cut the `detection_marks` fix.

## 9. Checked
- RAN: 8 radar tests, over all bounds and 300 random laws. 14 deliberate breaks in a private copy (hearing exponent 1.2, indoor rule removed, mark follows a silent man, TAB map into notes ...): all 14 turn a test red.
  One of them stayed green at first; the missing check was added.
- ALERT's review found two faults, both fixed and tested: a man flickering behind a fence was never drawn; the smudge kept one offset and copied his walk. There is no coefficient on the noise circles: it could only make them lie.
- LOOKED AT: both pictures. All five levels readable at 2x. Found and fixed: black walls lost on dark ground (now paper-edged), grey smudge lost on dark ground (now brush on paper), cones over the walls, walking circles blackening the arrow.
- NOT checked: anything in the engine, moving pictures, night levels, small text at 1x on a real scene.
- `radar.rs` has 569 lines, 400 of law and 169 of tests: over the limit of 450 if tests count.

## Vote
| Row | Worth 1-5 | Risk 1-5 | Gate |
|---|---|---|---|
| B1 | 5 | 1 | 7.1 |
| B2 | 3 | 1 | 7.1 |
| B3 | 5 | 4 | 7.1 |
| B4 | 4 | 2 | 7.1, after B3 |
| B5 | 3 | 2 | 7.1 |
| B6 | 4 | 3 | 7.1, with MISSION's marks in 7.6 |
| B7 | 5 | 2 | 7.1 |
| B8 | 4 | 2 | 7.1 geometry, 7.6 skins |
