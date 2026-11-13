# CHAR4 — wave 4 notes (3D artist + Historian: H7 + faces for H3)

Owner of `plugins/rig.rs`, `plugins/gear.rs`, `crates/co_body/**` (took over CHAR3). Fixes: H7 (hands read as fingers at play
scale, shotgun pump + tube, AK support hand, no sling clipping into the chest, fallen bodies vs props, M8 agent costume) and the
face side of H3 (panel 1 shows the FACE).

## What changed
- **Hands** (rig.rs `hand_mesh`, `hand_ink_mesh`, `HAND_K`): at the jury framing (467-615 px/m on 3200 px) the near silhouette ink
  (7-9 px) filled CHAR3's 11 mm (~6 px) finger gaps -> "mitten". Now 3 rounded ("sausage") fingers + thumb (J24 #4's comic 3+thumb),
  15-18 mm gaps, knuckle bumps, rounded palm, two ink lines on the back of the hand, drawn 1.15x life size: gaps ~9-10 px at play scale.
  Gloves brown leather (0.30,0.19,0.11) instead of black (J21 #5: black glove + black gun merged). Grip contract unchanged (mesh only).
- **Shotgun** `sg12p` (co_body gear.rs): barrel and tube magazine with an 8 mm gap, tube cap + barrel clamp, fat ribbed "corn-cob" pump
  (d 72 mm, was 50) proud of the stack; fore-grip on the pump (test asserts).
- **Sling** (gear.rs): slung gun now also clears the DRAWN deltoid balls (r 0.078 x s; caps 11 -> 13); strap rides the trapezius (was on
  top of the deltoid ball) and stands 1.8 cm off the chest. Back carry steeper (0.38 rad, was 0.62) and 6 cm right of the spine
  so the rifle's ends stick out less past the torso from the front (test: max sling push 10.7 cm < 12; M7 push 4.3 cm).
- **Fallen bodies** (`co_body::settle` + rig.rs): ragdoll joints rest on 3.5-10 cm contact spheres while the drawn thighs/skull/boots are
  thicker -> 4-5 cm sink into floor / crate tops. Each drawn joint is lifted out of the support under it by its drawn girth (max 8 cm),
  supports = floor + solid tops within 12 cm above the joint (bodies under desks are not lifted). Hit boxes keep the physics pose.
  `CO_CHAR4_NO_SETTLE=1` = off. MOTION5 applied CHAR4-R1: ragdoll contact radii = `drawn_radius(j).0.max(0.035)` (crate sides too).
- **M8 agent** (co_body wardrobe): 1988 power dressing — ivory shoulder-pad blazer (luma 0.79), sleeves pushed up, white blouse front,
  charcoal slacks, bare feet, no gloves. BUT the night look is RENDER's: cel.wgsl's night mass normalises costume luminance away and
  M8's player `rim_col` is cyan (0.45,1,1) = the "neon piping" every juror cited. Request CHAR4-R1 to RENDER4 (rim -> paper white,
  optional player costume value in the night mass).
- **Faces / H3** (`co_body::face`): `face_view(pose, look, head_k)` = eyes point + face dir exactly as the rig draws the head (same
  `head_look` as rig.rs: up to +-63 deg yaw / 30 deg pitch toward the aim), `portrait_lens(face, dist, swing)` = a 3/4 portrait lens.
  For FXHUD5's panel-1 camera (their `view_dir` used the actor root forward, which misses the head turn and a ragdoll's world pose).
- Telemetry: `gear_strap_deltoid_cm`, `rig_rag_sink_cm` / `rig_rag_sink_after_cm` / `rig_rag_settled`, `gear_bot_fore_gap_max_cm` /
  `_mean_cm` (palm to the handguard SURFACE: centre distance minus 5.5 cm) / `gear_bot_long_n` / `gear_bot_fore_worst_gait`.

## Tests (OBSERVED)
- `CARGO_TARGET_DIR=target-char4 cargo test -p co_body`: 41 passed (38 + face x2, settle x1; shotgun + M8 asserts added to existing tests).
- `CARGO_TARGET_DIR=target-char4 cargo test -p co_motion`: 49 passed (motion4 fit matrix on the new shotgun model: clip 0).
- Client `cargo build -p co_game` green, tour 3 s SUMMARY after every patch (binaries `artifacts/char4/bin/c4_{a..e}`).

