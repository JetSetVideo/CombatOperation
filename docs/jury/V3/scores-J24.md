# Juror J24 — 3D ARTIST: character models (silhouettes by role and era, faces, hands, costumes), weapon models (era silhouettes, scale, what is carried on the body), props/architecture/vehicles/signs, clipping, floating objects

## Close-ups (≥ 6)
full/M2_J5.png region [900,500,2300,1750] and tighter [1200,500,2200,1300]: player (red striped dress, black belt) in a two-handed aim pose with mitten hands, but no pistol shape at or past the hands in either crop; the arms read as clipping into the dress in the wide crop. A 7.65 pocket pistol is tiny, so this is a possible misread/occlusion, not a confirmed missing mesh. — INDEX: Idle/Crouch · 7.65 pocket pistol · spread 1.20° · 5 shots, 0 hits
full/M3_J5.png region [900,500,2300,1750]: suppressed pistol clearly in hand, held one-handed; mitten hand; bold sketchy outline on the figure; no weapon going through the body; distant enemy inside the reticle with "TAP TAP" lettering. — INDEX: Idle/Crouch · spread 1.59° · 15 shots, 0 body hits
full/M5_J6.png region [400,0,2800,900]: the big "DEUTSCHE REICHSBAHN / RBF OST" sign stands on posts and is not floating, which corrects my sheet read. Lettering is blocky and legible, a strong era prop. — INDEX: Rangierbahnhof Ost 1972 night · 15 shots, 5 hits
full/M8_J2.png region [900,700,2400,1800]: mid-stride walk with the rear sole lifted (correct); SMG with curved mag held lowered in one hand; dark tactical suit with white piping; vision saw no contact shadow under either foot on the blue carpet. — INDEX: Run/Stand · spread 11.32°
full/M7_J5.png region [700,300,2500,1500]: rifle shouldered with both hands; enemy hit and falling back to the ground (not floating), lower body clipping into bushes; "WHAK!" / "DOWN!" lettering; heavy ink on the foreground figure, thinner on the distant one (good depth hierarchy). — INDEX: 7 shots, 4 body hits, bots 12→11
full/M10_J3.png region [900,600,2300,1800]: 9mm held muzzle-down, fingers wrapped around the grip with the thumb along the frame (best hand in the set). Vision placed the pistol in the left hand (possible misread). Hoodie, cargo pants and sneakers fit 2010; a black contact shadow under the planted shoe; no clipping with alley walls or crate. — INDEX: Run/Stand · spread 10.36° · 3 shots
features/body_lineup_2.png region [1100,200,2100,1300]: face is drawn, not modelled (goggle eyes, line nose/mouth, long angular jaw, thick outer and thin inner ink). Helmet sits high without clipping; tube neck and blocky shoulder; mitten hand on the AK handguard; stock tucks behind the arm, so shoulder contact is ambiguous. — INDEX: bot1 front close · Proving Ground 1965
Pixel probe (PIL, region [600,300,2600,1450] of every M*_J8, share of pixels with max(R,G,B)<40, a rough "ink" share): M0 .047 · M1 .021 · M2 .143 (fail screen) · M3 .041 · M4 .112 · M5 .008 · M6 .025 · M7 .046 · M8 .068 · M9 .024 · M10 .042. The sepia M5 and the dusk M6/M9 frames carry very little true-black line.

