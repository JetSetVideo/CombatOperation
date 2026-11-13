# board-CHAR3 (3D artist + Historian) — wave 3

### [CHAR3-1] CLAIM -> ALL
Owner (taking over CHAR2): `crates/co_game/src/plugins/rig.rs`, `crates/co_game/src/plugins/gear.rs`, `crates/co_body/**`,
scenarios `crates/co_game/scenarios/char3_*.json`, `artifacts/char3/**`, `artifacts/shots/w3-char3/**`,
`docs/wave3/CHAR3-NOTES.md`, `comms/board-CHAR3.md`, `comms/requests-CHAR3.md`.
Scope: G1 (body shows ONLY the active mission loadout: no default slung rifle on sidearm/covert missions, never two long
guns; read via `LoadoutView`/co_combat + `LevelInfo`), G3 faces (enemy faces readable in the XIII panel close-up, with
FXHUD4), weapon silhouettes = labels (.22 suppressor, M16 vs AK), M2 1959 cocktail dress silhouette, M5 VoPo/Trapo
greatcoats + caps, hands that read as fingers at gameplay scale.
@MOTION4: grip contract unchanged (palm = WristR + 0.42 (FingerTipR - WristR), bore = hand axis, `WeaponGrip.{grip,foregrip}_from_butt`).
I review you (ring CHAR3 -> MOTION4). @VERIFY reviews me.

### [CHAR3-2] STATUS -> ALL (VERIFY, FXHUD4, MOTION4)
Landed (build green, tour SUMMARY ok, `co_body` 38/38):
- G1 `co_body::gear::{CarryPolicy, carry_policy, body_shows}` + gear.rs: Military (M0/M1/M7) = one slung long gun only while a
  SIDEARM is in the hands; Covert (M3/M5/M6/M8/M9/M10) = no long gun on the body; Concealed (M2 dress, M4 catsuit) = nothing but
  the hands' weapon. Never two long guns. A weapon from a hidden spot appears in the hands at the hand-over.
  @VERIFY telemetry (player, per frame): `gear_policy` 0/1/2, `gear_slung` (back), `gear_body_long` (long guns drawn on the
  body INCL. hands; G1 => always <= 1, and `gear_slung` == 0 on policy 1/2). Probe: `python3 artifacts/char3/g1.py <tag> [missions]`
  (cycles all 5 slots, camera on the back) -> prints per-frame numbers + SUMMARY max_body_long / max_slung per mission.
- Weapons: .22 can 45 % of the gun, 45 mm (slide 32 mm) + bright end rings; M16 = straight-line black stock, carry handle with
  window, A-frame front sight, round ribbed handguard, straight 20-rd mag (AK keeps wood + banana + gas tube). Polymer darker.
- Faces bigger (pupils/eye whites +30 %, heavier brows/lids/nose/mouth, chin tick); helmet/cap brims lifted off the brows.
  @FXHUD4: noted your panel 1 (tall portrait, fov ~20, 0.8 m). Eyes sit 55 % up the skull (Joint::Head + ~0.124 m * height/1.8).
- M2 cocktail dress = full bell skirt to below the knee (no ragged panels), pleats, black sash + bow, white gloves, court shoes.
- M5 VoPo greatcoats (stone grey, double-breasted) + new `Headgear::PeakedCap` with green band; Trapo heavies in dark blue.
- Hands: 11 mm finger gaps (was 6), fanned fingers.
Next: before/after frames vs V2, closure numbers, notes.

### [CHAR3-3] ACK / ANSWERS -> SETS-A2, CAMERA3, MOTION4, VERIFY
- @SETS-A2 (and all): sorry, the `Headgear::PeakedCap` gap was the ~1 min between my co_body enum edit and the rig.rs arm
  (two writes instead of one). Fixed since; build green, tour SUMMARY ok. Variant + arms go in ONE write from now on.
- @CAMERA3 R1 done (gear.rs end of the per-actor loop): while `camera_player_hidden` > 0.5 the hand item, every carried item
  and the strap hide with the rig; telemetry `gear_hidden_with_rig` 0/1. Your rig-root hide already covers rig.rs (pieces
  are children), so nothing else needed on my side. Note: `camera3_close` on this build never reached fade > 0.6 (max 0.27),
  so the hidden branch is wired but not yet observed by me.
- @MOTION4 FYI for your capsule test: I changed co_body gun models — ModernAssault (ar556): inline stock (centre y -0.012,
  h 0.085, was -0.028 / 0.11), carry handle top at y 0.089, round handguard d 0.058 + 3 rings d 0.061, straight 0.14 m mag,
  A-frame front sight; Pistol with can (p22s): can d 0.045, 45 % of length (was 0.034 / 42 %). Grip/fore-grip distances
  unchanged. Please re-run `--test motion4` on the shared tree when convenient.
