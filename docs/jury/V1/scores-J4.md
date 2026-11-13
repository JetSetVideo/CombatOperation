# Juror J4 — 3D ARTIST (character models, weapon models, props/architecture, clipping, floating, LOD)

## Close-ups (≥ 6)
full/M6_J3.png region [1100,800,2100,1800]: player from behind, blue jacket, red collar, brown cap, mitten-block hands; hands EMPTY although the equipped weapon is the .357 revolver; two long guns crossed on the back, overlapping/intersecting the jacket; ink outline present; boots planted with cast shadow — weapon .357 six-shot revolver, Idle/Stand, spread 2.73°
full/M2_J4.png region [1100,800,2100,1800]: walking player, hands empty (no pocket pistol in hand), long gun slung diagonally and intersecting the coat; boots planted with contact shadow + "TAP TAP" footstep lettering; read as male with hat — briefing names Agent Colette Marchand, so gender read is a possible misread — Run/Stand, 7.65 pocket pistol, spread 10.07°
full/M10_J4.png region [1100,800,2100,1800]: walking player, arms at sides, hands empty, holster on hip, large rifle slung across the back clipping the left shoulder; walls are flat halftone plaster boxes, rectangular doors, no arches/tiles/zellige — Run/Stand, 9mm service pistol, spread 8.99°
full/M9_J6.png region [1000,700,2200,1800]: crouched player in "aim + return fire" frame shows no pistol in hand (rifle on back, pistol holstered on thigh — possible occlusion); enemy NPC holds an undersized one-hand pistol; diamond-plate door is a flat texture, low-poly — Idle/Crouch, .45 service pistol, spread 0.92°, shots fired 7
full/M8_J3.png region [700,600,1700,1500]: player silhouette near-black on near-black; head barely readable, arms/hands/weapon/feet not separable, no ink outline or rim light visible — Idle/Stand, 9mm compact SMG, frame p50 13.9 ms
full/M4_J3.png region [1000,700,2200,1800]: thin ink outline is the only separation at night; female read (twin tails, sleeveless top, short skirt — possible misread, odd for a 1968 Monaco agent); rifle slung across back intersecting back/left arm; quay is a flat plane, building a box with lit windows, no boats — Idle/Stand, 7.65 pocket pistol, frame p50 18.0 ms
features/hands_weapons_2.png region [900,500,2300,1400]: rear hand on pistol grip, front hand on handguard — good; wooden stock clips into arm/torso; magazine reads STRAIGHT (an AK 7.62x39 needs the curved banana mag); ink outlines on the gun; the red/white rectangles near the gun are the spread reticle ticks, not debug boxes — 7.62x39 assault rifle, spread 6.30°
features/grip_front_3.png region [1150,350,2050,1250]: pistol readable (slide, grip, trigger guard); primary hand wraps grip, support hand mushy/merging under the grip rather than cupping; no torn shoulders — .45 service pistol ADS, spread 0.94°
features/mission_intro_m1_2.png region [800,400,2400,1400]: intro hero shot is a fedora figure with SMG + rifle on back, a blank signpost and a single box building on flat ground — no castle, no cable car, no mountains; red rectangles are screen-space reticle ticks — Werfen Castle 1954 night, frame p50 20.1 ms

## Per level
M0: art 3 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 3 — clean ink-outlined range blockout, SMG appears in hand only in ADS (J7, shots 29), rifle always on back, possible floating tan cubes in J5 (possible misread), hands are mitten blocks.
M1: art 2 · readability 2 · craft 2 · atmosphere 1 · gameplay-feel 2 — "Werfen Castle 1954" is flat-roof boxes + lamp pools: no stone, towers, battlements, cable car, mountains; fps_mean 49.5, J9 p50 41.1 ms.
M2: art 3 · readability 3 · craft 2 · atmosphere 2 · gameplay-feel 2 — villa is grey/beige box blockout with no 1959 Riviera detail; pocket pistol not in hand while walking; agent model gender read inconsistent with briefing (possible misread).
M3: art 3 · readability 3 · craft 2 · atmosphere 2 · gameplay-feel 3 — stipple-hatched water and sand are nice, but palms are cubes on sticks; docks/towers are slabs; Dr. No island not sold.
M4: art 2 · readability 2 · craft 2 · atmosphere 2 · gameplay-feel 2 — Port Hercule has no boats, no yachts, no Monaco facades; character readable only by thin outline; fps_mean 42.7, J5 p95 155 ms.
M5: art 2 · readability 2 · craft 2 · atmosphere 2 · gameplay-feel 2 — rail yard reads as dark boxes, rail cars and signal gantries barely modelled; fps_mean 52.6, J4 p95 292 ms.
M6: art 3 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 2 — containers and warehouse read as docks; revolver never visibly in hand in idle/walk, two crossed rifles clip the back; hp drops 100→42 so the fight lands.
M7: art 3 · readability 3 · craft 3 · atmosphere 2 · gameplay-feel 3 — best weapon read: M16-style rifle in two hands toward the reticle in J7 with casings and BLAM panel; jungle is flat brown terrain + cube hedges, no huts.
M8: art 2 · readability 1 · craft 2 · atmosphere 2 · gameplay-feel 2 — Nakagawa tower shows an exterior plaza greybox; player and enemies lost in black, no rim light; lamp posts are cube-on-pole.
M9: art 3 · readability 3 · craft 2 · atmosphere 2 · gameplay-feel 2 — corridors and doors readable but generic; J6 "return fire" with no pistol visible in hand; NPC pistol undersized for hand.
M10: art 3 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 3 — sunlit halftone medina alley is the strongest place read, but walls are untextured boxes without arches; rifle on back clips shoulder; hits land (body hits 4).

