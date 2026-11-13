# Juror J21 — INK ARTIST (Moebius / Vance-XIII / Hergé clear line / manga inking: weight hierarchy, silhouettes, hatching & screentone at play scale, foliage & architecture inking, drawn vs rendered)

Pixel probes (stdlib-style pillow scans of the full-res PNGs, HUD margins excluded, luma < 45 = "ink"):
- **Contour weight vs depth (horizontal dark-run median, far band y300–650 vs near band y1000–1400):** M0_J7 4→9 px, M3_J7 4→8, M5_J7 2→8, M7_J7 3→7, M9_J7 4→9, M10_J2 3→5. In play there is a real near/far weight hierarchy of about 2×. The intro panels invert it: landmark_m5_1 5→2, landmark_m2_1 5→3, mission_intro_m6_1 3→2. There, dense fine hatching dominates the foreground, which is the right instinct for an establishing panel.
- **Run mix per frame (thin 1–3 / mid 4–8 / thick 9–20 px):** about 0.26–0.53 / 0.17–0.45 / 0.12–0.34 in every level. That is three weights, not one constant line. M6_J2 has the most mid-weight line (0.45). M10_J7 is the thinnest (0.53 thin).
- **Paper grain:** three 64×64 sky patches in M0_J9 give luma sd 1.77–1.85, so the sky is a dead flat fill with no paper or brush texture.
- **Flatness (share of pixels within ±3 of their right neighbour):** 65 % (M10) to 91 % (M8_J7). M2_J7 is 98 % because it is a Mission Failed card, not gameplay.

