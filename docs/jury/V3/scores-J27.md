# Juror J27 — GAME DESIGNER + CONTROLLER specialist (readability of play, reticle as stability indicator, HUD hierarchy, hit/miss/damage feedback, stealth readability, settings/keybinding UX)

## Close-ups (≥ 6)
M4_J5.png region [1300,350,1900,850]: ADS reticle = white ring + centre dot + 4 short ticks, black outline, small gap between ring and ticks; reads well on the dark dotted ground. Sits on the upper third, horizontally centred. — Idle/Crouch aiming, spread 0.85°, 8 shots / 0 hits
M4_J5.png region [1300,650,1900,1150]: true screen centre is just floor; no reticle here. Confirms that the aim point sits on the upper third (cinematic framing). — spread 0.85°
M1_J4.png region [1200,250,2000,900]: no reticle while sprinting. Snow particles, the castle gate and a small orange enemy far away are readable. Hiding the reticle is fine, but nothing replaces it (no collapsed or greyed mark). — Sprint/Stand, spread 20.82°
M0_J2.png region [1350,700,1850,1200]: the hip reticle is a single red dash with a white/dark outline. No ring and no ticks. Pixel probe (R>200,G<70,B<70): 250 px, bbox 5×50 px at (1612,944). In M0_J3 it is exactly 250 px / 5×50 px at (1571,1161). The mark is the same size at both spreads, so the hip reticle does not show stability. — Run spread 10.44° vs Sprint spread 15.33°
M0_J4.png region [0,1300,1000,1800]: stealth panel = SEEN (yellow, about 35%), NOISE (blue, about 10%), ALERT (empty), HEALTH (red, full, "100"). Off-white comic panel with a black border; you can read it at a glance. The HEALTH number is the weakest element. — Sneak/Crouch, hp 100
M8_J4.png region [2500,0,3200,650]: radar is a halftone disc with dashed range rings. Player arrow is purple; the enemy blip is pink with a pale facing/vision cone; objective diamonds are cyan. It stays legible on the dark tower interior. This is a good stealth tool. — Sneak/Crouch, bots alive 12
M10_J5.png region [0,1250,1100,1800]: no HUD at all (no health, stealth bars or ammo) while the XIII strip is on screen. Pixel probe (share of near-black ink): bottom-left panel 0.000 and radar corner 0.001 on M10_J5, versus 0.106 / 0.055 on M10_J4 and 0.100 / 0.056 on M10_J6. M1_J5 (THUD inset) is also 0.000 / 0.000. — hp 37 at this frame, so health disappears exactly when it matters

## Per level
M0: art 4 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — clean HUD hierarchy (objective, radar, stealth, ammo), BANG! words and impact marks; 4 body hits on 19 shots. The hip reticle is a fixed dash that ignores the 10–15° spread.
M1: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — night castle reads well and the THUD inset fires on a hit, but the whole HUD vanishes under the inset (J5). Enemies are tiny or absent in most frames; 2 hits on 32 shots.
M2: art 4 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 2 — in J5 the enemy shows a clear red "!" but the player stands in the open with no readable cover. hp goes from 100 to 0 between t=10.4 s and 12.8 s with no damage indicator in J5. 4 of 9 frames are the MISSION FAILED / K.I.A. screen.
M3: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — cover (sandbags, crates, radar dish) and the enemy alert ("WHO?", ALARM RAISED) read well, and tracers show the misses. But 35 shots for 0 body hits gives the silenced .22 no tactile payoff.
M4: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — best stealth readability: red enemy silhouettes, "?" then "!" alert states, ring reticle on target, BAM! on fire. 1 hit on 17 shots.
M5: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — I could not pick out an enemy in any frame, yet J6 logs 5 body hits, so the action happens off-read. The alarm word is legible (exact text is a possible misread). The rail-yard signage sells the place.
M6: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 2 — white comic impact star in J5. Vision found no reticle in several idle frames (possible misread). 0 hits on 19 revolver shots, so impact feedback goes unrewarded.
M7: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 4 — best combat frame of the round (J5): hit-marker ticks on the reticle, WHAK!/DOWN! in-world, RAF!/THUD strip that leaves the objective alone, 4 hits on 7 shots. The camo enemy blends into the jungle.
M8: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — the only level with full damage feedback: red vignette plus a top-centre directional triangle, legible HEALTH 65 and a cyan reticle sitting on the enemy. 3 hits on 54 shots is low.
M9: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 2 — enemies behind cars and crates are readable and the tracers show. 0 hits on 13 shots, and no reticle was found in J8/J9 (possible misread).
M10: art 4 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 3 — the PAF!/THUD strip lands, but the HUD is hidden at hp 37 (measured above). Vision read health 35→15 while INDEX says 37→74, so the health read is a possible misread. The reticle is absent in most frames.

