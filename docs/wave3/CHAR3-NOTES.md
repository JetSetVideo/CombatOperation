# CHAR3 — wave 3 notes (3D artist + Historian: loadout on the body, weapons, faces, dress, VoPo, hands)

Owner of `plugins/rig.rs`, `plugins/gear.rs`, `crates/co_body/**` (took over CHAR2). Fixes: G1, G3 (faces, with FXHUD4),
G8 character parts (weapon silhouettes = labels, M2 1959 dress, M5 VoPo/Trapo greatcoats + caps), hands at play scale.

## What changed
### G1 — the body shows only the active loadout
- `co_body::gear::{CarryPolicy, carry_policy(mission), body_shows(policy, spot, held_long)}` (pure, tested):
  - Military (M0 range recruit, M1 commando, M7 jungle commando): ONE long gun slung on the back, and only while a SIDEARM is
    in the hands; hip holster + belt grenades shown.
  - Covert (M3, M5, M6, M8, M9, M10 — plain-clothes agents / cops): no long gun on the body ever; holster + belt shown.
  - Concealed (M2 cocktail dress, M4 catsuit): nothing but the weapon in the hands (clutch / thigh rig out of sight).
  - Never two long guns: a long gun in the hands (or travelling to the back) empties the back.
- `plugins/gear.rs`: `Gear.policy` (player from `LevelInfo.mission_id`, bots military — they only carry their held gun); the
  back slot, holster and belt obey `body_shows`; a weapon drawn from a hidden spot appears in the hands at the hand-over
  (`held_in_switch`) instead of flying out of an invisible sling. The loadout itself is still COMBAT's rule (`player_loadout`
  = `combat.rs::equip_player`: mission loadout when it names 5 catalogue weapons, else `era_loadout`) and the hands follow
  `LoadoutView.weapon_name`.
- Telemetry (player): `gear_policy` 0/1/2, `gear_slung`, `gear_body_long` = `gear_long_on_body` (long guns drawn on the body
  incl. the hands), `gear_hidden_with_rig`.
- CAMERA3 R1: while `camera_player_hidden` > 0.5 the hand item, carried items and the strap hide with the rig root.

### Weapon silhouettes = labels (J14 #7, J19 M7)
- M16 (`ar556`, ModernAssault): straight-line black stock in line with the bore, carry handle with its window (rear post with
  aperture, front post, top bar; top at y 0.089 m vs AK sights < 0.06), A-frame front sight tower, round ribbed handguard,
  straight 20-round magazine, slim birdcage. The AK keeps wood, banana magazine, gas tube, dropped stock.
- Polymer furniture darker (0.085) so a 1980s black rifle never grades to "wood brown" under the M7 maroon grade.
- `.22` suppressed pistol (`p22s`): can 45 % of the gun (0.135 m), 45 mm diameter (slide 32 mm), bright end rings.
- QA hook `CO_CHAR3_GUNS=1` (gear.rs `gun_rack`, PostStartup): every catalogue model on a rack 3 m +X of the spawn, right side
  to the camera, catalogue order (stderr lists `[char3] rack col/row: id`); `python3 artifacts/char3/guns.py <tag> [mission]`.

### G3 faces (enemy face readable in the XIII panel close-up)
- Eye whites 21 x 14.5 mm (was 18 x 12.5), pupils 11 x 14.5 mm (was 8.5 x 12), heavier lid line + lower-lid tick, scowling
  brows 50 x 16 mm (was 46 x 13), heavier nose shadow/nostril, mouth 48 x 8.5 mm (was 42 x 6.5), chin tick.
- Helmet rim tipped up at the front (rim at y 0.144 + 0.22 rad tilt) so it rides above the brows; cap/ball-cap visors lifted.
- FXHUD4's panel 1 (tall portrait, fov ~20, ~0.8 m) frames the same view as `looks.py` "face * panel" shots (fov 20, 0.95 m).

### M2 1959 cocktail dress (J19 #2, J14)
- Full bell skirt from the waist to 5 cm below the knee (hem = 1.95 x hip, waist = 0.5 x hem; new 0.5 taper in `TAPERS`), even darker hem band, 8 pleat
  lines, black waist sash + back bow; the ragged cloth panels are gone for skirts. Short white evening gloves with a cuff band over the lower forearm, court shoes
  with a stiletto post and pointed toe (was a block heel).

