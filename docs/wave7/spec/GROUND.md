# W7 GROUND: land with waves, printed grounds, flags, quiet signs (G1 G2 G3)

Law `lab/co_law/src/ground.rs` (450 lines with tests). Pictures `artifacts/wave7/ground/{patterns,flags_signs}.svg`.
Marks: **[read]** in the code on 28-29 Dec, **[ran]** a command gave it, **[guess]** neither.

## 1. What the player sees
- Snow lies in long drifts, sand in low dunes, the jungle floor heaves. Beside the path, never under it.
- Each ground is drawn with its own pen: ripples, cracks, planks, setts, tufts. The artist leaves empty paper between the patches.
- A flag shows where the wind goes: it hangs in a lull, lifts as the gust front arrives, sinks in rain.
- Behind a sign the page is clean, so the word is read first.

## 2. Real or drawn: the decision
| Rule | Why |
|---|---|
| Real = baked once into a wave-6 `HeightPatch`. Nobody calls `relief` after that | feet, bullets, bots and sight already read the patch [read], so there is still one height |
| Drawn = ink from `drawn`, never a height | joints, ripples and cracks are under 2 cm (`DRAWN_MAX_M`); feet would only stumble |
| Anything between 2 cm and a real swell is a solid (kerb, step) | a drawn step the foot ignores is a lie |
| Real swell is at most 30 cm | under the eye of a prone man, 0.35 m in `co_ai::senses` [read]; banks of wave 6 stay the only ground cover |
| Laid ground (planks, setts, pavers, tarmac, flagstone, gravel) is flat | people levelled it |
| 0 height within 1.5 m of paths, patrols, posts, goals, solids | the scripted runs and wave 6's proofs stay valid |

| Level | Ground | Real swell at defaults [ran] | Ink near [ran] | Best match within 40 m [ran] |
|---|---|---|---|---|
| 0 Proving | cracked hardpan | 11 cm, 3.7° | 2.1 % | 0.19 |
| 1 Werfen | snow | 26 cm, 8.7° | 1.5 % | 0.41 |
| 2 Cap Ferrat | gravel | flat | 1.2 % | 0.11 |
| 3 Kingfisher Cay | sand | 24 cm, 8.2° | 1.8 % | 0.22 |
| 4 Monaco | planks (deck) | flat | 4.6 % | 0.55 |
| 5 Berlin | ballast | 10 cm, 3.2° | 8.8 % | 0.37 |
| 6 Marseille | setts | flat | 9.4 % | 0.49 |
| 7 Costa Sombra | mud | 17 cm, 5.8° | 3.1 % | 0.27 |
| 8 Los Angeles | tarmac | flat | 1.1 % | 0.28 |
| 9 Hong Kong | pavers | flat | 2.6 % | 0.55 |
| 10 Tangier | flagstone | flat | 4.1 % | 0.37 |
| 11 Kerguelen | tussock | 22 cm, 8.0° | 2.2 % | 0.17 |
| 12 Range | grass | 14 cm, 6.3° | 1.5 % | 0.29 |

Best match = highest correlation of a 4 x 4 m square with any other place of a 44 x 44 m field, every 5 cm, four squares per ground (the worse of
this search and the unit test is shown). 1 = the same picture; an 8 m tile scores 1.00. Planks and pavers score highest because rows are
parallel by nature. My limit of 0.6 is a choice, not a measured threshold of the eye.

## 3. Definitions
- `place_of(level) -> Place {kind, wind_yaw, seed}`: main ground of level 0..=12. `wind_yaw` is the same angle as `Environment::of_level` [read].
- `relief(place, x, z, free_m, law)`: 0..0.30 m, three sines bent by a noise. `free_m` = metres to what must keep its ground.
- `amplitude`: lowers the height until the slope limit holds, for waves AND edge ramp, after the cut into triangles.
- `relief_grid(place, min, cell, n, free, law)`: heights for `HeightPatch.h`; the rim is 0.
- `drawn(place, x, z, px, law)`: ink 0..1; `px` = metres per pixel. It fades to paper before lines get thinner than a pixel, so no shimmer.
- `flag_of(level)`, `lift(wind, wet, law)` 0..1, `flag_phase(..)`, `cloth(size, u, v, phase, lift, law)`: metres, x downwind.
- `board_dist(p, corners)` px, negative inside; `quiet(d_px, letter_px, nearer, law)`: 0 = no tone, 1 = as always.

