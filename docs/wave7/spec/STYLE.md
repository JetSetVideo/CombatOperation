# Wave 7 STYLE: G4, and the STYLE side of E2 B8 A8 G2

Law `lab/co_law/src/style.rs` (448 lines, 7 tests), sheet `examples/style_sheet.rs`, pictures `artifacts/wave7/style/L00..L12.svg`, `radars.svg` (4.0 MB).
[READ] = read in code on 28 Dec about 23:45. [RAN] = a command printed it. [GUESS] = neither. Nothing here has run in the game.

## 1. What the player sees
Every level is another book: its own paper, inks, printed tone, page border, letters, sound spellings, radar print, health segments, guards and flags.
One look at the radar, the health segments or the border tells which level it is (each of the three is unique across the table, tested).

## 2. What is there today
- [READ] The code has **13** levels (0..=12), not 12. Level 0 is the Proving Ground, 12 the Shooting Range. The table has 13 rows.
- [READ] `co_world/maps/palette.rs era_palette(year)` works per DECADE. So 1 = 2, 0 = 3 = 4, 5 = 6, 7 = 8 and 10 = 11 have exactly the same paper, ink and accents.
- [READ] `fx/comic.rs era_for_year` gives four letterings for all levels: 1-3, 4-7, 8-9, 10-11. Tone, border and radar print are one for the whole game.
- [READ] Already different per level and KEPT: `NightScript`, maps, props, wardrobe, idle scenes, challenge call, climate. My guard outlines and habits are the shipped ones, named.
- Palette kept as shipped on 1, 3, 6, 8, 9, 11. New on 0, 2, 4, 5, 7, 10, because another level already used theirs. Level 12
  shipped the kit's default cream, shared by no level; I made it yellow by choice, so that the range looks like none of the missions. Easy to undo.

## 3. The table (the data itself is `style::ALL`; this is a reading copy)
| Level | Tone | Border | Letters | Radar print | Health segment | Guard: outline / habit / mark | Flags |
|---|---|---|---|---|---|---|---|
| 0 1965 Proving Ground | Dots 7.0 px 45.0° | Holes | ComicNeueBold Stencil | rings of a pasteboard target | Dash | round green helmet, sleeves rolled / drops the magazine and stretches / chalk tick | red range flag; orange and white windsock |
| 1 1954 Werfen | Engraving 5.0 px 15.0° | Scallop | ComicNeueBold SnowCap | brass field compass, frost at the rim | Icicle | ski cap and long greatcoat / warms his hands at the brazier / ringing bell | grey raven pennant; Austria, red white red |
| 2 1959 Cap Ferrat | Wash 14.0 px 30.0° | Brush | ShantellBold DryBrush | garden sundial | Pearl | white dinner jacket, bow tie / leans on the wall and smokes / raised eyebrow | France, tricolour; party pennants on a string |
| 3 1963 Kingfisher Cay | Dots 9.0 px 75.0° | Plain | ComicNeueBold Shadow | radar scope with its beam | Lamp | white overall and hard hat / sits with one boot off / flashing hat lamp | Jamaica, gold saltire on green and black; Obsidian black lozenge |
| 4 1968 Port Hercule | Engraving 7.0 px 90.0° | Rope | Bangers Hollow | sea chart with rhumb lines | Float | sailor collar, or slim dark suit / cigar and toast at the rail / shark fin | Monaco ensign; string of signal flags |
| 5 1972 East Berlin | Dots 6.0 px 0.0° | Rail | Anton Stencil | track diagram of the signal box | Sleeper | peaked cap, belted greatcoat / one match, two cigarettes / red signal lamp | GDR, hammer and compass; shunter's yellow signal flag |
| 6 1977 La Joliette | Brush 10.0 px 20.0° | Torn | Bangers Shadow | harbour plan with a coffee ring | Rivet | leather jacket and flares / counts banknotes, holds his hat / cigarette glow | City of Marseille, blue cross; Panama ensign, four quarters |
| 7 1985 Costa Sombra | Brush 13.0 px 70.0° | Teeth | ShantellExtraBold Drip | wet field map with contours | Leaf | floppy hat, tiger stripes, rain cape / empties the rain out of his cap / startled birds | Costa Sombra, white sun; Frente Sombra banner |
| 8 1988 Halcyon Tower | Dots 4.0 px 45.0° | Slash | Bangers Speed | pixel grid of a pager | Pixel | shoulder harness, long hair, no hat / looks at his watch, warms at the vent / radio burst | USA, stars and stripes; California bear flag |
| 9 1997 Golden Harbour | Dots 11.0 px 60.0° | Dash | PermanentMarker Halo | round window lattice | Lantern | black suit, sunglasses at dusk / wipes the rain out of his eyes / mirror flash | Union flag; Hong Kong, colonial blue ensign |
| 10 2010 Tangier | Engraving 9.0 px 45.0° | Tiles | SpecialElite Worn | eight-pointed star of a tiled floor | Tile | plate carrier and cap, or djellaba / pours mint tea from high / phone screen | Morocco, green star; port pilot flag, white and red |
| 11 2014 Terminus | Wash 18.0 px 80.0° | Rivets | Anton Frost | satellite orbits | Gauge | hooded storm shell, orange collar / lights up under NO SMOKING / orange strobe | Voss banner; TAAF, torn, tricolour in the corner |
| 12 1965 Shooting Range | Engraving 12.0 px 0.0° | Ticks | SpecialElite Solid | stopwatch face | Cartridge | paper man with scoring rings / tips over when hit / hole | red range flag; wind ribbon at each lane |

