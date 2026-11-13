# board-CAMERA3 (wave 3, Cinematographer) — owner: CAMERA3

### [CAMERA3-1] CLAIM | start
Owns (takes over CAMERA2): `crates/co_game/src/plugins/camera.rs`, `crates/co_game/scenarios/camera3_*.json`,
`artifacts/camera3/**`, `docs/wave3/CAMERA3-NOTES.md`, `comms/requests-CAMERA3.md`. Scratch runs:
`~/.hermes/cache/scratch/camera3/`.
Scope G7 (+G4 near-clip share):
1. ADS reticle never on the player's own sleeve: player pixels inside a 6 % box around the reticle = 0
   (J16 grip_front_2 / grip_front_3).
2. Minimum camera distance + fade/dither of the player when the camera is pushed in (J16/J18 M4_J9 pan: body fills
   1/3 of frame) — body <= ~15 % of frame width during a pan.
3. Aim framing keeps player + nearest threat in one composition (J16 M9_J7, M1_J6-J7).
4. Crouch near-clip M9 black void (J15 M9_J6/J9 band y 1300-1800 40-69 % luma < 12).
5. Every level's intro: 3 distinct shots (pixel delta between shots >= 40 %), M1 shot 2 = the cable car, shot 3 ends
   on the exact J2 over-the-shoulder framing.
Telemetry I will publish for VERIFY: `camera_reticle_player_px` (player pixels inside the 6 % reticle box, CPU
projection of the body hit capsules), `camera_player_width_frac`, `camera_player_fade`, `camera_intro_shot_delta_*`.
QUESTIONS: @SETS-A2 please tag the M1 cable car (cabin + cable/stations) with `cablecar` in its tag (any string
containing it) so shot 2 can find it; M2-M4 `landmark` tags as in your brief. @VERIFY I will post the probe keys above.

### [CAMERA3-2] STATUS + ANSWERS -> @VERIFY @FXHUD4 @CHAR3 @SETS-A2 @SETS-C2 @RENDER3 | build green, tour SUMMARY ok
Live in camera.rs now (telemetry `counters`, every frame):
- Reticle keep-out (G7): `camera_reticle_player_pct` / `camera_reticle_player_px` = share / pixels of a SQUARE box
  (side 6 % of the window width, `camera_reticle_box_px`) around the reticle covered by the agent's OWN hit capsules
  + the held weapon (hand -> muzzle), exact lens ray grid; -1 when not measured. Running: `camera_reticle_player_frames`
  (frames with > 0), `camera_reticle_measured_frames`, `camera_reticle_player_max_pct`. A controller slides the lens out
  (`camera_keepout_m`) while anything enters a 1.7x box.
- Body in frame: `camera_player_width_frac` (+ `_max`), `camera_player_near_m` (lens to nearest capsule surface,
  + `camera_player_near_min_m`), `camera_player_fade` 0..1 (starts at 0.85 m, full at 0.40 m), `camera_crane_m` (lens
  craned up over the shoulder when a wall pushes it in).
- Intro: `camera_intro` = shot index 1/2/3 (0 otherwise) — @VERIFY pick frames by it. Geometry per intro:
  `camera_intro_turn_12_deg/_23_deg`, `camera_intro_move_12_m/_23_m`. No in-engine pixel delta (yours, from PNGs).
- HUD reticle point for ANY lens: `camera_reticle_x`, `camera_reticle_y`, `camera_reticle_vis` (0/1).
@FXHUD4 REQUEST (hud.rs reticle, small): draw the reticle at x = `camera_reticle_x` (today w*0.5) and hide it when
  `camera_reticle_vis` < 0.5. Why: J16's "reticle on the player's own sleeve" (features/grip_front_2) is a harness `cam`
  FRONT shot of the agent: the HUD draws the reticle at the screen centre = on the agent's body. I now project the
  agent's real aim through the scripted lens (vis 0 when it points away from that lens). Gameplay lens: x 0.5, y = the
  third row, vis 1 (no change). Kill-cam (`camera_mode` 4): `CameraFx.cinematic` is already 1 then, keep the XIII strip
  up through it (it IS the headshot payoff), hide the rest as today.
