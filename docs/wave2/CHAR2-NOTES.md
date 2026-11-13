# CHAR2 — wave 2 notes (3D artist + Historian: wardrobe, weapons, hands, faces)

Owner of `plugins/rig.rs`, `plugins/gear.rs`, `crates/co_body/**` (took over GEAR's wave-1b code). Fixes F8 (models) + F11.

## What changed
### F11 era wardrobe — `co_body::wardrobe` (new, pure, 4 tests)
- `outfit_for(archetype, sex, mission, year, seed, is_player)`: the player wears the mission agent's dossier costume, and bots
  wear their faction's uniform for their role (Guard / Heavy / Officer / Sniper / Civilian). Every `OutfitHint` carries a `look`
  code (agent = mission x 10, bot = mission x 10 + role, 900 + era = fallback). `look_name(code)` gives the readable name.
- Agents: M0 1965 recruit in an olive commando sweater + maroon beret · M1 1954 Hugo in a white snow smock + knit cap + scarf ·
  M2 1959 Celeste in a wine-red cocktail dress (skirt cloth panels, pearls, heels, chignon) · M3 1963 Crane in a khaki bush
  shirt with rolled sleeves · M4 1968 Vittoria in an aubergine roll-neck catsuit + gloves · M5 1972 Feld in a quilted work
  jacket, flat cap and scarf · M6 1977 Mercadier in a tan leather jacket + denim flares · M7 1985 Calderon in ERDL jungle
  fatigues + boonie · M8 1988 Dana Whitlock in a cranberry power suit with shoulder pads, BAREFOOT · M9 1997 Kit Lau in a
  khaki hooded rain jacket, jeans and sneakers · M10 2010 Nour in a terracotta hoodie, cargo pants and sneakers.
- Factions: M1 Grey Hand (loden mountain kit, black leather greatcoat officer, snow-smock sniper) · M2 Syndicat Opale (white
  dinner jackets, black tuxedos, party dresses) · M3 Obsidian (WHITE OVERALLS + hard hats, beret officer) · M4 Varga (sailor
  whites, dark suits + sunglasses) · M5 Section Grey (stone-grey railway police, greatcoat officer) · M6 Carlotti (leather +
  flares, docker overalls) · M7 Frente Sombra (TIGER STRIPE, beret + shades colonel) · M8 Kessel (charcoal kit + vests, grey-
  suit boss) · M9 Jade Lantern (black suits, print shirts, white-suit "Mirror") · M10 HOLLIS (coyote softshell, plate
  carrier, ball cap; medina civilians in djellabas).
- rig.rs no longer paints every jacket with `NeedsRig.outfit` (that single colour was the "universal blue coat").
  New pieces: dress/skirt + closed cloth panels, robe, hoodie (hood, kangaroo pocket, strings), overalls/parka zips,
  turtleneck, lapels, bow tie, necklace, shoulder pads, rolled/short/bare sleeves (`Attach::Band`), flares, cargo pockets
  (`Attach::SegBox`), camo stripes (tiger) and blotches (ERDL) on torso + limbs, shoes / heels / bare feet, flat cap,
  ball cap, hard hat, hood, bandana, bun hair.
- Sex comes from PARENT's `mission.rs::cast_agent` (`NeedsRig.archetype`, women in M2/M4/M8/M9/M10).

### F8 models
- AK curved magazine: `GunSpec` builds magazines with curve >= 0.2 rad as a 4-segment banana arc (tilt 0.25 -> 1.6 x curve;
  AK bend 0.51 rad). This covers the AK and the compact SMG. Test `ak_magazine_is_a_curved_banana`.
- Sling: at most ONE long gun on the back (`CarrySpot::Stowed` for the others). The back gun is the last long gun held,
  or the previous one while a long gun is in the hands, and nothing goes on the back while the held long gun travels to it.
  Its bore sits `SLING_OFFSET` 5 cm off the back. Every frame it is pushed out of the torso hit capsules + 1 cm
  (`co_body::gear::sling_clear`). A 5-segment webbing strap runs from the front swivel over the left shoulder, across the
  chest to the right hip, then to the butt swivel.
- Hands: palm + 4 two-segment finger blocks (6 mm gaps so the ink pass draws each finger) + a two-block thumb, in 3 shapes:
  grip / cup / relaxed. rig.rs swaps the mesh from `WeaponGrip`:
  - a held two-handed gun under 0.4 m puts the LEFT hand in the cup shape (half-curled fingers, thumb forward), but only
    while the two palms are < 15 cm apart (MOTION3's one-handed pistol low ready leaves the left hand relaxed);
  - long guns close both hands;
  - empty, holstered or ragdolled hands relax.
- Gear follows MOTION3's hand axis always (MOTION3-1 patch): `dir = hand_dir` whenever the pose is MOTION's.

### Faces (panel scale)
- Features sit on the skull/jaw surface (`face_z`): bold pupils over eye whites, lid lines, brows, nose shadow + nostril
  line, mouth line. Men add mouth-corner ticks + cheek creases; women get lash flicks, thin two-stroke brows, a closed
  mouth line and lips. Seeded moustaches on male bots; sunglasses per wardrobe.

## Tests (OBSERVED)
- `CARGO_TARGET_DIR=target-char2 cargo test -p co_body`: 37 passed. Wave 1b had 31. New: 4 wardrobe tests
  (`every_mission_agent_has_its_own_costume`, `dossier_specific_costumes`, `faction_uniforms_follow_the_dossiers`,
  `every_role_in_every_mission_is_covered_and_deterministic`), `ak_magazine_is_a_curved_banana`,
  `slung_long_guns_never_enter_the_torso`. The last covers 6 archetypes x 2 sexes x 6 leans/twists x 7 long guns and prints
  `worst penetration before 8.1 cm, after -0.01 cm, max push 11.1 cm`.
- `cargo test -p co_motion` (with the new gun specs): 5 + 11 + 12 pass. motion3.rs is 10/11; the failure is MOTION3's
  in-progress `ragdoll_draped_over_cover_slides_to_the_floor`, which does not involve gun specs.
- Client `cargo build -p co_game`: 0 errors, 0 warnings in rig.rs / gear.rs / co_body.

## Scenarios / tools
- `artifacts/char2/wardrobe.py <tag> [missions]` probes the spawn and writes + runs `scenarios/char2_wardrobe_m<m>.json`
  (agent front, face, back/sling). Modes:
  - `CHAR2_MODE=lineup` + `CO_CHAR2_LINEUP=1` (rig.rs QA hook): 7 static unarmed mannequins of every role in the mission's
    faction wardrobe, 4 m on +X of the spawn, so the uniforms are deterministic. Bots patrol, which makes them a poor
    target for these shots.
  - `CHAR2_MODE=bots` (nearest bots): unreliable, kept for reference.
- `scenarios/char2_hands.json` (M0): pistol ADS cup grip from the front-left, AK low ready from the left side (magazine),
  AK ADS.

## Before / after (V1 frame -> wave-2 frame, close-up, number)
| F | before (docs/jury/V1/inputs) | after (artifacts/shots/w2-char2) | close-up + number |
|---|---|---|---|
| F11 agent M2 | full/M2_J3.png (blue coat + hat) | w2/m2/001_003.7s.png, face w2/m2/002_005.3s.png | [1100,200,2100,1100]: "white eyes + black pupils, closed mouth line + lips"; `rig_player_look` 20, `rig_player_female` 1 |
| F11 agent M7 | full/M7_J4.png (blue suit) | w2/m7/003_007.3s.png | [1000,300,2200,1800]: "camouflage blotches, short sleeves"; look 70 |
| F11 agent M10 | full/M10_J4.png | w2/m10/001_003.7s.png | [1000,300,2200,1800]: "hoodie with kangaroo pocket, olive trousers with thigh pockets, white sneakers, ponytail"; look 100 |
| F11 bots | features/body_lineup_2.png (one generic soldier) | l1/m3/002_005.1s.png, l1/m2/002_005.0s.png, l1/m7/002_005.0s.png | M3 "one-piece coveralls, white hard hats, beret, brim hat"; M2 "white jacket + black bow tie, black suits"; M7 "green camouflage x5, plain civilians x2"; `rig_looks` 6 per level |
| F8 sling | full/M4_J3.png, full/M6_J3.png (crossed guns clipping) | w1/m2/003_006.6s.png, w2/m7/003_007.3s.png | [1000,250,2200,1150]: "rifle drawn entirely on top of the body, does not cut into it"; `gear_slung` 1, `gear_sling_clip_cm` 0.0 on all 11 missions; push 2.0-4.9 cm |
| F8 AK mag | features/hands_weapons_2.png (straight mag) | hands1/002_006.6s.png | 1280 px read: "distinctly curved banana magazine bending toward the muzzle"; test bend 0.51 rad > 0.35 |
| F8 hands / cup | features/grip_front_3.png (mushy support hand) | hands1/001_003.6s.png | [1000,400,2600,1400]: "support hand wraps under the firing hand, thumb forward along the slide, separate finger blocks"; `rig_hand_cup` 1, foregrip gap 4.8 cm |

## Cost (swarm load, `valid_perf: false`; my own counters)
- `gear_us` 36-60 us/frame (wave 1b 14 us; the extra is the player's per-frame hit capsules for `sling_clear`).
- `rig_update_us` 20-117 us/frame for 5-20 actors.

## Open items
- SETS-C-R1 FAIL (open): a robed woman mannequin in the M10 lineup (`CO_CHAR2_LINEUP=1`, `fix_m10/002_005.0s.png` [1400,200,2800,1700])
  shows one forearm ending in a stump. The rigid skirt/robe flare is already narrowed (1.3/1.22 -> 1.08/1.04); suspect a front
  robe cloth panel covering the relaxed hand in the rest pose. Next: drop/shorten the robe's front panels and re-shoot.
- Female read of the faces is "slightly female" (vision). Hair (bob / bun / ponytail) and lips carry it; brows still read heavy.
- Night levels (M5): lineup colours read "dark blue" under moonlight. RENDER2's rim light / colour script owns that.
- Mid-switch, the previously slung gun pops out while the held long gun travels to the back (no overlap; a pop, not a blend).
- Bots carry only their held weapon (no back gun), as in wave 1b.

## Requests to PARENT
- None blocking. Optional: harness camera keys relative to the player (`cam_rel`) would make per-mission wardrobe shots
  deterministic without the probe pass.
