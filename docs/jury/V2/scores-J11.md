# Juror J11 — INK ARTIST (line work: Moebius / Vance-XIII / Hergé clear line / manga inking; outline weight & hierarchy, silhouettes, hatching & screentone, drawn vs rendered)

Pixel probe used throughout (stdlib python on 800-px BMP copies of the full frames): `dark` = share of pixels with luma < 35;
`thinLine` = share of dark pixels that have a brighter (+60 luma) neighbour within 2–3 px on BOTH sides (i.e. a line,
not a black mass); `thin/dark` = how much of the black on screen is line rather than fill. Higher thin/dark = clearer line.

| frame | mean luma | dark | thinLine | thin/dark |
|---|---|---|---|---|
| M0_J9 | 161 | 3.7% | 1.68% | 0.46 |
| M3_J9 | 158 | 4.8% | 2.29% | 0.48 |
| M6_J9 | 148 | 2.2% | 0.78% | 0.35 |
| M10_J9 | 122 | 4.1% | 0.97% | 0.24 |
| M1_J9 | 110 | 6.3% | 0.58% | 0.09 |
| M2_J9 | 108 | 8.3% | 0.61% | 0.07 |
| M5_J9 | 91 | 6.4% | 0.56% | 0.09 |
| M8_J9 | 84 | 11.4% | 0.79% | 0.07 |
| M4_J9 | 83 | 22.8% | 1.38% | 0.06 |
| M7_J9 | 75 | 52.1% | 0.97% | 0.02 |
| M9_J9 | 70 | 44.2% | 0.53% | 0.01 |

4×4 grid of `dark` per cell: M7_J9 bottom half 56–99% per cell, M9_J9 bottom half 43–100% per cell (vs M0_J9 0–9%).

## Close-ups (≥ 6)
full/M0_J4.png region [1000,500,2200,1800]: walking character, medium-to-heavy black contour on body/boot, mostly uniform with a slight thick/thin at boot and cuff; sparse interior lines (sleeve seam, hem, trouser crease); halftone dots on jacket, trousers, door and wall; diagonal hatching in the cast shadow under the boot; door/wall lines are thinner than the figure's → a real Hergé-style hierarchy (figure > prop > ground). The ground has no contour, only tone — J3 walk, Run/Stand, spread 15.88°.
full/M0_J4.png region [1000,1000,1500,1500]: tighter crop of the leg: a regular, evenly spaced halftone dot grid that follows the fabric (object-space, not a screen overlay — good); the black contour is crisp but has visible stair-step aliasing and uniform width (shader line, not a brush) — same frame, spread 15.88°.
full/M9_J9.png region [0,0,1600,900]: architecture edges inked in black (not just value change); flat spotted blacks plus hatching/dot tone on walls and steps; objective panel lettering legible, neon strip has no readable lettering — Golden Harbour Plaza 1997, spread 1.88°.
full/M9_J9.png region [800,1000,2400,1800]: the dark ground does carry diagonal hatching and fine dot tone, trousers carry vertical hatching, but the legs separate from the ground only by a thin pale rim, no black contour; at play scale this is the zone the probe measures as 43–100% near-black per cell — the tone exists but is too fine/too dark to read — dark 44.2%, thin/dark 0.01.
full/M7_J9.png region [900,400,2300,1500]: soldier readable, dark contours separate him from the bushes; hatching on armour/boots; foliage is blobby rounded masses with flat fills, not drawn leaf clusters (no Moebius/Vance foliage shorthand); cyan reticle + inked yellow star + "HEADSHOT!" — Costa Sombra 1985, shots 39, body hits 2; frame dark 52.1%.
full/M8_J4.png region [1000,500,2200,1800]: night office — the character is a flat black silhouette with a thin cyan/white rim that is uneven and broken in places; no folds, no interior line; desks/walls DO get black contours + purple halftone; a "TAP TAP" footstep word appears lower left (possible misread) — Halcyon Tower 1988, Run/Stand, spread 16.01°.
full/M2_J9.png region [1600,0,3200,900]: roof and tree canopy have continuous black contours (no dash/flicker); radar face has dot screentone; sky/clouds flat and line-free; line weight does NOT thin with distance (uniform across depth); a few shapes in the crop could not be identified (possible misread) — Villa Les Mouettes 1959, hp 57.

## Per level
M0: art 4 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 4 — clearest line in the set (thin/dark 0.46): heavy figure contour, thinner props, object-space halftone, inked "PAF!" panels; line is uniform shader weight with aliasing.
M1: art 3 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — snow-night castle reads as mood, but figures turn into black cut-outs with pale rim; black is fill not line (thin/dark 0.09); 32 shots / 1 body hit.
M2: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — roofs/trees contoured continuously, but no depth thinning and a flat line-free sky; mauve palette reads more "filter" than BD colour (thin/dark 0.07); hp 54 by J7.
M3: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — highest line density (thinLine 2.29%), bright clear-line daylight, foliage and dock props inked; 32 shots / 0 body hits.
M4: art 3 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — harbour night: white rim on black figures (readable), boats/buildings drawn in thin pale lines that merge with the dark water; 22.8% near-black in J9.
M5: art 3 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — sepia rail yard has a nice line hierarchy (figures heaviest, wagons mid, sheds thin) per sheet read, but most black is mass (thin/dark 0.09).
M6: art 3 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — figure and crates contoured, distant architecture defined by colour blocks only on the sheet; the intro shot proves the team CAN ink architecture (see features).
M7: art 3 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 3 — rain + jungle at dusk: 52% of J9 is near-black, bottom half 56–99% per cell; hatching only survives in close-up; foliage blobs, not drawn leaves.
M8: art 3 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — strong noir idea (black figure, cyan rim, violet halftone room), but the rim is broken and the figure has zero interior drawing; hp 63 at J6.
M9: art 3 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 3 — atrium in rain: hatching and dot tone are there at full res yet the lower half of J9 is 43–100% near-black per cell; legs separate from ground only by a pale rim; 17 shots / 0 hits.
M10: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — characters strongest outline, props thinner, white walls mostly flat planes with outline only on major edges; no hatching on walls in sheet read.