### M5 1972 East Berlin (J19 #3)
- Guards/officers: Volkspolizei greatcoats (stone grey, officer darker + gloves), double-breasted (2 x 3 bright buttons), coat
  tails to below the knee; heavies = Transportpolizei dark-blue greatcoats. New `Headgear::PeakedCap` (Schirmmuetze: flat
  crown raised at the front, cloth band in the accent colour — dark green VoPo / black Trapo — black visor clear of the brows).

### Hands (J14 #4 "mitten blocks")
- Finger blocks 12 mm on a 23 mm pitch: 11 mm gaps (were 6 mm), fanned +-0.1 rad (relaxed 1.6x). Projected at the jury's
  3200 px play framing (3 m, vfov 52 deg, ~615 px/m) a gap is ~6.8 px (was ~3.7 px).

## Tests (OBSERVED)
- `CARGO_TARGET_DIR=target-char3 cargo test -p co_body`: 38 passed (wave 2: 37). New `carry_policy_shows_only_the_active_loadout`;
  `silhouettes_carry_their_signature_parts` extended (.22 can >= 40 % length and >= 1.3x slide height; M16 carry-handle top
  > 0.085 vs AK < 0.06; M16 one straight magazine + round handguard; M16 stock centre >= 1 cm higher than the AK's).
- MOTION4's `cargo test -p co_motion --test motion4` on the new models (my target dir): 5 passed (clip 0 on every weapon/pose).
- Client: `cargo build -p co_game` 0 errors / 0 warnings in rig.rs, gear.rs, co_body; tour 3 s prints SUMMARY after every patch.

## Scenarios / tools
- `artifacts/char3/g1.py <tag> [missions] [--full]` — G1 closure: 5 slots cycled with the camera on the back; per-frame numbers.
- `artifacts/char3/looks.py <tag> <missions> [gun_slot]` — agent front/back, held gun side, faction lineup, 3 panel-style face
  close-ups (fov 20), relaxed hand + pistol grip close-ups (`CO_CHAR2_LINEUP=1` mannequins).
- `artifacts/char3/guns.py <tag> [mission]` — weapon rack.
- Frozen binaries `artifacts/char3/bin/co_{a..f}` (co_f = current). Harness labels lag shots by ~1 key under load: pick by PNG.

## Before / after (V2 frame -> wave-3 frame, close-up, number)
| item | before (docs/jury/V2/inputs) | after (artifacts/shots/w3-char3) | close-up + number |
|---|---|---|---|
| G1 M2 dress | full/M2_J3.png [1067,450,2133,1650] "black rifle sling with a buckle crosses the dress" | a1/m2/002_005.2s.png (back), g1a m2 003 | "her back is completely clear of any weapons, straps or slings"; `gear_policy` 2, `gear_slung` 0, `gear_body_long` 0 with the pistol |
| G1 M6 cop | full/M6_J4.png "a long gun still slung across the back" | a2/m6/002_005.3s.png | "no rifle/shotgun, no sling strap; pistol in hand, holster on the hip"; policy 1, slung 0 |
| G1 M7 two rifles | full/M7_J6.png "a second rifle slung on the back" | a1/m7/002_005.2s.png | "no rifle or sling strap on the back", holster on the hip; policy 0, slung 0, body_long 1 (the held M16) |
| G1 all missions | J14/J18/J19/J20 | g1all (all 5 slots x 11 missions) | see closure numbers below |
| M16 vs AK | full/M7_J6.png [200,250,1600,1150] "AK-style, wood stock, banana mag" | guns1/003_006.5s.png [1200,200,2050,500] | rack: "solid black stock, straight magazine, carrying handle on top ... strongly resembles an M16"; AK rows "wooden stock, curved banana magazine, AK-47"; test numbers above |
| .22 suppressor | J14 M3 "silencer not legible" | guns1/003_006.5s.png [150,150,1000,1650] | "the topmost handgun has a cylindrical suppressor tube extending beyond the slide"; can 0.135 m x 45 mm |
| G3 faces | features/headshot_panels_3.png [1000,0,3200,900] "grey helmet with NO face features" | a2/m0/005_010.8s.png [800,100,2400,1700] (M0 OPFOR helmet, fov 20) | "whites + black pupils, thick black brows, nose, mouth bar clearly visible; helmet does not cover the eyes; stern expression"; same on a1/m7/005 (boonie) |
| G3 face IN the XIII strip | features/headshot_panels_3.png (no face) | strip1/031_007.9s.png [0,0,2000,900] (`fxhud4_strip`, binary co_e, headshot served, `hud_strip_vis_s` 0.48) | panel 1 "close-up portrait: thick black eyebrows, two eyes with dark pupils, a large nose, a moustache, a mouth line; green helmet"; 2 of 3 runs landed a headshot, strip on screen 2.09-2.31 s |
| M2 dress | full/M2_J3.png "straight, slightly flared, mid-thigh, slit"; J19 M2_J4 "tunic" | a1/m2/001_003.4s.png (flare 1.45) -> m2front2/004_007.0s.png [900,100,2300,1800] (flare 1.95, co_f) | "fitted bodice, cinched waist, wide flared skirt, hem ~2-2.5x the waist, below the knee, white gloves to mid-forearm, mid/late 1950s" (VERIFY on flare 1.45: hem/hip ~1.7 "moderate A-line") |
| M5 VoPo | J19 M5 "no VoPo/Transportpolizei uniforms" | a1/m5/005_010.9s.png (lineup, `CO_CHAR2_LINEUP=1`) | "7 figures in long below-knee coats, double-breasted with two rows of buttons, and peaked caps" |
| M2 gloves | J19 "gloves" asked | m2front/002_004.3s.png (front close, binary co_e) | "white gloves vs tan arms, a clear glove edge/cuff on each forearm, separate fingers and a thumb" (cuff band added after a read saw the gloves as skin) |
| hands | full/M6_J4.png "mitten blocks with no separate fingers" | a4/m0/008_015.1s.png [600,200,2600,1600] (close-up) | "four separate fingers, each two segments separated by visible gaps, a distinct thumb: reads as a hand with fingers, not a mitten"; gap 11 mm = ~6.8 px at play scale (was 6 mm / 3.7 px) |

## Closure numbers
- G1 (`g1.py g1all`, binary co_d, 11 missions x 5 slots cycled, 12 frames each = 132 frames; `artifacts/char3/g1_g1all.json`):
  max `gear_body_long` = 1 on all 11 missions; max `gear_slung` = 0 on M2/M3/M4/M5/M6/M8/M9/M10 (policy 1/2) and 1 on
  M0/M1/M7 (policy 0, only with a sidearm in the hands). VERIFY's independent `qa_w3` sweep: 11/11 PASS (board-VERIFY).
- Weapons: co_body test numbers above; rack frame reads M16 / AK / suppressor correctly.
- Faces: 3/3 panel-style close-ups (M0 helmet, M7 boonie, M2) read "whites + pupils, brows, nose, mouth, stern expression".

## Cost (swarm load, `valid_perf: false`; my own counters)
- `gear_us` 14-56 us/frame (wave 2: 36-60); `rig_update_us` 54-770 us/frame for 7-20 actors (spikes = sibling load).

## Open items
- M7 from behind at low ready (VERIFY r1/m7/009, crop): the HELD M16 (`gear_player_model` 11, `gear_slung` 0, no strap entity) reads
  as "a rifle slung on the back with a strap + a pistol in the hand" in 2 vision reads. The body draws no second gun; it is the
  held rifle's low-ready silhouette behind the hip (MOTION4 pose + my model). Candidate fix next wave: a lighter M16 accent
  (carry handle / handguard rings) so the held gun separates from the back.
- M2 skirt is a straight-sided cone (A-line read), not a rounded petticoat bell: a curved profile needs a custom mesh.
- Hands at true play distance: the close-up reads "four fingers + thumb"; at the over-the-shoulder distance vision reads on
  dark/occluded hands stay unreliable (several conflicting reads). No gameplay-distance closure frame yet.
- Vision reads of the HELD M16 from behind at low ready still say "AK" on the whole frame (one crop said M16 with carry
  handle, another AK): the silhouette is mostly hidden by the arm at that angle; the rack frame is the unambiguous read.
- Bots still carry only their held weapon (no holster/back items) — unchanged from wave 2.
