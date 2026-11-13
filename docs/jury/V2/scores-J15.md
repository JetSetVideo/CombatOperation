# Juror J15 — GRAPHIC SPECIALIST (rendering/lighting)

Method: vision on all 11 sheets (1280 px copies) + 8 feature frames; 10 region close-ups on full-res files; PIL pixel probes
on every J2..J9 frame (mean luma Rec.709 0-255 · "clip" = share of pixels with any channel ≥ 242 · "dark" = luma < 40;
640×360 resample). HUD cards alone account for ~3-9 % "clip" in every frame.

## Close-ups (≥ 6)
full/M9_J6.png region [800,600,2400,1500]: lower foreground is a flat black block with no ink, tone or texture, cyan strip at its lower edge — reads as an unrendered occluder/near-clip void, not wet ground. Pixel probe: band y 1300-1800 has 40-69 % of pixels at luma < 12 in J6/J9, vs 0-7 % in J3/J4 (standing) — crouch/aim camera problem — frame p50 11.9 ms, Idle/Crouch
full/M4_J6.png region [600,1000,2600,1800]: night harbour ground blown to flat cream (RGB ≈ FF F0 C9), no falloff edge, halftone and ink lost inside; player still outlined. Frame clip 44 % vs 8-10 % in the other M4 frames (mean luma 154 vs 83-102) — shots fired 11, spread 0.85°
full/M5_J6.png region [600,1000,2600,1800]: warm orange lamp pool with soft radial falloff, readable boots and casings, but no rails/ink/ground texture inside the pool (fill wipes the line work). Clip 24 % vs 0-5 % in other M5 frames — shots fired 7
full/M7_J3.png region [600,600,2600,1500]: rain-soaked brown path with fine diagonal hatching, puddle, inked foliage, rain streaks; readable at full res but very low key: mean luma 75-87, 21-54 % of pixels below luma 40 across J2..J9 for a "first light" mission — Run/Stand, 5.56 rifle
full/M1_J7.png region [800,400,2400,1400]: snowy courtyard, reticle on distant silhouette behind a wall, casings in the air, halftone buildings intact; no comic muzzle star visible during sustained SMG fire. Frame mean luma jumps to 174 (others ≈108), clip 46 % — cause (snow framing vs light pulse) uncertain, possible misread — shots fired 23, p95 54.1 ms (capture-inflated)
features/headshot_panels_3.png region [1000,300,3200,1300]: only one "HEADSHOT!" starburst with black-inked lettering; no 2-3-panel XIII inset strip, no gutters (possible capture-timing miss) — body hits 2, spread 0.74°
full/M8_J6.png region [900,400,2500,1300]: enemy readable inside the cyan reticle only through a pale lilac outline; bodies are solid black (crushed, no interior tone); emissive round wall panels + soft floor pools; visible stair-stepping on thin outlines, reticle and floor waves — hp 63, frame p50 14.7 ms
full/M10_J4.png region [1000,300,2200,1100]: cast shadows hard (correct for cel) but stair-stepped and likely shimmering; ink lines jagged with uneven weight; walls carry a halftone/screentone, whites keep dot detail (not blown); effectively no anti-aliasing — Run/Stand, spread 11.16°
full/M6_J8.png region [1000,400,2400,1200]: hard inked impact splash + "BANG"/"CLANG" lettering on target, ejected casing; no muzzle light spill, no smoke; minor edge aliasing — shots fired 23, body hits 0

## Per level
M0: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — clean day exposure (luma 154-163, dark 3-5 %), hard shadows, ink holds; flat sky, no muzzle light spill, aliased edges. Clean perf p50 5.4 / p95 8.5 ms.
M1: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — best night: blue palette, white outlines, halftone, snow particles, light pools; black-silhouette bodies, J7 exposure spike (luma 174), outline aliasing. Clean perf p50 6.5 / p95 7.7 ms.
M2: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — strong flat tone bands but dim for a Riviera day (luma 95-107), flat sky, detached/weak contact shadows, jaggies.
M3: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — bright tropical key (luma 159-182) with halftone; flat water, stair-stepping on fences/poles, 32 shots 0 hits gives no impact read.
M4: art 3 · readability 2 · craft 2 · atmosphere 3 · gameplay-feel 3 — neon/moon night has mood but J6 blows 44 % of the frame to texture-less cream and J9 crushes (27 % dark); enemies share the player's silhouette language.
M5: art 3 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 3 — warm sepia lamp pools with real falloff, but distant enemies dissolve into unlit yard; pool fill erases rails/ink (J6 clip 24 %).
M6: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — readable, well exposed (luma 128-148), inked impacts; flat pale sky, no light spill, little 1977 grime/haze.
M7: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — hatching + rain veil sells weather, but low-key exposure (up to 54 % dark), uniform rain overlay, weak in-world flashes; inset panel in J9 helps.
M8: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — purple neon office has a look; bodies crushed to black, enemies readable only by outline, sparse muzzle flashes; highest INDEX frame times (p50 up to 16.8 ms, not cleanly re-measured).
M9: art 2 · readability 2 · craft 2 · atmosphere 2 · gameplay-feel 2 — darkest level (luma 62-74, 35-55 % dark) for a plaza; flat black void in crouch/aim frames (J6/J9); rain is a repetitive screen overlay; almost no combat FX.
M10: art 3 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — strong sun/shade and screentone walls, good place read; jagged shadow and ink edges, no dust/haze in the distance.

