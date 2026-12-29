# Wave 7 DECODE: spoken → decoded → owner

`FLAG` = my reading, may be wrong, cheap for the owner to correct. `W6` = wave 6 already builds part of it: extend that, never build a second one.
Agents may sharpen a row. They may not drop one.

## A. Alert, guards
| id | Spoken | Decoded | Lane | Notes |
|---|---|---|---|---|
| A1 | alert system is not a bar, a charging circle around the radar | One scene alert 0..1 drawn as a ring round the radar; the ALERT bar goes | ALERT, RADAR | bar exists today |
| A2 | inexistent, slightly gray, yellow, orange, red | Five levels, Calm / Noticed / Search / Hunt / OpenFire; Calm draws nothing | ALERT | thresholds 0.10 0.35 0.65 0.90 |
| A3 | scene level is above individual enemies | The scene alert is fed by all guards and in turn sets what each may do; a guard keeps his own state | ALERT | |
| A4 | rate of losing is proportional to the level and the distance to thresholds | The law in `lab/co_law/src/alert.rs` | ALERT | FLAG: read as "high alert loses points faster, but waits longer first" |
| A5 | keep doing rounds, search mode, panic mode, shooting on sight | A behaviour table: level × rank × role → what he does. Panic belongs to recruits and civilians | ALERT | W6 ranks, challenge |
| A6 | enemies seeing other enemies change their behaviour | Contagion: a guard reads what an ally he SEES is doing (running, aiming, lying down), with delay and distance | ALERT | |
| A7 | improve the vision corner of the different types | Vision CONES that differ by role, rank, posture, light: near wide lobe + far narrow lobe, sweep, blind back | ALERT | FLAG "corner" = cone |
| A8 | enemies central, a cool characteristic | Each guard has one readable signature (posture, gear, habit, drawn alert mark) | ALERT, STYLE | FLAG |
| A9 | guards very slow if passive, waiting at an outpost | CORRECTED (D32): today they are too slow at zero alert; they must look alive there. Tempo still rises with the level | JOINTS, ALERT | W6 idle scenes |

## B. Page interface
| id | Spoken | Decoded | Lane | Notes |
|---|---|---|---|---|
| B1 | source of the noise with circles centred on the arrow; no noise level | Delete the NOISE bar. The player's noise = circles round his arrow, radius = distance a guard could hear | RADAR | exact radius from `co_ai::senses` |
| B2 | radar slightly transparent, more round the edges, keep the north | Disc alpha falls toward the rim; N stays at full strength | RADAR | |
| B3 | less clear where people are if you haven't seen them; sketch map, shadow maps | Fog of knowledge: walls drawn as sketch lines; men are unknown / heard / seen / last seen; indoor men stay unknown until seen | RADAR | today every guard is shown |
| B4 | then you start to see the cones | Cone appears once the guard has been seen, fades with the age of the sighting | RADAR | |
| B5 | radar shrinks as the alert grows | Size is a smooth function of the alert with a small snap at each threshold; replaces today's shrink on aiming | RADAR | rings and digits keep a minimum size |
| B6 | tap by default to see the better map and objectives | TAB opens the big map with objectives, notes, timers | RADAR, MISSION | FLAG "tap" = TAB key |
| B7 | health around the radar, compact, divided, red, number inside | Red segmented arc round the radar, number set inside it | VITALS, RADAR | replaces the health card |
| B8 | interface integrated using comic, manga | Every indicator is a drawn thing: ink, paper, stamp, speed line, tone; no plain rectangles | STYLE, RADAR | |
| B9 | sketch map of the beginning may be lying | The briefing map can differ from the true level: a wrong wall, a missing room, a rumour; corrected in ink when discovered | MISSION | FLAG "lying" = untrue |

## C. Body, health, weapons
| id | Spoken | Decoded | Lane | Notes |
|---|---|---|---|---|
| C1 | you don't regain health; only the health pack | Remove regeneration. A pack is the only full return | VITALS | reverses the wave-1 rule in `co_combat/health.rs` |
| C2 | a bit of health you can recover, not a gut shot | The last few hp of a light limb wound can come back up to the current segment; torso, gut, head: never | VITALS | |
| C3 | the less health the more you are affected | Effects by segment lost: sway, limp, breath, pain pause, page tint | VITALS, JOINTS | bounded, still playable at 1 hp |
| C4 | blood where you got shot, scratches on jeans | Marks at the hit place on body and cloth: blood, tear, graze, dust; stay for the mission | VITALS | FLAG "jeans" = clothing |
| C5 | same for enemies; arm numbed, lose weapon | Limb states for guards: numb arm drops or changes hand, leg limps, hand cannot fire | VITALS | W6 disarm |
| C6 | little bullet icons, number = magazine and current | One drawn round per cartridge; shape by calibre; rows when over 15 | VITALS | |
| C7 | other chargers modelled on the character | Spare magazines are objects on the belt; one vanishes per reload | VITALS | |
| C8 | run out, drop the weapon, find another, ammo cases with animation | Empty → drop → take from ground or case, with a hand animation | VITALS | W6 GroundWeapon |
| C9 | constraints shoulders, neck, head, hips, knees, ankles, feet, finger feet | Coupled joint limits: one joint's range depends on its neighbour; toes bend in push-off | JOINTS | W6 `limits.rs` has fixed ones |
| C10 | head tilting while shooting: opposite side vs weapon side | Cheek weld as a coupling: weapon shoulder rises, neck bends toward it, opposite shoulder drops, eyes stay level | JOINTS | |
| C11 | ragdolls more dynamic | Same limits as soft springs with muscle tone fading after death or stun | JOINTS | W6 throw |

