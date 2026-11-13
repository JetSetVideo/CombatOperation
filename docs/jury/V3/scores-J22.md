# Juror J22 — Colourist / bande dessinée artist (flat colour, tone bands, palette per era & time of day, paper texture, planes, night/fog/lamp pools, colour identity per level)

Pixel probes (PIL on the full-res inputs, centre crop x 20–80 % / y 12–78 % to avoid HUD cards, downsampled to 240×160):
"hue share" = share of pixels with S>0.2 and V>0.15 that fall in the 30°-wide hue bin starting at that angle; "flat" = share of
adjacent-pixel luminance steps <0.5 along column x=1600, y 40–1500 (a cel-flat image is mostly flat steps, a gradient/grain image is mostly
0.5–4 steps); "grain" = mean |ΔL| between horizontal neighbours in the sky patch x 1400–1800, y 80–280.

| frame | mean L | mean sat | top hue share | flat steps | grain |
|---|---|---|---|---|---|
| M0_J2 | 154 | 0.23 | 30° 78 % | 14 % | 5.0 |
| M1_J2 | 87 | 0.25 | 210° 89 % | 23 % | 3.9 |
| M2_J2 | 80 | 0.34 | 30° 60 % / 0° 33 % | 25 % | 2.0 |
| M3_J2 | 157 | 0.27 | 30° 59 % / 240° 26 % | 22 % | 1.9 |
| M4_J2 | 72 | 0.43 | 180° 99 % | 27 % | 1.1 |
| M5_J2 | 73 | 0.55 | 0° 97 % | 28 % | 0.8 |
| M6_J2 | 119 | 0.23 | 0° 40 % / 180° 27 % | 24 % | 2.4 |
| M7_J2 | 105 | 0.20 | 30° 35 % / 60° 24 % | 12 % | 2.0 |
| M8_J2 | 79 | 0.56 | 210° 85 % | 29 % | 2.3 |
| M9_J2 | 108 | 0.30 | 210° 88 % | 20 % | 6.8 |
| M10_J2 | 116 | 0.33 | 210° 52 % / 0° 31 % | 16 % | 5.9 |

Reading: every level owns a colour key (M4 teal 99 %, M5 umber 97 %, M1/M8/M9 blue 85–89 %): an album-cover identity per level is
really there. But the colour is not flat. Only 12–29 % of luminance steps are flat; the rest is grain, screentone and gradient. The game
reads "printed comic with screentone" more than "ligne claire flat colour".

## Close-ups (≥ 6)
full/M1_J2.png region [800,0,2400,800]: near-flat navy sky with star/snow specks, light-blue mountain planes in halftone dots, uniform dark-navy contours, warm amber window rectangles. Depth comes from value steps, not fog. Good BD night. Index: Schloss Kraehenfels 1954 night, Idle/Stand, spread 4.75°; centre mean L 87, 89 % of hues in the 210° bin.
full/M5_J5.png region [1000,900,2200,1500]: the "lamp pool" is a single flat reddish-brown with no warm/cool step and no pool edge. No rails or sleepers show in this crop. Character silhouette is readable (dark boots and skirt against the brown). Index: Rangierbahnhof Ost 1972 night, aim+return fire, spread 0.96°; level sat 0.55, 97 % of hues in 0–30°, only 6 luminance bands (16-level histogram bins >2 %).
full/M4_J7.png region [1600,150,3000,1000]: the warm doorway light is a soft radial glow with visible concentric banding (not a flat shape). It spills a pale warm wash onto a crosshatched cool ground. The facade is in halftone dots, the ink is strong, and there are no mirror reflections in the water. Index: Port Hercule 1968 night, pan, spread 2.17°; 98 % of hues in the 180° bin.
full/M10_J2.png region [1200,300,2600,1200]: cobalt dado, grey whitewash upper wall, ochre stall wood. Shading is vertical/diagonal hatching plus halftone speckle on flat bands, with variable-weight black ink. Cast shadows are hard-edged but neutral grey-blue, not coloured. An "orange robot arm" in the foreground is a possible misread. Index: Tangier Medina 2010, Idle/Stand, spread 2.79°.
full/M8_J9.png region [1000,0,3000,900]: sky gradient runs from burgundy at the top to navy at the skyline. Facades are halftone, window lights are flat beige stickers with no bloom, and the ink is pale lavender (coloured line, very BD). Warm/cool split present. "Floating pink bars" is a possible misread. Index: Halcyon Tower 1988 night, look up, hp 52, spread 6.34°.
full/M3_J2.png region [400,150,2800,1000]: sea and sky are flat cyan bands, sand has 2 tones (tan + purple shadow), palms have 3 (light green / mid / blue-purple shadow). Black ink on foliage, with Ben-Day dots over suit, trees and sand. Reads as 60s spy-fi comic, not Technicolor film. Index: Kingfisher Cay 1963, Idle/Stand, spread 3.05°; richest palette of the set (1300 distinct 5-bit colours, 11 luminance bands).
full/M0_J2.png region [1100,600,2100,1750]: walking agent with 3 tone bands on the jacket (pants lack a light band) and a 2–3 px black contour. Gloved hand grips the weapon, and one boot is planted with an attached cast shadow. No clipping seen. Index: Proving Ground 1965, J3 walking, Run/Stand, spread 10.44°.
full/M9_J3.png region [800,300,2600,1300]: the cyan "入口 ENTRANCE" and magenta strip are flat hard shapes with no glow or spill. The wet ground is halftone plus pale diagonal sheen, with no sign reflections. Rain is sparse uniform white strokes. No golden warmth anywhere. Character readable by outline, but close in value to the background. Index: Golden Harbour Plaza 1997, J3 walking, spread 10.56°; 88 % of hues in the 210° bin.
features/headshot_panels_2.png region [0,0,3200,1000]: heavy uniform black panel borders, narrow white gutters, bold slightly irregular all-caps lettering ("PAF!" and "TAC-TAC-TAC!" in yellow with black outline, "THUD" in white). Flat colour plus halftone. Reads as a convincing XIII-style inset, though it has no balloons or bursts behind most words. Small labels ("TCHAK", "TOK") are a possible misread. Index: 7.62x39 rifle, spread 0.87°, 12 shots / 1 body hit.
full/M2_J7.png region [600,150,2600,1650]: FAILED card. Comic display headers sit over clean sans/mono stats, with blue hand-lettered notes, cream cards and a red GRADE F block on a dark halftone board. Reads like a BD dossier page. "UNDER PAR!" on a failed run is a possible misread. Index: hp 0 from t=12.8 s, shots 7 / hits 2.

