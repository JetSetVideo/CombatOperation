# Wave 7 WORDS: D1-D6, drawn sound

Law `lab/co_law/src/words.rs`, sheet `examples/words_sheet.rs`, picture `artifacts/wave7/words/words_sheet.svg`. The game has no audio: a sound is a word.
[READ] = read in the code on 28 Dec, 23:40 to 00:10 (wave 6 is still editing it). [RAN] = a command printed it. [GUESS] = neither.
Nothing here has run in the game. The sheet uses its own stroke letters, not the game's atlas.

## 1. What wave 6 already gives, and stays
[READ] `co_core::onoma`: size from loudness, distance and noise floor (`cap_px`), growing spelling `BL(A)M` (`Lettering`), three voices with 7 words and 96
letters (`admit`), repeats of a walk, brass words by floor (`casing_word`), steps by ground (`step_word`). `fx/letters.rs` `LetterMind::ask` judges each word,
`fx/page.rs` `page_words` lays it, `letter_pass.rs` draws it behind people and pillars. Wall and floor words already lie in their plane (`in_plane`).

What is missing against the request:
| Row | Gap [READ] |
|---|---|
| D1 | Words of the air (BLAM, WHAK, BOOM) face the camera flat: `Place::Air => (cr, cu, ..)`. Floor words are tilted up to 0.62 facing, so they hardly lie |
| D2 | The contact is real (`fx.rs`, particle update), but the word ignores the calibre: `casing_word(floor, contact)` |
| D3 | No pause per kind of sound, except brass (0.5 s). No rule keeps two words from covering each other |
| D4 | `canon(cue, era, seed)` can give the same spelling twice in a row. Letters differ only by a small random wobble |
| D5 | `ask_step` does not know the stance: crouched steps are written, only smaller |
| D6 | BOOM is a flat word 1.4 m above the blast; it does not know the fireball |

## 2. The laws
**D1 `lay(source, On(normal) or Air, cap, width, cam) -> 4 corners`**, same corner order as `Mark.at`.
- On a surface: the word is painted there. On the ground its line runs across the look and letters are written longer, as STOP on a road (at most x 2.4).
- In the air: an upright sheet turned toward the middle of the page like a corridor wall, up to 34 deg at the page side. The end at the side is the larger.
- Seen so steeply that a level line would run up the page: the word runs along the line of the surface that is level on the page.
- Always: reads left to right, never closer to edge-on than `least_facing`, never higher on the page than asked, near end at most 2.2 x nearer than the far end.
- Lay it with the camera of its birth and keep the corners. Then the word stands in the world while the reader moves.

**D2 `touches(height, speed up, ground)`** gives time, speed and size of up to 3 contacts. The first always speaks. Snow, sand, mud, grass, leaves, carpet and
water swallow the bounces. `Case::of(case length, plastic)` gives five voices; `follow` strings bounce words behind the first.
[RAN] 1.4 m, thrown up 1.4 m/s:
| Case, ground | Touches (s) | Words in the sheet | Size |
|---|---|---|---|
| 9 mm, stone | 0.70 1.12 1.28 | TINK TIN TK | 1 0.62 0.38 |
| .50, metal | 0.70 1.19 1.42 | DANG LING TIN | 1.7 x (1 0.67 0.45) |
| 9 mm, wood | 0.70 1.03 | TOK TUK | 1 0.55 |

**D3 `importance` and `Director`.** Importance = weight of the sound x loudness x nearness. In order: a bounce whose first touch was not written stays silent; the same kind
within 0.4 s and 2.5 m melts into the standing word, which grows (at most x 1.5); a kind pauses 0.6 s unless the new sound is 1.6 x graver; 7 seats, 2 of
them only for danger. A tell (`Click`, `Wire`) counts as danger and takes the seat of the least word that is no tell.
`places` slides crowded words up or down by at most 0.14 of the page height; one that finds no place is not drawn. Drawn boxes never overlap.
[RAN] 3000 random asks: 978 written, 88 melted, 477 paused, 1457 found the page full.

**D4 `spell`, `stand`, `letter`.** Each sound has 3 or 4 spellings that still differ when stretched (TIINK = TINK for the eye); the last one of the family is never taken
again. How letters stand follows the event: brass on metal rings on an arc, on stone it falls, small shots shake, big ones swell. The letters stay in reading order.

**D5 `step_drawn`, `step_noise`.** Crouched or lying: no word. A landing still speaks. Loudness x 0.70 when crouched; the circle on the radar stays true to it.

**D6 `boom(centre, radius, i, n, cam)`** gives four corners per letter. Feet stand inside the near face of the fire, heads lean out and back. The crown is the radius times one
shape, so it grows with the fire. FIRE owns the radius: `fireball_radius`, `fireball_heat`, `fireball_lift`, used as they are. `boom_red` colours from the foot up.
[RAN] blast radius 6 m: fire 1.00 m at 0.05 s, 2.20 at 0.15 s, 2.70 from 0.4 s.
| Distance | Crown, page heights | Letter boxes, share of the page | Foot : head width on the page |
|---|---|---|---|
| 5 m, 8 m | 0.70 x 0.31 (bound reached) | 4.2 % | 1.37 |
| 13 m | 0.55 x 0.25 | 2.6 % | 1.34 |
| 34 m | 0.21 x 0.09 | 0.4 % | 1.28 |