## Features
features/thermal_2.png: 4 — stylised hot yellow/orange bots on cold purple field pop instantly, ink outlines survive; not a classic thermal ramp, mild banding in flat purple areas.
features/night_1.png: 4 — readable moonlit navy night (luma 83, only 1.8 % below 40), lamp halos, white outlines, halftone; slight halo banding.
features/night_2.png: 4 — soft warm lamp pool, balanced exposure, player high-contrast; adaptation reads.
features/flash_night_2.png: 5 — clean comic white-out (91 % of pixels with a clipped channel) with radial speed lines, HUD and reticle kept, no fringes or banding.
features/flash_night_3.png: 4 — recovery starburst, scene re-emerges legibly (clip 44 %), hard stylised edges, no ghosting.
features/headshot_panels_3.png: 2 — only a single "HEADSHOT!" burst; the XIII inset-panel strip is not visible (possible capture timing); lettering slightly jagged.
features/smoke_2.png: 4 — smoke is an inked, halftoned volume that fully occludes the bot, no alpha-sorting or hard clip lines.
features/mission_intro_m1_2.png: 3 — strong caption box + halftone night, but low-contrast background (castle reads ambiguous), no volumetric light/fog, aliased diagonals.
(Other feature files were not inspected under this lens.)

## Overall
art: 3 — the comic toolkit is there (flat tone bands, ink, halftone/hatching, inked FX, lettering) and the feature shots prove it, but un-antialiased ink and shadow edges make it look like a 3D toon shader, not a drawn page.
readability: 3 — day levels read well; night/low-key levels crush bodies to black (M4, M5, M8, M9) and enemies share the player's silhouette treatment.
craft: 3 — no anti-aliasing visible anywhere at 3200×1800, M9 black void, night light pulses blow out 24-46 % of frames, shadows detach in M2/M6.
atmosphere: 3 — M1, M10 and the night/flash/smoke features land; most levels lack fog, sky detail or volumetric light, M9/M7 are just dark.
gameplay-feel: 3 — inked impacts and flash white-out are tactile, but in-world muzzle flashes rarely light anything and the headshot inset strip is missing. Perf: clean M0/M1 p95 8.5/7.7 ms meets 60 FPS; M2-M10 only have capture-inflated upper bounds (INDEX p95 up to 25.4 ms on M8_J8) — unproven, not failed.
VOTE: FAIL — the lighting features (night, flash, smoke, thermal) are ship-quality, but aliased line work everywhere, the M9 void, night blowouts and dark M7/M9 stop me from calling it "the comic-book shooter you asked for" today.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M10_J4.png [1000,300,2200,1100] and full/M8_J6.png [900,400,2500,1300]: ink lines and shadow edges are stair-stepped — add SMAA/FXAA after the outline pass (or MSAA + analytic-coverage outlines) and vary line weight by depth, so the line work reads as brushed ink.
2. full/M9_J6.png and M9_J9.png band [800,1300,2400,1800]: 40-69 % of pixels luma < 12, a flat black untextured block in crouch/aim — fix camera near-clip/occluder fade when crouched, or give that mesh tone + halftone.
3. full/M4_J6.png [600,1000,2600,1800] (clip 44 %) and full/M5_J6.png (clip 24 %): clamp muzzle-flash/lamp light intensity and tone-map the lit tone band so lit ground stays below ~235 and keeps halftone/ink inside pools.
4. full/M9_J2..J9 (luma 62-74) and full/M7_J2..J9 (luma 75-87, up to 54 % dark): raise ambient/sky fill and exposure for these day/dawn missions; target mid-key ≈ 100-120 like M6/M10.
5. features/headshot_panels_3.png [1000,300,3200,1300]: render the XIII 2-3-panel inset strip (framed head close-ups, gutters, written noise) on headshot, not just a single "HEADSHOT!" burst; hold it long enough for capture.
6. full/M8_J6.png, M5_J8..J9, M4_J8..J9: give enemies a distinct outline/rim hue (e.g. warm red rim) and a lifted interior tone at night so they don't crush to the same black silhouette as the player.
7. full/M2_J* and full/M6_J* character feet/props: shadows detach and lack contact — add a cel-thresholded contact shadow/AO under feet and props, raise shadow-cascade resolution with filtering before the cel step.
8. full/M6_J8.png [1000,400,2400,1200] and full/M0_J7.png: muzzle fire casts no light — add a 1-2 frame small point light with a hard cel step plus a consistent inked muzzle star on every shot; add distance fog/haze bands to M3/M6/M10 skylines for depth. Then re-measure M2-M10 frame time cleanly (no screenshot writes).