Ground is GROUND's `place_of(id).kind`. Which national flag flies is GROUND's decision (`flag_of(id)`); a test fails if my row does not show the same land.
Sky over night levels: `stars`, one of INK's `SkyStyle`; None by day and dusk.
Voice: 8 local spellings per level (`CUES`: Shot, Burst, SoftShot, Blast, Crash, Metal, Step, Hurt) in wave 6 bracket form. The owner's own words keep every second
turn, as `co_core/onoma/table.rs` does today. Languages: English 0 3 8 12, German 1 5, French 2 6, Italian 4, Spanish 7, romanised Japanese 9 (shipped manga era), noir lower case 10 11.
Props: two shipped ones and one new per level, each with 3 variations. All 26 shipped tags were found in the map source [RAN]. Whether each variation exists today was not checked.

## 4. Laws
| Function | Range | Meaning |
|---|---|---|
| `distance(a, b, eye, law)` | 0..1 each | colour, form, voice, world and their weighted mean; symmetric; 0 only for equal rows |
| `seen(c, eye)` | 0..1 | the colour for normal, red-blind, green-blind, blue-blind eyes (Machado 2009, full strength) |
| `contrast`, `delta_e` | 1..21, 0..~1 | WCAG ratio; OKLab distance |
| `legible(accent, paper, law)` | 0..1 | the accent darkened just until it reads as text. Light or dark paper only |
| `word_fill`, `cut_at` | | words without an ink contour take the legible colour; words under 44 px wear no snow, drips or stencil bridges |
| `grid_colour(d, law)` | 0..1 | the radar print, 22 % of the way from paper to ink |

| Parameter `style.*` | Default | Bounds | Going up |
|---|---|---|---|
| colour_full | 0.16 OKLab | 0.05..0.60 | palettes must lie further apart |
| k_colour, k_form, k_voice, k_world | 1.0 | 0.25..4 | that group weighs more |
| text_contrast | 3.0 | 1.5..7 | darker accent text |
| grid_ink | 0.22 | 0.08..0.40 | the print shows more, men less |
| cut_min_px | 44 | 24..120 | fewer decorated words |

## 5. Numbers [RAN]
- 78 pairs, 4 kinds of eye. Nearest in total: 0 and 5 at **0.76** (green-blind). Nearest by colour alone: 1 and 2 at 0.26 (blue-blind). Form never under 0.83, voice 1.0, world 0.75.
  The number 0.65 I demand is a choice. That a PLAYER tells them apart is not proven by it.
- Alert: grey, yellow, orange, red on an INK track, at least 3.02:1 for every eye on every level. Closest two colours 0.139.
- Health crimson on PAPER at least 4.28:1. **On an ink track a red-blind player had 1.5:1: full and lost segments looked the same.** So lost segments must show paper.
- Alert orange and red were changed for this: `[1.0, 0.58, 0.04]` and `[0.90, 0.28, 0.18]`. RADAR's `teeth` double the colour with a shape.
- Shipped accents of 3, 5, 6, 9 come within 0.05 of an alert colour. Rule: no accent is ever used on the rings. No test can guard this until RADAR draws in the game.
- Hot accents of 6, 7, 8, 9 are under 3:1 as raw text on their paper; today's HUD prints ammunition and health in that colour. `legible` repairs it.
- 10 deliberate breaks, each caught: old orange, old red, SAR flag, raw accent as small word, doubled radar print, empty-list distance, strong radar print, a 1955 rifle in 1954, reversed search in `legible`, dark paper.

## 6. What I saw, and changed because of it
- First sheet: at full ink the radar print lied. Dots looked like men, harbour outlines like rooms, a clock hand like a cone. Now those shapes are gone and `grid_colour` is faint;
  the sample walls and man on `radars.svg` stand out on all 13.
