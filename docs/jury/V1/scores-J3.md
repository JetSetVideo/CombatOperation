# Juror J3 — Letterer / Panel designer (typography, onomatopoeia, XIII inset panels, HUD as comic design, dossier, settings)

## Close-ups (≥ 6)
features/headshot_panels_3.png region [1600,0,3200,900]: two inset panels, cream outer frame + thin black inner rule, upright (no tilt), separated by a wide empty sky gap rather than a tight gutter; SFX "KRAK!" and "BLAM!" in yellow upper-case with black outline, slanted, comic-style; panels clear of the radar — INDEX: t=8.0 s, spread 6.59°, but "shots fired 0, body hits 0", so the trigger can't be confirmed as a headshot from the metrics
full/M2_J1.png region [0,0,1600,900]: the dossier reads as printed matter: cream paper with faint texture, typewriter body, heavy italic sans title "A THIEF ON THE CORNICHE", paper clip, red matricule stamp (CO-1959-03-…), AGENT Celeste Marchand; the ID photo is a grey placeholder silhouette with no face — INDEX: t=0.6 s, Villa Bellevue 1959, p95 7.1 ms
full/M7_J8.png region [0,0,1400,700]: objective card is a flat white box with a black rule and no paper or halftone; header "OBJECTIVES - ALARM!" in bold italic condensed sans, checklist in mono/sans with "[ ]" ASCII brackets; very legible but it reads as generic UI, not lettering — INDEX: t=14.2 s, 32 shots / 1 body hit
full/M7_J8.png region [0,1300,3200,1800]: status card (SEEN cyan / NOISE / ALERT pink bars, "HEALTH 100 (CAP 100, 0 REGEN)") and weapon card ("CROUCH", "5.56 ASSAULT RIFLE", "28 / 60", "READY - slot 2"): flat paper cards with ink borders and a pink/cyan/black palette on a halftone ground. This is the most "comic" piece of the HUD, but it carries developer phrasing — INDEX: hp 100, Idle/Crouch, 5.56 assault rifle
full/M7_J8.png region [2400,0,3200,700]: radar is a uniform vector black ring with a flat lavender fill, no compass letter and no ink wobble; blips are a chevron, a cone, and cyan/magenta diamonds that tell apart by colour/shape. Reads as a generic minimap — INDEX: bots alive 12
full/M5_J6.png region [1100,400,2100,1400]: tan ring reticle with four ticks and a dark outline, legible on the blue-grey night; French SFX "PAN!" upper right is a good BD touch; the enemy is only a low-contrast silhouette behind the reticle — INDEX: spread 1.48°, shots fired 1, p50 23.3 ms
features/settings_screen_3.png region [400,100,2800,1500]: cream ground, thick ink borders, tab "MOUSE & PAD" in blue, focused row yellow with a red outline, [-]/[+] buttons; MOUSE AIM MULTIPLIER shows x0.80, which matches INDEX 0.70→0.80; LOOK CURVE graph; units such as "0.126 deg/count" are developer-facing. Left labels look cut, but my crop starts at x=400 (possible misread, not a defect) — INDEX: t=9.9 s
full/M0_J7.png region [800,200,2400,1200]: the big yellow starburst with red lettering says "ALARM!", a game state rendered as an SFX burst; under the reticle the hit-location label "LOWER ARM" is set in plain white UI sans; no clear tracers — INDEX: shots fired 29, body hits 3, spread 1.08°
full/M8_J8.png region [1500,0,3200,900]: one inset with a white ruled border showing a weapon (not a head) with "TCHAK!" (cyan, black outline) inside; "BRRRAP!" and "BRRAK!" float outside. It's a decent BD panel, but it's not the XIII headshot language — INDEX: shots 34, body hits 5, bots alive 11
features/mission_intro_m1_2.png region [0,1100,3200,1800]: intro caption sits in a black letterbox bar with white italic caps ("1954 | WERFEN CASTLE …", partly possible misread). It's legible, but it's a film subtitle, not a BD récitatif box — INDEX: t=3.4 s, p95 27.4 ms

