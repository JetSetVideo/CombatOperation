# Wave 8 DECODE: spoken -> decoded -> row, owner

`FLAG` = my reading. `W6`/`W7` = exists or is planned there: extend it, never build a second one.

| Row | Spoken | Decoded | Lane | Exists today |
|---|---|---|---|---|
| L1 | light meter for the character to be in the shades | Exposure of the agent + light moon | LIGHT, GAUGE | `light_level_at` at one chest point; no meter for the player |
| L2 | guards to detect distance with all the parameters | One table and one function: light x stance x speed x angle x weather x rank -> metres and seconds | LIGHT | `senses.rs`, `table.rs` |
| L3 | spotlight detectors | Searchlights that sweep, touch, hold, call; can be shot, unplugged, passed behind | LIGHT | decorative props only in M0 M1 M3 M5 M7 M8 |
| S1 | a switch to interact and deactivate the siren or lights in a building | Light switches, fuse box, siren cut-off, worked by hand (F) | SWITCH | `LightSwitch`, `Generator`, `Alarm` on a power graph; only bullets reach them; `Hand::Switch` has no user |
| S2 | add doors | Leaves that open, close, slam, lock; guards open them too | SWITCH | a fixed box; only a kick |
| F1 | frames for the windows and doors | Frame, jamb, head, sill, mullions, handles, by era | FRAME | `dress_window` in some levels |
| F2 | junctions between walls and ceilings and ground | Skirting, cornice, quoin, coping, contact shadow; no bare edge, no gap | FRAME | none |
| F3 | improve the 3D generators for variations | Seeded, bounded generators: same seed = same object, neighbours differ | FRAME, GUNS | `Kit`, `grown`, `gun_spec` |
| R1 | clearer distinctions of effects between inside and outside | `Enclosure` 0..1, read by rain, fog, tone, smoke, words, camera | RAIN | one up ray in `render.rs` |
| R2 | water dripping from the border of the roof under the rain | Beads at eaves, drops, rings at the same place, wet strip | RAIN | none |
| R3 | water physics | Runoff, puddles that fill, wakes and rings from feet and bullets | RAIN | `Water` volumes, splash crowns |
| N1 | last known position to go toward if tracking | LKP with certainty, ghost, suspicion map, sweep | MIND | `Mind.last_known`, random search ring of 3-7 m |
| N2 | more diverse and tuned behaviours, all parameters | Reactions to: dark room, open door, dead siren, missing friend, beam contact; roles lead/follow/anchor/flank; doubt | MIND | wave 6 ranks and HALT; W7 behaviour table (7.2) |
| G1 | improve the 3D models for the weapons | Real proportions, bevels, moving parts, wear, era | GUNS | `gun_spec`, boxes and cylinders |
| A1 | interact animation | Reach, contact, follow-through for switch, door, wheel, take | GAIT | `Reach` on pickup only |
| A2 | running animations depending on weapon, 2 arms or one | Long gun: two-handed port run. Handgun: one hand low, free arm pumps. Knife, empty: both pump | GAIT | `sprint_carry` for long guns |
| C1 | camera, its relation to the character, effects, objects | Swept arm, room-aware distance, ink cut-out of what hides him, fight framing | CAM | shoulder brain, framing solver |
| C2 | collision detection, line of sight | One sight answer for camera, guard and radar, tested against each other | CAM | `raycast`, `Occluder` |
| P1 | brushes and their parameters, inks, colour theory, layers, operators | Brush table, layer order, colour script calm -> alarm, checks by number | PAINT | `ink_post`, `cel`, `grade`; W7 `ink.rs`, `style.rs` |
| P2 | volumetric | Shafts and beams as drawn wedges with dust | PAINT | wave 6 lamp cones |
| P3 | Dragon Ball Z manga, 2D tag combat | Hit grammar: anticipation, contact, impact frame, focus lines, after-image | PAINT | impact frame, comic.rs |
| U1 | clearer UI elements, visually translating the stats | One instrument, table in PROMPT section 3 | GAUGE | bars; W7 radar law |
| U2 | radar integrates sound, light, alert | The light moon joins W7's ring; noise and alert stay W7's | GAUGE | |
| E1 | each level different biome and era | PROMPT section 6; levels stay as they are in place and year | second unit | W7 `style.rs` |
| E2 | elements for each level with secrets | W7 `STAKES` + one hidden place each | second unit | W7 law only |
| T1 | command line tool to debug, accelerate the test | Faster build and test run, one `co` command, one-second scenario checks | PARENT, VERIFY | 57 GB target, plain cargo test |
| D1 | the directors (set creator, painter, animator...) | FLAG: the ROLES that build and judge. Each lane signs as one; a jury of all of them judges at the end | all | role jury |
| D2 | physics, mathematics, normalisations, triangulations | Laws in PROMPT section 4, each swept over its bounds | all | |
