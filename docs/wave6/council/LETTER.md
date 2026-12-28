# LETTER — Round 1 (comics letterer, historian of onomatopoeia: BD, US, manga)

Rows owned: G1 G2 E5 I4. OBSERVED = file:line or URL I opened. SNIPPET = URL seen only as a search extract. INFERRED = my judgement
(every tuning number is INFERRED until played). MODEL = I ran the formula in Python, not in the game. `P/` = `crates/co_game/src/plugins/`.
Cost S/M/L = small / medium / large share of a lane.

## 0. Facts in today's code
| # | Fact | Source |
|---|---|---|
| F1 | A word is a flat UI `Text` + 6 ink copies laid over the screen. It cannot lie on a wall, follow perspective or pass behind a guard. | OBSERVED P/fx.rs:715-787, 1387-1495 |
| F2 | Words are fixed `&'static str`. No vowel can grow; the whole word appears at once and fades at once. | OBSERVED P/fx.rs:487, comic.rs:158 |
| F3 | Font size is set once at birth. `word_size` is flat under 10 m and flat again past 25 m, so size says little about distance. | OBSERVED P/fx.rs:220, 1438-1442 |
| F4 | `Noise` of kind Voice, Glass and Impact letters nothing in `fx_events` (`_ => {}`). Glass and impacts get words by other routes, voices get none there. | OBSERVED P/fx.rs:1151-1200 |
| F5 | There is no snow material. M1's base ground is `Dirt` painted white, its drifts and roofs are `Ice` labelled "snow". Step puffs test the level WEATHER, not the floor, so M1 also puffs snow on stone indoors. | OBSERVED l01_castle.rs:33, 180, 427; fx/world5.rs:417 (first half corrected after reading ARCH) |
| F6 | The player's own sneaking never letters a step (`step_word`). The slow walk in silent snow the owner describes is blocked by this rule. | OBSERVED P/fx.rs:323 |
| F7 | M1 air is -9 C. | OBSERVED maps/mod.rs:49 |
| F8 | The ink pass draws lines from the depth prepass AFTER the main pass. Letters drawn in the main pass would get the outlines of what is behind them printed on top. | OBSERVED render.rs:244, ink_post.wgsl:1-3 |

## 1. What the ask misses
1. **The page already has a sound code; we use only one of its signs (size).** Pointed letters = high sound, round = dull; size =
   volume; a shaky line = vibration; an arc = crescendo then decrescendo; letters may run in the picture's perspective.
   OBSERVED https://citebd.org/neuvieme-art/onomatopee-et-son . That list is my specification.
2. **"Vowels" is half the rule.** Vowels and breathy consonants (S, H, F, R, L, M, N, Z) can be held; P, T, K, B, D, G cannot, they
   only repeat. The owner's own SHHH and TSSS stretch consonants. INFERRED (phonetics).
3. **"Letters during longer, fading faster"** reads as French *durer*: letters LAST longer, then leave FASTER. Today 35 % of a word's life
   is a slow ghost fade (F2; P/fx.rs:1445). FLAG for the owner, cheap to flip.
4. **A held vowel means bigger, stronger or longer** in manga too. OBSERVED
   https://nomansguy.wordpress.com/2023/02/04/translating-manga-sfx-guide-part-1
5. **Loud came late.** Early strip sounds were as small as the dialogue; big open coloured letters settled in by the 1930s. OBSERVED
   https://kleinletters.com/Blog/lettering-terms-and-pioneers-part-3 . Size must be earned: if steps shout, blasts cannot.
6. **Lettering is drawing, not type.** Franquin imitated the noise himself, then tried spellings; a letter can be dry with rough edges
   or soft and round. OBSERVED https://radiofrance.fr/franceinter/gaston-lagaffe-en-toutes-lettres-8983844
7. **A word can be an object in the room.** In a 1992 noir episode BLAM overlaps a shoulder while the ejected casing passes in front of the
   letters. OBSERVED http://lukearnott.weebly.com/uploads/7/2/7/6/7276461/arnott_blam_ijoca.pdf . Our 2001+ era prints SFX in
   SpecialElite, a typewriter face (comic.rs:65); noir bangs are heavy drawn blocks, so that is the wrong tool (INFERRED).
8. **Silence is a word, and also a blank.** Manga writes "shiin" for no sound; the usual credit is Tezuka, 1951-52, and it is disputed.
   OBSERVED https://zawatto.com/meme/shiin/ . In July 2014 (M11's year) a US issue with a deafened hero left its balloons blank.
   SNIPPET https://artsbeat.blogs.nytimes.com/2014/07/24/one-of-marvels-avengers-turns-to-sign-language
9. **We have no audio, so lettering is not decoration: it is the only sound channel.** A 2003 cel-shaded shooter already used "tap-tap-tap" to
   show guards behind walls. OBSERVED https://en.wikipedia.org/wiki/XIII_(2003_video_game) . In July 2024 a major shooter turned its sound
   visualiser on by default for everyone. OBSERVED https://caniplaythat.com/2024/08/09/icymi-fortnite-enables-visualize-sound-effects-xbox-shares-gamescom-accessibility/
10. **Cold decides the crunch.** Above about -10 C the boot partly melts the snow; colder, grains rub and squeak. OBSERVED
    https://cimss.ssec.wisc.edu/wxwise/squeak.html . M1 is at -9 C (F7): it crunches, it must not squeak.

## 2. The drawn sound engine (row G1)
**Definition.** Every audible event becomes a `SoundCue`; a pure function grows a word from it; the word lives on a surface, in the air
or along a path, and its size is what the ear would get.