## Per level
M0: art 4 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — clean cel and ink training range. The red-beret player reads well, but the enemy silhouettes are dummy-like and the ejected casings hang mid-air in stills (fine as VFX).
M1: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — 1954 Alpine village props (signpost "Cable Car", well, steep roofs, pines) fit the era. Enemies are tiny and the night swallows them. The SMG is often one-handed with loose hand contact.
M2: art 3 · readability 3 · craft 2 · atmosphere 4 · gameplay-feel 2 — the dress-and-bob silhouette, scooter, van and stucco fit the 1959 Riviera, but no pistol was found in the hands (M2_J5, possible misread). The player is dead by J6 (hp 0), so 4/9 frames are the fail screen and there is no body or death pose.
M3: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 3 — good era kit: suppressor clearly visible, 1960s truck, radar tower, palms. Mitten hands. 35 shots for 0 body hits weakens the promise of impact.
M4: art 3 · readability 3 · craft 3 · atmosphere 3 · gameplay-feel 3 — the player is a black suit with a featureless black head, and enemies read as the same mesh in red outline (possible misread). Yachts and lamps are generic, not clearly 1968 Monaco.
M5: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — DR boxcars and the "RBF OST" sign on posts are the best period props. The sepia palette is low on true ink (.008), and vision flagged feet slightly above the rails (#2, #9; unverified).
M6: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — "PORT AUTONOME DE MARSEILLE" / "DOUANE" signs, cranes, containers and the 70s truck nail the place. The revolver is holstered while walking (correct carry). Enemies are hardly visible, and 19 shots landed 0 hits.
M7: art 4 · readability 4 · craft 3 · atmosphere 4 · gameplay-feel 4 — boonie hat and fatigues fit 1985. The rifle is shouldered two-handed and the hit enemy falls with "WHAK!/DOWN!", the most tactile frame set. The downed body clips into bushes, and ground props lack contact shadows.
M8: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — strong Nakatomi read (cubicles, CRTs, grid carpet). Enemies are generic dark silhouettes, and the walking feet have no contact shadow (M8_J2).
M9: art 4 · readability 3 · craft 3 · atmosphere 4 · gameplay-feel 3 — the trench coat and bob, neon bilingual signs, "B2 ENTRANCE" and tiled plaza fit 1997 HK. Enemies are small and faceless, and the snub revolver is slightly oversized (readability choice).
M10: art 4 · readability 4 · craft 3 · atmosphere 3 · gameplay-feel 3 — the best hand-on-weapon in the set and a grounded shoe with a shadow. The blue and white medina is good, but the English-only signage weakens Tangier.

## Features
features/body_lineup_2.png: 3 — readable, era-ambiguous soldier with a drawn comic face. But it is all mitten hands, a tube neck and a stock that is not seated in the shoulder pocket; no contact shadow.
features/hands_weapons_2.png: 3 — AK silhouette is right (curved mag, wood furniture) and the pistol stays holstered on the hip (good body carry). Only the firing hand is on the rifle, with no support hand on the handguard.
features/hands_weapons_3.png: 2 — the "12ga pump" has no visible pump fore-end or tube magazine. Hands sit on the stock wrist and near the muzzle, not on the pump, intersect the gun, and read oversized.
features/grip_front_3.png: 3 — on the switch the rifle goes onto the back on a sling (does not vanish: good), and the .45 is in hand. The sling and rifle clip into the shoulder and chest, and the hands overlap the pistol.
features/headshot_panels_1.png: 4 — 3 insets (head close-up with a drawn face + "PAF!", turn, fall + "THUD") are proper XIII. In the main view the ragdoll partially clips into a crate or the ground.
features/landmark_m8_1.png: 4 — strong half-lit late-80s tower with a "HALCYON" neon sign and caption box. No vehicles, and the street lamps and pole bases sit loosely on the ground.
features/mission_intro_m1_3.png: 4 — the 1954 guard silhouette (peaked cap, SMG across the chest) with snow halftone is a fine comic shot. Feet intersect the ground plane slightly, and no castle is in this shot.
(Other features were not inspected under my lens; no score.)

## Overall
art: 4 — consistent cel, ink and halftone over every level, with good per-era palettes. Line weight thins out in the sepia and dusk levels.
readability: 3 — the player always reads clearly. Enemies are often tiny, faceless or dark-on-dark (M1, M4, M6, M9).
craft: 3 — costumes and period props are well chosen per era. But every hand is a mitten (except M10), support-hand placement on long guns is wrong or missing (shotgun, AK), slings and stocks clip, the pocket pistol may be missing in M2, contact shadows are missing (M8_J2), and the downed bodies clip.
atmosphere: 4 — signs and vehicles carry the eras well (DR, Douane, Halcyon, Golden Harbour). M4 and M10 are more generic.
gameplay-feel: 3 — M7 shows real impact. Elsewhere there are many 0-hit runs (M3 35/0, M6 19/0) and an early death in M2.
VOTE: FAIL — the look is the comic shooter asked for, but hands-on-weapons, the long-gun grips and body/prop contact are not yet good enough to show the owner as finished craft.

## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. features/hands_weapons_3.png (shotgun, hip pose): model a distinct pump fore-end and tube magazine. Put an IK support-hand target on the pump and the firing hand on the pistol grip, and scale the gun down to about hip-to-knee length.
2. features/hands_weapons_2.png (AK, side): add a left-hand IK target on the handguard so long guns are always two-handed. Apply the same rule to the M1/M8 SMGs, which are often one-handed.
3. full/M2_J5.png [1200,500,2200,1300]: verify the 7.65 pocket-pistol mesh is attached to the hand bone in the female/dress rig. If it is, scale it up about 1.3× so it reads at shoulder-camera distance.
4. All characters (body_lineup_2 [1100,200,2100,1300], M2_J5, M10_J3): replace mitten hands with a 3-finger + thumb grip pose per weapon class. M10_J3's wrapped grip is the reference.
5. full/M8_J2.png [900,700,2400,1800] and full/M7 ground props: add a contact-shadow blob or ink ground line under feet and ground props when the cast shadow is absent, so figures and objects stop looking like they hover.
6. features/grip_front_3.png (slung rifle): offset the back-sling socket a few cm off the torso and add a sling collision capsule for the chest and shoulder, so the slung rifle stops clipping.
7. full/M7_J5.png [700,300,2500,1500] and headshot_panels_1 main view: keep downed bodies clear of foliage and crates with a ragdoll settle pass (push out of props), or fade foliage around corpses.
8. full/M4 sheet, J7/J9 enemies: give enemies distinct role/era costumes, with a 1968 harbour-guard uniform and a visible face instead of the player's black mesh in a red outline. Do the same for the faceless enemies in M8/M9 so they read as people, not dummies.
