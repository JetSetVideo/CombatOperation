# Juror J18 — STUNT SPECIALIST (body mechanics: feet, weight, weapon handling, sprint, recoil, hit reactions)

Method: vision on all 11 sheets (1280 px copies), 8 region close-ups on full-res frames, 7 feature frames (1280 px copies).
Note on the frame set: the per-level frames are labelled J1, J1, J2, J3, J5, J6, J6, J7, J8 in INDEX. **The scenario's J4 sprint
and J9 look-up are never captured in any level**, so I could not judge a sprint pose at all. The only locomotion frame
is `_J4` (INDEX gait "Run/Stand", spread 9–16°), which reads as a walk.

## Close-ups (≥ 6)
full/M0_J4.png region [1000,400,2200,1700]: walking agent, planted boot flat on the sand **with a dark contact shadow** (good), arm swings naturally — but **both hands are empty; the 9mm SMG is slung on the back** during the walk. The brief says "weapons in the hands" — INDEX: Run/Stand, weapon 9mm compact SMG, spread 15.88°.
full/M0_J4.png region [900,600,2300,1800]: tighter crop on the trailing leg: foot lifted mid-swing, only a cast shadow, no sliding/sinking seen — same frame, t=6.6s.
full/M7_J7.png region [900,600,2300,1800]: crouched rifle fire. Squat with left heel planted, right heel raised (correct, balanced). **Support hand is not on the rifle**; stock looks to sit inside the vest/upper arm rather than in the shoulder pocket (possible misread — clipping suspected). HUD ammo reads 0/90 during "sustained fire" (possible misread) — INDEX: Idle/Crouch, 5.56 assault rifle, spread 1.24°, shots 30, body hits 1.
full/M6_J6.png region [800,500,2400,1800]: crouch with both boots flat (good). Revolver held **one-handed**, free hand at the side, and **a spent brass casing is flying out beside the shooter** — a revolver does not eject on firing (possible misread, but vision described it as a brass cylinder). Enemy stands upright, no flinch — INDEX: Idle/Crouch, .357 revolver, spread 0.52°, shots 14, body hits 0.
full/M8_J5.png region [900,700,2300,1800]: crouched sneak reads right (knees bent, hips low, torso forward), visible foot planted, **no contact shadow**; the 9mm SMG appears held one-handed at the waist like a pistol (possible misread); body cut by the left frame edge — INDEX: Sneak/Crouch, spread 7.13°.
full/M4_J9.png region [900,700,2300,1800]: pan frame — the player is reduced to an oversized foreground boot at the left edge (grounded, no clipping); a distant pedestrian strides with legs separated, "TAP TAP" footstep lettering is a nice touch — INDEX: Idle/Crouch, spread 2.17°.
features/grip_front_3.png (1280 copy, whole): pistol ADS — squared **isosceles stance, both arms extended, support hand cups the firing hand**, feet shoulder-width. Best pose in the build — INDEX: .45 service pistol, spread 0.94°.
features/grip_front_2.png (1280 copy, whole): rifle ADS — moderate stance, both feet planted, support hand on handguard, trigger hand on grip, stock near the shoulder pocket, but head not on the stock (no cheek weld); minor hand/weapon intersection — INDEX: spread 0.56°.
features/grip_front_1.png (1280 copy, whole): labelled "low-ready" but the **muzzle points UP ~45° with the stock at the hip** — that's a port-arms/high carry, not low ready (low ready = muzzle down, stock in the shoulder). Pink rectangular overlays on shoulders/chest/leg look like hitbox debug boxes leaking into the capture (possible misread) — INDEX: spread 4.21°.

## Per level
M0: art 3 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 3 — clean grounded walk with contact shadow, but SMG slung/hands empty while moving; insets "PAF!/HIT!" give impact; enemies mostly targets.
M1: art 3 · readability 2 · craft 3 · atmosphere 4 · gameplay-feel 3 — black silhouette on snow reads well; stride frame has one foot lifted, OK; very dark at night so hands/grip are hard to read; 1 body hit for 32 shots (INDEX).
M2: art 3 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — two-hand low-ready pistol and raised aim are consistent; enemies show "!" / "?" states but no hit reaction even though player hp drops to 54 (INDEX).
M3: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 2 — lunge/stride frames have plausible weight shift; 32 shots, 0 body hits (INDEX), so no hit reaction can be shown.
M4: art 3 · readability 2 · craft 2 · atmosphere 4 · gameplay-feel 3 — pistol switches between one-hand and two-hand raised; J9 pan crops the player down to a boot; 0 hits in 21 shots (INDEX).
M5: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — pistol grip mostly two-handed and raised when firing; crouch-and-lean reads; one hit (INDEX) with a readable enemy reaction.
M6: art 3 · readability 3 · craft 2 · atmosphere 3 · gameplay-feel 3 — boots planted in crouch, but revolver one-handed, casing ejects from a revolver (possible misread), enemy shows no flinch; "FUMP/KLANK!" lettering sells the shot.
M7: art 3 · readability 3 · craft 2 · atmosphere 4 · gameplay-feel 3 — rain dawn compound looks good; crouched rifle fire has the support hand off the gun and a stock possibly clipping the vest; HEADSHOT + THUD inset shows a fall (good).
M8: art 3 · readability 2 · craft 2 · atmosphere 4 · gameplay-feel 3 — neon interior silhouette; SMG reads one-handed like a pistol; sneak crouch good but no contact shadow; player cut by frame edge; ALARM banners cover the action.
M9: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 2 — consistent two-hand pistol low-ready/aim, feet hidden behind cover; targets are floating drones, 0 hits in 17 shots (INDEX), so no hit reaction.
M10: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — grounded stances; the pistol alternates between one-hand low-ready and two-hand raised (stays readable); one hit (INDEX) with an impact flash.