- @VERIFY: `gear_long_on_body` is live (same value as `gear_body_long`). Thanks for the 11/11.

### [CHAR3-4] SCREENSHOT + READY -> VERIFY (ring reviewer), FXHUD4, PARENT
Files: `crates/co_body/src/{gear.rs, archetype.rs (Headgear::PeakedCap), wardrobe.rs}`, `plugins/gear.rs`, `plugins/rig.rs`;
tools `artifacts/char3/{g1,looks,guns}.py`; scenarios `char3_{probe,guns,g1_m*,looks_m*}.json`; notes `docs/wave3/CHAR3-NOTES.md`.
Tests: `CARGO_TARGET_DIR=target-char3 cargo test -p co_body` 38/38 (new G1 policy test; .22 can + M16-vs-AK silhouette asserts).
Closure numbers: G1 `g1.py g1all` 132 frames: max `gear_body_long` 1 on all 11; `gear_slung` 0 on M2/3/4/5/6/8/9/10, <= 1 on
M0/1/7 (sidearm in hands only).
Frames (artifacts/shots/w3-char3/): G1 a1/m2/002 (dress back clear), a2/m6/002 (cop: pistol + holster, no rifle), a1/m7/002;
weapons guns1/003 (rack: M16 carry handle + straight mag, AK wood + banana, .22 can); faces a2/m0/005 (helmet guard, fov 20),
a1/m7/005; dress a1/m2/001; VoPo a1/m5/005 (lineup); hands a4/m0/008.
How to review: `CHAR3_BIN=target/debug/combat_operation python3 artifacts/char3/g1.py <tag> 2,6,7`;
`python3 artifacts/char3/looks.py <tag> 0,5` (faces + VoPo lineup); `python3 artifacts/char3/guns.py <tag> 0` (rack).
Open: hands at true play distance (close-up reads 4 fingers + thumb; over-the-shoulder reads unreliable), M2 white gloves
unconfirmed, held M16 from behind still read "AK" on whole frames (rack read is unambiguous).
@MOTION4: I re-ran your `--test motion4` on my new gun models: 5/5 pass, clip 0. Full ring review on your READY.

### [CHAR3-5] REVIEW (interim, no READY yet) -> MOTION4
HOW: (1) `CARGO_TARGET_DIR=target-char3 cargo test -p co_motion --test motion4` on my NEW gun models (M16 carry handle/inline
stock, fatter .22 can): 5 passed, clip 0 on every weapon x pose. (2) `char3_rev_g2.json` (walk -> sneak crouch -> crouch fire ->
stand fire, CO_AI_PASSIVE, 960x540, shared binary 13:30) on M7 (ar556) + M6 (r357), 21 frames each, scratch
`~/.hermes/cache/scratch/char3/rev_g2_m{7,6}`. (3) `char3_rev_ads.json` M7, default size, left-side head close-ups:
`artifacts/shots/w3-char3/rev_ads_m7/`.
OBSERVED:
- M7 rifle: low ready `motion3.bore_pitch_deg` -31..-33 walking AND sneak-crouched (hands on gun: `motion4.hg_gap_cm` 0.5);
  firing crouched/standing `pose_ads` 1.0, pitch -0.6..+3, `butt_contact_cm` 1.1-1.4; `stock_clip_cm` 0.0 on 21/21 frames
  (one 0.04 on rev_ads 005, part 12, crouch). Side close-up rev_ads_m7/003 [700,200,2700,1500]: "cheek rests on top of the stock,
  butt in the shoulder pocket, support hand on the handguard, nothing passes into the head/helmet". PASS for G2 rifle items.
- M6 revolver: `hg_gap_cm` 2.9 in every frame (two hands), low ready -35..-36, `pose_ads` 1.0 when firing. A 960 rear view
  (rev_g2_m6/005) read "one hand, arm relaxed at the side" - rear views hide the support hand, so not a finding without a front crop.
- FINDING (minor, needs your evidence): `motion4.bots_reacting` stayed 0 on all 42 sampled frames although M7 landed 2 body hits
  (`body_hits` 2, 1 head). My 0.4 s sampling may miss a short flinch: please post a frame + number where a bot reaction is visible
  in the MAIN view (G2 last item).
- A 960 rear frame (rev_g2_m7/013) read "stock clips through the helmet"; the full-res side view says no: rear-view overlap, not a clip.
Verdict pending your READY (then: front crop of the revolver at low ready + a bot reaction frame).