## Scenarios / tools
- `artifacts/char4/hands.py <tag> [mission] [bin]` -> `char4_hands.json`: left close (fov 30, 1.3 m), left PLAY SCALE (fov 52 at 3.7 m =
  CAMERA4's ~3.6 m framing, 467 px/m) and front-left close per slot (shotgun/rifle/pistol/smg). Frames in `~/.hermes/cache/scratch/char4/`.
- Reused: `gear_weapons` (hands_weapons_*), `motion2_grip` (grip_front_*), `body_lineup` (body_lineup_*), `qa_w4_reel`, rack
  `CO_CHAR3_GUNS=1 artifacts/char3/guns.py` (frames `artifacts/shots/w3-char3/char4_rack/`).

## Before / after (V3 jury frame -> wave-4 frame, crop, number)
| item | before (docs/jury/V3/inputs) | after (c4_e) | read + number |
|---|---|---|---|
| shotgun | features/hands_weapons_3 (J24 "no visible pump fore-end or tube") | rack `char4_rack/002` crop [0,0,1700,1100]; play scale `h_c/frames/002` | rack: "fat ribbed wooden pump, separate thinner tube running past the pump with an end cap"; play scale (467 px/m): "brown pump fore-end and parallel tube magazine identifiable"; test: gap 8 mm, pump 2.8x tube |
| AK bots in play (reel) | (VERIFY2 r2: centre/surface max 11-42 cm) | M9 `qa_w4_reel` 960x540 (c4_i) | surface gap 0.0 on 18/22 frames; 28.0 only with `motion4.bots_reacting` 1 (hit reaction, by design); 5.2 / 4.6 on 2 firefight frames |
| AK support hand + fingers | features/body_lineup_2 (J24 "mitten hand on the AK handguard", J28 "support hand can't be read") | `lineup_e/004` crop [900,550,1600,1050] | "forward support hand on the wooden handguard between magazine and barrel; both hands drawn with separate fingers, not mittens"; `gear_bot_fore_gap_max_cm` 0.0 (n 4) |
| hands at play scale | M2_J5/M10_J3/body_lineup_2 "every hand is a mitten" | `h_c/frames/002` crop [1380,700,1720,1000] (shotgun, 467 px/m) | "three separate finger bumps/notches plus a thumb: a simplified hand with fingers rather than a mitten"; pistol close `h_e/009`: "four fingers and a thumb ... hands with fingers rather than mittens". Mixed: rifle play-scale crop still "simplified, mitten-like" |
| sling | features/grip_front_3 (J24 "sling and rifle clip into the shoulder and chest") | `grip_e/005-007` (M7 pistol out, slung M16) | `gear_sling_clip_cm` 0.0, `gear_strap_deltoid_cm` 0.0, push 4.9 cm; `grip_e/006` crop [1000,150,2200,1500]: "strap lies flat over the shoulder and chest, the rifle stays entirely behind the body; no clipping through the shoulder, deltoid, neck or chest" |
| fallen bodies | M7_J5 / headshot_panels_1 main view (J24 "downed body clips into bushes / crate or the ground") | M0 `qa_w4_reel` kill (frames 017-022) | `rig_rag_sink_cm` 5.1 -> `rig_rag_sink_after_cm` 0.0 (VERIFY2 mid sweep: 4.1-5.0 -> 0.00 on 11/11). No crop yet. Bushes are not solids: unchanged |
| H3 face in panel 1 | features/headshot_panels_3 (J23 "head panel shows helmet/back only") | `strip_f3/048_013.2s.png` crop [0,0,1600,900] (`fxhud4_strip`, CO_AI_PASSIVE, binary c4_f with FXHUD5's `face_of` on `co_body::face`; 1 of 3 runs served a headshot) | "first panel shows the victim's FACE: frontal close-up, helmet atop, nose, moustache, eyes/brows visible"; `hud_strip_face_dot` 0.96 (> 0.5 = lens in front of the face) |
| M8 costume | full/M8_J2 (J29 "neon-trimmed tactical bodysuit") | `reel8_e/006` (c4_e) -> `reel8_i/006` (c4_i, RENDER4 applied CHAR4-R1) crop [700,380,1400,1560] | c4_e: "black fitted suit + cyan/green neon stripe"; c4_i: "NO bright neon piping, only white/pale-lavender seam edging" but still "dark quilted jacket, tactical/stealth bodysuit" (night mass: jacket box luma 34 vs trousers 23) |

## Open items
- M8: neon trim CLOSED (RENDER4 CHAR4-R1 rim -> paper white). The "bodysuit" read stays: the night cel mass keeps the ivory
  blazer near-black (keep_v x3 not visible). Next: RENDER4 a larger light-costume factor, or (mine) a leg-following pencil skirt.
- Hands at play scale: vision reads vary per weapon/angle (shotgun/pistol "fingers", AK at 467 px/m "simplified, mitten-like").
- Ragdoll vs foliage: bushes are props, not solids — bodies still pass through them (crate sides now handled by MOTION5's radii).
- Slung rifle from a FRONT cam (motion2_grip 005, c4_g): vision still calls it "diagonal across the front" (the butt peeks out at the
  right hip, the strap crosses the chest); numbers say behind the body and clear (clip 0, strap-deltoid 0). Ambiguous read, not a clip.
- H3 panel-1 face: FXHUD5 adopted `face_view` (hud.rs `face_of`); 1 strip observed (face_dot 0.96). More strips = VERIFY2's >= 3/4.

## Ring review
- MOTION5 reviewed me: PASS round 1 (MOTION5-3; note: AK play-scale fingers "blocky", matches my open item).

### I review FXHUD5
- Round 1 on FXHUD5-4 READY: PASS (board-CHAR4 CHAR4-7). Reticle r vs spread Pearson 0.996, sprint/ADS 4.4x, drawn 8/8; strip HUD-off
  frames 0; damage drops = hits 5, unfed 0; M7 strips panels 3/2/3/3 tilt +-1.1..2.8, M3 panels 3/3/3/3 tilt -3.8..+1.2; crops: words
  KRAK-KRAK!/KRUMP (M7), PFFT.../FLUMP (M3), panel 1 = face. Notes: faint vignette on 1-hp hits (edge red share 0.015-0.022), no centre
  dot while sprinting, M3 panel count constant.