## Features
features/headshot_panels_2.png: 4 — muzzle flash is a hard-edged inked star (not a glow); "PAF / TOK / THUD" lettering is uneven hand-lettered SFX; the 3-panel inset strip has black borders and white gutters; player and bot outlines bold, buildings thinner. Closest thing to XIII in the build.
features/headshot_panels_3.png: 4 — "HEADSHOT!" burst with black contour, skewed bold letters; HUD boxes inked; inset strip not clearly identified on the downscaled read (possible misread).
features/mission_intro_m6_2.png: 5 — best ink frame in the set: letterboxed panel, yellow caption box with hand-lettered "MARSEILLE. AUTUMN 1977…", basilica and walls inked with heavier foreground / thinner background contours and screentone on stone. This is the target look.
features/grip_front_3.png: 4 — hands and fingers inked and wrapping the grip, gun contoured separately, inked face (brows, moustache); gun line same weight as body (could be one step thinner); feet cut by frame edge (camera framing).
features/night_2.png: 3 — figure stays readable via white outline over dark fill and halftone survives in the dark, but the lamp pool is a soft gradient disc; a comic would cut it as a hard-edged shape.
features/thermal_2.png: 3 — hot bot reads instantly as a silhouette, but the ink pass disappears entirely; thermal becomes a plain colour-ramp render (no contour, no tone).
Other feature files (flash_night_*, smoke_*, body_lineup_*, settings_screen_*, hands_weapons_*, grip_front_1/2, mission_intro_m1_*, thermal_1, night_1, headshot_panels_1): not inspected individually by this juror — no score.

## Overall
art: 3 — real object-space halftone, hatching in cast shadows, inked muzzle stars, hand-lettered captions and a correct figure>prop>ground weight hierarchy in day levels; but the line is one mechanical width (no taper, no thick/thin), aliased at 3200 px, doesn't thin with distance, and the tone layer is too fine to survive at play scale (every sheet read reported "no hatching"; it only shows on 500-px crops).
readability: 3 — day levels read cleanly (M0/M3 thin/dark 0.46–0.48); in 6 of 11 levels black is fill not line (thin/dark ≤ 0.09), and M7/M9 bury the lower half of the frame in near-black (up to 99–100% per cell).
craft: 3 — hands wrap the grips, faces are inked, contours don't flicker; rim lines on night silhouettes break up, foliage is undrawn blobs, thermal drops the ink pass entirely.
atmosphere: 4 — place and era come through strongly (snow castle, Monaco night, sepia rail yard, violet 1988 office, rain atrium); the M6 intro panel is genuinely BD.
gameplay-feel: 3 — inked impact stars, SFX words and inset panels give the hits weight, but body hits are low in many runs (M3 32/0, M9 17/0, M1 32/1), so the panels rarely fire in the J-frames.
VOTE: FAIL — the intro panel and the day levels show the drawn look the owner asked for, but in half the levels the ink turns into black mass and the hatching/screentone can't be seen at play scale, so overall it still reads as a toon-shaded render with comic UI.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M9_J9.png & full/M7_J9.png lower half (region [800,1000,2400,1800]): raise the floor of the dark tone to a dark mid-grey and draw ground hatching/dots 2–3× coarser and lighter than the surface, so the probe's ≥ 90% near-black cells drop below ~40% and the hatching that is already there becomes visible at 1080p.
2. All gameplay frames, every outline (seen on full/M0_J4.png [1000,1000,1500,1500]): change the uniform shader line to a variable-weight line: thick on silhouette/occlusion edges, thin on creases, tapered ends, thinner with depth (M2_J9 showed no depth thinning), and anti-alias it to remove the stair-steps.
3. Night levels M1/M4/M5/M8/M9 characters (full/M8_J4.png [1000,500,2200,1800]): keep the rim, but add a black outer contour around it and 2–3 interior lines (collar, belt, sleeve fold, knee) so figures are drawn, not cut-outs; make the rim continuous on the silhouette.
4. Screentone scale (full/M0_J4.png legs; all sheets): tie dot/hatch period to screen size (≈ 6–10 px at 1080p) instead of world size, so tone reads on whole frames and not only on 500-px crops.
5. Foliage in M7 (full/M7_J9.png [900,400,2300,1500]) and M3: replace blob shading with inked leaf-cluster contours (scalloped silhouette + a few interior strokes, Moebius/Vance shorthand) and spotted blacks under the canopy.
6. Architecture far planes in M6/M10 (sheets M6 J8–J9, M10 J4–J9): add the contour + screentone treatment already used in features/mission_intro_m6_2.png to the in-game building planes; large white walls need at least edge lines and a tone band at the base.
7. features/night_2.png lamp pool: replace the soft gradient disc with a hard-edged light shape (flat lit colour inside, dot tone at the edge band), comic-style.
8. features/thermal_2.png: keep the ink pass in thermal mode — white contours on cold geometry and black contour around hot bodies — so the vision mode stays in the drawn world.