## Features
settings_screen_1.png: 4 — tabs CONTROLS / MOUSE & PAD / VIDEO are clear; the "PRESS A KEY FOR RELOAD" modal is high-contrast with ESC CANCELS / DEL CLEARS. Against it: the capture was opened with pad A but only keyboard cancels are shown; there is no dim behind the modal, which hides rows; the table is dense.
settings_screen_2.png: 4 — a model swap prompt: "F IS USED BY INTERACT — SWAP? F→RELOAD, R→INTERACT", with A/ENTER = SWAP and B/ESC = CANCEL. It names both actions and both keys. Against it: the INTERACT row is not highlighted, the background is not dimmed, the message is duplicated in the status line, and a column header is clipped ("MOUS").
settings_screen_3.png: 4 — the MOUSE & PAD tab is clearly selected and the focused MOUSE AIM MULTIPLIER row is highlighted at x0.80 (the 0.70→0.80 step is confirmed). It offers dead zones, a response curve with a graph, and LB/RB TABS / B BACK pad hints. The bottom hint text is very small.
headshot_panels_1.png: 4 — a real XIII move: a 3-panel strip top-left with PAF! and THUD that stays clear of the reticle. There is no hit marker on the main reticle, and in-game the same strip hides the HUD (see M10_J5 / M1_J5).
thermal_2.png: 3 — hot bots read instantly against the cold purple and the HUD stays legible. The player is the same hot yellow as the enemies, so only the radar arrow tells you which figure is you.
(Other feature files were not inspected under my call budget; no score.)

## Overall
art: 4 — consistent ink outlines, halftone radar, comic HUD panels and lettering; it reads as BD across all 11 levels.
readability: 3 — the stealth panel, alert icons, radar cones and the settings UI are good. Against that: the HUD vanishes during strips, enemies are lost in jungle and night (M5, M7), and the hip reticle is a fixed dash.
craft: 3 — the UI is solid (settings is near ship quality), but the run shows rough edges: a death screen 2.4 s after first contact (M2), and the reticle is missing in many frames.
atmosphere: 4 — every level has a distinct place, era and time of day, and night/thermal/rain all read.
gameplay-feel: 3 — ADS reticle tightening (0.6–1° vs 10–21° moving), comic impact words and the M7/M8 feedback promise a tactile shooter. But damage direction is missing in most levels and hit rates are low (M3 0/35, M6 0/19, M9 0/13), so the frames rarely show impact landing.
VOTE: FAIL — the comic presentation and settings screen are there, but the reticle does not yet show stability outside ADS and the HUD disappears mid-fight, so I would not show the owner this as the responsive shooter he asked for today.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. M0_J2 / M0_J3 region [1350,700,1850,1200]: replace the fixed 5×50 px red hip dash with the ADS-style ring + ticks from M4_J5 [1300,350,1900,850], with tick distance driven by spread (10.44° walk, 15.33° sprint, 0.85° ADS). On sprint (M1_J4 [1200,250,2000,900]) show a collapsed or greyed reticle instead of nothing.
2. M10_J5 and M1_J5, bottom-left [0,1250,1100,1800] and radar [2500,0,3200,650]: never hide health/ammo/radar while the XIII strip is up (measured ink 0.000 vs 0.10 baseline). Keep the strip in its top-left box and leave the HUD on.
3. M2_J5 → M2_J6 (hp 100→0 in 2.4 s): make the M8_J5 damage kit (red vignette + top-centre directional triangle) universal and add a low-health pulse on the bottom-left panel. Also review damage scaling for the pocket-pistol level so first contact is not a death screen.
4. M10_J5–J9 bottom-left HEALTH panel: at or below 40 hp, pulse the health bar and number and add a "HIT!" lettering flash. A single red number at the same weight as the stealth bars is not enough.
5. M7_J5 centre (enemy against foliage) and M5_J6 (5 hits, no readable enemy): give enemies a stronger ink rim or a light colour-key outline and keep the "!"/"?" alert glyph over them in combat as well as in stealth, as M4 does.
6. M3_J5–J7, M6_J5–J7, M9_J5–J9 (0 hits on 35/19/13 shots): add a distinct miss read (dust puff + small "PTANG" lettering) vs the hit marker seen only in M7_J5, and check that the scripted aim actually lands. Players need to tell a miss from a hit at a glance.
7. settings_screen_1.png capture modal: show "B / ESC CANCELS · Y / DEL CLEARS" when capture was opened from the pad, and dim the table behind modals. In settings_screen_2.png also highlight the INTERACT row that loses F and fix the clipped "MOUS" header.
8. thermal_2.png foreground figure: tint or outline the player differently (e.g. cyan ink) in thermal so you are not the same hot yellow as the bots.
