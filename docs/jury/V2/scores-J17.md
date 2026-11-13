# Juror J17 — game designer + controller specialist (play readability, reticle-as-stability, HUD hierarchy, hit feedback, stealth readability, settings/keybinding screen)

## Close-ups (≥ 6)
full/M0_J6.png region [1100,450,2100,1350]: white ring reticle with centre dot and 4 ticks, high contrast on grey/beige; enemy silhouette inside the ring; yellow inked "HIT!" under the target; brass casings flying; no tracer seen. The ring looked large for the spread (vision estimate ≈1/3 of the crop height); possible misread — spread 1.05°, shots 11, body hits 1
full/M1_J8.png region [1100,450,2100,1350]: gold ring reticle ≈0.39 of crop height around a black humanoid with a red "!" above it; "WINGED!" lettered inside the ring; casings on the snow; still readable in the dark — spread 5.08°, body hits 1 (word matches the hit count)
full/M6_J8.png region [1100,450,2100,1350]: tight cream reticle, ≈1/9 of crop height, with 4 brackets on a dark enemy; "BLAM!", blood splat, wall hole. Compared with M1_J8 the reticle clearly shrinks as spread drops, so it works as a stability indicator. Blood plus "BLAM!" while INDEX says body hits 0 could mean miss feedback looks like hit feedback; possible misread — spread 0.47°, shots 23, hits 0
full/M0_J4.png region [700,600,2300,1800]: rear-left view of the player while running. Boot is planted, ink outlines are thick and hatched, and a long gun is slung on the back with no hands visible in the crop. Reticle reads as a small red bar, not a wide spread ring; possible misread — Run/Stand, spread 15.88° (the widest of the run)
full/M9_J6.png region [1000,400,2200,1400]: the enemy is a flat black silhouette on a dark purple rain background. It is hard to pick out without the reticle and the teal "!" marker. "TAP TAP" lettering sits near its legs (possible misread); no muzzle flash — spread 0.86°, shots 10, hits 0
full/M8_J6.png region [0,1150,1400,1800]: inked off-white HUD card showing SEEN (cyan, ~30%), NOISE (empty), ALERT (full) and HEALTH ≈64 (INDEX 63, regen to 68 by J9; possible misread). There is no red vignette or damage-direction indicator at the screen edge after a hit — hp 63, body hits taken
full/M4_J5.png region [2200,0,3200,800]: round, beige, halftone-dotted radar with tick bezel. It shows the player arrow, an enemy view cone (faint pink), red and orange enemy dots and a yellow objective diamond on the rim. It is legible at night, but I saw no 3D world marker for the objective — Sneak/Crouch, spread 4.55°
features/headshot_panels_3.png region [800,200,2400,1300] + [0,1250,1300,1800]: an inked yellow starburst and "HEADSHOT!" sit on the target with the reticle centred on them. There are no bordered inset panels anywhere in the crop, and the whole-frame read also found zero, even though the CO_FXHUD_TEST_PANELS hook is supposed to open the strip. HUD lettering is hand-lettered caps — spread 0.74°, hits 2
features/settings_screen_3.png region [0,0,3200,700]: VIDEO is the highlighted tab, not MOUSE & PAD. Rows: FULLSCREEN OFF (focus box), VSYNC OFF, FOV 70°/90° (two reads disagree; possible misread), CAMERA SHAKE 100 %. The MOUSE AIM MULTIPLIER 0.70→0.80 step the scenario claims is not on screen; RB looks like it overshot by one tab, or the capture timing is off

## Per level
M0: art 4 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 4 — clean range: the reticle, "HIT!" and the SEEN/NOISE/ALERT meters all read at a glance; a plain test-site mood fits the tutorial
M1: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 4 — snow night reads thanks to white outlines; "WINGED!" fires on the only hit (32 shots/1 hit); distant black silhouettes get lost
M2: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — hp drops 100→54 between J6 and J7 with no on-screen damage cue I could find; enemies blend into the muted villa palette
M3: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — strong Caribbean colour, but 32 shots, 0 hits and comic words (possible misread) blur what counts as a hit; red/yellow "!" markers help
M4: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — best night stealth read (radar view cones, rim-lit silhouettes, "!"/"?" states); 21 shots, 0 hits, so no confirmed impact is shown
M5: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — rail-yard fog is moody; silhouettes read, but no comic hit words were seen and 16 shots gave 1 hit
M6: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — the tightest reticle (0.47°) on a clear target, and containers read as cover; blood plus "BLAM!" with 0 body hits makes hit confirmation ambiguous
M7: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 4 — the richest impact vocabulary (BAM/BLAM/HEADSHOT, star flashes); uniforms blend into the foliage
M8: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — the purple/yellow tower palette keeps outlined enemies readable; taking 37 damage shows no vignette or direction arrow
M9: art 3 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 3 — neon rain looks great as a mood, but the enemy is a black shape on a dark background (only the reticle and "!" find it); 17 shots, 0 hits
M10: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — blue walls and red doors give good figure/ground; the path north is readable; "PAP!" feedback on the hit

