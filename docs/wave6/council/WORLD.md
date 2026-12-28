# WORLD — Round 1 (environment artist, geomorphologist, naval architect)

Rows: I1 I2 I3 H2 E2, plus one H1 scene per level. OBSERVED = file:line or URL. INFERRED = my judgement or arithmetic.
MAPS = `crates/co_world/src/maps/`. Axes: N = -Z, S = +Z; positions are (x, z) in metres. No cargo and no game was run: positions
come from the source and from SETS5's top-view map test (existing binary), never from a new build.

## 1. What this ask misses

- **WORLD-1 The lair has no visible sea.** The drawn ground is one opaque plane at y = 0, 40 m wider than the level on each side
  (`plugins/world.rs:162-168`). M11's sea and pen water lie at y -0.15 to -0.3 (`l11_lair.rs:68-69, 288-291`), so they are under the
  ground. The existing SETS5 shot from the sea side shows no water. A submarine placed today would sit in a floor. Fix this before I2:
  let a level cut rectangular holes in the drawn ground. OBSERVED (code + shot), fix INFERRED.
- **WORLD-2 Our ships are barges.** Length / beam: M4 yacht 60 x 18 m = 3.3 (4.0 with bow and stern); M6 freighter 60 x 17 m = 3.5
  (`l04_yacht.rs:59`, `l06_docks.rs:30`). Real: Christina O 99.06 x 10.97 m = 9.0 (https://en.wikipedia.org/wiki/Christina_O);
  Shemara, 1938, 64.09 x 9.1 m = 7.0 (https://en.wikipedia.org/wiki/Shemara%20(yacht)). They read as buildings because of
  proportion, not missing detail. Length and sheer come before portholes.
- **WORLD-3 One cloud layer already exists, frozen.** `ink_post.wgsl:224` draws a single cloud field, on day skies only, with no time term.
  It arrived in commit ab03886, after the Jury V3 frames, so V3's "empty sky" is out of date. The job is: more layers, drift,
  night clouds, cloud TYPES per place. Do not write a second system. OBSERVED.
- **WORLD-4 Anything past 700 m becomes sky.** The ink pass treats depth > 700 m as sky (`ink_post.wgsl`, `let sky = zc > 700.0`): no outline,
  cloud strokes on top. All far landscape must stand at 420-650 m from every playable point. The camera's `far: 600` (camera.rs:404) is
  not a limit: Bevy 0.16 culls with `intersect_far = false` and an infinite projection (bevy_render visibility/mod.rs:583,
  projection.rs:333). OBSERVED.
- **WORLD-5 Mountains are cones, but these places are not conical.** `kit.rs::massif` stacks cones everywhere. The Tennengebirge above Werfen is a
  karst PLATEAU with sheer walls, top 2,430 m (https://en.wikipedia.org/wiki/Tennen_Mountains). Kerguelen is flood basalt: stepped
  benches (https://earthlogs.org/2020/11/10/kerguelen-plateau-a-long-lived-large-igneous-province/). M3 has a smoking volcano
  (`l03_base.rs:352`), yet Jamaica's volcanic record is Miocene (https://www.cambridge.org/core/journals/geological-magazine/article/abs/miocene-submarine-volcano-at-low-layton-jamaica/2872C5A4A3DAB6DC1020BEFBAF4F28FE).
  Its true signature is cockpit karst: steep cones of 30-40 degrees
  (https://halacsolcha.org/index.php/halac/article/download/705/646/3242).
- **WORLD-6 Wind already has four private values.** Gun cooling assumes 1-12 m/s by weather name (`co_combat/heat.rs:83-91`); snow, dust and
  flags each have their own or none. One resource must feed all, heat included, or the hat and the smoke will disagree.
- **WORLD-7 Oil does not light from a bullet.** Flash points: petrol about -43 C, diesel no. 2 about 52 C, motor oil above 215 C
  (https://www.engineeringtoolbox.com/flash-point-fuels-d_937.html, given in F). At our 2-31 C, spilt diesel or lube oil needs a
  FLAME. That is a better game: cut, spill, then choose the fire. Each stack must say what is inside.
- **WORLD-8 Season is ignored by the plants.** M1 is winter: European larch is bare then (https://conifersociety.org/conifers/larix). M9 is
  30 June: Bauhinia blakeana flowers November to March (https://en.wikipedia.org/wiki/Bauhinia_%C3%97_blakeana), so leaves only.
- **WORLD-9 No slopes exist at all.** Ground is box tops or y = 0 (`co_net/sim.rs` and `nav.rs` ground functions). E2 and I3 cannot start before a
  shared height function does.
- **WORLD-10 Two levels are full.** M1 has 428 solids and 1,096 props, M4 1,076 props; caps are 440 and 1,100 (tests.rs, SETS5 stats). New
  detail has to REPLACE primitives. One lofted hull or one grown tree must count as one prop.

## 2. DECODE rows rewritten

### I1 — Sky and far landscape
**Definition:** three depth steps behind the level: far ring (real landmarks of that place), two or three drifting cloud decks, and
the sky page. Everything is drawn flat, inked, and moves with the one wind.

**Scale rule.** Keep the real angle, not the real size: `height_m = tan(real elevation angle) x 550 m`. Ring at 420-650 m (WORLD-4).
Today M1's peaks stand 27 degrees high; the real plateau from Werfen is about 16 (2,430 m seen from 548 m at ~6.5 km). INFERRED
arithmetic; heights sourced below.

| M | Far ring (420-650 m) | Angle | Clouds, low to high | Cover |
|---|---|---|---|---|
| 1 Werfen, winter night, snow | Tennengebirge: flat-topped wall with vertical gullies; the castle rock is 155 m (https://burg-hohenwerfen.at/en/the-castle/history) | 16 | torn stratus below the wall top; snow cloud lit from below by the town | 8/10 |
| 2 Cap Ferrat, dusk | cape and lighthouse; Mont Agel 1,148 m (https://en.wikipedia.org/wiki/Mont_Agel) | 9 | thin cirrus, pink underside | 2/10 |
| 3 Kingfisher Cay, noon | cockpit karst cones, reef line; volcano removed or made a cardboard joke of the villain | 7 | trade cumulus, flat common base, ragged tops | 4/10 |
| 4 Monaco, night, clear | Tete de Chien, ~550 m, sheer (https://fr.wikipedia.org/wiki/T%C3%AAte_de_Chien), terraces of lit windows | 21 | one thin moonlit band | 1/10 |
| 5 East Berlin, fog | Fernsehturm, 365 m in 1969 (https://berliner-fernsehturm.info/en/profile-berlin-tv-tower) as a red light only; Klingenberg stack 144 m (https://de.wikipedia.org/wiki/Liste_der_h%C3%B6chsten_Bauwerke_in_Deutschland) | 4 / 8 | none; fog page | 10/10 |
| 6 Marseille, overcast | Notre-Dame de la Garde: 149 m hill + 41 m tower + 11 m statue (https://www.monuvista.com/en/monuments/notre-dame-de-la-garde-marseille/) | 5 | fast ragged stratus under a grey deck: "mistral noir" (section H2) | 9/10 |
| 7 Costa Sombra, rain dawn | forest ridges in 3 tones, cloud caught between them | 12 | stratus tongues in the valleys, nimbostratus above | 10/10 |
| 8 Los Angeles, Dec 1988 | the Library Tower as an unfinished steel frame with a crane | 14 | none; stars washed out by city glow | 0/10 |
| 9 Hong Kong, 30 June 1997 | Victoria Peak ridge, top cut by cloud; harbour lights | 8 | low rain cloud lit gold and pink by neon | 10/10 |
| 10 Tangier, spring noon | the Strait, Spain as a pale strip, Jebel Musa 842 m (https://en.wikipedia.org/wiki/Jebel_Musa_%28Morocco%29) | 2 (draw 4) | "levanter" banner cloud on the summit (https://weather.com/news/weather/news/2023-10-12-weather-words-levanter-cloud) + high cirrus | 2/10 |
| 11 Kerguelen, night rain | basalt benches: 6-9 horizontal steps, snow on the treads only | 10 | two decks at different speeds, gaps that open on the moon | 8/10 |

M8 date check: construction started January 1988, topped out 18 April 1989 (https://en.wikipedia.org/wiki/U.S._Bank_Tower_(Los_Angeles)).
A bare frame with a crane in December 1988 is correct, and no other game set shows it.

**Cloud motion.** Real angular speed = wind / cloud height. Trade cumulus at 600 m in 8 m/s wind crosses overhead at 0.76 deg/s; cirrus at
9 km in 30 m/s at 0.19 deg/s. Parameters: `deck { height_m, cover, scale, edge, speed_mul 0.5..1.5, tones 3 }`, offset =
integral of wind.dir x speed / height, never the raw gust (clouds must not jerk).
**Accept:** (a) unit: every ring vertex is 420-650 m from every spawn, objective and route point; (b) two screenshots 10 s apart on M3, M6, M11:
cloud edges moved >= 3 % of the screen width, ring moved 0; (c) blind juror names the place from a sky-only crop on >= 7 of 11 levels;
(d) reticle contrast against the sky >= 3:1.

### I2 — Boats and the submarine
**Definition:** hulls lofted from stations (cross-sections along the keel) with four things a sailor sees first: sheer (deck line curves up
to bow and stern), flare, a raked stem and a boot-top stripe at the waterline.
`Hull { loa, beam, freeboard_mid, sheer_bow, sheer_stern, rake_deg, flare_deg, stations: 9..13, transom | cruiser | double_ended }`.
Colliders stay the boxes of today, so decks, routes and patrols do not move.

| Where | Hull | Size (m) | Notes |
|---|---|---|---|
| M4 `Calypso Nera`, 1968 | converted warship-hull yacht, in the family of Christina O (a River-class frigate built 1943, yacht since 1954: same source as WORLD-2) | drawn LOA 94, deck beam 18, waterline beam 14.5; sheer +2.2 bow, +0.8 stern; stem rake 28 deg | bow to z -88, counter stern to z +6 inside the basin (z -90..40). L/B 5.2 on deck, 6.5 at the waterline: still wide, no longer a barge. Narrowing the walkable deck would break the patrol at x -5..7 |
| M4 runabouts | Riva Aquarama, from 1962 | 8.02-8.78 x 2.62 (https://aestheticons.wordpress.com/2017/01/22/riva-aquarama-2/) | today 7.5 m long (`l04_yacht.rs:219`): below the shortest real one |
| M4 sailing yachts | long-keel sloops, overhangs both ends | 11 x 3, mast 14 | today a capsule and a stick (`l04_yacht.rs:224`) |
| M6 freighter, 1977 | US C1-M-AV1 coaster, 338.5 x 50 ft (https://vesselhistory.marad.dot.gov/ShipHistory/Detail/7412) | real 103.2 x 15.2, L/B 6.8; ours drawn 103 x 17 | under Panama's flag and real for the date: one sailed for Bahamas Lines, Panama until 1982 (https://en.wikipedia.org/wiki/USS_Beaverhead). Drawn z -78..+25 around the deck solid. House and funnel aft (INFERRED) leave the present deck route on the cargo well |
| M6 small craft | barquette marseillaise, 4-9 m, rounded ends (https://fr.wikipedia.org/wiki/Barquette_marseillaise); pointu, both ends equally pointed | 6-8.5 x 2.4 | today ellipsoids (`kit_b.rs:459`). Eye-level tell: high carved stem post, one bright strake |
| M11 beach | whale catcher wreck, like Petrel, 1928, 35.1 m (https://en.wikipedia.org/wiki/Petrel_(1928_ship)) | visible bow half 14 x 6 | today an 11.5 m sphere. High flared bow with harpoon platform |

**The submarine (M11, 2014): German Type 206A.** 48.6 x 4.6 m, draught 4.3 m, 23 crew
(https://en.wikipedia.org/wiki/German_submarine_U-24_(S173), https://en.wikipedia.org/wiki/Type_206_submarine). Why this one:
- It FITS: the pen is 49 x 7 m. A Soviet or nuclear boat does not. Today's capsule is 22 m.
- It is TRUE to 2014: the class left German service in 2010-11, and Colombia bought hulls in 2012, some only for spare parts (same page).
  Voss's boat is a third "spare-parts" hull that never arrived. That line is fiction; the sale is not.
- It can GET there: 4,500 nautical miles surfaced range (same page).
Placement: centre (-34, -66.5), bow east; it overhangs the level edge by about 3 m, out of reach. About 1 m of rounded casing above water,
fin 3.3 m tall and 7 m long set forward of midships, forward planes, rubber fenders, four doubled mooring lines to bollards, one brow (gangway) at x -10,
red lamp in the open hatch. Casing and fin proportions INFERRED; check against photographs before modelling.
**Accept:** (a) unit: `loa / beam` within 5 % of this table, colliders unchanged byte for byte except M11; (b) M11 frame from the dock: water
visible, fin + bow + two lines in one shot; (c) blind juror says "submarine" and "ship", not "building", on M11, M4, M6;
(d) each hull <= 6,000 triangles, 1-3 draw calls; mission_4_run and mission_6_run unchanged.

### I3 — Plants that grew, ground that eroded
**Definition (plants):** a seeded generator that grows a mesh from a small species record, 5 variants per species, shared by instances. Method: Weber and Penn
1995, numeric parameters per branch level (https://courses.cs.duke.edu/fall02/cps124/resources/p119-weber.pdf).
`Species { h, trunk_d, bare_frac, levels, n, angle_deg, curve, tropism, leaf: Card|Fan|Pinnate|Cushion, leaf_n, wind_lean, season }`.
`bare_frac` = part of the trunk without branches; `tropism` < 0 droops, > 0 reaches up. Sizes INFERRED unless linked.

| M | Species | h (m) | trunk (m) | bare | n | angle | tropism | Silhouette to hit |
|---|---|---|---|---|---|---|---|---|
| 1 | Norway spruce | 14-24 | .4 | .10 | 26 | 95 | -.35 | hanging skirts, snow on the upper face |
| 1 | European larch, bare | 12-20 | .35 | .30 | 18 | 80 | +.2 | skeleton: fine drawn twigs |
| 2 | Aleppo pine (Cap Ferrat stands: https://hal.science/hal-03384011v1/file/RFF_1957_1_1.pdf) | 8-14 | .4 | .55 | 9 | 50 | +.1 | leaning, broken flat crown |
| 2 | Italian cypress | 9-13 | .3 | .05 | 40 | 15 | +.9 | black flame |
| 3 | Red mangrove, prop roots (https://floridamuseum.ufl.edu/southflorida/habitats/mangroves/species) | 4-8 | .2 | .45 | 8 | 60 | 0 | 7-12 arched roots, clear air under them |
| 3 | Coconut palm | 8-14 | .28 | 1 | 18 fronds | - | -.6 | curved trunk; fronds in V section with gaps |
| 4 | Canary date palm, 2.4-4.6 m leaves (https://ask.ifas.ufl.edu/publication/ST439) | 7-10 | .7 | 1 | 40 | - | -.4 | full ball on a fat trunk |
| 5 | Silver birch, first on Berlin's dead rail yards (https://blog.berlin.bard.edu/schoneberger-sudgelande-search-sun) | 4-11 | .15 | .35 | 14 | 40 | -.5 | white marked stem, thin yellow autumn veil |
| 5 | Black locust | 5-9 | .2 | .4 | 9 | 45 | +.2 | crooked zigzag, pods |
| 6 | London plane, pollarded | 7-9 | .45 | .5 | 5 | 55 | +.4 | fists of knuckles, few brown leaves |
| 7 | Kapok (https://crtrees.org/species-accounts/ceiba-pendandra) | 25-35 | 1.6 | .65 | 7 | 75 | 0 | plank buttresses, table crown |
| 7 | Coffee under Erythrina shade trees | 2 / 9 | .05 / .3 | 0 / .5 | 20 / 6 | 70 / 45 | -.2 | planted rows under loose umbrellas |
| 8 | Mexican fan palm, planted along LA boulevards in 1931 (https://sunset.com/home-garden/plants/palm-tree-varieties) | 18-25 | .35 | 1 | 24 fans | - | -.2 | absurdly thin pole, small head, dead-leaf skirt |
| 9 | Chinese banyan on masonry walls | 6-10 | .5 | .3 | 9 | 60 | -.1 | curtain of aerial roots over the wall |
| 9 | Bauhinia, leaf only | 5-7 | .2 | .4 | 8 | 50 | -.2 | two-lobed leaf cards |
| 10 | Fig, bougainvillea, potted geranium | 3-5 | .2 | .3 | 7 | 65 | -.1 | colour spilling over parapets |
| 11 | Azorella cushion; Kerguelen cabbage (https://en.wikipedia.org/wiki/Flora_and_fauna_of_the_Kerguelen_Islands) | .2 / .5 | - | - | - | - | - | green pillows and rosettes. NO trees |

**Definition (ground):** a height patch whose shape comes from erosion, with the walked paths as its valley floors.
`HeightPatch { rect, cell 0.5 m, h[] }`, bilinear, one function read by feet, rays, nav grid, walk grid and mesh. At most 3 per level.
Recipe: noise -> stream-power gullies -> slumping above a rest angle (methods: Olsen 2004, https://web.mit.edu/cesium/Public/terrain.pdf; Mei 2007,
https://inria.hal.science/inria-00402079/PDF/FastErosion_PG07.pdf) -> baked at build with a fixed seed, never simulated at run time.
**The trick that keeps the routes:** within 1.5 m of every route leg, patrol leg, spawn, objective and post, height is forced to the present floor
(y = 0). Land only RISES beside the path: 0.3-1.4 m banks, eased over 2 m. A trodden path is a hollow way, so this is also correct.
Slope limits: walkable <= 32 deg; walk-grid step per cell <= 0.31 m, under the 0.55 m climb.

| M | Patches (rest angle) | Look |
|---|---|---|
| 1 | snow drifts against walls (34) | wind-scooped, sharp lip downwind |
| 3 | sand and runnels to the mangrove (30) | ripples, tide line |
| 5 | coal tip and slag heap replacing two box pyramids (36) | gullied cone |
| 7 | red-clay track banks, two gullies (32) | rills, exposed roots |
| 10 | none (a city) | - |
| 11 | shingle beach berm; peat hags in the yard (30) | black vertical edges, green cushions |

M2, M4, M6, M8, M9: no patch; far ring and plants only. The stepped box hills of wave 5 stay as built terraces where they are masonry (L6, L8, L9).
**Accept:** (a) unit: along every scripted leg patch height = old height +-1 cm; the 11 mission runs need no edit; (b) unit: walk-grid flood reaches the same
objectives as before; (c) no two plants of a species within 25 m share variant and scale; (d) props per level fall on M1 and M4;
(e) juror names the biome from a plants-only crop on >= 8 of 11.

### H2 — One wind, with gusts
**Definition:** `Wind { dir, mean, gust01, gust_id, speed() }` in m/s, one writer, read by clouds, smoke, snow, rain slant, flags, plants, lettering, barrel cooling
and hats. A gust is a front that crosses the map, so trees bend BEFORE it reaches the soldier: that is the player's warning.
Shape: `u = mean + (peak - mean) * 0.5 * (1 - cos(2 pi t / T))`, T 2.5-4 s, the standard discrete gust
(https://www.law.cornell.edu/cfr/text/14/25.341). Front speed = mean, minimum 6 m/s. Interval random 12-40 s, seeded.
Peak / mean stays near published 2 s over 10 min factors, 1.4-2.1 (https://cyclone.wmo.int/pdf/Chapter-Eleven.pdf); M7 is a rain squall, above it.

| M | From | Mean / gust m/s | Basis |
|---|---|---|---|
| 1 | N | 4 / 8 | valley snow |
| 2 | S | 3 / 6 | sea breeze dying |
| 3 | E | 6 / 10 | trade wind |
| 4 | N | 2 / 4 | land breeze |
| 5 | - | 1 / 2 | fog needs still air |
| 6 | NW | 9 / 19 | mistral: mean 50 km/h, gusts 80-100 (https://meteofrance.com/meteo-a-z/le-mistral-vent-regional). Usually it clears the sky; the rare "mistral noir" keeps cloud and cold (https://figaronautisme.meteoconsult.fr/actus-meteo-marine/2026-06-09/89018-mistral-noir-comprendre-ce-phenomene-meteo-rare), which suits our overcast |
| 7 | E | 3 / 9 | squall |
| 8 | NE | 7 / 14 | Santa Ana, autumn to spring (https://www.britannica.com/science/Santa-Ana-winds) |
| 9 | S | 4 / 8 | trough rain, NOT a typhoon: the first cyclone signal of 1997 came on 31 July (https://www.hko.gov.hk/en/wxinfo/pastwx/mws199707.htm) |
| 10 | E | 8 / 15 | levante / chergui (https://tangerlocal.com/en/guides/when-to-come/) |
| 11 | W | 10 / 20 | 35 km/h average, often far more (https://institut-polaire.fr/en/subantarctic-islands/subantarctic-islands) |

**Hats.** Lift at local speed >= 12 m/s: inside Beaufort 6, "umbrellas used with difficulty", 38-49 km/h
(https://www.rmets.org/metmatters/beaufort-wind-scale); the exact figure is INFERRED. So hats fly on M6, M8, M10 and M11 only, outdoors, brim hats and
caps, never helmets. At most 1 loose hat at a time and 3 per mission. Beats: hand to head 0.4 s before (30 % save it) -> hat lifts, tumbles
6-14 m, rolls on its brim -> man turns (2 s, back to the player) -> walks to fetch if < 12 m and calm -> puts it on.
Combat or suspicion cancels the fetch.
**Accept:** unit: shape is continuous, same seed gives the same gusts; telemetry `wind.speed`, `wind.gust_id`; in one M6 gust, smoke, flag, plant and hat
directions agree within 15 deg; scripted: hat off -> fetched -> on, or cancelled by an alert, never lost through a wall.

### E2 — The rope-held drums
**Definition:** nine 200 L drums lie on a ramp behind one taut rope and a chock. Cut or shoot the rope: they roll, knock men down, burst, spill. Fire is a second decision.
- **Drum:** 0.585 x 0.88 m, about 20 kg empty (https://utilunit.com/drums-ibc/200-l-steel-drum/), about 190 kg full of oil. Three files of 2 + 1.
- **Ramp:** `HeightPatch` 2 x 2 points, 4 m wide, 12 m long, 2.4 m high = 11.3 deg. Arithmetic (INFERRED, rolling resistance 0.02): foot reached in 4.0 s at
  6.1 m/s, about 4 kJ per drum. A thin liquid barely turns with the shell, so a full drum beats an empty one down
  (https://lecdem.physics.umd.edu/d/d2/d2-03.html).
- **Run-out:** resistance 0.15 on yard ground stops it in about 14 m. Never let one roll past 16 m.
- **Hit:** speed > 2.5 m/s knocks down; > 5 m/s kills guards; the player loses 60 % and falls. Rope creaks 0.5 s first, drawn, so all may jump clear.
- **Spill:** 3 of 9 burst. 200 L at 1 cm = 20 m2, a 2.5 m radius, spreading in 6 s and running DOWN the patch gradient. Walking in it: slip, dark footprints.
- **Fire:** diesel or lube oil lights from flame, flare, explosion, burning man or cigarette end left 3 s on it, not from a bullet (WORLD-7). Burns 20 s at 2 m2/s spread.

| M | Ramp centre, rolls | What it hits | Contents, reason |
|---|---|---|---|
| 0 | (16, -37), W | test guard at (-3..3, -38) | test bench |
| 1 | (-3, 27), S | patrol (-10, 40)-(10, 35) | cable-car winch diesel |
| 3 | (15, -8), N | patrol x 15, z -16..-45 | generator diesel |
| 5 | (-29, 17), N | patrol x -28, z 10..-40, along its length | shunter diesel, V 100 stands nearby |
| 6 | (-10, 22), N | patrol z 7 | ship lube oil |
| 7 | (-22, 9), E | patrol z 10, x -15..15, along its length | depot diesel |
| 11 | (21, 49), W | beach patrol (-12, 52.5)-(14, 49) | old whale oil: burns yellow and smoky (INFERRED) |

Found by scanning the top-view maps: 5 x 13 m clear ground, 12 m clear lane, at least one patrol crossing, no scripted route in the lane. Not checked in
3D: the WORLD lane must confirm sight lines and headroom. No ramp on M2, M4, M8, M9, M10: no free ground or no reason for oil.
**Accept:** scripted knife cut on M6: 9 roll, first at the patrol line in 4.5 s +-1, all at rest within 16 m, none inside a solid; 3 puddles; bullet into the puddle = no fire,
flare = fire; same seed, same result twice; mission runs unchanged when nobody touches the rope.

### H1 — One directed scene per level
Each uses guards that already exist (line = `k.bot` in the map file), loops until someone is suspicious, and gives the player ONE opening.

| M | Scene | Who, where (x, z) | Opening |
|---|---|---|---|
| 0 | "Drill" | guard (-14, -22) practises drawing, drops the magazine, looks round | tutorial takedown |
| 1 | "Brazier" | patrol guard halts at (-10, 40) by a coal brazier, palms out, stamping; the handler (-15, 30) joins, dog lies down | fire blinds them to the dark side |
| 2 | "Last light" | guard (0, 28) leans on the balustrade, back to the house, lights a cigarette, watches a white sail | 14 s with his back turned |
| 3 | "Boot" | guard (0, 45) sits on a crate, pours sand from one boot, hops | one boot off: he cannot chase |
| 4 | "The toast" | officer (0, -18) lifts a glass on the aft deck; guard (4, -22) lights his cigar, lighter glow on both faces | both night-blind for 3 s |
| 5 | "One match" | officer (-4, -71) and guard (4, -70) meet; one match, two faces in the fog, then only two red dots | dots show exactly where they are |
| 6 | "The dealer's hat" | dealer (63, 0) counts notes on the freighter's deck; the mistral takes his hat; guard (56.5, -8) runs for it, notes fly | target alone at the rail |
| 7 | "Under the eaves" | sentry (0, 8) shelters under the thatch, wringing out his cap; colonel (-4, -44) shaves at a mirror on the veranda | the mirror: approach from his blind side, or be seen in it |
| 8 | "Night shift" | plaza guard (0, 30) warms his hands over a street steam vent beside the Christmas tree, hums; second man in the lobby (0, -12) waves him in | steam hides the player |
| 9 | "Awning" | guard (0, 40) under a shop awning pokes the bulging canvas with his barrel; water dumps on him; civilian (-8, 24) laughs | he wipes his eyes 4 s |
| 10 | "Mint tea" | door guard (31, -31) pours tea from high up, one hand on the tray; patrol man (0, 50) stops for a glass each lap | both hands busy, weapon slung |
| 11 | "No smoking" | dock guard (3.5, -65) smokes beside the submarine under a no-smoking sign, tapping ash in the pen; the mooring line creaks, he looks up | ash, oil on the water: fire |

**Accept:** each scene visible from the scripted route for >= 6 s; contact sheet of 12 frames, a blind juror states what each man is doing for >= 9; telemetry
`scene_id`, `scene_beat`; suspicion ends any scene within 0.3 s.

## 3. New ideas (6)
- **WORLD-11 Boot-top and tide (S, I2):** hulls heave 3-6 cm and roll 0.5 deg with the wind; lines tighten and slacken. Drawn only, colliders fixed.
- **WORLD-12 Gust as cover (S, H2 D1):** while `gust01` > 0.6, footstep noise counts half. Trees announce it, the player moves with it.
- **WORLD-13 The page turns windy (S, H2 I4):** during a gust, background pencil hatching leans up to 6 deg with the wind.
- **WORLD-14 Clouds over the moon (M, I1 D1):** on M11 the moon goes in and out every 25-45 s; the AI's sun light follows the same value. Darkness you can time.
- **WORLD-15 Swell in the pen (S, I2):** two-tone water sheet with drawn foam arcs around hulls, shared by M4, M6, M11.
- **WORLD-16 Dossier plates (S, I1):** one line on the briefing about the real place (Library Tower frame, mistral noir, U-boat sale).

## 4. Cut or simplify
- Cut runtime erosion, runtime plant growth, whole-level terrain. Bake; 3 patches at most.
- Cut volumetric clouds. Flat decks with ink edges cost one or two extra noise reads and look like our page.
- Cut a walk-in submarine. One hatch glow is enough; the interior is a level of its own.
- Cut M3's volcano plume. If the owner loves it, the villain painted it on canvas.
- Simplify boats to 4 generated hull families (warship-yacht, coaster, runabout, double-ender) plus the submarine.
- Drop order if time runs out: WORLD-16, WORLD-13, hat fetching, M3 / M1 ramps, far plants. Never drop WORLD-1.

ROUND1 DONE