## Features
features/thermal_1.png + thermal_2.png: 4 — hot orange bot on cold magenta field, head/limbs/weapon readable, environment geometry still legible.
features/flash_night_1..3.png: 3 — not individually close-upped; night shots of the same range blockout, flash sequence plausible (flash_night_3 p95 80.3 ms hitch).
features/night_1.png + night_2.png: 3 — warm wall-lamp pool reads, player silhouette + SMG readable inside the pool; no lamp-post model, light source is tiny.
features/headshot_panels_1..3.png: 3 — two XIII-style insets of a helmeted head with KRAK!/BLAM! exist, but enemy head has no face, and in _3 the rifle is on the back with empty hands (shots fired 0).
features/hands_weapons_1..4.png: 3 — AK-pattern rifle and pump shotgun (tube mag + wooden pump) recognisable at a glance; mitten hands, straight AK magazine, stock clipping into arm, shotgun rear hand occluded.
features/grip_front_1..3.png: 3 — front faces have painted dot eyes, modelled nose, painted moustache; AR-15 read correct for 5.56; pistol support hand mushy.
features/body_lineup_1..2.png: 2 — enemy bot has painted face, 6-7 heads, mitten hands; AK held across the body not seated in the hands, stock/mag/handguard intersect the arms.
features/settings_screen_1..3.png: 3 — outside my lens; not close-upped, scored neutral.
features/mission_intro_m1_1..3.png: 1 — fly-over shows a box, a signpost and a flat plane; nothing that says castle, Alps, or 1954.
features/smoke_1..2.png: 3 — puffy comic smoke with faint ink edge is the right idea, but in _2 it sits beside the bot without occluding it, and no grenade is visible in hand.

## Overall
art: 3 — ink outlines, halftone/stipple hatching and lettering give a real comic base, but the models under it are greybox primitives so it reads "outlined blockout" more than BD.
readability: 3 — day levels read well; night levels (M1, M4, M5, M8) lose the character and enemies, no rim/backlight on silhouettes.
craft: 2 — consistent role silhouettes and planted feet with contact shadows, but mitten hands, slung long guns intersecting backs on every character, equipped pistol/revolver absent from the hands outside ADS, straight AK mag, cube trees, no LOD hierarchy (everything equally low).
atmosphere: 2 — the 10 eras/places live in the briefing text; the geometry (castle, Monaco harbour, Caribbean island, jungle compound, office tower) is mostly undifferentiated boxes.
gameplay-feel: 3 — spread numbers track gait (sprint 18-25° → ADS 0.4-1.3°), ADS shows weapon + casings + panels; but sub-60 fps on M1/M4/M5 and empty hands in "return fire" frames undermine it.
VOTE: FAIL — the comic shading layer is there, but the models, weapons-in-hands and era architecture are still blockout, so it is not yet "the comic-book shooter you asked for".

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M6_J3.png + full/M2_J4.png + full/M10_J4.png region [1100,800,2100,1800]: put the EQUIPPED weapon in the hands in idle/walk/sprint (low-ready pistol/revolver in the right hand, two-hand low-ready for long guns); today only ADS frames show it.
2. full/M6_J3.png region [1100,800,2100,1800] and full/M4_J3.png region [1000,700,2200,1800]: re-seat back-slung long guns on a sling offset 4-6 cm off the spine with a strap mesh, and cap them at one; stop the stocks/barrels passing through the shoulder and jacket.
3. features/mission_intro_m1_2.png + full/M1_J3.png (whole frame): model Werfen Castle — keep with crenellations, round tower, stone wall kit, cable-car line and a mountain backdrop card; currently flat-roof boxes on a flat plane.
4. full/M8_J3.png region [700,600,1700,1500] (and M4/M5 night frames): add a cool rim/back light or white ink inner-line on the player and bots at night so head, arms, weapon and feet separate from the background.
5. features/hands_weapons_2.png region [900,500,2300,1400] + features/body_lineup_2.png: model a curved 30-rd AK magazine, re-pivot the stock to sit in the shoulder pocket (no arm clipping), and seat bot hands on grip + handguard.
6. full/M3_J9.png (vegetation) and full/M7_J7.png: replace cube-on-stick trees with 3-6 card/fan palm fronds and jungle clumps with ink-edged leaf silhouettes; add thatched huts/watchtowers to Val Verde.
7. features/grip_front_3.png region [1150,350,2050,1250] + all mitten hands: give hands at least a thumb + two finger blocks and a dedicated cup-grip pose so the support hand wraps under the pistol instead of merging.
8. full/M4_J3.png + full/M10_J4.png: era/place set dressing — boats, yacht masts and Belle-Époque facades for Port Hercule 1968; horseshoe arches, tiled door frames, awnings for Tangier — and verify M2/M4/M10 agent models match the briefing agent (possible gender/outfit mismatch).