## 4. Parameters
| Id | Default | Bounds | Going up |
|---|---|---|---|
| ground.height_m | 0.28 m | 0..0.30 | higher drifts |
| ground.k_relief | 1 | 0..2 | rougher level (still ≤ 0.30 m) |
| ground.slope_deg | 20 | 3..28 | swells keep more of their height. A cap from added worst cases: real slopes reach about half of it |
| ground.ease_m | 2.5 m | 1..6 | land rises further from the path |
| ground.blank | 0.45 | 0.10..0.90 | more empty paper |
| ground.k_line, k_ink | 1 | 0.5..2, 0..1.5 | thicker, darker |
| flag.half_wind | 3 m/s | 1..10 | needs more wind to fly |
| flag.wave_speed | 0.6 | 0.2..1 | faster folds |
| flag.fold_rad | 0.65 | 0..0.9 | deeper folds |
| flag.k_wet, flag.rate_max | 1, 4 Hz | 0..2, 1..6 | heavier when wet, quicker flutter |
| sign.margin, sign.fade | 0.7, 0.8 letters | 0.2..2 | wider, softer clean border |
| sign.small_px, sign.wide_px | 7, 48 px | 4..16, 8..120 | only larger words, larger zone (1080 rows) |
| sign.k_quiet | 1 | 0..1 | 0 = off |

## 5. Flags
| Level | Flag | Fact |
|---|---|---|
| 0, 12 | red range flag | shipped already [read] |
| 1, 1954 | Austria | today a plain red cloth flies on the bergfried (`l01_castle.rs`) [read]: replace |
| 2, 1959 | France, dark blue | from memory |
| 3, 1963 | Jamaica, 1:2 | flag of independence, August 1962, from memory |
| 4, 1968 | Monaco, 4:5 | red over white, shipped as two boxes `ensign` [read] |
| 5, 1972 | GDR, 3:5, emblem | emblem since 1 October 1959 (Wikipedia, flagdb) |
| 6, 1977 | City of Marseille | from memory; STYLE has a second tricolour here, I ask for this one |
| 7, 1985 | Costa Sombra, white sun | invented by STYLE |
| 8, 1988 | USA, 50 stars | 50 stars since 1960, from memory; today two boxes [read] |
| 9, 30 June 1997 | colonial Hong Kong ensign | official until the handover on 1 July (Wikipedia). `l09_mall.rs::handover` shows the SAR flag at dusk, hours too early [read] |
| 10, 2010 | Morocco | from memory |
| 11, 2014 | TAAF | adopted 23 February 2007 (Wikipedia, fotw) |

The pictures in `flag_paint` (example file) are a sketch at 30 x 20 points: the Hong Kong arms, the GDR wreath and the TAAF letters are only hinted.
A flag that must be read closer than about 10 m needs a drawn texture.

## 6. Places in the game that change (gate 7.4, after wave 6 is committed)
| File, function | Change | Writer → reader |
|---|---|---|
| `co_world/maps/banks.rs`, `add` | after the banks: one patch per level from `relief_grid`, cell 1 m, `free` from the existing `Keep::free`. `Keep` leaves 1.5 m round legs but 0.5 m round boxes: use 1.5 for both | WORLD → everybody through `LevelDef::terrain` |
| same | grass, rocks and grown plants are left out of `Keep` on purpose [read]: add `terrain.base(x, z)` to their y or they sink up to 30 cm | WORLD |
| `co_game/plugins/world.rs`, `build_level` | ground material gets the kind and seed; `flat_mesh` gives every triangle its own normal [read]: the swell needs smooth normals or the ink pass may draw the grid | WORLD → cel, ink |
| `ink_post.wgsl`, tones on surfaces | port of `drawn`, multiplied with INK's tone and with `quiet`. Not in `cel.wgsl`: marks painted before the ink pass get outlined a second time (skill note) | INK |
| ground flag for that pass | needs one bit beside the foliage flag (`alpha + 2`); all readers must decode it: `cel`, `grade`, `ink_post`, `ink_pre` [read] | RENDER |
| `kit.rs`, `Kit::sign`, `letters` | keep the board: centre, yaw, size, letter height (today only strokes tagged `sign:`) [read] | WORLD → `quiet` |
| `ink_pre.wgsl` | the quarter-size pass writes alpha 1.0, unused [read]: put `quiet` of the up to 8 largest boards there | INK → `ink_post` |
| new flag entity, `plugins/world.rs` | mesh of 16 x 8 cells from `cloth`; `wind_at(params, pole, now)`, `flag_phase` kept per flag; pole turned to the wind | WORLD |

M4: the base plane is the quay and the planks are the yacht's deck, which is a solid. So the pattern must follow the surface underfoot:
deck and other wood → Planks, quay → Setts with M4's seed. M8 and M9 need the same for rooms (a carpet is not tarmac).

## 7. What wave 6 already gives
`HeightPatch`, `Terrain::{base, raycast}`, `NavGrid::build_on`, `Keep::free`, eight eroded banks (two each on M1, M3, M5, M7), `WindParams` with gust fronts,
`Environment::wet01`. I add no second height, no second wind.