## Per level
M0: art 3 · readability 4 · craft 3 · atmosphere 2 · gameplay-feel 3 — Sand/taupe range (78 % of hues in the 30° band, mean L 154) is clean and readable, but it is the least characterful cover and the landmark reads "weak". The day has no time-of-day accent (long shadow, coloured sky).
M1: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — The best night: navy screentone sky, amber windows, value-step planes and a "THUP" inset. Night mean L 87 keeps it readable but dim. 2 hits from 32 shots.
M2: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 2 — Rose dusk, terracotta and the red-dress agent make a true Riviera album cover (ink<35 at 16.6 % = strong blacks). But hp hits 0 at t=12.8 s, so J6–J9 are 4 identical FAILED screens.
M3: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 2 — Flat cyan sea/sky bands, 2–3-tone sand/palms and Ben-Day dots make the most "printed BD" level. 0 body hits in 35 shots does not sell impact.
M4: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 2 — Strong teal noir with a doorway lamp pool, but 98–99 % of saturated pixels sit in one hue bin. It is a monotint with a banded radial glow and no water reflections. 1 hit from 17 shots.
M5: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — Umber/sepia identity (97 % one hue, sat 0.55) plus localised "ALARM AUSGELÖST!" lettering is good. But the night has no cool counter-colour and the lamp pool is one flat brown, so it reads as old-photo daylight. Only 6 luminance bands.
M6: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 2 — Golden-hour ochre/sienna against denim and dark sea is a clear 70s Marseille. 7.1 % of centre pixels clip a channel (≥242) in J2 (low sun/sky). 0 hits from 19 shots.
M7: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — Rain, haze and "THUD" insets work, but this is the lowest-saturation level (sat 0.17–0.20) with no dominant key (35 % top hue). The olive/khaki mud lacks a jungle signature colour, and 12 % flat steps make it the least cel-flat.
M8: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — Indigo base (85 %, sat 0.56) with amber office windows, burgundy→navy sky, halftone facades and lavender ink: the most "album cover" night. Red alarm wash reads well. hp 65→52, 3 hits from 54 shots.
M9: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 2 — Neon-rain Hong Kong is strong, but "Golden Harbour" is 88–94 % blue with zero gold. Neon is flat with no spill on wet ground. Highest grain (6.8). 0 hits from 13 shots.
M10: art 4 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — Cobalt dado and ochre/whitewash with real hatching and hard diagonal shadows, but the shadows are neutral grey and the landmark (white/blue rooftops) reads "weak" as a cover. hp falls to 37 while 4 hits land from 15 shots.

