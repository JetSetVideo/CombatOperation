# Juror J7 — game designer + controller specialist (readability of play, reticle-as-stability, HUD hierarchy, hit feedback, stealth readability, control promise, settings/keybinding)

## Close-ups (≥ 6)
full/M0_J7.png region [1200,500,2000,1300]: tight circular reticle (white ring, black outline, centre dot, four short inner ticks) sits on the enemy; red tracer streak goes through it; the only hit text is a plain "LOWER ARM L" label under the target, which looks like debug text, not a comic hit word — spread 1.08°, shots 29, body hits 3
full/M0_J5.png region [1000,300,2200,1500]: while sprinting the reticle opens into four widely spaced red bars with a large empty centre, so the stability read is clear; the player is mid-stride, the rifle is slung across the back and a small weapon is in the right hand; a "TAP TAP" footstep word by the boot works as a noise cue; there are no speed lines — spread 18.48° (vs 1.08° in M0_J7), Sprint/Stand
full/M8_J4.png region [900,400,2300,1600]: near-black night frame; the player is a dark silhouette with no rim light or light ink edge and blends into the background; four pink bars around the centre are most likely the spread reticle (possible misread); no enemy readable — spread 12.91°, Run/Stand, fps_mean 64.9
full/M9_J5.png region [0,1300,1000,1800]: bottom-left stealth/health block on a cream card: SEEN (orange, about full), NOISE (blue, about ¾), ALERT (teal, about full) bars, "HEALTH 100 (CAP 100, 0 REGEN)"; high contrast, uppercase, legible; the bars have no numbers — hp 100, shots 3
full/M4_J7.png region [2500,0,3200,650]: radar is a beige disc with a thick black ring, range rings and a blue player arrow; 3 red enemy arrows sit in light-blue halos (detection/noise rings); there is one pink detection blob and yellow diamond objective markers on the edge; no north marker; reads well against the night scene — bots alive 12, shots 10, hits 0
full/M8_J9.png region [1600,0,3200,1100]: 2 XIII-style inset panels with white-and-black ink borders; the bottom one is a clear close-up of an enemy face, the top one is darker; the sound words are cyan italic caps "KRAK!" and "BLAM!"; the panels do not cover the radar — body hits 6, bots alive 10
full/M10_J6.png region [2200,1300,3200,1800]: weapon card reads "ADS CROUCH / 9MM SERVICE PISTOL / 9 / 45 / READY - slot 2"; stance and aim state are written out; ammo is shown once here (the duplicate-ammo note from the sheet pass is a possible misread) — spread 0.82°, hits 1
full/M5_J3.png region [1000,400,2200,1400]: night rail yard; the player is a flat dark silhouette with an ink outline but no rim light; wagons and walls show only as outlined edges with flat dark fills and almost no hatching; lamp windows are pale rectangles; one tiny enemy sits far down the tracks — frame p50 16.0 ms / p95 25.0 ms

## Per level
M0: art 3 · readability 4 · craft 3 · atmosphere 2 · gameplay-feel 4 — Day range reads cleanly: the reticle visibly goes from 18.48° (sprint) to 1.08° (aim), and the "!" marks and ALARM starburst are clear; the setting is a generic test range; 148.8 fps mean; only 4 hits from 44 shots.
M1: art 3 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 2 — Night castle has mood, but enemies read poorly in J6–J8 even with the BLAM words; fps_mean 49.5 and p95 37.2 ms (J9 p95 55.8 ms) break the 60 FPS promise.
M2: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 2 — BLAM!/POW! words fire, but 11 shots give 0 body hits, so you never see a hit confirmed; possible floating white square above the player in J5 (possible misread); ms_max 978.8 ms.
M3: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — Clear HUD corners and KRAK!/BAM! inset panels; the ALARM in J5 appears with no enemy on screen, so the cause is unclear; 2 hits from 31 shots.
M4: art 3 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 2 — Dark port; the radar and ?/! marks carry the stealth read better than the scene; fps_mean 42.7 and p99 149.8 ms (J4/J5 p95 145/155 ms while walking and sprinting); 0 hits from 14 shots.
M5: art 3 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 2 — Too dark: enemies only become readable once marked (J9); 0 hits from 26 shots; J4 p95 292 ms during walk; fps_mean 52.6.
M6: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 4 — The best damage loop: red vignette as hp falls 100→82→42, BUDDA!/BANG!/THUP words, "!" marks; 161 fps mean.
M7: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — In the jungle, enemies show up mainly as red "!" marks rather than bodies; KLANG!/BAM! panels appear; 1 hit from 41 shots; 153.9 fps.
M8: art 3 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 3 — The player is nearly invisible at night (J4 close-up), but the inset panels in J7–J9 are the clearest in the build; 6 hits and 2 kills; fps_mean 64.9 with p95 19.2 ms, which is borderline.
M9: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 4 — Stealth readability done right: !/? over enemies, red radar dots, SEEN/NOISE/ALERT bars, KRANG!/BUM! panels; 145.3 fps.
M10: art 3 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 4 — The medina has a sense of place; 4 hits and 2 kills give real payoff, but the stacked BLAM! starburst plus insets in J6–J7 cluttered the radar/centre on the sheet (possible misread); 131.4 fps.

