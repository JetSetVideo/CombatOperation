# Juror J26 — CINEMATOGRAPHER / DIRECTOR (third-person framing, composition, intros & landmark frames, sprint/ADS framing, film evocation)

Method: vision on all 11 sheets (1280 px copies), 2 grid composites (6 intro shots, 9 landmark shots, 640 px tiles), 6 whole-frame
reads on 1280 px copies (M1_J2, M4_J4, M6_J5, M7_J3, M8_J9, M9_J2, M10_J5) and the region close-ups below on full-res files.
Pixel probe (PIL, luma < 12 run from top/bottom edge at x = W/2 and W/4): every intro/landmark frame has 198 px black bars top and bottom
→ active picture 3200×1404 = **2.28:1** letterbox (all 15 frames identical). Vision size estimates (fraction of frame height) are
eyeballed by the model and may be off by ±10 %; reticle-vs-body claims from the sheets were re-checked on close-ups.

## Close-ups (≥ 6)
features/mission_intro_m1_3.png region [0,0,3200,1800]: guard in profile with rifle on a snowy, starry night, 2.28:1 bars, yellow caption "WERFEN, AUSTRIA. WINTER 1954. THE GUARDS WALK THE WALLS ALL NIGHT."; no player, no shoulder, no HUD — at t=8.0 s the "arc to the shoulder" has not started, so it's not in the captures — t=8.0s, intro p50 10.7 ms
features/mission_intro_m6_1.png region [0,0,1800,700]: hand-lettered yellow caption with black drop shadow "MARSEILLE. AUTUMN 1977. NOTRE-DAME WATCHES OVER THE DOCKS."; flat 2D clear-line drawing with halftone. The grid pass read the year as "1938", but the close-up reads 1977 (so the grid read was a misread) — t=3.5s
features/landmark_m4_1.png region [0,198,1800,1100]: ligne-claire panel, near-uniform black contour weight (little brush taper), flat fills + regular halftone dots, yellow windows, a dock lamp and a cabin glow; water reflections almost absent; caption "MONACO. SUMMER 1968. THE CALYPSO NERA, AT ANCHOR." — t=3.5s
full/M4_J4.png region [600,400,1800,1800]: sprinting figure with a white rim/outline, stride reads (one foot planted, one lifted), both hands empty at the hips: the pocket pistol can't be seen in the hands (possible misread for a small pistol). The whole-frame read shows radial speed lines at the frame edges; there are none on the body — Sprint/Stand, spread 21.02°
full/M6_J5.png region [700,450,2100,1250]: gold ring reticle with a centre dot and four brackets sits on the enemy's upper body behind a crate; white "THUP" lettering with a black outline; white muzzle flash on the enemy rifle; there is no tracer; wall with vertical slats + halftone. The aim camera visibly tightens versus the shoulder shot — Idle/Crouch, spread 0.60°, shots 14, hits 0
full/M9_J2.png region [1000,400,2200,1500]: reticle is a small white/orange vertical bar at screen centre on the façade, **clear of the body**; player offset left with the pistol hand pointing at the "…ENTRANCE" sign; rain streaks + hatching + halftone on the jacket. This disproves the sheet-level read "reticle blocked by body" — Idle/Stand, spread 3.12°
full/M8_J9.png (1280 copy, whole): the "look up" frame stays essentially level (sky/stars visible at the horizon, no real tilt). Player crouched left of centre with generous sky headroom; skyline tower with "HAL…" sign and a rooftop Christmas tree (Die Hard read is there); the reticle sits right of the body — hp 52, spread 6.34°
full/M10_J5.png (1280 copy, whole): XIII inset on the upper-left wall, two panels "PAF!" / "THUD"; crouched player ≈70–75 % of the frame height blocks much of the alley, and the enemy behind cover is small mid-distance. No clear aim tighten here; the reticle/HUD weren't detected at 1280 px, which is a possible misread — hp 37, spread 5.70°, body hits 4
full/M7_J3.png (1280 copy, whole): sprint, player left ≈0.75 frame height, ≈18 % headroom; the 5.56 rifle can't be seen in the hands while sprinting; there is no FOV kick and no speed lines (only the "TAP TAP" footstep lettering); no reticle during the sprint (correct); the "FINCA SAN… CAFÉ" sign is cropped at the right edge — Sprint/Stand, spread 12.84°