## Features
features/grip_front_3.png: 4 — textbook isosceles, cupped grip, planted feet.
features/grip_front_2.png: 3 — correct hands, no cheek weld, minor hand/gun intersection.
features/grip_front_1.png: 2 — "low-ready" is actually muzzle-up port arms; probable debug hitbox overlay visible.
features/headshot_panels_2.png: 4 — shouldered two-hand rifle, feet planted, inked star muzzle flash, ejected casings; inset strip shows hit → backward fall → body on the ground with dropped rifle (the only hit reaction/ragdoll sequence I could clearly see).
features/hands_weapons_3.png: 2 — HUD says "DRAWING…", shotgun still slung on the back, hands empty; the capture happens before the draw finishes, so the shotgun grip is never shown.
features/body_lineup_2.png: 1 — "bot1 front close" shows an empty red room corner, no bot visible (possible misread of a tiny bot, but none seen); the body line-up can't be judged.
features/mission_intro_*, thermal_*, night_*, flash_*, smoke_*, settings_*: not inspected through my lens (no character mechanics); no score.

## Overall
art: 3 — cel shading, halftone textures, ink outlines and comic lettering are there; bodies are low-poly blocks rather than drawn figures.
readability: 3 — the silhouette reads in most frames, but grip and crouch are often hard to read at night/neon and when cut by the frame edge, and banners cover the lower centre; the INDEX says "Crouch" for J6–J9 while most sheet reads saw standing.
craft: 2 — feet are generally planted and stances are balanced (no floating seen), but the hand/weapon contract fails: weapon slung during locomotion, support hand off the rifle in crouched fire, one-handed SMG/revolver, revolver ejecting brass (possible misread), mislabelled low-ready, no sprint pose captured.
atmosphere: 3 — places and eras are distinct (snow castle, Riviera dusk, neon tower, rain compound); stunt-wise the "TAP TAP" footsteps and inset falls add flavour.
gameplay-feel: 3 — inked muzzle stars, casings, insets and lettering promise impact, but in the main view enemies rarely flinch or stagger; hit rates are very low (M3 0/32, M4 0/21, M9 0/17, INDEX); recoil is barely readable on the body.
VOTE: FAIL — the bodies stand well on their feet, but the weapon is still not in the hands while moving, the rifle/revolver handling breaks basic firearm mechanics, and hit reactions only exist in the insets, so this isn't yet the tactile comic shooter the owner asked for.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. full/M0_J4.png centre [1000,400,2200,1700]: during walk/run keep the active weapon in both hands at low ready (muzzle ~30–45° down, stock in the shoulder) instead of slung on the back; only holster on an explicit holster action.
2. full/M7_J7.png player [900,600,2300,1800]: crouched rifle fire — put the support hand IK on the handguard, the stock in the shoulder pocket, and push the stock out of the vest (shoulder-pocket socket offset).
3. features/grip_front_1.png: rename or fix "low-ready" — rotate the rifle so the muzzle points down, stock tucked in the shoulder; remove the pink hitbox debug boxes from release captures.
4. full/M6_J6.png [800,500,2400,1800]: revolver — two-hand isosceles like grip_front_3 when aiming, and no casing ejection on fire (revolvers keep brass until reload).
5. Capture script, every level `_J*`: add the missing J4 sprint frame (forward lean ~15–20°, weapon tucked across the chest, high knee drive) and J9 look-up; currently no sprint pose can be reviewed.
6. Main-view hit reactions (full/M6_J6.png enemy, M2/M9 sheets): add a directional flinch/stagger on body hits and a ragdoll/scripted fall in-world, not only in the inset strip (features/headshot_panels_2.png shows the fall only in the panels).
7. full/M8_J5.png [900,700,2300,1800]: hold the compact SMG two-handed (support hand on the mag well/foregrip), add a contact shadow under the boots on interior floors, and keep the player inside the frame during the crouched sneak.
8. features/hands_weapons_3.png and features/body_lineup_2.png: re-shoot after the draw finishes (no "DRAWING…") and frame the bot in body_lineup_2 so shotgun grip and enemy body mechanics can be reviewed.