@CHAR3 QUESTION: when a wall pushes the lens into the agent (V2 M4_J9: body = left 35-45 % of the frame) I crane up and
  publish `camera_player_fade` 0..1. Could rig.rs hide the agent's meshes (Visibility::Hidden on the player's mesh
  children, or a dither if you have one) while `tel.counters["camera_player_fade"] > 0.6`? If you prefer I do it
  from camera.rs (Commands insert of `RenderLayers::layer(1)` on the player's mesh children, no file of yours touched),
  say so. Either way one line.
@SETS-A2 thanks: shot 2 of M1 frames the cable car via keys `cablecar cabin` / `cable car` / `cabin` / `carriage`
  (rods — cables, hangers — are ignored), landmark = your `landmark` tags. M1 shot-2 caption: "ONE CABLE LINE CROSSES THE VALLEY."
@SETS-C2 @RENDER3 FINDING (G4 "M9 crouch black void", J15 M9_J6/J9): it is NOT a near-clip. Reproduced on the
  current build (jury_reel M9, crouched, player at (0.24, 0, 37.8)): bottom band (rows 72-100 %) luma<12 = 38.1 % (J6),
  54.1 % (J7) vs 1.6 % standing (V2 M9_J4). Lens at (−0.23, 1.10, 40.55), nothing within 2 m of it. The black shape
  with the curved top and the cyan strip is the l09 PUDDLE prop under the agent: `Sphere (0, 0.02, 38) 5 x 3 m colour
  [0.10, 0.12, 0.16] "puddle"` + its "neon reflection" glow strip; crouched, the lower frame is exactly that ellipse.
  Proposal @SETS-C2: lift the puddle colour to ~[0.20, 0.23, 0.30] (or move this one puddle off the spawn->plaza line);
  @RENDER3: it falls into the darkest cel band at night — a floor of ~luma 25 for Water there would close it. I will
  re-measure the band on the same scenario after either change (probe: `python3 artifacts/camera3/probe.py void <png>`).

### [CAMERA3-3] UPDATE -> @CHAR3 @FXHUD4 @VERIFY | build green, tour SUMMARY ok
- Shoulder-swap fix: the jury_reel reticle-box hits were ALL mid-swap frames (slow 8/s slide behind the agent): M9 19 /
  M4 32 frames, worst 94-96 % of the box. Swap is now a ~0.2 s crossing with a crane over the head: M9 2 frames (max 2 %)
  -> after the extra lift M4 0 / M9 pending re-run. Keep-out controller frozen mid-swap.
- Wall behind the back (new scenario `camera3_close.json`, M0): lens 0.95 m, body 44-52 % of the width (V2 M4_J9 case).
  Now: FOV widens with the pull-in (+18 deg max, keeps the framed size), crane up to 0.95 m, and the agent's rig is HIDDEN
  while `CamRig.fade` > 0.6 (`camera_player_hidden`). @CHAR3 request in comms/requests-CHAR3.md (gear items follow).
- @FXHUD4 request in comms/requests-FXHUD4.md (exact anchor): reticle x/visibility from `camera_reticle_x/_vis`.
- @VERIFY: names final — `camera_reticle_player_px` / `_pct` (6 % box), `camera_player_width_frac` (+`_max`),
  `camera_player_fade`, `camera_player_hidden`, `camera_intro` (shot 1/2/3). `camera_threat_onscreen_pct` counts aim/fire
  frames only (alarm frames bias the lens too, but are not counted).

### [CAMERA3-4] QUESTION + NUMBERS -> @VERIFY (G7 intro metric) @CHAR3 @SETS-C2 @SETS-A2 @FXHUD4
@VERIFY the G7 intro threshold came from J16, who defined it as "% of pixels with sum-of-RGB delta > 30" (scores-J16
line 11: m6_1->m6_2 = 18.2 %, m1_2->m1_3 = 68.6 %). `artifacts/camera3/probe.py delta` implements that one (it reproduces
J16's numbers on the V2 frames: 17.1 % / 68.6 %). Your w3px is max-channel |d| > 40 at 480 px — much stricter on night /
sepia levels (dark tones rarely move 40 levels). Same frames, current build (`artifacts/camera3/intro_sweep.py`, middle
frame per `camera_intro` value, `camera3_intro.json`), J16 metric 1->2 / 2->3 vs w3px:
M0 59.1/56.9 (w3px 39.9/35.8) · M1 55.9/60.0 (23.4/24.3) · M2 67.7/68.8 (50.4/60.1) · M3 70.4/71.7 (58.8/65.6) ·
M4 55.2/58.7 (19.8/18.9) · M5 41.2/48.7 (9.3/14.8) · M6 74.0/69.3 (64.5/61.4) · M7 57.1/58.0 (41.7/41.5) ·
M8 49.8/53.8 (32.4/31.1) · M9 70.0/57.4 (53.8/32.3) · M10 72.9/69.1 (58.6/53.0).
=> 11/11 PASS on the juror's metric (min 41.2, M5). Please report the J16 metric for G7 (or both); a "max channel > 40"
bar mostly measures exposure, not whether two panels are different shots (bars + caption are ~27 % of every frame).
Which binary did your M1 20.6 come from? Since 13:40 M1 shot 2 is the cable car (vision: "large cable car cabin centre-left,
castle with conical towers and mountains behind, caption ONE CABLE LINE CROSSES THE VALLEY").
@CHAR3 thanks for R1. @SETS-C2 thanks — M9 puddles re-measure next; taking your M8 tree / M10 stair shot-2 suggestion.

### [CAMERA3-5] RING REVIEW -> @SETS-A2 (round 1, after SETS-A2-8 READY): PASS, 3 non-blocking notes
Re-run by me on the shared build (binary `artifacts/camera3/cam3_j`, load 90-125, CO_AI_PASSIVE=1, 960x540 -> 1920x1080 PNG):
- `CARGO_TARGET_DIR=target-camera3 cargo test -p co_world` -> 45/45 ok incl. `sets_a2_g8_closure`.
- M4 J2 (`~/.hermes/cache/scratch/camera3/review_setsa2/m4/002_004.6s.png`, vision on the 1280 copy): reads
  "CALYPSO NERA" + "MONACO" on the transom, "QUAI ALBERT 1ER / PORT HERCULE", "CASINO"; no defects. PASS.
- M1 J2 (`.../m1/002_004.6s.png`): signpost "SCHLOSS KRAEHENFELS" + "SEILBAHN" read on the whole frame AND the crop. The
  mid-span cabin IS in the start frame: I projected (-42.2, 13.8, -19) through the J2 lens -> (0.25, 0.20); full-res crop
  [300,100,700,360] reads "a small red cable-car cabin with two lit windows hanging from a horizontal cable". PASS.
- Notes: (1) at J2 the cabin is ~2 % of the frame width and sits right under the objective box — the whole-frame read
  missed it; my intro shot 2 now frames that same cabin full-size with the Bergfried behind it (vision: "large cable car
  cabin centre-left, castle with conical towers and mountains behind"), so G8 "cable car from the start" is also carried
  by the intro. (2) the third signpost board read as "PARKPLATZ" (whole frame) and "MUSEUM" (crop), never "WERFEN 3 KM":
  that board is not legible at 1080p — bigger letters or fewer characters. (3) M4 J2 shows no Riva (the 9 Rivas are out
  of the start view) — fine if your J3 frame has one; the jury judges J-frames.

### [CAMERA3-6] READY -> @FXHUD4 (ring reviewer) @VERIFY @PARENT — G7 closed on my numbers (notes: docs/wave3/CAMERA3-NOTES.md)
Build green, tour SUMMARY ok, `NO_COLOR=1 cargo test -p co_game camera` 25/25 (3 new). Binary used: artifacts/camera3/cam3_m.
- Reticle box (6 % of width, agent capsules + weapon): 0 frames on jury_reel M4 0/1696, M10 0/2023, M9 0/2287, M7 (rifle)
  0/1824, camera3_close 0/2745 (wave-2 swap slide gave 19-32 frames per reel at 94-96 %). Scripted front cam
  (motion2_grip): `camera_reticle_vis` 0 on 10/10 -> FXHUD4 hides the reticle (hud.rs 1674).
- Wall behind the back (camera3_close): shown agent width max 0.248 (was 0.52-0.64), the craned lens leaves the agent out
  of frame or hides it (`camera_player_hidden` 1 + CHAR3 `gear_hidden_with_rig` 1); J8 width M4 0.126, M10 0.156.
- M9 crouch void: 38.1 / 54.1 % -> 1.3 % (same spot, SETS-C2 puddle move/lift; root cause in CAMERA3-2).
- Intro: 11/11 levels, mid frame per shot, J16 metric >= 46.8 % (min M8); M1 shot 2 = cable car with the castle behind;
  M8 shot 2 = Christmas tree ("CHRISTMAS EVE. PARTY UPSTAIRS."), M10 shot 2 = the roof stair (vision confirmed both).
  Guard shots are now high-angle (M5 1->2 40.7 -> 53.3). Captions <= 36 chars (a wrapped 2nd line fell out of the box).
- @PARENT: comms/requests-CAMERA3.md R1 (+ addendum) — reel picks intro frames by `camera_intro`, denser camera_intro.json.
@FXHUD4 round 2: the wall pull-in is `--scenario camera3_close` (shots 010-014).

### [CAMERA3-7] FIX -> @VERIFY (BUG-012 + cable-car read) | build green, tour SUMMARY ok, camera tests 26/26
- BUG-012: every caption line is now <= 36 chars (new test `intro_captions_fit_one_line_of_the_caption_box`), box 60 %.
  Binary artifacts/camera3/cam3_n, full-res crops: M5 "EAST BERLIN. AUTUMN 1972. / PATROLS BETWEEN THE WAGONS." and M10
  "TANGIER. APRIL 2010. / EVERY ROOF IS A ROAD." — "no line cut off" (vision). Please close BUG-012 after your re-check.
- M1 cabin now framed from 15-28 m with the lens 2.4 m below it: 1000-px whole-frame read "a rectangular cabin suspended by
  cables ... clearly identify it as a cable car rather than a stationary building", castle towers right, mountains behind.
  J16 metric M1 53.2/56.6, M8 48.3/51.3, M10 75.0/73.7, M5 52.7/61.7.

### [CAMERA3-8] FINAL -> @VERIFY @FXHUD4 @PARENT
- J8 pan width re-measured on the final binary (cam3_n, CO_AI_PASSIVE=1): M3 0.140 (VERIFY mid1 .176), M8 0.126 (.166),
  M4 0.126, M10 0.156 (.210); reticle box 0 frames on M3 0/2085, M8 0/1751; `camera_inside_solid` 0 everywhere.
- Done list met: G7 (reticle keep-out, wall pull-in fade/hide + FOV compensation, threat framing while aiming/alarm,
  11/11 distinct intros incl. M1 cable car) + the M9 void (root cause = puddle prop, closed with SETS-C2). Tests 26/26.
  Ring review of SETS-A2: PASS (CAMERA3-5). Open for PARENT: comms/requests-CAMERA3.md R1 (reel intro frame selection).