Closer than about 8 m the letters stop growing and stand inside the fire (sheet, panel 10). This is the only case where they do not follow its edge.

## 3. Parameters
Defaults and bounds are in `tunable!(WordsLaw)`, 20 numbers. The ones to try first: `turn_deg` 34 (how strongly air words turn), `least_facing` 0.22,
`cooldown_s` 0.6, `shift_page` 0.14, `boom_spread_deg` 74, `boom_tall` 0.70. Per level: `k_cooldown`, `k_bounce`.

## 4. What changes in the game
| File, function | Change |
|---|---|
| `fx.rs` `Word` | new: `laid: Option<[Vec3; 4]>` (corners at birth), `chain: u32`, `blast_m: f32`. Writer: FX |
| `fx/page.rs` `page_words` | `Place::Air`, `Floor`, `Wall`: right, up, base and cap from `lay`, once. `Bore`, `Path`, the shout balloon and edge words stay |
| `fx/page.rs` `write_line` | lift, turn, size from `letter`; the era's wobble stays on top, halved |
| `fx/page.rs`, new `boom_line` | one mark per letter from `boom`, every frame, radius = largest so far |
| `fx/letters.rs` `LetterMind::ask` | pause, melting, tells before `admit`; voices and the 96 letters stay with `admit` |
| `fx/letters.rs` `ask_step` | needs the stance: `Kinematics.stance` of the source, already read in `write_words`. Landings come as `NoiseKind::Landing`, another branch |
| `fx/ground.rs` `Contact`, `brass_words` | add the case (from `ShotFired.caliber`) and a chain number; remove the fixed 0.5 s |
| `fx.rs` casing particle | bounce from `Ground::bounce`. `life: 1.1` must grow to about 1.8 s, see below |
| `co_motion::step_loudness` and `co_ai::footstep_loudness` | crouch factor 0.8 becomes 0.70 in BOTH. Replace, do not multiply |
| `world5.rs` `era_say` for `Sfx::Explosion` | give `blast_m` and the centre |

**Brass dies too early [RAN on a copy of the particle's equations, 60 fps].** Its drag and bounce 0.35 give contacts at 0.72, 1.03 and 1.13 s, but it lives 1.1 s: the third is lost.
With metal's 0.45 the second comes at 1.13 s and is lost too.

**Three fireballs are shipped [READ]:** `destruction.rs` (0.4 x radius, 0.55 s), `props.rs` (0.45 x, 0.6 s, fallback), `world5.rs` `fireball` (particles). BOOM can only stand on one.
FIRE's radius must drive the drawn one, or letters and fire part.

**Red from the foot up:** `Mark.fill` is one colour per mark and the shader reads it flat. Three slices per letter (`uv` and `cell` cut in height) need no shader change.
BOOM then costs up to 3 x 8 marks of `MARKS_MAX` 1100.

Switch: `CO_W7_OFF=D1,D2,D3,D4,D5,D6`. Off = wave 6 exactly.

## 5. Proof in the game
| Row | Scenario | Pass |
|---|---|---|
| D1 | the same BLAM left, middle, right and from a roof (`CO_FX_CUE`), static cams, `--no-hud` | a stranger points at the source of each word; `CO_FX_LOG` corners agree with the law |
| D2 | 9 mm, 5.56, .50 over stone, metal, wood, snow | time of the word = first contact within one frame; words differ |
| D3 | 30 s firefight, log on | never over 7 words, no two boxes overlap, every tell written |
| D4 | 200 shots, log on | no spelling twice in a row per family |
| D5 | walk, crouch, jump into a crouch | step words: yes, 0, landing only; guard hears a crouched step at less distance |
| D6 | grenade at 5, 13, 34 m, shots every 0.05 s | feet inside the drawn fire in each frame |

## 6. Risks
- Free words of the air may be hard to read while the camera turns fast. The turn is bounded, but only play can tell.
- A tapered letter drawn as two triangles bends its texture along the diagonal. Three slices reduce it; look at a full-size crop.
- `places` cuts a word when two stand close (sheet, panel 3: KRAK is missing). A tell must be passed with the highest importance there, or it can be cut.
- Wave 6 moves words off the reticle after laying them. Order must be: lay, keep off the reticle, `places`.
- Ground words that lie flatter are thinner. Judge brass at full size on M0 and M1 before raising `least_facing`.
- New spellings use letters A-Z only. STYLE keeps local spellings per level; its list wins, mine fills what it leaves open.

## 7. What I would refuse or cut, and why
- Permuting the letters of a word (reading "letter order" literally): BMOO is not read as BOOM. Order varies by arc, fall, climb and shake instead. FLAG for the owner.
- A word for every bounce of automatic fire: the pause writes one case in several, the brass itself is still drawn.
- BOOM that keeps growing when the blast is on top of the player: it would hide the way out.
- Crouched steps drawn "very small": the request says none.

## Vote
| Row | Worth 1-5 | Risk 1-5 | Gate |
|---|---|---|---|
| D1 | 5 | 3 | 7.5 |
| D2 | 4 | 2 | 7.5 |
| D3 | 5 | 2 | 7.5; tells before H5 |
| D4 | 3 | 1 | 7.5 |
| D5 | 4 | 1 | 7.1, it is one condition |
| D6 | 5 | 3 | 7.5, after FIRE's fireball |
