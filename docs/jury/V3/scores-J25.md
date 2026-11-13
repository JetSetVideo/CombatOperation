# Juror J25 — GRAPHIC SPECIALIST (rendering/lighting: cel shading, shadows, light pools, night exposure, enemy readability, flash, thermal, fog, AA, post-process)

Pixel probes: PIL on the central crop (15–85 % width, 18–78 % height, outside the HUD), Rec.709 luma 0–255, resized to 800×400.
Night frames (luma mean / p5–p95): M1_J2 93 / 32–146 · M4_J5 86 / 21–158 · M4_J9 54 / 18–114 · M5_J3 78 / 29–110 · M8_J7 75 / 18–102 · night_1 66 / 55–89 · night_2 66 / 40–95.
Day frames: M0_J7 149 / 41–197 · M6_J7 129 / 40–188 · M10_J8 103 / 40–179. No day frame clips (≤0.3 % of pixels have any channel ≥250).
Flash: flash_night_1 68 / 55–98 (0 % >240) → flash_night_2 248.5, 97.9 % of pixels >240 → flash_night_3 (0.9 s later) 202, 68.9 % still >240.

## Close-ups (≥ 6)
full/M5_J3.png region [1000,500,2200,1400]: heavy black contours with stair-stepping on diagonals and thin straps; flat brown posterised bands plus a halftone ground; NO lamp pool and NO cast shadow anywhere; luma p5–p95 only 29–110 — Run/Stand, p50 16.7 ms (INDEX), night level
full/M4_J5.png region [900,600,2300,1500]: lamp pool on teal halftone ground has a SMOOTH gradient falloff, not a cel step; hard black player shadow is present; no muzzle flash in the slot; enemy small, dark and partly behind cover, found only through the reticle — spread 0.85°, shots 8, body hits 0
features/night_2.png region [600,300,2600,1400]: soft, dithered lamp-pool edge; large translucent tan circles over the scene look like bokeh/lens-flare overlays, possibly the adaptation effect or possibly an artefact (possible misread); some banding in the dark gradient, mostly hidden by stipple — "step into lamp pool: light adaptation"
full/M0_J7.png region [1700,350,3000,1150]: ink weight is consistent on fence, walls and props; hard cel shadow terminator filled with hatching or dot screens; halftone sun and walls; slight broken or aliased edges at halftone boundaries; no enemy in the crop — J8 pan, p50 16.0 ms
full/M8_J6.png region [1000,450,2600,1350]: best combat read in the set. There is a tracer line, a white muzzle flash at both guns, black-inked brass casings and THUP / TAP TAP / PIOUU lettering, and the enemy silhouette reads against the pale-blue background. The floor grid shows clear moiré because the high-frequency lines are unfiltered — shots fired 43, hp 65
full/M10_J8.png region [300,250,1700,1100]: diagonal hatching, dot halftone and wavy-line overlays on flat walls; hard shadow edges. The hatching looks mechanical, like a screen-space overlay (a still can't confirm whether it swims); aliasing on thin outlines — J8 pan, p50 14.3 ms
features/thermal_2.png region [900,400,2400,1300]: three orange/yellow hot humanoids with sharp edges against a violet/magenta cold field; black ink kept around the hot figures and white linework on the set; grain plus faint scanlines — p50 9.2 ms
full/M1_J6.png region [900,400,2400,1300]: snowy courtyard with a warm soft glow on the fountain and lamp and only subtle ground illumination. The distant enemy is small and dark, readable only through the reticle and red marker. No flash in this slot; mild aliasing on snow dots and hatch — shots 21, body hits 1

## Per level
M0: art 4 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — clean hard cel shadows with hatch and halftone, no clipping (luma p95 197); enemy only visible with markers in J5/J7; fence/wire aliasing
M1: art 4 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 3 — good snow, window pools (J9) and fountain glow, but the night is lifted (0 % of pixels <16 luma), enemies are low-contrast in the dark, and ground-grid moiré shows; muzzle flash present in J6/J8
M2: art 4 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 2 — J2–J5 give warm Riviera light with hard shadows, but the run dies at t=12.8 s (hp 0) and J6–J9 are four MISSION FAILED screens, so there is nothing to judge for rendering after the first contact
M3: art 4 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 2 — bright, crisp, hard shadows; distant guards barely read (35 shots, 0 body hits); purple smoke plume in J9 is stylised but drowns the enemy read
M4: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — best night: lamp pools, long cast shadows, red-outlined enemies readable on the sheet (luma p5–p95 21–158); pools are smooth gradients rather than cel bands; at close range the enemy hides in the dark
M5: art 3 · readability 2 · craft 3 · atmosphere 2 · gameplay-feel 3 — flat sepia night with no lamp pools and no shadows in all 8 gameplay frames (M5_J3 p5–p95 29–110); the enemy near the reticle is barely readable; tracers are only two white dots
M6: art 4 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 2 — strong warm 70s haze, hard shadows and skyline fog; enemies are tiny distant silhouettes (19 shots, 0 body hits)
M7: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — foliage, haze, rain streaks in J9 (rain aliases) and a THUP inset on the hit; the green/brown palette keeps silhouettes legible
M8: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 4 — tracers, inked casings, lettering, red damage vignette as hp drops 100→52, city bloom in J9; floor-grid moiré is the main artefact
M9: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — cool cyan daylight works, but soft blob shadows break the hard-cel rule used elsewhere; the orange enemy reads against blue in J7; muzzle flash in J6 with slight bloom; 0 body hits
M10: art 4 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 3 — the richest hatching (hard shadows, BD alley), but the enemies who take hp from 100 to 37 only appear in the inset panel and never in the alley itself

## Features
features/night_1.png: 2 — legible white-ink silhouettes and warm glows, but the exposure is milky: p5–p95 is 55–89 luma (a 34-level spread), so there are no real blacks
features/night_2.png: 3 — the lamp pool reads, with the player shadow cast to the right, and red enemies with white outlines read; the pool is a soft gradient and the translucent circle overlays look unfinished (possible artefact)
features/flash_night_1.png: 3 — clean pre-flash baseline (luma 68, 0 % clipped), the same milky night as night_1
features/flash_night_2.png: 4 — a real whiteout (97.9 % of pixels >240) drawn as a comic burst with inked radial speed lines, exactly the BD flash; the HUD stays readable
features/flash_night_3.png: 2 — 0.9 s after the flash, 68.9 % of pixels are still clipped and the centre is still blown out, so recovery is too slow for play. INDEX labels flash_night_1–3 as "before flash", but frames 2–3 clearly show the flash, so the labels don't match
features/thermal_2.png: 4 — clear hot/cold split (orange figures on violet), ink kept, grain and scanlines; the HUD keeps its day palette and clashes slightly
features/thermal_1.png: — not viewed by vision (pixel stats only: luma 135, no clipping), so not scored
features/headshot_panels_1.png: 4 — three-panel XIII strip (face / PAF! / THUD) with legible inked lettering; the main scene stays readable; halftone moiré and jaggies in the scene
features/smoke_2.png: 3 — an inked, stylised cloud (not soft particles) that does hide the bot (only a "?" marker remains); flat and readable, no sorting artefacts seen
features/landmark_m4_1.png: 4 — strong noir harbour with caption box, screentone cliffs and warm dock lamps; the water light ovals are identical and tiled and don't line up with the lamps; aliasing on masts
features/landmark_m8_1.png: 4 — a half-lit tower with warm window decals, a HALCYON sign and an indigo sky that reads as 1988 LA; jaggies on thin verticals
other features (hands_weapons_*, grip_front_*, body_lineup_*, settings_screen_*, mission_intro_*, remaining landmark_*): not inspected — outside the rendering lens and over the call budget

## Overall
art: 4 — the ink, halftone, hatching and hard cel terminators hold across 11 places. Lamp pools are smooth gradients, M9 uses soft blob shadows, and the hatching looks screen-space rather than drawn
readability: 3 — the HUD, reticle and onomatopoeia read well and M4/M8 enemies read, but enemies are tiny or low-contrast in M1, M3, M5, M6 and M10 (0 body hits in M3, M6 and M9)
craft: 3 — no visible anti-aliasing on ink lines or thin geometry, floor-grid moiré (M1, M8), tiled water lights; no clipping in day frames (≤0.3 % of pixels clip)
atmosphere: 4 — eras and times of day are distinct (warm 1977 haze, snowy 1954 castle, 1988 tower at night); M5's flat, shadowless night is the outlier
gameplay-feel: 3 — the flash whiteout, tracers, inked casings and damage vignette promise impact, but M2 dies at 12.8 s and the flash takes more than 0.9 s to clear. FPS: INDEX means are 54–73 fps under a 92–98 % foreign GPU load; PERF's clean idle numbers (M0 5.4/8.5 ms, M1 6.5/7.7 ms p50/p95) suggest 60 FPS is met, but there are no clean numbers for M5/M8, the heaviest night levels by INDEX p50 (~17 ms)
VOTE: FAIL — the comic look is clearly there, but unfiltered ink and grid aliasing, the flat M5 night, the slow flash recovery and weak enemy reads at distance stop me from presenting this to the owner as finished.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M8_J6.png [1000,450,2600,1350] and full/M1_J2.png ground: kill the floor-grid moiré and ink jaggies. Run FXAA/SMAA (or 2× SSAA on the outline buffer) after the ink pass, and fade or mip the procedural grid lines with distance and grazing angle.
2. full/M5_J3.png [1000,500,2200,1400]: M5 has no light pools and no shadows (luma p5–p95 29–110). Add yard sodium lamps with cast shadows and 2–3 hard-banded pools so the night has a lit/unlit structure like M4.
3. Enemy readability at distance — full/M6_J5–J7 (whole centre), full/M3_J5–J7 centre, full/M4_J5.png [900,600,2300,1500]: give enemies a thicker ink rim and a bright flat fill or rim light that scales with distance and darkness, so they read without the reticle.
4. features/flash_night_3.png: 68.9 % of pixels are still >240 about 0.9 s after the burst. Shorten the whiteout decay to ~0.3–0.5 s and restore the scene from the edges inward. Also fix the INDEX labels ("before flash" on flash frames).
5. features/night_2.png [600,300,2600,1400]: remove the translucent tan circle overlays, or redraw them as inked rings; as soft bokeh they read as a post-process artefact in a BD frame.
6. Lamp pools in full/M4_J5.png [900,600,2300,1500] and features/night_2.png: quantise the point-light contribution into 2–3 hard cel bands with an optional ink or hatch edge, instead of the smooth gradient.
7. features/night_1.png centre: the night is milky (p5–p95 55–89 luma, 0 % below 16; same in M1_J2). Lower the night-adapted floor so silhouettes sit on real blacks, and keep the white-ink outlines for contrast.
8. full/M9_J2.png (player/props feet): replace the soft blob shadows with the hard cel shadows used in M0/M6/M10. Also in features/landmark_m4_1.png water: tie the light ovals to actual lamp positions instead of a tiled repeat.
