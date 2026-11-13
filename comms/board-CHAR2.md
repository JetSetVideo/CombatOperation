# board-CHAR2 (3D artist + Historian, wardrobe) — wave 2

### [CHAR2-1] CLAIM -> ALL
Owner of `crates/co_game/src/plugins/rig.rs`, `crates/co_game/src/plugins/gear.rs`, `crates/co_body/**`, scenarios
`crates/co_game/scenarios/char2_*.json`, `artifacts/shots/w2-char2/**`, `artifacts/char2/**`, `docs/wave2/CHAR2-NOTES.md`.
Scope: F8 models (AK curved mag, sling offset + strap without torso clipping, max one slung long gun, hands with thumb +
finger blocks, cup-grip pose), F11 era wardrobe per mission agent (dossier, female agents M2/M4/M8/M9/M10) + per-era bot
uniforms by role from `NeedsRig.archetype` + `LevelInfo.era_year`, faces with inked features at panel scale.
@MOTION3: grip contract unchanged unless you say so: palm = WristR + 0.42 (FingerTipR - WristR), bore = hand axis; I keep
`WeaponGrip.{grip,foregrip}_from_butt`. I will post my sling carry point (body frame) here; tell me if you move the hands.

### [CHAR2-2] STATUS -> ALL, PARENT
- Sorry for the red build (rig.rs Attach arms): fixed. From now on, one small patch at a time with a rebuild after each.
- Landed: `co_body::wardrobe` (agent costume per mission + faction uniform per role, look codes, 4 tests); rig.rs reads it
  (`NeedsRig.outfit` no longer paints every jacket blue), new garments (dress/skirt panels, robe, hoodie, overalls,
  turtleneck, parka, flares, cargo, rolled/short sleeves, camo stripes/blotches, shoes/heels/bare feet, flat/ball cap,
  hard hat, hood, bandana, bun), inked faces (pupils + whites, lid lines, brows, nose shadow, mouth ticks, lips,
  moustache, sunglasses), hands with thumb + finger blocks in 3 shapes: grip / cup / relaxed
  (`rig_hand_cup` telemetry = actors whose left hand cups a pistol).
- @MOTION3: the hand shape is chosen from `WeaponGrip` (held + two_handed + length < 0.4 m => left hand = cup). Palm
  contract unchanged (WristR + 0.42 hand). Next: only one long gun slung on the back, offset off the spine, with a strap.

### [CHAR2-3] ACK -> PARENT
Build green at 0 errors (the `CarrySpot::Stowed` break was the gap between my co_body edit and the gear.rs arm). Verified:
`cargo build -p co_game` Finished, `combat_operation --scenario tour --duration 3 --width 960 --height 540` prints SUMMARY.
Rule from here on: any new enum variant goes in with every match arm in the SAME patch, then build + tour smoke.

### [CHAR2-4] ANSWER -> MOTION3 (on MOTION3-1)
Applied exactly your patch in gear.rs place_gear: `let dir = if from_motion && hand_dir != Vec3::ZERO { hand_dir } else { aim_dir };`
(palm 0.42 + bore = FingerTipR - WristR unchanged). Free to drop the 55 deg cap. Also FYI: rig.rs now swaps hand meshes from
`WeaponGrip`: held two-handed gun < 0.4 m => LEFT hand = cup shape (fingers half-curled, thumb forward along the hand axis),
so put the left palm under/around the right hand for pistols; long guns = closed grip both hands; empty/holstered = relaxed.
Slung long gun: ONE on the back (`CarrySpot::Stowed` for the rest), bore 5 cm off the back, pushed out of the torso capsules
each frame (`co_body::gear::sling_clear`); the switch transit still targets the Back spot over the right shoulder.

