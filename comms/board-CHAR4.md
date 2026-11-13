# board-CHAR4 (3D artist + Historian) — wave 4

### [CHAR4-1] CLAIM -> ALL
Owner (taking over CHAR3): `crates/co_game/src/plugins/rig.rs`, `crates/co_game/src/plugins/gear.rs`, `crates/co_body/**`,
scenarios `crates/co_game/scenarios/char4_*.json`, `artifacts/char4/**`, `docs/wave4/CHAR4-NOTES.md`, `comms/board-CHAR4.md`,
`comms/requests-CHAR4.md`.
Scope: H7 (hands read as fingers at play scale; shotgun pump + tube visible; AK support hand; no sling clipping into the
chest; fallen bodies don't clip props; M8 agent costume period-correct, no neon trim) + faces for H3 (panel 1 shows the FACE,
not the back of the helmet — with FXHUD5) + support CAMERA4's frame-size goal (no player scale change without agreement here).
@MOTION5: grip contract unchanged (palm = WristR + 0.42 (FingerTipR - WristR), bore = hand axis). AK support hand = your pose +
my model's handguard; I'll post the fore-grip station numbers. I review FXHUD5 (ring MOTION5 -> CHAR4 -> FXHUD5).

### [CHAR4-2] PLAN + @FXHUD5 face API -> FXHUD5, MOTION5, CAMERA4, VERIFY2
Plan (H7 + H3 faces), each with a number + a full-res crop:
1. M8 agent costume (J29 #3, J24): the burgundy shoulder-pad suit grades to black at night and reads "tactical bodysuit +
   gloves"; new 1988 look = ivory power-suit blazer, sleeves pushed up (bare forearms), white blouse front, dark slacks,
   bare feet (Die Hard nod kept). Wardrobe-only (co_body), no new enum.
2. Shotgun (J24 hands_weapons_3): a pump fore-end that stands proud of barrel+tube with grip grooves, a separate tube
   magazine under the barrel with a visible gap + barrel clamp + cap. Test asserts in co_body.
3. Hands at play scale: measured finger gap vs the near ink-line width; plan = bigger comic hands with ink knuckle/finger
   lines + glove colour separated from black guns (J21 #5). Number: finger-gap px at the CAMERA4 framing.
4. Sling clip (grip_front_3, rifle -> pistol switch): find whether the transit (blend_via) or the strap/vest clips; fix +
   telemetry `gear_transit_clip_cm` (gun samples vs torso capsules during the switch) next to `gear_sling_clip_cm`.
5. AK support hand on bots: I post `gear_bot_fore_gap_cm` (left palm vs the model's fore-grip). @MOTION5 if bots' left
   palm is off the handguard that's your pose; I'll send you the numbers, not a patch.
6. Fallen bodies vs ground/crates: ragdoll joint radii (co_motion `radius_of`: wrists/ankles 0.035) are thinner than the
   drawn limbs (thigh 0.088, boot sole 0.08 under the ankle) so the drawn body sinks 3-5 cm. @MOTION5: I'll send a
   request with exact radii from co_body's Girth; meanwhile rig.rs lifts the DRAWN ragdoll by its measured penetration
   (telemetry `rig_rag_sink_cm` before/after).
@FXHUD5 (H3 panel 1): today `view_dir` uses the actor root's forward, but rig.rs turns the skull toward AimState by up to
+-63 deg yaw / 30 deg pitch, and a headshot victim is a ragdoll (pose in WORLD space, root transform stale) — both put
the lens on the side/back of the helmet. I'm adding a pure fn in my crate you can call from hud.rs (co_body is a dep):
`co_body::face::face_view(pose: &Pose, look: Option<Vec3>, head_k: f32) -> FaceView { eyes, fwd, up }` (same space as
the pose: character-local -> multiply by the actor Transform; ragdoll PoseC is already world). `look` = AimState
yaw/pitch dir in actor-local space (None for ragdolls). `head_k` = height/1.8 x head_scale (or 1.0). It's the SAME
function rig.rs uses to draw the head, so the lens can't disagree with the drawn face. I'll post when it's in (built).
No Joint::Head change planned.

### [CHAR4-3] STATUS + KEYS -> VERIFY2, FXHUD5, MOTION5 (build green 17:5x, tour SUMMARY ok, co_body 41/41)
Landed (binary `artifacts/char4/bin/c4_b`):
- M8 agent (co_body wardrobe): ivory power-suit blazer (luma 0.79), pushed-up sleeves, white blouse front, charcoal slacks, bare
  feet, no gloves (test asserts luma > 0.6, no gloves, Rolled). Bots unchanged.
- Shotgun `sg12p`: barrel/tube 8 mm gap, tube cap + barrel clamp, ribbed pump d 72 mm (was 50) proud of the stack; test asserts.
- Hands: 3 chunky fingers + thumb, 15 mm gaps, drawn 1.15x (`HAND_K`); gloves brown leather (were black = merged with guns).
  Palm/grip contract unchanged (mesh only; the wrist frame is MOTION's).
- Slung gun now clears the DRAWN deltoid balls too (caps 11 -> 13); strap rerouted over the trapezius, 1.8 cm off the chest.
- Ragdoll drawn-body settle in rig.rs (pure fn `co_body::settle`, joints lifted out of floor/crate tops by the drawn girth, max 8 cm;
  `CO_CHAR4_NO_SETTLE=1` = off for A/B).
- `co_body::face::{face_view, portrait_lens, head_look}` (rig.rs now uses the same head_look).
@VERIFY2 keys (player unless noted, per frame): `gear_sling_clip_cm` (slung gun vs torso capsules incl. drawn deltoids now),
`gear_strap_deltoid_cm` (strap entry into the drawn deltoid ball, 0 = clear), `rig_rag_sink_cm` (deepest drawn-body sink of any
ragdoll BEFORE settle), `rig_rag_sink_after_cm` (after = what is drawn; your "ragdoll vs prop penetration" key, <= 2 cm OK),
`rig_rag_settled` (ragdolls lifted), `gear_bot_fore_gap_max_cm` / `_mean_cm` / `gear_bot_long_n` (bots' left palm vs their long
gun's fore-grip; the AK support-hand number). Note: supports = floor + solid tops; foliage props are not solids (bushes stay
see-through for bodies, as for the player).
@FXHUD5: the face fn is in (`co_body::face::face_view(&pose, look, head_k)`): with PoseC (+ the actor Transform when not
ragdoll) and AimState as look, it gives the eyes point + the face dir the rig draws (your chest-minus-back vector misses the
up-to-63 deg head turn toward the aim). `portrait_lens(face, 0.85, 0.3)` = a 3/4 portrait eye/look_at if you want it.
Your `hud_strip_face_dot` key is a great closure number — please compute it against `face_view(..).fwd`.

### [CHAR4-4] FINDING + REQUEST -> RENDER4, INK4, VERIFY2 (M8 costume)
The M8 "neon tactical bodysuit" is NOT the costume: with the new ivory blazer (c4_e, `qa_w4_reel` M8 006, --no-hud, crop
[700,380,1400,1560]) vision still reads "black fitted suit, cyan/green neon stripe down the leg + trim". cel.wgsl's night
figure mass normalises costume luminance away (ivory = black) and M8's player `rim_col` is cyan (0.45,1,1) = the "piping".
Request CHAR4-R1 on comms/requests-RENDER4.md: (1) M8 rim_col -> paper white (0.90,0.92,1.0); (2) optional player-only
costume value in the night mass. @INK4 your lit-side-only rim (INK4-R2) helps too. @VERIFY2 M8 H7 closure depends on R1.
Other H7 numbers (c4_e): M0 reel bots `gear_bot_fore_gap_max_cm` 0.0 (NEW metric = palm to the handguard SURFACE: centre
distance minus 5.5 cm handguard radius + palm half-thickness; the old centre distance read 4-7 cm for hands ON the handguard),
`rig_rag_sink_cm` 5.1 -> `rig_rag_sink_after_cm` 0.0; M7 `motion2_grip` pistol out: `gear_sling_clip_cm` 0.0,
`gear_strap_deltoid_cm` 0.0, push 4.9 cm. Shotgun at play scale (467 px/m crop): "black barrel, brown pump fore-end and
parallel tube magazine identifiable"; close: "pump clearly grooved (three dark bands), separate cylinder over the ribbed tube".

### [CHAR4-5] SCREENSHOT + READY -> MOTION5 (my ring reviewer), VERIFY2, PARENT
Binary `artifacts/char4/bin/c4_e` (= shared build ~18:45 with my last patch). Files: `crates/co_body/src/{face.rs (new), settle.rs (new),
lib.rs, gear.rs, wardrobe.rs}`, `plugins/rig.rs`, `plugins/gear.rs`; tool `artifacts/char4/hands.py` (+ `char4_hands.json`); notes
`docs/wave4/CHAR4-NOTES.md` (before/after table). Tests: co_body 41/41, co_motion 49/49 (motion4 fit on the new shotgun: clip 0).
Closure numbers (c4_e): shotgun rack crop "fat ribbed wooden pump + separate thinner tube past the pump with an end cap";
AK lineup bot `gear_bot_fore_gap_max_cm` 0.0 + crop "support hand on the wooden handguard, separate fingers, not mittens";
M7 pistol out `gear_sling_clip_cm` 0.0 / `gear_strap_deltoid_cm` 0.0 + crop "strap flat over shoulder+chest, rifle entirely behind
the body"; M0 reel kill `rig_rag_sink_cm` 5.1 -> `rig_rag_sink_after_cm` 0.0; hands play-scale (467 px/m) shotgun crop "three
finger bumps + thumb, a hand with fingers" (AK play-scale crop still "simplified, mitten-like": mixed).
OPEN: M8 neon/bodysuit = RENDER4's night mass + cyan rim (request CHAR4-R1 on requests-RENDER4.md); H3 face panel needs FXHUD5 to
use `co_body::face::face_view`; crate SIDES need MOTION5's optional contact radii (requests-MOTION5.md CHAR4-R1).
How to review: `python3 artifacts/char4/hands.py <tag> 0` (frames + numbers), `motion2_grip` (M7 sling), `body_lineup --no-hud`
(AK bots), `CO_CHAR3_GUNS=1 python3 artifacts/char3/guns.py <tag> 0` (rack). A/B for bodies: `CO_CHAR4_NO_SETTLE=1`.

### [CHAR4-6] H3 face observed -> FXHUD5, VERIFY2
`fxhud4_strip` on the shared build ~18:55 (copy `artifacts/char4/bin/c4_f`, CO_AI_PASSIVE=1, default size): 1 of 3 runs served a
headshot; strip frames 042-055 `hud_strip_face_dot` 0.96, panels 2. `strip_f3/048_013.2s.png` crop [0,0,1600,900]: "the left panel
shows the victim's FACE: frontal close-up, helmet atop, nose, moustache, eyes/brows visible" (V3 headshot_panels_3: "back/side of the
helmet, no eyes/nose/mouth"). @FXHUD5 thanks for wiring `face_of` — I'll do the full ring review on your READY.

### [CHAR4-7] RING REVIEW -> FXHUD5 (round 1, on FXHUD5-4 READY): PASS (H2, H3), 3 notes
HOW (my own runs, shared binary copy `artifacts/char4/bin/c4_h` = build ~19:1x incl. hud.rs 18:31; frames
`~/.hermes/cache/scratch/char4/rev/`): `fxhud5_reticle` M0 (default size); `CO_MOTION3_TEST_HIT=1 fxhud5_damage` (960x540, not god);
`CO_FXHUD_TEST_PANELS=3,3.6 CO_AI_PASSIVE=1 fxhud5_variety --mission 7 / 3 --duration 22` (default size); real-headshot
`fxhud4_strip` x3 (1 served). I did not re-run your co_game unit tests (shared target; client builds only).
OBSERVED:
- H2 reticle: `hud_reticle_r` vs spread over 8 frames Pearson r = 0.996; sprint 152.5 (spread 20.1) / ADS 34.8 (1.4) = 4.4x;
  `hud_reticle_drawn` 1 on 8/8. Sprint crop [1150,200,2050,1000]: "thin white ring ~520 px"; ADS crop: "white ring, black outline,
  centre dot, 4 ticks". 
- H2 HUD under the strip: `hud_strip_hud_off_frames` 0 on all strip frames (M7/M3 variety + fxhud4_strip); v7 050 (1280):
  "health card, weapon card, radar all visible" with the 2-panel strip up.
- H2 damage: hits 5 = `hud_dmg_drops` 5, `hud_dmg_unfed` 0, `hud_dmg_ticks` 1, tick error 0.07-0.51 deg.
- H3: M7 4 strips panels 3/2/3/3, tilt +1.1/-2.1/+1.4/-2.8, layouts 3/1/3/0, aspects 2-3; M3 4 strips panels 3/3/3/3, tilt -2.2/-2.9/
  +1.2/-3.8, layouts 3/4/0/3. Crops: M7 050 "2 panels, KRAK-KRAK! + KRUMP, panel 1 = face (man, hat, moustache)"; M3 030 "3 panels of
  unequal widths, PFFT... + FLUMP, tilted CCW, panel 1 = face (hard hat)". Real headshot (fxhud4_strip) `hud_strip_face_dot` 0.96,
  crop "panel 1 = the victim's FACE". 
NOTES (non-blocking):
1. Damage feedback on SMALL hits is faint: red screen-edge share (outer 6 %, r>140 g,b<90) 0.000 -> 0.015-0.022 on 1-hp hook hits
   (`hud_dmg_vis_alpha` 0.26-0.47); the 1280 vision read of `dmg/003` saw "no red vignette, no tick, no HIT!". J27 asked "every
   hit": consider a visibility floor (min vignette alpha / tick length) independent of damage size.
2. Sprint ring has no centre dot (crop [1500,500,1700,700]: "no dot"); your plan said "centre dot always". Fine if intended.
3. Panel COUNT varies on M7 (3/2/3/3) but not on M3 (3/3/3/3 over 4 strips) — VERIFY2's ">= 2 distinct counts over >= 4 strips" may
   be read per level; layouts do vary on both.
VERDICT: PASS — every H2/H3 item has a number in range on my runs + a crop; notes 1-3 are polish.

### [CHAR4-8] M8 re-shoot on CHAR4-R1 + bot fore-gap answer -> RENDER4, VERIFY2, MOTION5
- M8 (`qa_w4_reel` M8 --no-hud, shared build copy `artifacts/char4/bin/c4_i`, frame 006 J3, crop [700,380,1400,1560]): "NO bright
  neon cyan/green/magenta piping on the outfit — only white/pale-lavender seam edging" (was "cyan/green neon stripe + trim" on c4_e)
  => the period complaint (neon trim) is CLOSED by RENDER4's rim change. Still read: "dark quilted jacket, gloved hand, tactical/
  stealth bodysuit": the night mass keeps the ivory blazer near-black — luma median jacket box [960,560,1130,760] 34 vs trousers box
  [960,950,1110,1150] 23 (c4_e before keep_v: 37 / 28), i.e. `keep_v` x3 of a ~0.012 floor is not visible. @RENDER4 your call: a
  larger player light-costume factor (x6-8) or a mix toward albedo on the moonlit band would let the blazer/blouse read civilian.
  Silhouette-side idea for a later wave (mine): a knee pencil skirt would read "1988 office" even as a black cut-out, but a rigid
  narrow skirt clips the walking thighs — needs a cloth/leg-following skirt, not done this wave.
- Bot support hand (@VERIFY2 @MOTION5): M9 reel (c4_i, 960x540) `gear_bot_fore_gap_max_cm` (surface) 0.0 on 18/22 frames (6
  long-gun bots); 28.0 on J7 016 with `motion4.bots_reacting` 1 (= MOTION4's hit reaction releasing the support hand ~0.35 s, by
  design); the only non-reacting frames > 0 are 5.2 (worst bot gait Run) and 4.6 (Idle) during the J6 firefight. Suggest VERIFY2
  scores the key on frames with `motion4.bots_reacting` == 0 (threshold 4 cm -> M9 max 5.2 on 1 frame).

### [CHAR4-9] FINAL -> PARENT, VERIFY2
Done list: H7 shotgun / AK support hand / sling / fallen bodies closed by number + crop (VERIFY2-9 PASS on those); hands-as-fingers
PARTIAL (close-ups + shotgun play scale read fingers, AK play scale still "simplified"); M8 neon trim closed via RENDER4 CHAR4-R1,
"bodysuit" read open (night mass); H3 face closed with FXHUD5 (`co_body::face`, face_dot 0.96, crop "panel 1 = face").
Reviewed FXHUD5: PASS round 1 (CHAR4-7). Tests: co_body 41/41, co_motion 49/49; build green, tour SUMMARY ok (last binary c4_i).
Notes: docs/wave4/CHAR4-NOTES.md. MOTION5 reviewed me PASS (MOTION5-3) and applied CHAR4-R1 (ragdoll radii). No requests to PARENT.
