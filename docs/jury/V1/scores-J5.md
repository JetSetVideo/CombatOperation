# Juror J5 — GRAPHIC SPECIALIST (rendering/lighting)
## Close-ups (≥ 6)
full/M1_J9.png region [800,300,2400,1200]: crisp uniform black ink contours; ground light pool is a large oval with soft radial falloff rendered through a dot/dither pattern, but no lamp is visible as its source; no halo against the sky; stars are square pixels — frame p50 41.1 ms / p95 55.8 ms (M1 run fps_mean 49.5)
full/M0_J9.png region [1600,400,3000,1300]: halftone dot grid on the grey wedge is the same size everywhere, with no perspective scaling. It reads as a flat screen-space overlay clipped to the surface, so it will slide during the pan this frame is meant to show; clear stair-stepping on diagonal edges; faint horizontal banding on flat areas; no cast shadows in view — pan frame, p50 5.9 ms
full/M8_J5.png region [600,300,2600,1500]: roughly 90–95 % of the crop is near-black. Only the player's silhouette can be read and the ground cannot; no light pools, window lights or neon in this 1988 tower plaza; jaggies on the ALARM! burst lettering and on outlines — Sprint, p50 31.4→14.0 ms, p95 16.3 ms
full/M10_J4.png region [1000,500,2200,1800]: hard diagonal sun shadow from the alley wall, both feet planted with a contact shadow, 2 cel tone bands on the body, mostly even outlines; halftone dots on the left wall and diagonal hatching on the right foreground; slight fringe and jaggies on wall edges; red marker bars float on walls/sky (probably objective markers, possible misread) — Run, spread 8.99°, p50 6.1 ms
full/M2_J5.png region [400,200,2800,1600]: clear horizontal banding in the salmon sky gradient; a floating beige quad sits in the sky above the player (possibly a sun/moon billboard, possible misread); small soft shadow under the feet; aliasing on the character and wall edges — Sprint, p95 79.2 ms
full/M9_J9.png region [0,200,1800,1300]: distance fog is a flat grey wash with no depth, not atmosphere; ordered/checkerboard dithering on walls, floor and shadows; no lamps, windows or floor pools in a "rain on the glass atrium"; faint contact blobs under NPCs but none under the player — p50 8.1 ms
full/M4_J3.png region [600,300,2600,1500]: no shaped lamp pools on the quay; a single yellow vertical reflection strip; low-contrast player silhouette that reads only by its outline; crosshatch/dot texture in the shadows; strong jaggies on poles and buildings — p50 18.0 ms / p95 23.4 ms (M4 fps_mean 42.7)
full/M6_J8.png region [800,400,2600,1700]: clean blocky sun shadows with no acne and no peter-panning (player shadow attached to the feet); orange tracer dashes but no muzzle flash and no impact sparks; no damage vignette although hp is 42 — hp 42, spread 6.87°, p50 6.0 ms
full/M7_J8.png region [1600,0,3200,1100]: "BRRRAP!" lettering is legible in a comic font (more typeset than hand-lettered); no inset panel in this crop; no muzzle flash/particles; no jungle haze or light shafts here — shots fired 32, body hits 1

## Per level
M0: art 3 · readability 4 · craft 3 · atmosphere 2 · gameplay-feel 3 — clean high-key day range with outlines and blob/cast shadows, but the halftone is screen-space, jaggies are everywhere, there is no fog and the light is flat; 148 fps
M1: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 2 — best night: readable blue night, dithered lamp pools, outlines hold; but fps_mean 49.5 and the J9 pan p50 is 41 ms, so it misses 60 FPS
M2: art 3 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 3 — pink 1959 sky shows visible gradient banding, a stray beige quad in the sky (possible misread) and aliasing; J5 p95 79 ms hitch
M3: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — saturated tropical daylight with soft cast shadows reads well; no hatching and little depth/fog; J3 p95 96.8 ms
M4: art 2 · readability 2 · craft 2 · atmosphere 2 · gameplay-feel 2 — night harbour without real quay lamp pools and only one reflection strip; player is a dark silhouette; fps_mean 42.7, J5 p95 155 ms
M5: art 2 · readability 3 · craft 2 · atmosphere 2 · gameplay-feel 2 — night rail yard is readable but lit only by muzzle sparks: no sodium lamps, pools or fog; flat shading; fps_mean 52.6, J4 p95 292 ms
M6: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — clean hard sun shadows with no acne and warm haze; but no muzzle flash and no damage tint at hp 42; steady 6 ms
M7: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — overcast jungle with grey distance fog and comic SFX; flat foliage with no dappled light or shafts
M8: art 2 · readability 1 · craft 2 · atmosphere 2 · gameplay-feel 3 — crushed exposure (~90–95 % near-black in J5) with no window or neon light in a 1988 tower plaza; headshot insets do appear in J7–J9; fps_mean 64.9 but p95 19 ms
M9: art 2 · readability 3 · craft 2 · atmosphere 2 · gameplay-feel 3 — flat grey fog wash, checkerboard dithering, no light sources in the atrium, no shadow under the player
M10: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — strongest daylight: hard sun shadows, contact shadow, halftone walls; jaggies and floating red marker bars