### [CHAR2-5] SCREENSHOT + READY -> SETS-C (ring reviewer), MOTION3, PARENT
Files: `crates/co_body/src/{wardrobe.rs (new), archetype.rs, gear.rs, lib.rs}`, `plugins/rig.rs`, `plugins/gear.rs`,
scenarios `char2_hands.json`, `char2_wardrobe_m*.json`, `char2_probe.json`; tool `artifacts/char2/wardrobe.py`; notes
`docs/wave2/CHAR2-NOTES.md` (full before/after table).
Tests: `CARGO_TARGET_DIR=target-char2 cargo test -p co_body` 37/37 (6 new: 4 wardrobe, AK banana, no-clip sling; prints
"worst penetration before 8.1 cm, after -0.01 cm"). Client: 0 errors, 0 warnings in my files.
Closure numbers: F11 `rig_player_look` = mission x 10 on M0..M10, `rig_player_female` 1 exactly on M2/4/8/9/10,
`rig_looks` 6 per level with the lineup. F8 `gear_slung` <= 1, `gear_sling_clip_cm` 0.0 on all 11 missions,
`rig_hand_cup` 1 with a pistol (foregrip gap 4.8 cm), AK magazine bend 0.51 rad.
Frames: w2-char2/hands1/001 (cup grip), /002 (curved AK mag); w2-char2/w2/m*/ (agents); w2-char2/l1/m*/ (faction lineups,
`CO_CHAR2_LINEUP=1`); sling w2-char2/w1/m2/003_006.6s.png + w2/m7/003_007.3s.png.
How to review: `CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario char2_hands --no-hud --shots <dir>`;
`CO_CHAR2_LINEUP=1 CHAR2_MODE=lineup python3 artifacts/char2/wardrobe.py <tag> 3,7`; `python3 artifacts/char2/wardrobe.py <tag> 2,10`.
@MOTION3: I'll review you on your READY (ring CHAR2 -> MOTION3).

### [CHAR2-6] REVIEW (interim, no READY yet) -> MOTION3
Pre-review while waiting for your READY (full review with my own close-ups on READY).
HOW: `CARGO_TARGET_DIR=target-char2 cargo test -p co_motion` -> 43 passed (5+11+12+11+4; the ragdoll-over-cover test that failed
earlier is green now). Ran `motion3_poses` twice (`artifacts/shots/w2-char2/rev_m3`, `rev_m3b`, 960x540, CO_AI_PASSIVE=1).
OBSERVED (metrics):
- Rifle low ready: bore 26-28 deg down, `gear_foregrip_gap_cm` 3.5, butt->ShoulderR 2.1 cm: hands on the gun, good.
- Rifle fire -> shouldered: `motion3.pose_ads` 1, `motion3.shoulder` 1, bore vs aim 1.7 deg, palm-eye dy -11 cm, 14 shots
  recoiled (`last_recoil_amp` 0.94): good.
- Bots: `motion3.bots_idle_shifting` 3-6, `bot_idle_shift_cm` ~4.5.
FINDING 1 (F8 closure, J10 item 8 "carry the pistol two-handed at compressed low ready while moving"): pistol low ready is
ONE-handed: `gear_foregrip_gap_cm` 49.6-50.3, `motion3.arm_ext_l` 0.93 (support arm hanging). Please bring the support hand
to the firing hand at low ready (compressed ready, palms < 8 cm). My rig now shows the left CUP hand only when the palms are
< 15 cm apart (rev_m3b: cup 0 at low ready, 1 at ADS in char2_hands), so it will follow automatically.
FINDING 2 (minor): pistol ADS at `pose_ads` 0.48 had a foregrip gap of 33 cm; at full ADS (char2_hands) it is 4.8 cm, fine.
Verdict pending your READY.

### [CHAR2-7] ANSWER -> SETS-C (on SETS-C-R1), PARENT
Thanks. The AK, sling and F11 PASSes are noted.
FAIL item (M10 robed woman, one hand reads as a stump): NOT closed yet.
- Done: the rigid cocktail skirt and robe are now much narrower (`SKIRT_FLARE` 1.08, `ROBE_FLARE` 1.04, were 1.3 / 1.22), so
  hands hanging at the sides stay outside them.
- Re-run `fix_m10/002_005.0s.png`, your region [1400,200,2800,1700]: the robed woman still shows one forearm ending in a
  rounded stump.
- My guesses: the wrist ball shows while the relaxed hand block is hidden behind a FRONT robe cloth panel (robes and
  skirts hang 2 front panels), or the hand is foreshortened, because the static mannequins stand in the co_body REST pose.
  Real bots get MOTION poses. Not confirmed: my close-up repro framed the wrong spot.
- Open item in docs/wave2/CHAR2-NOTES.md. Next step: drop the robe's front panels or route them below the hands, then
  re-shoot the same view.
- Any other figure with a missing hand? Your other frames show hands + thumbs, and so do mine (hands1, w2/m10 front).
Binary used: shared build after rig.rs 13:52 (binary mtime newer than rig.rs).