## D. Drawn sound
| id | Spoken | Decoded | Lane | Notes |
|---|---|---|---|---|
| D1 | source of the sound and camera position decide how it is written | Word is laid in perspective: bearing, distance, height, facing of the surface | WORDS | W6 letter pass |
| D2 | casing sound when it hits the ground, by ground and ammo | Cue at first contact; word from calibre × ground; bounces get smaller words | WORDS | W6 brass |
| D3 | avoid overloading, hierarchy, frequencies | Director: importance, places on the page, cooldown per family, merge of repeats | WORDS | W6 budget 7 words |
| D4 | variation of letter order and shapes | Each family has spellings and letter deformations chosen by situation, never twice the same in a row | WORDS | |
| D5 | crouching: no boot sounds on the ground | Crouched steps draw no word and make less noise | WORDS | the small circle on the radar stays, FLAG |
| D6 | BOOM letters follow the explosion, inside the fire, nearest part closer | Letters stand on the blast: near edge at the fireball, far edge outward, grow with it, lit red by it | WORDS, FIRE | |

## E. Ink, light, sky
| id | Spoken | Decoded | Lane | Notes |
|---|---|---|---|---|
| E1 | shadow system in ink printing style, forms added or subtracted, NR XR operators | Shadows, highlights, reflections are drawn SHAPES combined with OR, AND, NOT, XOR, NOR by a rule per material and ink | INK | FLAG "NR XR" = NOR, XOR |
| E2 | always differences by inks, colours, types, forms | The rule and tone vary by surface, ink and level | INK, STYLE | |
| E3 | shadows more defined borders, textures for lights | A drawn edge line, dry-brush border, printed tone inside light too | INK | |
| E4 | bug: sky divided in the middle when aiming at night | Star coordinates jump at −Z and rescale with the lens. See LANES, INK | INK | cause read in code, to be proven |
| E5 | sky and stars improved, variation, not always points | Constellations, milky band, brush, wash, engraving, dots: chosen by level | INK | |
| E6 | lamp at night: circle too basic; light can't go up | Pool shape from shade and mast: cut-off above, soft side, mast shadow, wall climb | INK | W6 cones |
| E7 | reflections | Drawn as cut-out shapes on wet, metal, glass | INK | |

## F. Oil, fire, air
| id | Spoken | Decoded | Lane | Notes |
|---|---|---|---|---|
| F1 | see the oil dropping | Drops and thread from the leak to the pool, rate from the height of oil left | FIRE | FLAG "flake" = leak; W6 drums |
| F2 | hidden circles mixed, fill the gaps between perimeters | Pool = one outline from hidden moving circles joined by a smooth union | FIRE | |
| F3 | ripple on the oil | Rings from each drop, damped, reflected at the outline | FIRE | |
| F4 | flames have a source, spread, curves, higher at the centre | Flame tongues rooted on burning oil; height from the depth inside the burning area; curved | FIRE | |
| F5 | dark smoke from the flame | Smoke leaves the flame tips, dark, thins | FIRE | |
| F6 | smoke and breath in winter go up faster, more; none in summer | One rise law from air temperature and wind; breath only when cold | FIRE | FLAG "wireless" = "whereas in summer" |

## G. Places
| id | Spoken | Decoded | Lane | Notes |
|---|---|---|---|---|
| G1 | textures for grounds with waves and better topology | Pattern + relief waves per ground (snow, sand, mud, stone, grass, planks, tarmac), non repeating | GROUND | W6 banks |
| G2 | put some flags | Flags in the global wind, right for place and year | GROUND, STYLE | |
| G3 | clear background without texture when there is a signpost | A quiet zone behind signs: no tone, no hatch there | GROUND, INK | |
| G4 | each level its own props, palettes, UI, weapons, enemies, sound codes | One identity table per level, 12 levels, every column filled and different | STYLE | |

## H. Mission and dangers
| id | Spoken | Decoded | Lane | Notes |
|---|---|---|---|---|
| H1 | objectives tied to time limits, succeed or fail | Clocks per objective, drawn; failing one changes the mission, it does not always end it | MISSION | W6 bomb |
| H2 | the hostage is executed | Hostage scene with its own rising danger, tied to scene alert and clock, with clear warnings | MISSION, ALERT | |
| H3 | hidden objectives, secret places | Secrets per level, hinted by the map, by talk, by marks | MISSION | |
| H4 | dog almost always tries to jump, tension in the leash, when you find the enemies | Leash as a rope with tension; the dog pulls, handler leans back; release at a threshold | HAZARD | W6 dogs |
| H5 | claymores, explosive mines in certain levels | Claymore (direction, wire) and buried mine, with drawn tells | HAZARD | new |
| H6 | disarm one by coming from behind and cutting it with a knife | From the rear 120° only, crouched, knife out, takes time; it can then be carried and placed | HAZARD | FLAG carry = my addition, off by default |

## I. Method
| id | Spoken | Decoded | Lane |
|---|---|---|---|
| I1 | more parameters and coefficients, 1 when unchanged | `tunable!`: every number has unit, bounds, note; every coefficient ships at 1.0 | all, VERIFY |
| I2 | all equations bounded | `sweep`: finite and in range at every bound | all, VERIFY |
| I3 | agents work together, review each other's code | Review ring, boards, votes | all |
| I4 | screenshots improved with Nano Banana, then rework | Paint-over → list of differences → code change → new screenshot | VERIFY | 
| I5 | update the md files, plan step by step | `PLAN.md` is changed at every step | PARENT, all |