```
SoundCue { cue: CueId, pos, normal: Option<Vec3>, vel: Vec3, loud: f32 /* gunshot = 1.0 */, dur_s: f32 /* 0 = impulse */,
           surface: Surface, source: EntityId, hold: Option<u32> /* sustained: same id each frame */ }
```
New pure module `co_core/src/onoma.rs`: `grow(cue, era, env, seed) -> Word { glyphs: [Glyph; 16] }`, `Glyph { ch, t_in, t_out, scale, dy, rot }`.
No strings on the heap. AI hearing and lettering read the SAME loudness. The adapter from today's `GameEvent` keeps other lanes working.

### LETTER-1 Phonetic grammar
`word = attack + nucleus x n + tail`, written `BL(A)M`: only the bracket grows. Plosives never stretch; they repeat as syllables.
- **Attack** = how it starts: K/T = hard and small, B/D/G = heavy, SH/F = air, CR/KR = break, PL/GL = liquid.
- **Nucleus** = pitch: I = high (glass, brass), A = middle (guns, wood breaking), O/OU = low and hollow (drums, blasts, water). INFERRED.
- **Tail** = how it stops: K/T/P = cut dead, M/N/NG = rings on, SH/SS = debris, nothing = swallowed.
- **Letter shape** follows the attack: `jag` 0..1 pulls corners into points (K, T, CR = 0.8; B, O, M = 0.1). The sharp/round link held across
  25 languages. OBSERVED https://royalsocietypublishing.org/rstb/article/377/1841/20200390/108730/The-bouba-kiki-effect-is-robust-across-cultures

### LETTER-2 Time: stretch, entrance, hold, exit
- **Stretch** `n = clamp(round(1 + S * log2(1 + d / 0.12 s)), 1, n_max)`, d = sound length in s.

| Family | S | n_max | n at d = 0.05 / 0.2 / 0.5 / 1.2 / 4 s (MODEL) |
|---|---|---|---|
| P percussion (steps, shots) | 0.6 | 3 | 1 / 2 / 2 / 3 / 3 |
| R ring, L roll | 1.0 | 6 | 2 / 2 / 3 / 4 / 6 |
| B blast, H hiss | 1.3 | 8 | 2 / 3 / 4 / 5 / 8 |
| W wind | 1.5 | 10 | 2 / 3 / 5 / 6 / 9 |

- **Room adds length**: `d = d_event + d_echo`, `d_echo = clamp(0.03 s/m * (m - 3 m), 0, 0.90)`, m = mean of 6 rays, a ray that hits nothing within
  30 m counts 0 (open field = no echo). One set of rays per source per 0.5 s. A pistol says BLAM in an office (m = 4) and BLAAM in the
  M9 atrium (m = 20). MODEL.
- **Held sounds** (`hold`): the word stays open and gains one letter when `n(d_so_far)` steps up. The tail is written only when the sound stops.
- **Entrance**: attack letters together at t = 0; each held letter `tau = clamp(d / n, 0.033, 0.12) s` later; then the tail. Each letter pops
  0.6 -> 1.15 -> 1.0 of its size in 0.11 s.
- **Profile along the word**: impulse 1.15 -> 0.75 (BOOOom), approaching source 0.75 -> 1.2, rumble `1 + 0.2 sin(pi u)` on an arc.
- **Hold** `max(0.50 s + 0.06 s * letters, d)`. **Exit** <= 0.25 s in total: letters leave in reading order, 0.09 s each, and are ERODED
  (threshold of the glyph field), never made transparent: same rule as LIGHT-C2 smoke.
- **Accept**: unit tests on the n table; fade share <= 25 % of life for every row of section 3; frames at +0.03, +0.2, +0.6 s of one blast show
  1-2, then 4+, then all letters.

### LETTER-3 Size = what you would hear
- **Drawn only if audible to the player**: `D_ear < co_ai::audible_radius(L)` (70 m * L^1.3, senses.rs:93) with the same wall transmission as `hear()`,
  and `L >= 2 N` (LETTER-4). Ear = the player's head. Eye = the camera. Today steps letter out to 40 m whatever their loudness.
- **World cap height** `H = 0.17 m * g * sqrt(L) * q * sqrt(max(D_cam, 4) / 4)`; g = gain of the row, q = quiet gain. The last factor is the cheat
  comics always make: half of the perspective shrink is given back, so far words stay legible but still smaller.
- **Screen limits** at 1080 rows (scale with rows): 14 px cap height minimum, 170 px maximum, 300 px for blasts.

| Case (MODEL, 52 deg vertical FOV, 1080 rows) | cap px |
|---|---|
| own sneak on snow, calm night, 3.5 m | 17 |
| own walk on snow, calm / own run on concrete, calm | 34 / 37 |
| guard walking at 5 m | 20 |
| own pistol / pistol at 20 m / rifle at 40 m | 68 / 26 / 21 |
| blast L 1.5 at 10 m / L 3 at 40 m | 101 / 71 |