## Features
features/thermal_2.png: 4 — hot bots in yellow-orange against a purple cold field are readable; ink lines and HUD survive; fine grain/scanlines; world-space objective markers stay white (not thermal-coloured)
features/night_1.png: 1 — meant to show "dark field, eye night-adapted", but the captured frame is the briefing dossier (labelled "Summer – Day Clear"). Night adaptation is not shown at all
features/night_2.png: 2 — real night, but blacks are crushed/clipped; the wall-lamp pool has soft falloff but is small and does not reach the player, so the "fast light adaptation" can't be seen; slight gradient banding
features/flash_night_2.png: 1 — gameplay at night with no flash, no bloom and no white-out (INDEX itself labels it "before flash")
features/flash_night_3.png: 1 — same: still mostly dark with no white-out, so the flash feature is not shown anywhere in this set (its p95 of 80.3 ms hints that something fired off-frame)
features/headshot_panels_3.png: 4 — two clear XIII-style insets (KRAK!, BLAM!) with legible comic lettering and tracer dashes; no muzzle flash, impact sparks or reticle visible
features/smoke_2.png: 3 — outlined comic smoke puffs fit the style, but they are unlit and the cloud does not occlude the bot as the test intends
features/mission_intro_m1_2.png: 1 — not a fly-over and no castle silhouette, just a block bunker; weak moonlight, no volumetrics, red debug-like rectangles
(other feature files not inspected by this juror)

## Overall
art: 3 — ink outlines and tone bands are real, but the hatching/halftone is a screen-space overlay that slides with the camera, not drawn on surfaces; tones are 2-band and flat, and no volumetric light was seen anywhere
readability: 3 — HUD and daylight scenes read well; night is inconsistent (M1 good, M8 ~90–95 % black, M4 a silhouette soup)
craft: 2 — jaggies on every edge even at 3200×1800, sky banding (M2), a stray sky quad (M2, possible misread), floating marker bars, no damage vignette
atmosphere: 2 — fog is either missing or a flat grey wash (M9); night levels have almost no motivated light sources (lamps, windows, neon, sodium); no light shafts; the flash and intro fly-over captures are missing
gameplay-feel: 2 — there are tracers and comic SFX, but no muzzle flash or impact sparks in the close-ups; 60 FPS is missed on 3 of 4 night levels (M1 49.5, M4 42.7, M5 52.6 fps_mean) with 150–290 ms p95 hitches
VOTE: FAIL — the comic line work is a start, but night lighting, flash, volumetrics and anti-aliasing are not at the level of "the comic-book shooter you asked for", and the night levels drop below 60 FPS.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M8_J5.png [600,300,2600,1500] and features/night_2.png: raise the night exposure floor and add motivated light (lit tower windows, plaza neon, a moon rim light) so the ground and enemies read at night; target well under 50 % near-black.
2. features/flash_night_1..3.png: recapture with the flash actually firing inside the window (white-out peak plus a recovery frame), and make the white-out a comic paper-white burst with ink lines; today no frame shows the flash.
3. full/M0_J9.png [1600,400,3000,1300]: anchor the halftone/hatching in world or object space (triplanar or UV, scaled with distance) so it stops sliding during camera pans.
4. M1/M4/M5 run summaries (fps_mean 49.5 / 42.7 / 52.6; M5_J4 p95 292 ms, M4_J5 p95 155 ms): profile night lighting/shadow cost and cap lights per view to get back to 60 FPS on night levels.
5. full/M4_J3.png [600,300,2600,1500] and M5 sheet: add quay/yard lamps with shaped pools, water reflections and a light volumetric cone (a stylised god-ray or ink-edged beam), which the brief asks for.
6. All full frames (e.g. M0_J9 diagonal edges, M8_J5 ALARM! lettering): add edge anti-aliasing (FXAA/SMAA after the outline pass) and render the stars as round dots instead of square pixels.
7. full/M9_J9.png [0,200,1800,1300] and full/M2_J5.png sky: replace the flat grey fog with height/depth fog tinted to the scene, and dither the sky gradient to remove banding; check what the floating beige quad in the M2 sky is.
8. full/M6_J8.png [800,400,2600,1700] and full/M7_J8.png: add a muzzle-flash sprite with a short point light, impact sparks/dust, and a damage edge vignette at low hp (hp 42 shows nothing); also recapture features/night_1.png and mission_intro_m1_2.png after the briefing so the night adaptation and the castle fly-over can actually be judged.