## Features
features/settings_screen_1.png: 4 — Full rebinding table (ACTION / KEY 1 / KEY 2 / PAD) with a QWERTY/AZERTY label toggle, clear focus highlight, "--" for unbound, and keyboard plus pad help in the footer. Nits: WEAPON 1–5 and PREV WEAPON have no pad binding, and harness strings such as "LAYOUT AZERTY FROM CO_INPUT_TEST" and "DEFAULTS (SCRIPTED RUN)" are visible.
features/settings_screen_2.png: 4 — The pad capture prompt "PRESS A KEY, MOUSE BUTTON OR WHEEL FOR RELOAD" is shown on the highlighted RELOAD row and is legible.
features/settings_screen_3.png: 4 — Pro-grade pad tuning: stick look speed 185°/s, aim multiplier, dead zones of 12/15/95 %, response curve with an exponent and a live curve graph, trigger threshold, hold/toggle options; the conflict note "F -> RELOAD (moved from INTERACT – now unbound there)" is good. Values change with −/+ buttons rather than sliders, and the footer text is small.
features/thermal_2.png: 4 — Hot yellow/orange bodies against a cold purple world make targets instantly readable; it stays stylised and the HUD stays legible; no on-screen THERMAL mode label (possible misread).
features/thermal_1.png: 1 — Byte-identical to night_1.png (md5 66e9cb67…), so the labelled "normal view of bot" in daylight is not what the file shows; a capture error, not judgeable.
features/night_1.png / night_2.png: 2 — The lamp pool is not a hard-edged comic light shape and the player stays a dark blob; light adaptation cannot be read.
features/flash_night_1/2/3.png: 2 — No comic flash (white burst or rays) visible in any of the three, and all three are labelled "before flash" in INDEX; probably a capture-timing problem, but either way the flash is not shown.
features/smoke_2.png: 3 — The cloud has an ink outline and reads as a volume, but the enemy is still partly visible at its edge, so occlusion is incomplete.
features/headshot_panels_2.png: 4 — The reticle is tight (1.44°) and sits on the enemy's head.
features/headshot_panels_3.png: 3 — The KRAK!/BLAM! inset panels look right (hand-drawn style, head close-up), but they appear with shots fired 0 while the rifle is still slung in DRAW (0.69 s of 1.14 s), so the panels are not tied to an actual shot.
features/hands_weapons_2.png / hands_weapons_3.png: 4 — Rifle and shotgun both held two-handed and seated in the hands, feet on the ground, inked; "STEADY" is written on the weapon card.
features/grip_front_2.png / grip_front_3.png: 4 — Rifle ADS and two-hand pistol cup grip are believable with no float; spread 0.56° / 0.94°.
features/body_lineup_2.png: 4 — The bot is inked and cel-shaded, with a simple face and feet planted.
features/mission_intro_m1_2.png: 4 — Readable caption card "1954 | WERFEN CASTLE … ALONG THE CABLE LINE" (possible misread of exact words).
Not inspected by this juror: hands_weapons_1/4, grip_front_1, body_lineup_1, mission_intro_m1_1/3, smoke_1, headshot_panels_1.

## Overall
art: 3 — Consistent ink outlines, flat tones and comic lettering, but the scenes are mostly flat fills with little hatching or brush texture, and the night levels collapse into dark flats.
readability: 3 — HUD hierarchy is strong: objectives top-left, radar top-right, stealth/health bottom-left, weapon bottom-right, all on high-contrast cream cards. Night levels (M1, M4, M5, M8) lose the player and the enemies, though.
craft: 3 — Weapons sit in two hands and feet are planted, but there is debug text in play ("LOWER ARM L"), panels appear without shots, two capture files are identical, and a possible floating square in M2_J5.
atmosphere: 3 — Era caption cards and places (castle 1954, medina 2010) come through, but the training range and the dark night maps feel generic.
gameplay-feel: 3 — The reticle works as a stability gauge (0.43°–25.3°, STEADY/ADS words) and the stealth loop (SEEN/NOISE/ALERT, !/?, TAP TAP, radar halos) is genuinely good. However, 3 of 11 runs land 0 hits from 11–26 shots, and 3 night levels average 42–53 fps, missing the 60 FPS promise.
VOTE: FAIL — The controls, reticle, stealth HUD and settings screen are close to shippable, but the night levels are unreadable and below 60 FPS, and hit confirmation is weak, so this is not yet "the comic-book shooter you asked for".

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M8_J4.png [900,400,2300,1600] and full/M5_J3.png [1000,400,2200,1400]: in the night levels (M1/M4/M5/M8), give the player and bots a light rim or a white outer ink line and raise the ambient floor, so silhouettes separate from the background without needing "!" marks.
2. M4 (fps_mean 42.7, p99 149.8 ms; J4/J5 p95 145/155 ms), M1 (49.5) and M5 (52.6, ms_max 799 ms): profile the night-lighting path; walking and sprinting must hold 16.7 ms.
3. full/M0_J7.png centre [1200,500,2000,1300]: replace the plain "LOWER ARM L" label with a comic hit tick on the reticle plus a short hit word. Also check why M2/M4/M5 register 0 body hits from 11/14/26 shots (aim script or hit registration).
4. features/headshot_panels_3.png: tie the inset panels to a confirmed headshot event (shots fired is 0 here and the rifle is still in DRAW), and block fire or show "DRAWING" on the reticle during the draw.
5. full/M10_J6.png / M10_J7.png right half: keep inset panels in a fixed gutter below the radar (as M8_J9 [1600,0,3200,1100] already does) and keep starburst words away from the reticle centre.
6. features/flash_night_1–3.png: recapture an actual flash frame and stylise it as a white burst with ink rays; at the moment no flash reads at all.
7. features/thermal_1.png and features/night_1.png are byte-identical (md5 66e9cb67…): recapture thermal_1 as the labelled normal day view of the bot, so the thermal before/after comparison can be judged.
8. features/settings_screen_1.png right table: add pad bindings for WEAPON 1–5 and PREV WEAPON (or a weapon wheel on Y-hold), hide the harness strings ("FROM CO_INPUT_TEST", "SCRIPTED RUN"), and enlarge the footer help line. On settings_screen_3.png, show a slider bar next to the −/+ values.