## Features
features/landmark_m0_1, m2_1, m3_1, m4_1, m5_1, m7_1, m8_1, m9_1, m10_1: 4 — Nine distinct era/geography colour keys with yellow caption boxes. M2, M3, M4, M8 and M9 read as album covers; M0, M5, M7 and M10 are weaker.
features/mission_intro_m1_1..3: 4 — Moonlit indigo with warm windows, a maroon cable car on a diagonal and a lone silhouette guard: real BD découpage with halftone snow.
features/mission_intro_m6_1..3: 3 — Ochre/peach sky and slate docks, crosshatch shading. Shot 2 (a lone figure against a flat wall) is a weak plane. Vision read "Autumn 1959" on the caption against INDEX "1977" (possible misread).
features/headshot_panels_1..3: 4 — Real XIII inset strip: black borders, gutters, hand-style lettering (PAF!, THUD, BLAM!, TAC-TAC-TAC!), flat plus halftone. Re-arms on every headshot. Missing burst balloons behind the words.
features/thermal_1, thermal_2: 4 — Thermal shifts to magenta/purple/black with white line and silhouettes pop. It is a bold, graphic palette swap, which is the right BD answer.
features/night_1, night_2: 4 — Night is lifted navy, not crushed. Stars, white/light-blue contours and warm amber lamp pools all read in three tiers.
features/flash_night_1..3: 3 — The flash is a blown cream/white radial starburst that hides the scene. It should be a hard-edged white silhouette pass with black shapes (a comic "flash panel") instead of an overexposure.
features/smoke_1, smoke_2: 2 — The smoke is a soft grey gradient blob, the only element in the game with no ink and no tone bands. It breaks the style.
features/hands_weapons_1..4, grip_front_1..3: 3 — Weapons sit in the hands (pistol, rifle, shotgun, grenade, ADS, holster switch) with cel ink and hatching, but poses are stiff and static.
features/body_lineup_1, body_lineup_2: 3 — Enemy close-up has a heavy red halftone room and comic shading (good). The briefing/missions screen typography is clean sans, not classic comics.
features/settings_screen_1..3: 3 — Clear and functional, but the blue/yellow sans UI could belong to any game. Comic ink appears only in the background.

## Overall
art: 4 — Colour identity per level is the build's strongest asset (one hue key at 85–99 % in six levels), with screentone, hatching and coloured line. But colour is not flat: only 12–29 % flat steps, radial-glow lamps, a gradient smoke, and sans UI around comic insets.
readability: 3 — Day levels are clear (M0 L 154, M3 L 157). Night and monotint levels sit at L 70–93 and the agent is close in value to cool backgrounds (M9). HUD and insets are legible.
craft: 3 — Feet planted with cast shadows and weapons in hands, but poses are stiff, the M5 rails/pool are under-drawn, and there is no water reflection in either harbour level.
atmosphere: 4 — Ten places and eras are distinguishable at thumbnail size: Riviera dusk, Monaco teal, Marseille gold, Halcyon indigo, HK neon rain. Weak spots are M0, M7 and M5's night-that-reads-as-sepia-day.
gameplay-feel: 3 — Reticle spread contracts properly (sprint 13–21° → aim 0.6–1.9°), and muzzle flash, casings, PAF!/THUD insets and the flash all land. But scripted hit rates are 0/35 (M3), 0/19 (M6), 0/13 (M9), and M2 ends at t=12.8 s.
VOTE: FAIL — the palettes and inset strip are already album-grade, but un-flat tone, a gradient smoke, a burned flash, sans-serif UI and a level that dies on frame 6 stop me showing it today as "the comic-book shooter you asked for".

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M7_J2.png and full/M0_J2.png, column x=1600 (12–14 % flat steps): quantise scene lighting into 3 hard bands (light/mid/shadow), keep screentone only inside the shadow band, and cut the sky grain (M9 6.8, M10 5.9, M0 5.0). Target: more than 60 % flat steps, so the colour reads as flat BD.
2. full/M5_J5.png region [1000,900,2200,1500]: the night is one flat umber (97 % one hue, 6 bands). Put the yard in a cool slate/blue-green base and draw each sodium lamp as a hard-edged amber ellipse on the ground plus one darker warm ring. Draw the rails and sleepers in ink.
3. full/M4_J7.png region [1600,150,3000,1000]: replace the banded radial door glow with a flat warm shape and a hard-edged light wedge on the quay. Add broken vertical warm reflection strokes in the water to break the 99 % teal monotint.
4. full/M9_J3.png region [800,300,2600,1300]: "Golden Harbour" has zero gold (88–94 % blue). Add a sodium/gold key light or gold-lit facades, and lay flat coloured neon spill shapes (magenta/cyan) on the wet ground under each sign.
5. features/smoke_2.png (centre cloud): redraw the smoke as an inked cloud with 2 flat grey tones plus a screentone shadow and a contour line instead of the soft gradient blob.
6. features/flash_night_2.png / flash_night_3.png (centre starburst): instead of a cream whiteout, render the flash frame as an inverted silhouette panel (flat white field, black figures and props, one radiating speed-line burst) for 2–3 frames.
7. features/body_lineup_1.png and features/settings_screen_1.png (headers and menu labels), plus the bottom-band HUD cards: swap the clean sans for the hand-lettered comic face already used in headshot_panels_2.png [0,0,3200,1000]. Keep numbers in a legible mono.
8. full/M2_J6–J9.png (FAILED screen from t=12.8 s, hp 0 after 7 shots): retune the M2 scripted run or difficulty so the frames show gameplay. Also colour the cast shadows in full/M10_J2.png [1200,300,2600,1200] (ultramarine on ochre, violet on whitewash instead of neutral grey), and give M7 a signature accent such as a wet emerald or orange flare (sat 0.17–0.20 is the flattest palette in the set).