Three things I read that wave 6 should know, none of them run:
1. `co_net/sim.rs::ground_height` takes only solids. A remote player on a bank or in a hole walks at y = 0 for the host. More relief makes it worse.
2. The M1 drifts are `MaterialId::Ice`, and `surface_at` turns a patch's material into a surface: steps sound like ice beside packed snow.
3. `Surface::of(Dirt)` is Mud. M0, M2, M5, M10, M11 and M12 have a Dirt plane, so gravel, ballast, flagstone and grass would all say "mud". WORDS (D2) needs the kind of ground.

## 8. Switch
`CO_W7_OFF=G1` (no swell, no pattern), `G2` (flags hang as boxes), `G3` (`k_quiet` = 0). `ground.k_relief = 0` alone keeps the drawing and removes the land.

## 9. Evidence so far
- [ran] `cargo test --offline --config profile.dev.opt-level=1 --lib ground`: 5 passed. VERIFY's `hostile_ground`: 3 passed.
- [ran] Broken on purpose, one line each, 9 of 9 caught: slope cap, height bound, ramp at the path, 8 m tile, far fade, cloth length, gathering, phase wrap,
  man in front of the sign. The first version of my tests missed two of them (ramp, phase wrap); the tests were changed, the law was right.
- [ran] My heights in the game's own `terrain.rs` (scratch copy without serde), 160 x 160 m, 20,000 points per level: feet and vertical bullet differ
  by less than 0.00001 m, path 0.0000 m, steepest 8.7° at 1 m cells. A 60 m sight ray that hits nothing costs 0.9 to 3.0 µs at 1 m cells, 1.7 to 4.2 µs at 0.5 m (two runs, busy machine).
- [seen] Sheet: planks, setts, flagstone, sand, snow, tussock and hardpan are recognisable without the title. Gravel, grass and ballast are faint. Pavers
  look like setts with larger stones. Tarmac shows only a few long cracks, and dark ink nearly
  vanishes on dark ballast: on night levels the lines should be printed lighter than the ground.
- [ran] FIRE's review: PASS with two findings. The hanging flag was 1.38 times too long across; lower threads now gather at the pole, corner diagonal 1.00,
  any two points at most 1.05 with folds. The note of `slope_deg` promised too much and is reworded.
- [seen] The sign with the quiet zone is read at once; without it the dots run into the letters. The man before it keeps his dots.

## 10. Proof still to be given in the game
| Row | Scenario | Number and picture |
|---|---|---|
| G1 | `mission_{1,3,7,11}_run`, switch on and off | all complete with the same objectives; `max |feet - ground_ray|` < 1 cm; screenshot at eye height and prone |
| G1 | static camera, slow pan | pattern does not swim; ink pass cost on and off, clean machine |
| G2 | fixed camera on a pole, 30 s with one gust | angle of the cloth follows `wind_at`; no jump between frames |
| G3 | M5, M6, M9 sign views, on and off | letters read at 1280 px; tone share inside the zone = 0 |

## 11. Risks
- GPU: `drawn` costs 9 cells of hashes for cracks, tufts and ballast. Not measured. If it is too dear, bake a 1024 px patch map per level and keep only the lines live.
- One patch of 160 x 160 m is 51,200 triangles at 1 m. Navigation build time over it is not measured.
- Bots walk paths that shift when heights change, even by 10 cm. Hence the free strip, and mission runs before and after.
- FIRE's oil pool is flat and reaches 3.26 m from its centre (FIRE's number). Keep swell 3.5 m off the whole drum lane and its ramp, not off one point.
- A prone man behind a 26 cm drift: his body is hidden, his eye at 35 cm is not. Guards' sight rays must aim at the head as well [guess].

## 12. What I would refuse or cut, and why
- Relief under paths. It looks better and would put every scripted run and post at risk.
- Footprints that dent the real ground. Draw them; a second moving height breaks the one-height rule.
- Cloth simulation. The wave law cannot tear, costs nothing and is the same for every player.
- Quiet zones for small or far lettering (under 7 px): they would punch holes in the page for words nobody can read.
- Cut first if time is short: pavers and tarmac detail, then the second flag of each level.

## 13. Vote
| Row | Worth 1-5 | Risk 1-5 | Gate |
|---|---|---|---|
| G1 drawn ground | 5 | 3 | 7.4 |
| G1 real swell | 3 | 4 | 7.4, after the drawing, levels 1, 3, 7, 11 first |
| G2 flags | 3 | 1 | 7.4 |
| G3 quiet zone | 4 | 2 | 7.4, can go first |