## Per level
M0: art 3 · readability 4 · craft 3 · atmosphere 2 · gameplay-feel 3 — rich SFX set (BRAKKA, BUDDABOOM), clean HUD; "ALARM!" burst misused as SFX; bare range setting; 148.8 fps mean
M1: art 3 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 2 — night castle: dossier and SFX ("BUDDABUDDA…") good, enemies murky; 49.5 fps mean, J9 p95 55.8 ms
M2: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — best dossier (agent, matricule, map sketch, loadout); "BLAM!" bursts; 11 shots / 0 body hits
M3: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — inset panels with "ZAZZ!/BOW!" at J8 (1 body hit; possible misread of words); typewriter + sans + comic SFX mix not unified
M4: art 3 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 2 — Monaco night: a single "BAM!", dark docks; 42.7 fps mean, J5 p95 155 ms; 14 shots / 0 hits
M5: art 3 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 2 — "PAN!" is the right BD idiom, the reticle holds up in the dark, targets don't; 26 shots / 0 hits; 52.6 fps mean
M6: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — "BLAM!/BANG!" well placed at the action; hp drops 100→42 but the change was not readable at sheet scale (possible misread)
M7: art 3 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — clearest HUD cards and "BLAM/BRRRAP!" at the muzzle; generic radar; dev text on the cards; 153.9 fps
M8: art 3 · readability 2 · craft 3 · atmosphere 3 · gameplay-feel 3 — insets fire ("TCHAK!" weapon panel) but show no heads; very dark plaza; 64.9 fps mean, p95 19.2 ms
M9: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — "BLAM/POW" plus an inset "BAM!" at J8 (1 body hit); grey mall interiors, little era or Hong Kong colour in the lettering
M10: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — "WHOOOM!" bursts and a top-right inset across J6–J8 (4 body hits); good medina framing; dossier clean

## Features
features/headshot_panels_1.png: 3 — aim-in frame (spread 10.28°), no panels expected; the HUD is legible
features/headshot_panels_2.png: 3 — tightened aim (spread 1.44°), no panel yet; reticle reads well
features/headshot_panels_3.png: 3 — real inset panels with good SFX lettering (KRAK!/BLAM!), but loose placement, no gutter rhythm, no tilt/overlap, and they show soldiers rather than a head close-up; metrics show 0 shots/0 hits
features/settings_screen_1.png: 3 — ink-bordered cream tabs, legible, dense; generic sans
features/settings_screen_2.png: 3 — focus state is clear; the red instruction line reads as UI, not lettering
features/settings_screen_3.png: 3 — the x0.80 value changes as INDEX says, and focus (yellow/red) is clear; dev units ("deg/count") and no paper/halftone treatment
features/mission_intro_m1_1.png: 4 — briefing dossier as printed matter (stamp, typewriter, map)
features/mission_intro_m1_2.png: 3 — fly-over is moody, but the caption is a film subtitle bar, not a BD caption box
features/mission_intro_m1_3.png: 3 — same caption treatment; dark shot
features/thermal_1.png: 3 — baseline; cel/ink look holds
features/thermal_2.png: 3 — thermal reads as a mode; no lettering/HUD adaptation to the mode
features/night_1.png: 3 — night readable through ink lines and HUD
features/night_2.png: 3 — lamp-pool adaptation visible
features/flash_night_1.png: 2 — flash not discernible at review scale (possible misread)
features/flash_night_2.png: 2 — same; no "FLASH/BOOM" lettering on the event
features/flash_night_3.png: 2 — same; p95 80.3 ms spike
features/smoke_1.png: 3 — throwable selected; weapon card updates
features/smoke_2.png: 3 — cloud blooms and occludes; flat, but reads
features/hands_weapons_1.png: 3 — briefing frame, nothing to judge for hands
features/hands_weapons_2.png: 4 — rifle held in both hands, no clipping
features/hands_weapons_3.png: 4 — shotgun grip believable
features/hands_weapons_4.png: 3 — grenade in hand; feet unclear
features/grip_front_1.png: 4 — low-ready reads clearly
features/grip_front_2.png: 4 — ADS pose solid (spread 0.56°)
features/grip_front_3.png: 4 — two-hand cup grip reads
features/body_lineup_1.png: 3 — briefing/missions screen, consistent print style
features/body_lineup_2.png: 3 — bot body grounded and inked, generic faces