- Stencil, frost, drips and speed lines ate small words: `cut_at`. Cream BLAAST on yellow paper was nearly invisible: `word_fill`.
- Still imperfect in the sheet: flags show bands only, no emblems; drips sit at even steps instead of under the letters' lowest points; level 11 is grey by intent, its small words are the dullest.

## 7. Where it goes in the game
| File, function | Change | Writer | Reader |
|---|---|---|---|
| `co_world/maps/palette.rs apply_canon`, `l00_proving.rs`, `l12_range.rs` | paper, ink, accents from the row (convert to LINEAR) | WORLD | `Palette` → HUD, RENDER |
| `plugins/hud.rs radar_rgba` | takes `RadarSkin` and `grid_colour` | HUD | radar image |
| `plugins/hud.rs` texts in `palette.accents` | `legible(..)` | HUD | |
| `fx/comic.rs` panel border | `Border` instead of the plain rule | FX | |
| `fx/comic.rs era_font`, `letter_pass.rs`, `fonts/letters/make.py` | face and cut per level | FX | `letters.wgsl` |
| `co_core/onoma/table.rs canon` | local word by level, not by era | FX | WORDS' director |
| ink pass tone | `Tone`; my px are at 1080 rows, INK's at 1800 (x 1.67) | RENDER | |
| `co_ai/skill.rs bot_weapon_id` | `arms` | AI | gear |

Letters: today 4 atlases of about 1 MB (json + png). Seven faces need 3 more (Shantell Bold, Shantell ExtraBold, Special Elite). Only one is loaded per level, so
video memory should not grow [GUESS]. Every cut is arithmetic on the distance field, no extra texture [GUESS until written in WGSL].
Switches: `CO_W7_OFF=G4` (everything), `G4C` colours, `G4L` letters, `G4B` borders, `G4R` radar print.

## 8. How it will be proven in the game
1. `jury_reel` on all levels, HUD on, no level names. A person who has not seen the table sorts 26 shots into 13 heaps: at least 24 right. Then the same with only the radar cut out.
2. The same shots through `seen` for the three colour-blind eyes: men and rings still found.
3. HUD text contrast measured on the PNG: at least 3:1.
4. Frame cost with the switch on and off, A/B/A, alone on the GPU.

## 9. Found for others (wave 6 owns the files)
- [READ] `co_ai/skill.rs role_weapon_id` gives snipers and slots 3-4 `sn762` in every year before 1990; `co_combat/weapons.rs` dates it 1955. Level 1 is January 1954. My row uses `br762`.
- [READ] `l09_mall.rs sar_flag` flies the Hong Kong SAR flag at dusk on 30 June 1997. It became official at midnight. GROUND and HAZARD say the same. Hang the colonial ensign,
  keep the SAR flag folded in a box as a prop.
- `l01_castle.rs` flies a plain red flag on the Bergfried; in 1954 Austria that reads as Soviet. My row: raven pennant of the Grey Hand, Austrian flag in the village.

## 10. Risks
- Spellings in German, French, Italian and Spanish are mine. No native speaker has read them [GUESS].
- Flags: GDR 1959, Jamaica 1962, TAAF 2007 agree with GROUND's list; I opened no source this session [GUESS]. The yellow shunter's flag and the signal string are invented.
- Changed papers alter every HUD card: check the settings and briefing pages too.
- Traps on 1, 7, 11 (HAZARD): no decoration of these levels may use a snow ring, cross-hatched mud or a thin bright line at shin height. None in my rows does. Nothing tests it.

## 11. What I would refuse or cut, and why
- **Refuse** alert and health colours per level. A meaning that changes colour must be learnt 13 times.
- **Refuse** radar print at full ink, and any print with dots, boxes or wedges.
- **Cut first** if time is short: the 13 new props and their variations (most work, least identity). **Keep first**: palettes and radar print, a few lines each.
- **Cut** the hollow and speed cuts if `letters.wgsl` gets slower. Face and colour already separate the levels.

## 12. Vote
| Row | Worth to the player | Risk | Gate |
|---|---|---|---|
| G4 colours, radar print, health segments | 5 | 2 | 7.1, together with RADAR (not 7.6) |
| G4 letters and spellings | 4 | 3 | 7.5 |
| G4 props and weapons | 3 | 3 | 7.6 |
| E2 tone per level | 4 | 3 | 7.4 |
| B8 borders | 3 | 1 | 7.1 |
| A8 guard mark and habit | 4 | 2 | 7.2 |
| G2 flags | 3 | 1 | 7.4 |