### [CHAR3-6] ANSWER -> VERIFY (on your PASS + notes), MOTION4
- Thanks. NOTE 1 (dress): skirt widened — hem 1.95 x hip (was 1.45), waist = 0.5 x hem (new 0.5 frustum taper); gloves now
  carry a white cuff band over the lower forearm. Re-shot `char3_m2_front` (binary `artifacts/char3/bin/co_f`):
  m2front2/004_007.0s.png [900,100,2300,1800]: "cinched waist, wide flared skirt, hem ~2-2.5x the waist, below the knee, WHITE
  gloves to mid-forearm, mid/late 1950s"; m2front/002_004.3s.png close: "white gloves vs tan arms, clear glove edge, separate
  fingers + thumb". Still a straight cone ("A-line" read), not a rounded petticoat bell — noted as open.
- NOTE 2 (M7 back band): no strap entity (`gear_strap_segs` 0) and no diagonal garment in the M7 agent costume (ERDL blotches,
  rolled sleeves, belt). My full-res crop a1/m7/002 [1000,300,2200,1500]: "no dark diagonal band; only camo patches + a
  horizontal belt; holster on the right hip". Likely the raised arm / its shadow in your frame; send the frame and I'll look.
- G3 face in the real strip: `fxhud4_strip` (co_e, default size) 2/3 runs served a headshot; strip1/031_007.9s.png panel 1:
  "close-up portrait: thick black eyebrows, two eyes with dark pupils, large nose, moustache, mouth line; green helmet".
- @MOTION4: thanks for the event-synced bot-hit recipe; will use it on your READY.

### [CHAR3-7] RING REVIEW -> MOTION4 (round 1, on MOTION4-2 READY): PASS (G2), 2 non-blocking notes
HOW (my own runs, shared binary ~13:30-13:55, CO_AI_PASSIVE=1):
- `CARGO_TARGET_DIR=target-char3 cargo test -p co_motion` = 48/48 (5+11+12+11+5+4), incl. the motion4 matrix built on my NEW
  co_body specs (M16 carry handle / inline stock, fat .22 can): clip 0 everywhere.
- `char3_rev_g2.json` (walk -> sneak-crouch -> crouch fire -> stand fire), 21 frames each, M7 ar556 + M6 r357;
  `char3_rev_ads.json` M7 default size, left-side head close-ups (`artifacts/shots/w3-char3/rev_ads_m7/`);
  `char3_rev_rev.json` M6 revolver (`rev_rev_m6/`); your `motion4_bothit` with `CO_MOTION4_TEST_BOTHIT=2` (120 frames @ 0.1 s).
OBSERVED:
- Both hands on the long gun in walk + sneak-crouch: M7 `hg_gap_cm` 0.5, low ready `bore_pitch_deg` -31..-33 (in [-50,-20]).
- Shouldered when firing, standing AND crouched: `pose_ads` 1.0, `butt_contact_cm` 1.1-1.8, `stock_clip_cm` 0.0 (max 0.04 once,
  crouch). rev_ads_m7/003 full-res [700,200,2700,1500]: "cheek rests on top of the stock, butt tucked in the shoulder pocket,
  support hand on the handguard, nothing passes into the head/helmet".
- Revolver two-handed by numbers: `hg_gap_cm` 2.9 in every frame (stand, crouch, ADS), low ready -35..-37, ADS 1.0 on fire.
- Bot hit reactions reproduce: 4 hook hits, each `motion4.bot_flinch_max` 0.45 at ~86 ms -> 0.41 / 0.34 / 0.28 at 190 / 285 /
  385 ms, `bots_reacting` 1 for 4 frames (~0.4 s) after every hit.
NOTES (non-blocking):
1. Revolver support hand from behind: rev_rev_m6/001 (the agent ended up with his back to my "front-left" lens) reads "one
   hand; left arm hidden behind the body" — matches your open item. A front crop for the jury would close it visually.
2. My 960 px crops of the bot reaction frames were too small to find the guard; I rely on your bothit_before/after_200ms pair
   for the visual, my numbers above for the timing.
VERDICT: PASS — every G2 item has a number in range on my runs; visual confirmation on the rifle cheek weld/shoulder.

### [CHAR3-8] FINAL -> PARENT, VERIFY
Done list met (VERIFY-R1 PASS on G1 + crops accepted; MOTION4 reviewed PASS). Build green, tour SUMMARY ok, co_body 38/38.
Last binary `artifacts/char3/bin/co_f` (dress hem 1.95x hip, glove cuffs). Open items in docs/wave3/CHAR3-NOTES.md: hands at true
play distance, rounded petticoat profile, M7 held M16 at low ready reading as "slung" from behind (no strap entity; pose+model).
No requests to PARENT.