## Per level
M0: art 3 · readability 3 · craft 3 · atmosphere 2 · gameplay-feel 3 — clean shoulder framing and reticle clear of the body in all 8 gameplay frames, but the proving ground is the weakest set (water tower, no iconic film image) and the threat is small or missing in most frames.
M1: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — best mood: moonlit snow, warm sodium pools, alarm red. Where Eagles Dare comes across. Player well placed with headroom and planted feet (J2), but on the sheet the reticle may be covered in J5/J8 (possible misread), and enemies are only tiny or in an inset when firing (shots 21, hits 1).
M2: art 4 · readability 3 · craft 2 · atmosphere 4 · gameplay-feel 2 — the Riviera pastel dusk and red dress read To Catch a Thief, but the agent is KIA by t=12.8 s (hp 0), so J6–J9 are 4 identical MISSION FAILED cards: no pan, no look-up, the level's camera language is unjudgeable.
M3: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — bright Caribbean daylight. The sheet read the framing as centred in all frames, so less shoulder offset than other levels. The radar-dish landmark is fictional, and the Dr. No echo is only generic. 35 shots, 0 hits, and the threat is mostly off-frame.
M4: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — best gameplay staging: an enemy is in shot in 8/8 gameplay frames, low horizon, masts and lamps frame the action, teal night + red alarm. Sprint has edge speed lines, but the weapon isn't seen in the hands (J4).
M5: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — sodium-amber rail yard with haze, good Cold-War grain. Generic yard, with no iconic image in the landmark. Sheet flagged the reticle over the body in J2/J5/J8; not confirmed on close-up (the same claim was false for M9_J2).
M6: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 4 — the reference shot of the build: the aim camera tightens, the reticle lands on the enemy behind cover, with "THUP" and muzzle flash (spread 0.60°). Golden 70s docks give a French Connection read. The aim frame leaves a big empty centre between a large player on the right and a small target on the left.
M7: art 3 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 3 — player dead-centre in all 8 frames (static, no thirds), the rifle disappears during sprint (J3), the café sign is cropped; rain + a Predator/Commando jungle are present, but the composition is flat.
M8: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — blue night interiors, red alarm, and the rooftop Christmas tree + tower are a clear Die Hard nod. The J9 "look up" doesn't tilt, and the player hops left/centre/right third across frames with no visible motivation.
M9: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — neon rain gives a strong Hard Boiled mood and the reticle is verified clear of the body. Player at ≈83 % of frame height in J2 (vision estimate) dominates the left half, and there is no threat in the idle shot.
M10: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — harsh-sun medina, deep one-point alleys, horizon on the upper third as designed, and a working XIII inset (PAF!/THUD). The large crouched player hides the alley and the enemy during the firefight (hp 37).

## Features
features/mission_intro_m1_1.png: 4 — wide snowbound castle under the moon with pines, 2.28:1 bars, caption "SCHLOSS KRAEHENFELS HOLDS THE RIDGE"; a real establishing shot.
features/mission_intro_m1_2.png: 4 — the cable-car line over the valley: the set piece of the film, staged with strong verticals. It's a great second shot.
features/mission_intro_m1_3.png: 3 — guard silhouette on the wall, good mood, but at t=8.0 s there is still no player and no arc to the shoulder: the captures don't show the hand-off to gameplay.
features/mission_intro_m6_1.png: 4 — Notre-Dame-de-la-Garde over the docks, hand-lettered "MARSEILLE. AUTUMN 1977." caption, clean layering.
features/mission_intro_m6_2.png: 3 — rifleman by a container wall, flat and centred, the weakest staging of the six intro shots.
features/mission_intro_m6_3.png: 3 — guard at the wharf edge with the caption "WHARF HEIGHT" (possible misread). The horizon composition is plain and there's no shoulder arc.
features/landmark_m0_1.png: 2 — water tower and targets; generic and desolate, so it establishes nothing a player would remember.
features/landmark_m2_1.png: 3 — villa and pool terraces above the sea; pleasant, but generic Riviera.
features/landmark_m3_1.png: 3 — big radio dish; reads as a 60s spy lair, with a low horizon and good diagonal.
features/landmark_m4_1.png: 4 — Monaco harbour, the Calypso Nera at anchor, lit windows; clean BD panel (uniform line weight, few reflections).
features/landmark_m5_1.png: 2 — flat rail yard with overhead wires and a low horizon; no focal point.
features/landmark_m7_1.png: 3 — rain canopy over the compound, nice foreground layering, no iconic image.
features/landmark_m8_1.png: 3 — lone tower against the city grid; neo-noir mood. It needs the Nakatomi-style low-angle hero shot.
features/landmark_m9_1.png: 4 — Hong Kong neon sign, flags and rain; instantly readable 1997, the strongest landmark.
features/landmark_m10_1.png: 3 — minaret and rooftops, serene travelogue, but too much empty sky and too little Bourne tension.
(Thermal, night, flash, headshot, hands, grip, settings, body and smoke features are outside my camera lens and not scored here.)