- **Distance eats the attack**: high frequencies die first in air, as with far thunder (SNIPPET
  https://theguardian.com/news/2026/jul/03/weatherwatch-how-thunder-is-made). Under 60 m full word; 60-120 m the first consonant goes and `jag` = 0
  (BOOM -> OOOM); past 120 m vowels only, thin contour.
- **Behind a wall**: hollow letters (contour only) on the near face. At most 2.
- **Accept**: unit: px never rises with D and never falls with L; no footstep word when `hear()` = 0 for the player.

### LETTER-4 Quiet makes small sounds big
Noise floor `N = N_weather + 0.5 * sum(L_i * exp(-age_i / 2.5 s))`, `q = clamp((0.05 / N)^0.25, 0.6, 1.5)`.

| Page | snow night | clear night | day town | overcast | rain | storm |
|---|---|---|---|---|---|---|
| N_weather | 0.010 | 0.015 | 0.020 | 0.020 | 0.060 | 0.150 |

- Own sneak on snow (L 0.045) appears in calm (needs 0.020) and vanishes in rain (needs 0.120). A run (L 0.30) is not written for about 3 s after a
  gunshot. MODEL. F6's rule `!(own && sneaking)` is replaced by this one.
- **Accept**: replay "sneak 5 s, shoot, run 6 s" on M1: step words before the shot >= 3, in the 2 s after it 0, back within 8 s.

### LETTER-5 Repetition: one growing word, never a stamp
- **Automatic fire** = one word that gains a syllable per round: `TA` `KA` `TA`... up to 6, then the head is erased as the tail is added, so
  the word crawls backwards from the muzzle. Extends today's "one word per burst" (fx.rs:1078-1110).
- **Steps** alternate two spellings (left / right: KRUTCH, KRATCH). Same source, same word: size x `max(0.45, 0.85^(k-1))`, k = repeats with
  gaps under 1.2 s; from k = 6 only every second step is written. Reset after 4 s of rest, a new floor or a new gait.
- **Bounces** (casings, drums) shrink: each contact x 0.6 of the last, spacing from the real contacts.
- **No clones**: glyph variant + jitter come from `hash(source, k, letter)`. **Accept**: in OOOOO no two neighbours share the same outline; 30 rounds
  of SMG = 1 live word, <= 12 glyphs.

### LETTER-6 Wind (reads the one `Wind` resource of H2 / LIGHT-13)
- **A gust writes itself**: at gust onset with U > 6 m/s, one word `(W)(OU)H` in pencil contour, 0.6-1.2 m high, 8-20 m from the camera, letters
  strung on a streamline, drifting at 0.35 U. d = gust length, so vowels grow WHILE it blows. Wave of the baseline: `0.12 H * U / 10`.
- **Pitch from the obstacle**: a wire sings at `f = 0.2 U / d` (Strouhal; SNIPPET https://en.wikipedia.org/wiki/Aeolian_tones ). Above 400 Hz the vowel is
  I (3 mm wire at 8 m/s = 533 Hz: `W(I)`), 100-400 Hz OU, below 100 Hz O (20 mm cable at 8 m/s = 80 Hz: `W(O)`). MODEL.
- **Wind bends the others**: air words lean `atan(U / 25)` downwind and their eroding letters fly off at 0.5 U.
- **Wind covers**: adds `0.02 * (U / 5)^2` to N, so a gust hides footsteps for the player AND, through the same N, for guards (offer to STEALTH).
- Max 1 wind word, at least 6 s apart. **Accept**: U 3 -> 12 m/s for 2 s gives 1 word with n from 2 to 7; at U = 3 m/s none.

### LETTER-7 Silence and deafness
- **Silence**: N < 0.03 for 6 s, no living guard above Unaware, player still. 1986-2000: a thin vertical `SH(I)N` once per 60 s. Other eras draw nothing:
  empty air is their silence.
- **Deaf after a blast** (blast under 6 m from the head, L >= 1.4): for 2.5 s other words appear as empty hollow shapes and one flat `(I)` line crosses the
  top third. Danger words (LETTER-9) stay filled. **Accept**: test blast at 4 m: `words_blank` > 0 for 2.5 s +-0.1, tick still filled.

### LETTER-8 Placement and perspective
| Mode | Used by | Rule |
|---|---|---|
| WALL | impacts, lamps, doors, drums | in the plane of `normal`, 0.02 m off it; baseline = camera right projected on the plane (always reads left to right) |
| FLOOR | steps, casings, spills | on the ground, baseline turned at most 35 deg from camera right toward the walking direction |
| BORE | gunshots | plane holds the barrel axis, letters grow 0.7 -> 1.2 away from the muzzle, yaw to camera at most 50 deg |
| PATH | ricochet, dart, wind, rope | letters on the curve, spacing by speed, at least 0.8 of a letter width |
| AIR | voices, blasts | faces the camera, 0.35 m above the source |

- **Never edge-on**: if `|n . view| < 0.35` tilt the plane toward the camera until 0.35. If the free face is narrower than the word: wrap at a syllable,
  then shrink to 0.7, then fall back to AIR.
- **Letters are objects**: tested against scene depth, so guards, casings and pillars pass in front (section 1.7). If over 40 % of the word is hidden
  for 0.15 s it slides along its baseline, once.
- **Renderer**: one `LetterPass` node between `InkPostLabel` and `FlashLabel` (render.rs:244), because of F8. It reads the depth prepass and draws ONE
  dynamic mesh (<= 96 quads) from one distance-field atlas (era font + brush variants, R8 1024x1024, built at level load). Fill, contour, erosion,
  hollow, jag and plate shift are all thresholds of that field. It replaces 24 x 7 = 168 text nodes. Budget to MEASURE: GPU <= 0.25 ms at
  3200x1800, CPU <= 0.15 ms. Fallback if the node slips: today's UI words plus LETTER-1 to -5, no perspective.
- **Accept**: a word on a wall seen at 45 deg: left and right letter heights differ >= 12 % at 3 m; a guard walking through it covers letters; no ink line of
  the wall is printed over a letter.

### LETTER-9 Density
| Class | Content | Weight |
|---|---|---|
| 0 Danger | bomb tick, growl, challenge shout, alarm, near miss | 100, never evicted |
| 1 Self | own shot, own hit, blast, being hit | 60 |
| 2 Enemy | their shots, dog run, bark | 40 |
| 3 World | impacts, doors, glass, lamps, drums | 25 |
| 4 Small | steps, casings, magazines | 12 |
| 5 Air | wind, drip, hum, silence | 6 |

- Caps: 8 live words, 96 glyphs, 6 % of the frame (sum of word boxes), 14 % for 0.6 s at a blast; 10 births per s; class 4 max 2 words, class 5 max 1.
- Eviction: lowest `weight * remaining life`, never a word younger than 0.25 s; an evicted word erodes in 0.08 s, it does not pop out.
- Overlap over 25 % of the smaller box: try up, right, left by one cap height, else drop the lower class. The reticle keep-out stays (fx.rs:289).
- Off screen: class 0 always, classes 1-2 if there is room: hollow word at 0.7 size on the frame edge, on the side of the sound, with a short tail. Max 3.
- **Accept**: telemetry `words_live`, `glyphs_live`, `words_area_pct`, `words_evicted`; M8 firefight for 60 s never breaks a cap.

### LETTER-10 Era sheets
| | 1954-65 ligne claire | 1966-85 pulp | 1986-2000 manga | 2001-14 noir |
|---|---|---|---|---|
| Levels | M1 M2 M3 | M4 M5 M6 M7 | M8 M9 | M10 M11 |
| Face | ComicNeue-Bold | Bangers | PermanentMarker | ADD Anton (OFL, https://fonts.google.com/specimen/Anton ), not SpecialElite |
| Fill / contour | ink on light, paper on dark; red or yellow only for bangs; contour 0.03 H | open letters, yellow/orange/red, contour 0.10 H + drop block 0.08 H | black, paper contour 0.12 H | black or paper, one accent per level, no contour |
| Tilt / letter jitter | 4 deg / 1.5 deg | 12 / 3 | 18 / 6, stacked for falls | 0-3 / 1 |
| Held sound drawn as | repeated equal letters on an arc | repeated letters that grow | ONE long brush bar through the vowel | letters spaced wider and wider |
| Cut-dead tail | full stop of the line | "!" | last letter sliced by a white stroke | nothing |
| "!" | bangs only | yes | yes, double for blasts | never |
| Plate shift | 0.03 H | 0.07 H | 0 | 0 |
| Density | x 0.8 | x 1.0 | x 1.0 | x 0.6 |

- Sources: even line and flat colour define ligne claire (OBSERVED https://www.cnap.fr/la-ligne-claire ). Open outlined coloured letters: Klein, section 1.5.
  Thor 337 (1983) is the pulp peak, letterer and artist planning the sound together (OBSERVED https://kleinletters.com/Blog/john-workman-letterer-and-artist/ ).
  Punctuation on effects divides letterers (OBSERVED https://blambot.com/pages/comic-book-grammar-tradition ): hence an era rule. Colour plates
  slipped in 1960s letterpress (OBSERVED https://legionofandy.com/2016/06/20/the-history-of-ben-day-dots-part-6-2-fun-with-registration/ ).
- **Drift inside an era** (INFERRED): 1954 sober -> 1963 looser, size x 0.9 -> 1.1; 1968 -> 1985 contour 0.08 -> 0.12 H; 2010 -> 2014 density 0.6 -> 0.5.
- **The owner's 13 words are canon in every era**: only the letterforms change. The local spelling (BOUM, DOKAAN) appears as the second variant.
- **Accept**: one contact sheet, BOOM / TSSS / TINK x 4 eras; a blind reader pairs each era with its label for >= 10 of 12.

## 3. Word table (LETTER-11)
Skeleton = `attack(held)tail`. Fam from LETTER-2. L on the caliber scale. d in s, echo comes on top. Noir is DERIVED: canon word in lower case, unheld
vowels dropped, no "!" (KR(A)K -> krk). `~` = same as canon.

### 3a. The owner's list
| Word | Trigger | Canon | 54-65 variant | 86-00 variant | Fam | L | d | g | Mode |
|---|---|---|---|---|---|---|---|---|---|
| shhh | finger-to-lips on a grab or knife takedown; also sliding sand | `SH(H)` | `CH(U)T` | `SH(I)` | H | 0.08 | 0.6 | 0.9 | AIR |
| crash | vehicle, shelf, glass roof, falling drums | `CR(A)SH` | `CR(A)C`, PATATRAS | `GASH(A)N` | B | 1.2 | 0.8 | 1.4 | WALL |
| shrack | torn metal or wood: door breach, robot plate, tank skin | `SHR(A)CK` | `CR(A)AC` | `BARI(I)` | P | 0.9 | 0.3 | 1.3 | WALL |
| tsss | hot barrel in rain or snow, steam, fuse, cigarette put out | `TS(S)` | `PS(S)` | `J(U)` | H | 0.10 | real length | 0.9 | AIR, rising |
| tink | casing on hard floor, small glass | `T(I)NK` | `T(I)NC` | `CH(I)N` | P | 0.10 | 0.05 | 0.8 | FLOOR |
| ting | thin steel hit, last bounce, wire | `T(I)NG` | `D(I)NG` | `K(I)N` | R | 0.25 | 0.5 | 0.9 | WALL |
| bong | oil drum, bell, buoy, submarine hull | `B(O)NG` | `~`, DONG | `G(O)N` | R | 0.7 | 1.5 | 1.2 | WALL |
| blam | big handgun, shotgun, door slam | `BL(A)M` | `P(A)N` | `BAKY(U)N` | P | 1.0 | 0.05 | 1.0 | BORE |
| boom | blast, tank, distant gun | `B(O)M` (min 2 O) | `B(OU)M` | `DOK(A)N` | B | 1.5-3 | 0.5 + 0.12 r | 2.2 | AIR |
| gloo | liquid leaving a drum, swallowing, sinking | `GL(OO)` x k | `GL(OU)` x k | `GOB(O)` x k | L | 0.15 | per gulp 0.45 | 0.9 | FLOOR, off the hole |
| bloop | bubble bursts: oil pool, water, submarine vent | `BL(OO)P` | `BL(OU)P` | `POK(O)` | P | 0.10 | 0.2 | 0.9 | FLOOR, in a circle |
| wooo | gust, wind in cables | `W(OO)` | `(OU)H` | `HY(U)` | W | 0.12 | gust | 1.0 | PATH |
| tick | see LETTER-14 | TIC / TOC | TIC / TAC | KACHI / KOCHI | - | - | - | - | own law |

### 3b. Knife, darts, guns, lamps
| Event | Canon | 54-65 | 86-00 | Fam | L | d | g | Mode |
|---|---|---|---|---|---|---|---|---|
| knife drawn | `SH(I)NK` | `TCH(I)NG` | `SHAK(I)N` | R | 0.06 | 0.2 | 0.8 | PATH |
| knife swing, miss | `SW(I)SH` | `F(F)T` | `HY(U)` | H | 0.08 | 0.15 | 0.8 | PATH on the arc |
| takedown (no gore) | `THK`, then `SH(H)` | `TCHAK` | `DOS(U)` | P | 0.12 | 0.05 | 0.9 | AIR |
| rope sawn, per stroke | `KR(R)T` | `CR(R)IC` | `GIR(I)` | H | 0.08 | 0.25 | 0.8 | on the rope |
| rope snaps | `TW(A)NG` | `DZ(OI)NG` | `BACH(I)N` | R | 0.5 | 0.5 | 1.2 | PATH along the recoil |
| bomb wire cut | `SN(I)K` | `CL(I)C` | `PACH(I)N` | P | 0.05 | 0 | 0.8 | AIR |
| man held | `M(M)PH` | `~` | `MUG(U)` | H | 0.10 | 0.4 | 0.8 | AIR |
| dart shot (air) | `PF(U)T` | `~` | `PUSH(U)` | P | 0.12 | 0.1 | 0.9 | BORE |
| dart in flight | `FW(I)P` | `FS(I)T` | `HY(U)N` | H | 0.05 | flight | 0.7 | PATH |
| dart in flesh / wall | `TH(I)P` / `TOK` | `PIC` / `TOC` | `PUS(U)` | P | 0.05 / 0.15 | 0 | 0.8 | WALL |
| asleep | `Z(Z)`, sizes 0.6 / 0.8 / 1.0, rising | `R(O)N` | `GUU(U)` | H | 0.06 | 2.4 per breath | 0.8 | AIR |
| body slumps | `FL(U)MP` | `P(OU)F` | `DOS(A)` | P | 0.25 | 0.2 | 1.0 | FLOOR |
| gun knocked away | `KL(A)NG`, then bounces | `CL(A)NG` | `GAK(I)N` | R | 0.35 | 0.3 | 1.1 | PATH of the gun |
| lamp hum | `BZ(Z)` | `~` | `J(I)` | H | 0.03 | held | 0.7 | AIR, calm only |
| lamp hit | `P(O)K`, `KS(S)H`, 1 s later `tk` | `CL(I)NG` | `PAR(I)N` | P, H | 0.5 | 0.1, 0.4 | 1.1 | WALL |
| lighter, then drag | `TCH(I)K`, `F(F)` | `CR(I)C` | `SHUB(O)` | P, H | 0.05 | 0, 1.0 | 0.7 | AIR |
| hat taken by wind | `FL(A)P` x 3, shrinking | `FL(O)P` | `BAS(A)` | P | 0.08 | 0.1 | 0.8 | PATH |

Gunshots keep `era_shot_word` as attacks (PAN, BLAM, KRAK, BUDDA, DOKYUN) but take their vowels from LETTER-2 and their syllables from LETTER-5.
Suppressed: `PF(F)T`, contour only, no jag.

### 3c. Oil and water
| Event | Canon | 54-65 | 86-00 | Fam | L | d / rate | g | Mode |
|---|---|---|---|---|---|---|---|---|
| drum rolls | `GOL(O)NG` | `BOL(O)NG` | `GOR(O)` | L | 0.6 | one syllable per turn = 1.84 m (200 L drum, 0.585 m wide); 3 m/s = 1.6 per s | 1.1 | PATH on the ground |
| drum hits drum / wall | `B(O)NG`, second one higher `B(A)NG` | `~` | `G(O)N` | R | 0.8 | 1.0 | 1.2 | WALL |
| oil pours | `GL(OO)` x k, size falls with what is left | | | L | 0.15 | 1 gulp / 0.45 s, stretches to 0.9 s at the end | 0.9 | FLOOR |
| oil spreads | `bl(oo)p` every 1.5 s | | | P | 0.06 | 0.2 | 0.7 | FLOOR |
| oil catches | `FW(OO)SH`, runs along the flame front | `VL(OU)F` | `GO(O)` | B | 1.0 | front length / speed | 1.5 | PATH |
| dive, body falls in | `SPL(OO)SH` | `PL(OU)F` | `ZAB(U)N` | B | 0.6 | 0.4 | 1.2 | FLOOR on water |
| swim stroke | `SPL(I)SH` | `FL(O)C` | `CHAP(U)` | P | 0.15 | 0.2 | 0.8 | FLOOR |
| swell on a hull | `SL(O)SH`, period of the swell | `CL(A)P` | `CHAP(U)N` | L | 0.08 | 0.8 | 0.8 | WALL at the waterline |
| drip, gutter | `PL(I)P` / `PL(O)P` in turn | `PL(I)C` / `PL(O)C` | `POT(A)` | P | 0.04 | 0 | 0.7 | FLOOR, calm only |

### 3d. Dogs (E7)
| Event | Canon | 54-65 | 86-00 | Fam | L | d | g | Mode |
|---|---|---|---|---|---|---|---|---|
| pant at heel | `HAH` x k | `~` | `HA` x k | P | 0.05 | 3 per s | 0.7 | AIR |
| growl = the warning, class 0 | `GR(R)` held; letters shake 2 % H at 12 Hz | `~` | `GUR(U)` | H | 0.35 | held | 1.2 | AIR, low, teeth-high |
| bark | `W(OO)F` | `OU(A)F` | `W(A)N` | P | 0.8 | 0.15 | 1.1 | AIR |
| run, claws on hard floor | `TKTK TKTK` (4 beats) | | `DAD(A)` | P | 0.25 | stride | 0.8 | PATH |
| leap | `HR(R)` stretched along the jump | | | H | 0.4 | flight | 1.2 | PATH |
| bite / shake | `CH(O)MP` / `RR-RR` | `GN(A)C` | `GAB(U)` | P | 0.4 | 0.1 | 1.2 | AIR |
| hurt, runs off | `Y(I)P` | `K(AI)` | `KY(A)N` | P | 0.5 | 0.2 | 1.0 | AIR |
| leash chain / released | `tik tik` / `CL(I)K` | `~` | `CHAR(A)` | P | 0.05 / 0.15 | 0 | 0.7 | AIR |

## 4. Row G2: named cases

### LETTER-12 Steps per ground, and the print they leave
**New tag** `Surface` (footfall data, not a new `MaterialId`): derived once at load from material + solid label + a level ground tag
(M1's white `Dirt` = packed snow) + "under a roof" (F5). Contact
time d: sneak 0.45 s, walk 0.25, run 0.12, sprint 0.08. So a slow foot writes a small LONG word, a run a big short one. L = `step_loudness` x k.

| Ground | Canon (left / right foot) | 54-65 | 86-00 | Fam | k |
|---|---|---|---|---|---|
| packed snow | `K(R)UTCH` / `K(R)ATCH` | `SC(R)ONTCH` | `GY(U)` | H | 1.2 |
| fresh snow | `F(F)MP` | `P(OU)F` | `ZUB(O)` | H | 0.7 |
| ice | `SK(R)IK` | `CR(I)C` | `TSUR(U)` | H | 1.1 |
| stone, concrete | `TAP` / `TOP` | `TAP` / `TOP` | `KATSU` / `KOTSU` | P | 1.0 |
| wood | `TOK` / `TUK`, 1 step in 6 `KR(EE)K` when sneaking | `TOC` | `GISH(I)` | P (creak H) | 1.25 |
| metal grating | `T(A)NG` / `T(O)NG` | `T(I)NG` | `KAN` / `KON` | R | 1.6 |
| gravel, ballast (M5) | `K(R)SH` | `C(R)IS` | `JAR(I)` | H | 1.3 |
| sand | `F(S)H` | `F(S)` | `Z(A)` | H | 0.55 |
| mud (M7) | `SKW(E)LCH` | `FL(O)TCH` | `GUCH(A)` | P | 0.7 |
| grass / dead leaves | `SW(S)H` / `K(R)SH` | `F(R)T` | `KAS(A)` | H | 0.6 / 1.1 |
| carpet | none under a run, then `pf` | | | P | 0.5 |
| puddle / knee water | `SPL(A)T` / `SL(O)SH` | `FL(A)C` | `PASH(A)` | P / H | 1.8 |
| glass shards | `K(R)NCH` | `C(R)IC` | `JAR(I)` | H | 1.35 |

**Footprints** (packed and fresh snow; mud and wet sand if cheap). Per plant: 0.29 x 0.105 m, toe-out 7 deg, left/right from `Footfall.foot`, depth 12 mm
sneak to 35 mm landing. Drawn as an inker does: an ink crescent on the wall of the print away from the light, 3-5 hatch strokes inside, a pale rim on the
lit side. Dogs: 4 toes + pad, 0.075 m. Drag marks for a pulled body: two parallel strokes. Ring buffer 512 (player 160, others 288, dogs 64), one
instanced draw. They stay; falling snow fills them in 240 s in the open, never under a roof. The word is written beside the print and its letters
sink INTO it on exit. **Accept**: 20 m walk on M1 = 26-32 prints alternating L/R, all on snow, 0 on indoor stone; `Surface` is Snow for >= 95 % of
M1's outdoor walk grid; frames at sneak and run show different n.

### LETTER-13 Casings per floor
Real floor contacts of the casing particle (bounce 0.35, fx.rs:1056), max 3 words of a cluster, each x 0.6. L = 0.10 k, class 4, FLOOR mode.

| Floor | First, second, last contact | k |
|---|---|---|
| wood (owner's case) | `TOK`, `tok`, `tk`, then `(r)` if it rolls | 1.0 |
| concrete, stone | `T(I)NK`, `tink`, `tk` | 1.2 |
| tile, marble | `T(I)NG`, `ting`, `ti` | 1.4 |
| steel deck, grating | `TL(I)NG`, `tling`, `ling` | 1.6 |
| carpet, grass, sand | `pf` once | 0.4 |
| snow | `pf`, then `ts(s)`: hot brass melts in | 0.4 |
| water | `pl(i)p` once | 0.6 |

Burst: one ring of small words on the ejection side, at least 3 contacts per word, one ring per shooter per 0.5 s. A 12-gauge hull says `TOP` (plastic) and
is only a word after 1966 levels; before, paper hulls `pof` (INFERRED, MIL to check). **Accept**: 10 rounds on M1's wooden floor letter only O words, on M11 steel
only I words; size of contact k+1 < contact k.

### LETTER-14 The bomb tick
**Definition.** One word per tick on the bomb; its size answers "how near?" and "how long?" at once, its rhythm answers "how long?" alone.
- r = distance player-bomb in m, T = seconds left. `c = 1 - clamp((r - 1.5) / 23.5)`, `u = 1 - clamp(T / 60)`, `w = 0.65 c + 0.35 u`.
- **Size** (screen law, cap height at 1080 rows) `h = 18 px * (150 / 18)^w`: equal steps look like equal steps of loudness.
- **Period** `P = 0.34 + 0.66 * min(T / 30, 1)^0.8` s, never faster than 2.9 per s. Words alternate TIC / TOC, left and right of the bomb.
- **Weight and colour**: contour 0.06 -> 0.14 H with u; ink above 30 s, accent red under 30 s, each tick keeps an eroding ghost for 1 P under 10 s.

| h px / P s (MODEL) | T 60 | T 30 | T 10 | T 1 |
|---|---|---|---|---|
| r 25 m | 18 / 1.00 | 26 / 1.00 | 33 / 0.61 | 37 / 0.38 |
| r 8 m | 49 / 1.00 | 71 / 1.00 | 91 / 0.61 | 101 / 0.38 |
| r 1.5 m | 71 / 1.00 | 104 / 1.00 | 133 / 0.61 | 148 / 0.38 |

- Behind a wall hollow, off screen on the edge, never evicted. Defused: the next word breaks off, `TI-`, then 2 s with no lettering at all.
- Devices: clockwork TIC / TOC up to 1977 levels, electronic `B(I)P` from 1985 (INFERRED, MIL decides). Rising loudness is overrated by listeners as an
  approach warning (SNIPPET https://nature.com/articles/25862 ), which is why growth, not colour, carries the alarm.
- **Accept**: unit: h strictly falls with r on 1.5-25 m and strictly rises as T falls from 60 to 0; P never rises as T falls (checked in MODEL on a 1 m x 1 s
  grid); a blind reader orders 4 crops (far/near x early/late) correctly.

## 5. Row E5: stun stars (LETTER-15)
**Definition.** Three small stars run in a tilted ring round the head of a stunned man, each pulling an ink tail along the ring; the ring slows and the stars go
out one by one as he recovers.
- History: "seeing stars" was popularised by Rudolph Dirks's strips (SNIPPET https://en.wikipedia.org/wiki/Rudolph_Dirks ); a 1934 page uses six-pointed ones after a
  blow to the head (OBSERVED Klein, section 1.5); Mort Walker named the sign "squeans" in 1980 (OBSERVED https://en.wikipedia.org/wiki/The_Lexicon_of_Comicana ).
- **Ring**: centre 0.10 m above the skull top (follows the head bone, 0.08 s lag), radius `1.6 * head radius + 0.04 m` (about 0.24 m), tilted 18 deg toward the camera and
  precessing +-6 deg at 0.5 Hz. Stars at 0, 120, 240 deg +-8 deg: hand-spaced, not machined.
- **Speed** 1.3 -> 0.5 turns/s as stun left goes 1 -> 0. **Star** 0.11 m, 5 points (6 in 1954-65), inner/outer 0.42, own spin 0.6 turn/s, bob 0.02 m, never under 12 px.
- **Tail**: one tapered ribbon 75 deg long, 0.7 star width to 0, plus one thin speed stroke outside it.
- **Countdown**: last 25 % of the stun: one star shrinks out per third, with a dot of ink left for 0.1 s. The ring is therefore a clock.
- Far side of the ring passes BEHIND the head (depth-tested). Shown if stun >= 0.8 s and under 40 m; max 6 rings. Knockdown: ring centred on the head on the ground.
- Player stunned: same ring over his head, plus the ring drawn large (radius 0.35 of the height) and thin at the frame's edge for 0.4 s. No blur, no flash.
- Era: 54-65 yellow with ink line; 66-85 yellow/red alternate; 86-00 ink with paper contour; 01-14 paper only, tail as one line.
- **Sleep never uses stars**: it uses `Z(Z)` (3b). Stars = he wakes in seconds, Z = he stays down. One sign, one meaning.
- **Accept**: telemetry `stun_rings`, `stun_stars` = 3 then 2, 1, 0; unit: angular gap 104-136 deg at any time; 8 frames of one turn: at least 2 stars visible in every
  frame and 1 hidden by the head in some; a blind reader says "stunned" on 4 of 5 crops at 10 m.

## 6. Row I4: hand-made ink (LETTER-16)
**Definition.** The drawing shows the hand that made it: lines waver, overrun and miss; hatching is uneven; the colour plate sits a hair off. Never random noise:
every accident is fixed to the world and repeats on the same corner tomorrow.
The pass already has boil, swell and broken tapered hatch (ink_post.wgsl:13-14, 165-181, 258). It is still regular because every line is perfectly closed and
every hatch patch has the same angle and spacing. J26 asked for "brush taper" (docs/jury/V3/scores-J26.md:52).

| Accident | Parameters (px at 1800 rows) | Where |
|---|---|---|
| wander | line offset 1.6 px rms, wavelength 110-160 px, world-anchored | all but actors |
| gap | 6 % of the length of INTERIOR lines, gaps 5-16 px | never on a silhouette |
| second pass | thin parallel line 3 px away on 12 % of length | vehicles, buildings |
| overshoot | lines cross at 35 % of box corners, 0.04-0.14 m past, tapering to 0 | baked quads per level, <= 1500, seen under 30 m |
| uneven hatch | per 2.5 m patch: angle +-5 deg, spacing +-18 %; 7 % of strokes missing, 1 in 40 twice as long | shadow bands |
| lift-off | last 15 % of a stroke breaks into dry-brush bristles | strokes over 60 px |
| plate shift | colour sampled 0.4 px off (54-65), 2.2 px (66-85), 0 (86-14), one direction per level | background; actors x 0.5 |
| missed corner | flat colour stops 2 px short of the line on the lit side, 1 object in 5 | props over 0.5 m |
| pencil left in | pale blue construction lines on far buildings, 7 % strength | over 40 m, first 6 s of a level and lavish pages |

- **Reading first**: every amplitude x 0.3 on actors and within 5 deg of the reticle. No accident ever touches a guard's silhouette, a dart, a tripwire or a tick.
- **Stable**: hashes take world cell and object id, never time. Boil stays as it is. A still camera must not shimmer.
- Setting `INK: CLEAN / HAND / LAVISH` = x 0 / 1 / 1.4. One new `vec4` appended at the END of `InkSettings`, Rust first.
- **Accept**: (a) one straight 6 m wall edge: deviation from its fitted line 1.0-2.5 px rms, today's value recorded first; (b) hatch angles over 20 patches: standard deviation
  3-6 deg; (c) two frames of a still camera 1 s apart: changed pixels <= today + 0.2 %; (d) guard crops scored equal or better with it on; (e) pass cost <= +0.4 ms at 3200x1800, to MEASURE.

### LETTER-17 Lavish pages
Six moments earn a richer page for 2.0 s (0.3 s in, 0.7 s out): first view of a level, boss entrance, drums let go, bomb defused, dog leap, last objective. Line weight x 1.25, one
extra hatch direction, pencil lines on, word gain x 1.2, class 4 and 5 words silent. At most once per 45 s. No page flash. **Accept**: `lavish_count` <= 1 per 45 s; a side-by-side pair
is told apart by a blind reader 5 of 5.

## 7. New ideas
- **LETTER-18 The O of TOC is the clock** (S, G2): inside 6 m the O becomes a dial, its white wedge = T / T0. No HUD timer needed.
- **LETTER-19 Heard mark** (S, G1 D1): when a guard's `hear()` of YOUR sound passes his notice level, that word gets one quick ink underline pointing at him. The player learns
  what noise costs, on the spot. Off for veterans (rank 3).
- **LETTER-20 Night words catch the flash** (S, G1 C3): at night a word is dim (60 % of paper) unless a flash or a lamp lights its spot; then it prints at full strength for as long
  as the light. Section 1.7 shows the precedent. Danger words are always full.
- **LETTER-21 Echo word** (S, G1): where `d_echo` > 0.5 s, a gunshot leaves one hollow copy at 0.5 size on the wall that returned it, after `2 D / 343` s.
- **LETTER-22 Drawn kana for five big sounds** (M, G1): M8 and M9 blasts, glass, drum, dog and silence use real katakana shapes with a small Latin gloss at 0.25 size. Needs an OFL kana
  face (Dela Gothic One, SNIPPET https://raw.githubusercontent.com/google/fonts/main/ofl/delagothicone/METADATA.pb ), about 25 glyphs. US editions of that era re-lettered the effects in English
  (OBSERVED http://chronotomo.aaandnn.com/1990/01/article-making-of-akira-epic-comic-part.html ), so romaji stays the default.

## 8. Cut or simplify
- Cut a second word list for noir: derive it (section 3). Cut hand-written variants beyond two per cell: jitter and `n` give the variety.
- Cut SpecialElite for effects; keep it for the dossier. Cut alpha fades on all lettering.
- Cut per-letter physics (letters that fall, bounce, collide). Erosion and wind drift are enough.
- Simplify perspective: planes only, no letters wrapped on cylinders or bent round corners.
- Simplify footprints to snow first; mud and wet sand only if the lane has room.
- Keep out: any audio. Read G1 as lettering only, as DECODE does.
- **If only three things ship**: LETTER-2 (growth and exit), LETTER-3 + 4 (size = hearing), LETTER-14 (tick). They work even on today's UI words.

## 9. Needs from others
ARCH: `SoundCue` and `LetterPass` ownership. WORLD: snow labels kept on every snow solid, one `Wind`. LIGHT: slot between ink and flash passes. MIL: hull and timer dates.
STEALTH: one noise floor N for guards and player. ANIM: contact time per plant, dog stride phase.

ROUND1 DONE