## Close-ups (≥ 6)
full/M0_J2.png region [1100,500,2100,1500]: The outer silhouette is heavier than the interior lines, but the contour is constant width with almost no taper. The jacket has a regular halftone dot screen that stays flat over the cylindrical arm (it doesn't wrap the form). The trousers have scribbled hatching that does suggest volume. The foot is planted with a contact shadow plus a cast shadow. The pistol is in the hand, but the black glove, gun and holster merge into one muddy dark cluster. — Run/Stand, 9mm compact SMG per INDEX, spread 10.44°.
full/M7_J7.png region [0,250,1400,1100]: This is the best foliage in the build. Bushes are clumped leaf masses with black contours and curved internal squiggle hatching. The trunk has diagonal bark hatching. The foreground blade leaves have bold contours and directional hatching. Distant hills use thinner grey lines. Reads as drawn, not alpha cards. — J8 pan, spread 1.96°, bots alive 11.
full/M7_J7.png region [1000,350,1700,1150]: The helmeted figure's torso is a big rectangular hatched block, most likely an oversized plate-carrier vest. A crate-body or clipping artifact can't be ruled out (possible misread). Either way, the silhouette is a box with arms and loses the human gesture an inker would give it.
full/M1_J2.png region [1000,400,2200,1500]: The dark-suited player is separated by a black contour plus a light rim on the lit side only. The rim varies in width and breaks at folds, so it behaves like a drawn highlight (good). The stone uses thin block lines plus a mechanical dot screen with no hatching. The windows are flat warm rectangles. Snow is white stipple. — Idle/Stand, 1954 night, spread 4.75°.
full/M8_J2.png region [900,400,2300,1500]: The player is a black fill with crosshatch, and a pale halo of constant width wraps the whole silhouette. That is a glow/cut-out, not ink. The office (desks, windows, floor grid) has uniform black edges, flat fills and a dot floor with no hatching, so it reads as untextured geometry plus an edge filter. — J3 walking, Run/Stand, 1988 night.
full/M10_J2.png region [0,150,1500,1150]: The clear-line architecture is the most Hergé-like in the build: bold, slightly organic wall edges, a clean arched red door, and stairs in clean perspective with blue/green flats. Walls use dot screen, not hatching. The hatching that does exist (overhang, clothes) is parallel in screen space and doesn't converge on the wall planes. The idle pose may have the hands behind the head (possible misread). — Idle/Stand, spread 2.79°.
features/headshot_panels_2.png region [0,0,1600,900]: The XIII strip has a heavy outer frame with a drop shadow, medium inner borders and clean white gutters. "PAF!" (yellow) and "THUD" (white) look hand-lettered, with black outlines, a skew, and they break the borders the way BD lettering does. Weak point: the figures inside the panels are cel re-renders with uniform shader lines, not inked close-ups (no hatching on the faces). — 7.62x39, spread 0.87°, shots 12.
features/landmark_m5_1.png region [600,250,2600,1400]: Close up, the "dense cross-hatching" seen in the whole-montage read is really a uniform halftone grid. It has the same pitch everywhere, does not get denser in shadow and does not recede into the fog. Mood comes from the sepia wash and the lamp halo, not from line. It reads as a mechanical overlay, not Vance-style hatching.

## Per level
M0: art 3 · readability 4 · craft 3 · atmosphere 2 · gameplay-feel 3 — clean contour hierarchy (4→9 px), but a flat untextured sky (sd 1.8), a pine drawn as a bare outlined triangle, and screens that ignore form.
M1: art 3 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — the lit-side rim and stippled snow read as drawn. The stone is dot-screen only, the black suit on dark blue stays close in value, and the THUD inset works.
M2: art 3 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 2 — pink halftone sky and red dress silhouette are strong, but the player is dead by J6 (hp 0), so 4/9 frames are the Mission Failed card. Little ink to judge.
M3: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — readable beach with good near/far weight (4→8 px). Water is flat bands and the canopies are flat lids with no leaf clumps or hatching.
M4: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — black player and red enemies pop. Boats and quays are minimal silhouettes. The WHOA word helps. The stars/dot screen are mechanical.
M5: art 3 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — the sepia monochrome and DR lettering give a real BD noir page. Far lines are the finest in the build (2 px), but the hatching is a single diagonal ground pattern.
M6: art 3 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — sunset docks with nice crane lattices (most mid-weight line, 0.45). Almost no hatching, so the surfaces are colour fields.
M7: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — the inked foliage, bark hatching and rain lines are the closest thing to Moebius in the build. The hatching gets noisy behind the figures, and the boxy vest silhouette hurts.
M8: art 2 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — the office reads as geometry plus edge filter, and the constant-width halo on the player is a glow, not ink. The TAP/THUP/ZIP words and the rooftop skyline help.
M9: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — the crosshatched wet paving is a good idea but tiles identically frame to frame. The facades are blocky, with no line inside the planes.
M10: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — the best clear-line architecture: arches, stairs and the blue/white/red palette. The hatching is screen-space and the camera is repetitive across J2–J9. hp 37 at J5–J7.

## Features
features/thermal_1.png: 3 — the normal reference frame, consistent with M0.
features/thermal_2.png: 3 — white edge lines on purple turn the scene into a pure line drawing, which is a valid graphic choice. All tone and screen work disappears.
features/night_1.png: 3 — night palette with outlined figures that stay readable. The dark is a flat fill, not a hatched or inked black.
features/night_2.png: 3 — the lamp pool/cone is readable, and the outlined runner holds.
features/flash_night_1.png: 3 — the dark baseline, with no flash yet (expected).
features/flash_night_2.png: 4 — a white starburst with radial lines, a true comic flash device.
features/flash_night_3.png: 4 — same, and consistent.
features/smoke_1.png: 3 — the throw frame, no cloud yet.
features/smoke_2.png: 4 — the smoke reads as an outlined comic cloud mass, not volumetric fog.
features/headshot_panels_1.png: 4 — 3-panel strip with gutters, WAH/THUP words and an impact starburst. The figures inside are re-renders.
features/headshot_panels_2.png: 4 — the lettering breaks the panel borders the way BD lettering does. The faces have no inking.
features/headshot_panels_3.png: 4 — re-arms on the next head, which is consistent.
features/hands_weapons_1.png: 3 — the pistol is in the hand but floats slightly, and the black hand/gun merge.
features/hands_weapons_2.png: 4 — two-hand rifle grip with a clean silhouette.
features/hands_weapons_3.png: 3 — shotgun is held, but the pump hand looks slightly detached.
features/hands_weapons_4.png: 3 — the grenade reads in the hand.
features/grip_front_1.png: 4 — low-ready rifle with clear contours and hatching on the gear.
features/grip_front_2.png: 4 — ADS front view, with the strongest crosshatch-plus-contour figure seen.
features/grip_front_3.png: 3 — the holster-reach pose reads. Flat greens.
features/body_lineup_1.png: 3 — full body with boots parallel and planted. A plain silhouette.
features/body_lineup_2.png: 3 — the staggered stance reads, on a red hatched ground.
features/settings_screen_1.png: 4 — consistent all-caps comic UI with a clear yellow modal.
features/settings_screen_2.png: 4 — the swap-conflict prompt is legible.
features/settings_screen_3.png: 3 — dense, with small monospaced type for the sliders.
features/mission_intro_m1_1.png: 4 — moonlit castle, pines and a caption box. A good BD establishing panel.
features/mission_intro_m1_2.png: 4 — the cable line gives depth.
features/mission_intro_m1_3.png: 4 — guard silhouette against the moon, classic.
features/mission_intro_m6_1.png: 4 — Notre-Dame de la Garde with heavy hatching on stone. Panel-like, and fine foreground line (3→2 px).
features/mission_intro_m6_2.png: 2 — a lone rifleman on an empty, unhatched wall. Reads as a plain render.
features/mission_intro_m6_3.png: 4 — the hatched rock mass versus the figure is a good value design.
features/landmark_m0_1.png: 3 — water tower with light hatching. Half render, half drawn.
features/landmark_m2_1.png: 4 — villa, palms and a gradient sky with hatched mountains.
features/landmark_m3_1.png: 4 — the radar dish carries strong hatching.
features/landmark_m4_1.png: 3 — yacht at night, mostly silhouette plus mechanical star dots.
features/landmark_m5_1.png: 3 — strong mood, but the close-up shows a uniform halftone grid rather than hatching.
features/landmark_m7_1.png: 4 — rain lines and hatched trees.
features/landmark_m8_1.png: 2 — the tower is uniform-edge geometry under an empty starry sky, close to a plain toon render.
features/landmark_m9_1.png: 3 — the rain hatching carries it. The facade is flat.
features/landmark_m10_1.png: 2 — white rooftops and a minaret with flat fills and no hatching. Clean but empty for a clear-line panel.

## Overall
art: 3 — There is a real 3-weight line system with depth scaling (far 2–4 px → near 7–9 px), and M7 foliage, M10 architecture and the M1/M6 intro panels genuinely read as drawn. Most surfaces, though, carry one flat, screen-space dot screen that doesn't follow form, darken in shadow or recede. Skies have no grain (sd 1.8), and M8 is plainly an edge filter.
readability: 4 — Silhouettes are the strongest asset: black or red figures on mid-tone grounds, outlined comic words and legible HUD/dossiers. The black-on-dark night value (M1, M8) is rescued by rims and halos.
craft: 3 — Hands hold the weapons and feet plant with contact shadows. Hand/gun clusters merge into black blobs, the boxy vest silhouette (M7) shows up, and M2's scripted run dies by J6.
atmosphere: 3 — M5 sepia, M6 sunset, M7 rain and M10 sun are distinct "albums". M0, M8 and M9 are generic, and night blacks are flat fills rather than inked masses.
gameplay-feel: 3 — The reticle spread visibly tightens (e.g. 15.33° sprint → 0.98° sustained fire in M0). Sound words, starburst flashes and the XIII strip land. Most frames still show a static over-shoulder pose with few speed lines or impact marks in the world.
VOTE: FAIL — the ink language is real and consistent, but at play scale most frames still read as a toon-shaded 3D scene with a flat dot overlay. They don't yet read as a drawn BD page, so it isn't yet the comic-book shooter that was asked for.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M5_J7 + features/landmark_m5_1 region [600,250,2600,1400] (and every level's walls/ground): replace the single fixed-pitch screen-space dot grid with tone-driven screens and hatching. Make it denser or cross-hatched in shadow, sparser in light, and fading with fog distance. Lay it in object or plane space so it follows walls and converges in perspective.
2. full/M0_J9 sky (patch sd 1.77–1.85) and all skies: add a paper/brush layer (grain, dry-brush cloud edges, a few drawn cloud contours). Then the flat fill reads as a printed page rather than a clear colour.
3. full/M8_J2 region [900,400,2300,1500]: drop the constant-width pale halo around the player. Use the M1-style lit-side-only rim (varies in width, breaks at folds), and give the office drawn interior lines (window mullions, desk edges with weight, hatched shadow under desks).
4. Contour shader everywhere (e.g. full/M0_J2 [1100,500,2100,1500]): add taper/pressure. Thin the contour where it meets light and swell it on the shadow side and at line junctions. Push the silhouette outline about 1.5× heavier than interior lines so the character's outer shape dominates.
5. full/M0_J2 hand/weapon cluster: separate glove, gun and holster with a 1–2 px light gap or rim and an interior line. Black-on-black currently merges into one blob, so neither "weapon in hand" nor gesture reads.
6. Foliage outside M7 (full/M0_J8 pine triangle, full/M3_J2 canopies, M2 palms): reuse the M7 approach (clumped leaf masses, internal curved hatching, bark hatching) instead of flat outlined lids and triangles.
7. features/headshot_panels_1–3 inset panels: render the panel faces with heavier ink (2–3 contour weights, hatched shadow side of the face, solid blacks) so the strip looks inked rather than like a cel re-render of the 3D models. Keep the current border-breaking lettering.
8. full/M7_J7 region [1000,350,1700,1150] and features/landmark_m10_1 / landmark_m8_1: break the boxy vest silhouette (bevel, straps, pouch contours, a waist line) and add hatched shadow planes to the empty establishing panels (minaret shade side, tower facade). That brings them up to the M6 or M2 intro standard.