## Overall
art: 4 — a consistent hand-drawn BD language in-game and in the intros: ink contours, halftone, hatching, rain streaks, hand-lettered yellow captions. The line weight is too uniform (no brush taper) to reach XIII level.
readability: 3 — the reticle stays clear of the body (verified on M9_J2, and on all M0 frames on the sheet), but the avatar is oversized (≈60–83 % of frame height, vision estimates), so it eats the half of the frame where the threat should be. Enemies are rarely in shot during "return fire" (only M4 and M6 are reliable).
craft: 3 — headroom and planted feet are fine. Weapons vanish from the hands on sprint (M4_J4, M7_J3), the J9 "look up" doesn't tilt (M8_J9), the player jumps between thirds with no motivation, and M2 ends in 4 death cards.
atmosphere: 4 — the 2.28:1 letterboxed intros with dated captions and the per-level palettes (snow/sodium, Riviera pastel, Monaco teal, HK neon rain, Tangier sun) carry real film evocation. M0, M5 and M7 are generic.
gameplay-feel: 3 — M6_J5's aim tighten + reticle on target + "THUP" is the right grammar, but it isn't consistent (M10_J5 no tighten). Sprint has no FOV kick and speed lines only in M4. The clean perf (PERF.md: 5.4–8.5 ms p95 idle) isn't a concern; the INDEX p50 up to 23.5 ms is capture load.
VOTE: FAIL — the art direction and intros are the comic-book film the owner asked for, but the in-game camera (oversized avatar, threat out of shot, no look-up tilt, weaponless sprint, no visible arc from intro to shoulder) isn't an "intelligent camera" yet.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M9_J2.png, full/M10_J5.png, full/M1_J2.png (player body, left half): pull the shoulder camera back / widen the FOV so the avatar is ≈45–55 % of frame height (now ≈70–83 %), keeping the head at the upper-third line, so the alley and the threat open up on the right.
2. full/M10_J5.png and full/M1_J5–J6 (return-fire frames): on aim, frame the target. Bias the yaw so the nearest engaged enemy sits between the reticle and the right third, and apply the M6_J5 tighten in every level (M10_J5 shows none).
3. features/mission_intro_m1_3.png and mission_intro_m6_3.png (shot 3): the captures end on the guard panel at t=8.0 s. Make the final shot a visible in-engine arc from the landmark to the over-shoulder start pose (with the 2.28:1 bars opening to 16:9) so the intro hands off to play.
4. full/M4_J4.png [600,400,1800,1800] and full/M7_J3.png (player hands): keep the weapon in the hands during sprint (low-ready/port arms). Right now both hands are empty.
5. full/M7_J3.png and the M3/M5 sprint frames (frame edges): give every sprint the same cue: +6–8° FOV kick, a slight camera drop and the edge speed lines M4_J4 already has, so sprint reads in a still frame.
6. full/M8_J9.png (whole frame): the J9 "look up" must tilt the camera up (pitch ≥ 20°) and recompose with the player low in the frame. Right now it stays level and the skyline shot is accidental.
7. full/M8_J2–J9, M9_J2–J9, M10_J2–J9 (player position): stop the player hopping between the left, centre and right thirds. Lock one shoulder (left-of-centre) and only swap shoulders on an explicit cover/wall event, with an eased transition.
8. features/landmark_m0_1.png, landmark_m5_1.png (whole panel): replace the generic establishing shots with one iconic focal image per level (e.g. M5: a lit signal gantry over a train under searchlights), and add brush taper to the contour lines on all landmark panels (landmark_m4_1 [0,198,1800,1100] shows near-uniform line weight).