## Features
settings_screen_1.png: 4 — full table (ACTION / KEY 1 / KEY 2 / PAD, 31 actions incl. lean, swap shoulder, thermal/NV); the AZERTY label mode keeps physical positions, which is good for French players. No focused-row highlight at open. INDEX says QWERTY but AZERTY looks selected (possible misread)
settings_screen_2.png: 3 — the focus box on RELOAD/KEY 1 is clear and the conflict line "F -> RELOAD (TAKEN FROM INTERACT)" is honest, but it leaves INTERACT with no key (pad only). I saw no "press a key/button…" capture prompt and no "pad connected" toast for the hot-plug
settings_screen_3.png: 2 — shows the VIDEO tab, not MOUSE & PAD, so the aim-multiplier edit is unproven; on the plus side, the VIDEO tab has CAMERA SHAKE, COMIC PANELS, ONOMATOPOEIA and INK OUTLINES toggles (good comfort options)
headshot_panels_1-3.png: 2 — inked muzzle star, impact and "HEADSHOT!" are good, but no XIII inset panel strip shows up in the frame meant to prove it
thermal_1-2.png: 4 — the hot bot pops yellow/orange on a purple cold scene and keeps its ink outline; HUD stays legible
night_1-2.png: 3 — the dark field reads only as faint outlines (night_1); the lamp pool in night_2 is clear
flash_night_1-3.png: 4 — clear white radial burst lighting the scene; HUD unaffected
hands_weapons_1-4.png: 4 — pistol in one hand, rifle and shotgun two-handed; the flash-grenade frame may have a hand/item offset (possible misread)
grip_front_1-3.png: 4 — shouldered rifle ADS and two-hand pistol cup grip look right; the reticle tightens from hip to ADS (4.21° → 0.56°)
smoke_1-2.png: 4 — hand-drawn cloud fully hides the bot, a readable tactical tool
body_lineup_2.png: 1 — no figure in frame (camera faces a red-walled room with a red slab); the capture fails its purpose. body_lineup_1 not inspected separately
mission_intro_m1_* / m6_*: 4 — letterboxed establishing shots with a place/date/objective card and the HUD hidden; they show the layout before play (judged from a 6-up montage only)

## Overall
art: 4 — consistent ink, halftone and flat-tone BD look across 11 places; neon and night levels sometimes reduce figures to plain black cut-outs
readability: 3 — HUD hierarchy is strong (objective top-left, radar top-right, stealth + health bottom-left, ammo bottom-right) and the radar view cones are excellent; enemy figure/ground fails at night (M9, distant M1/M5) and the objective is radar-only
craft: 3 — weapons sit in the hands and ADS poses are right; the body line-up capture is empty, and per-frame craft is hard to verify at play distance
atmosphere: 4 — each era and location reads instantly, and the intros help sell the film inspiration
gameplay-feel: 3 — the reticle really tracks stability (≈0.39 vs ≈0.11 of crop height at 5.08° vs 0.47°) and hit words are lively, but there's no damage-taken feedback, hit words appear with 0 recorded hits, and many runs end 0-for-20+, so the frames don't sell landing a shot
VOTE: FAIL — the controller and HUD foundations are good, but the signature XIII headshot panels don't show up, damage feedback is missing, and enemies vanish at night, so I wouldn't show this as the finished comic shooter yet.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. features/headshot_panels_3.png, whole frame (expected strip near [800,200,2400,1300]): make the headshot open 2–3 bordered inset panels (head close-up + lettered noise), keep them clear of the reticle, and re-capture so the hook demonstrably fires.
2. full/M8_J6.png and full/M2_J7.png, screen edges [0,0,3200,1800] border band: add damage-taken feedback — ink-hatched red edge vignette plus a directional tick toward the shooter, and a brief pulse on the HEALTH bar at [0,1150,1400,1800].
3. full/M9_J6.png region [1000,400,2200,1400] (and M1/M5 distant enemies): give enemies a light rim or paper-white inner fill and a minimum luminance gap from the background so a silhouette never shows as black on dark.
4. full/M6_J8.png region [1100,450,2100,1350]: separate hit from miss — use "BLAM!" and blood only on confirmed body hits, use a dust puff with a different word on misses, and add a hit-confirm reticle flash (the ticks closing in).
5. features/settings_screen_3.png tabs [0,0,3200,700]: make RB advance exactly one tab (CONTROLS→MOUSE & PAD), land focus on the first value as specified, and re-capture showing MOUSE AIM MULTIPLIER 0.80 plus the invert-Y / deadzone / aim-assist / vibration rows.
6. features/settings_screen_2.png bottom-left status line and RELOAD row: show a modal "PRESS A KEY / BUTTON — ESC to cancel" while capturing, warn before stealing a key ("F is used by INTERACT — swap?") instead of leaving INTERACT unbound, and toast "PAD CONNECTED" on hot-plug.
7. full/M4_J5.png world view (centre band [0,400,3200,1300]): add a small inked in-world objective diamond with a distance readout that matches the radar rim diamond at [2200,0,3200,800], so players don't have to look down at the radar to navigate.
8. features/body_lineup_2.png whole frame: fix the capture camera so it frames the bot front-on at full height with the feet visible, then re-shoot, because this is the only evidence for "bodies adapt to silhouette, feet on the ground".