## Overall
art: 3 — ink outlines, halftone grounds and cream-paper cards set the BD direction, but most type is digital (condensed italic sans, mono, clean sans) with no hand-lettered family and no paper texture on the HUD or settings
readability: 3 — HUD cards, reticle and SFX are very legible; night levels (M1, M4, M5, M8) hide enemies; state alerts and SFX share one visual language
craft: 3 — SFX vocabulary is varied and period-flavoured (PAN!, TCHAK!, BRRRAP!, KRAK!); inset panels exist but lack XIII composition (head close-up, stacked strip, gutter rhythm); developer strings leak into the HUD and settings
atmosphere: 3 — dossiers carry each era well (matricule, film credits, map sketch); in-game captions and HUD don't change by era (a 1954 castle and 2010 Tangier get the same HUD)
gameplay-feel: 3 — SFX bursts at the muzzle and a responsive reticle (spread 25.30° sprint → 1.27° crouch-aim in M1) promise punch, but four night levels miss 60 FPS (42.7–64.9 fps mean) and hit counts are very low (M2/M4/M5: 0 body hits)
VOTE: FAIL — the lettering and dossier work is promising, but the XIII headshot inset, the hand-lettered type system and the comic HUD are not yet there, so this is not "the comic-book shooter you asked for" today.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. features/headshot_panels_3.png [1600,0,3200,900] and full/M8_J8.png [1500,0,3200,900]: make the inset the XIII headshot beat. Show 2–3 panels as a tight stacked strip (12–16 px even black gutters, shared ink frame, 1–3° tilt, slight overlap), contents in order: victim's head close-up → impact with SFX → fall. Only fire on confirmed headshots (log the hit so INDEX shows it), never for reloads ("TCHAK!" weapon panel).
2. full/M0_J7.png [800,200,2400,1200]: stop using SFX starbursts for game states. Move "ALARM!" into the objective caption/HUD (red banner or récitatif); keep bursts only for sounds. Remove the "LOWER ARM" UI-sans label under the reticle, or letter it as a small hand-drawn tag.
3. full/M7_J8.png [0,1300,3200,1800]: remove developer phrasing from the cards. "(CAP 100, 0 REGEN)" → just the bar or a number; "READY - slot 2" → a slot pip. Settings_screen_3: hide "0.126 deg/count" behind an advanced toggle.
4. full/M7_J8.png [2400,0,3200,700]: redraw the radar as printed matter. Use a slightly irregular brushed ink ring, a halftone or paper fill, a hand-lettered "N", and inked blip glyphs (a tiny head icon for enemies, an arrow for the player); drop the flat lavender vector fill.
5. full/M7_J8.png [0,0,1400,700]: turn the objective box into a BD récitatif. Use a yellow/cream caption with an ink border and hand-lettered upper-case text; replace the "[ ]" ASCII checkboxes with inked ticks; give the header its own lettered style.
6. All HUD, settings and caption text (e.g. full/M7_J8.png bottom cards, features/settings_screen_1-3.png, full/M5_J6.png): adopt one hand-lettered comic family (upper-case, two weights, slight per-glyph variation) for HUD, captions and SFX. Keep typewriter only for the dossier. Today there are 3–4 unrelated digital faces.
7. features/mission_intro_m1_2.png [0,1100,3200,1800]: replace the black letterbox subtitle with a corner récitatif box ("WERFEN CASTLE — 1954 — NIGHT") in lettered type with an ink border. Let caption colour/paper shift per era (1950s cream, 1980s neon accent, 2010 cool grey).
8. full/M2_J1.png [0,0,1600,900] (and every J1 dossier): replace the grey placeholder silhouette with an inked agent portrait, add paper grain/fold/coffee-ring layering, and check the year line (possible "1969" misread vs 1959). No debrief screen was in the inputs: build a matching printed debrief sheet (stamped result, stats in typewriter, lettered grade) so the mission opens and closes on paper.
