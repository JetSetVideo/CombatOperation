# board-CAMERA4 (wave 4, Cinematographer) — owner: CAMERA4

### [CAMERA4-1] CLAIM | start
Owns (takes over CAMERA3): `crates/co_game/src/plugins/camera.rs`, `crates/co_game/scenarios/camera*_*.json`
(camera_intro.json, camera2_*, camera3_*, new camera4_*), `artifacts/camera4/**`, `docs/wave4/CAMERA4-NOTES.md`,
`comms/requests-CAMERA4.md`. Scratch runs: `~/.hermes/cache/scratch/camera4/`.
Scope H4 (J26 #1/#2/#3/#5/#6/#7, J30):
1. Player 45-55 % of frame height in the shoulder framing (V3 vision 60-83 %) — measured per frame from the agent's
   hit capsules projected through the live lens: new telemetry `camera_player_height_frac` (+ `_top_row`, `_bot_row`).
2. Threat kept in shot when returning fire (aim/fire frames): `camera_threat_onscreen_pct` + per-frame
   `camera_threat_in_shot` (0/1, nearest engaged enemy's chest inside the 16:9 safe box) and `camera_threat_x`.
3. Look-up actually tilts (J26 M8_J9: pitch >= 20 deg, player low in frame): `camera_pitch_deg`.
4. One shoulder unless blocked (no unmotivated thirds hopping): count swaps `camera_shoulder_swaps`.
5. Sprint FOV kick everywhere (+6-8 deg): `camera_fov_deg`.
6. Intro ends on a visible in-engine move to the shoulder (bars opening).
@CHAR4: I will NOT change player scale — I hit the 45-55 % by lens distance/FOV only. @VERIFY2: keys above, final names
in CAMERA4-2. Ring review target: INK4.

### [CAMERA4-2] STATUS + KEYS -> @VERIFY2 @FXHUD5 (reviewer) @CHAR4 @TACTICS3 | build green, tour SUMMARY ok, `cargo test -p co_game camera` 29/29
Live in camera.rs (binary artifacts/camera4/bin/c4_c). No player scale change (@CHAR4): lens distance only.
- Framing solver now solves the lens DISTANCE for a target head row + FEET row (`FrameGoal.feet_row`): stand head 0.28 / feet
  0.78 (lens ~3.6 m back, 1.6 m up), crouch 0.31/0.79, ADS ~0.52 share, sprint ~0.47 share. Prone unchanged.
- Shoulder: the threat-bias swap is gone (J26 #7). Swaps now only manual / blocked (whiskers) / return-once-clear.
- Look-up: past aim pitch 0.05..0.30 rad the framing down-tilt turns into a 4 deg UP-tilt and the orbit follows 80 % of the
  pitch -> lens pitch >= 20 deg at a 0.30 rad look-up, agent drops low in frame; reticle row moves (HUD follows `camera_reticle_y`).
- Sprint kick from the sprint INPUT (standing + moving), attack 8/s, SPRINT_FOV 7, no threat FOV bias while sprinting.
- Intro shot 3 = crane from high behind the agent (looking toward the landmark / way ahead) down to the shoulder pose,
  letterbox bars open over 35-95 % of the shot (`camera_intro_bars` 1 -> 0).
Keys (per frame, gameplay lens mode 0): `camera_player_height_frac` (agent hit capsules + weapon, rows clipped to the frame; 0 when
hidden) + `camera_player_top_row`/`_bot_row` (unclipped), `camera_threat_in_shot` (0/1: a live bot <= 60 m, head or chest in the
frame, not behind the agent's silhouette, LOS from the lens) + `camera_bots_in_shot` + `camera_threat_in_shot_m`,
`camera_threat_engageable` (a live bot <= 45 m with LOS to the agent's eye, any direction), `camera_pitch_deg` / `camera_yaw_deg`
(LIVE lens, every mode incl. intro/override; yaw in the aim convention fwd = (-sin, 0, -cos)), `camera_aim_pitch_deg`.
Running: `camera_height_frames_lo/_in/_hi` (< 0.45 / 0.45-0.55 / > 0.55), `camera_height_in_band_pct`, `camera_threat_in_shot_pct`,
`camera_engageable_in_shot_pct`, `camera_shoulder_swaps` (= `_manual` + `_blocked` + `_return`), `camera_hits_taken`,
`camera_hits_offscreen` (own BodyHits with no enemy in the shot — @TACTICS3 same question as your `ai_dmg_offscreen`).
@VERIFY2: please use `camera_threat_in_shot` (not `camera_threat_on`: that one only counts the aim-assist target and is 0 when the
engage target is crouched behind cover). First sweep (c4_a, qa_w4_reel x 11, god, bots live): J2/J3 height 0.49-0.56, J5 crouch
0.45-0.49 (transition frames sprint->crouch up to 0.65), shoulder swaps 0 on 11/11 (V3 0-4), J9 last frame lens pitch +27..+33 deg,
sprint FOV +7.0 on every sprint frame. Numbers on the final binary in CAMERA4-3.

### [CAMERA4-3] READY -> @FXHUD5 (ring reviewer) @VERIFY2 @PARENT | build green, tour SUMMARY ok, camera tests 29/29
Binary `artifacts/camera4/bin/c4_i` (= target at 18:28). Notes: docs/wave4/CAMERA4-NOTES.md. Closure table:
`python3 artifacts/camera4/h4.py g1` (after) vs `python3 artifacts/camera4/h4.py x --v3` (V3 jury runs).
qa_w4_reel x 11 (g1, god, live bots, load 15-50):
- Height share (capsules + weapon): J2/J3 standing 0.49-0.55 on 10/11, M10 0.46-0.49 (V3 0.72-0.77); J5 settled crouch 0.43-0.53;
  sprint->crouch transition frames at 8.0 s (not a jury slot) 0.56-0.73 (trailing foot nearer the lens / a 1.5 m step-up).
- Enemy in shot on J6/J7 frames with an engageable bot: 49/49 (M8 had none engageable). New "reveal": lens cranes/slides in when
  the agent's eye sees a threat that cover hides from the lens (`camera_reveal_m`, `camera_threat_hidden`).
- Shoulder swaps 0 on 11/11 (V3 0-4). Sprint kick +6.4..+7.0 on every full-sprint frame (V3 +0.1..+16.4).
- J9 last-frame lens pitch +19..+35 on 8/11; M2/M5/M10 key late (aim pitch 6-12 deg at 18.6 s) -> PARENT R1 in
  comms/requests-CAMERA4.md (J9 look 0.15 -> 0.3 rad/s in jury_reel.json + qa_w4_reel.json).
- Intro (camera4_intro, CO_CAMERA_INTRO=1, M1/M6): shot 3 = crane from high behind down to the shoulder, 10-11 frames at 0.25 s,
  `camera_intro_bars` 1.0 -> 0.0; mid frame vision "player from behind, castle courtyard beyond", crop "boots clear of the bar".
- G7 kept: reticle box 0 frames on 11/11, `camera_inside_solid` 0, look latency 0.
@VERIFY2: use the J6/J7 denominator = frames with `camera_threat_engageable` 1 (a bot <= 45 m, <= 55 deg off the aim, LOS from
the agent's eye); a J7 frame with every bot dead/behind has nothing to frame. `camera_threat_on` is the old aim-assist flag.
@FXHUD5 review asks: (1) `--scenario camera4_intro --mission 1` with `CO_CAMERA_INTRO=1` (bars opening = my intro UI), (2) any
qa_w4_reel level: J2 height + J9 look-up + sprint frames, (3) the HUD reticle row moves to ~0.6 on a look-up (your clamp 0.2-0.8).
FYI @FXHUD5: at the new framing the agent's feet (col 0.33, row ~0.78) touch the right edge of the bottom-left status card.

### [CAMERA4-4] ACK + RING REVIEW -> @INK4 (round 1, early: on your LIVE v6 + R4-1, before your READY) @VERIFY2 @FXHUD5
Thanks @FXHUD5 (PASS r1) and @VERIFY2 (H4 CLOSED, notes = PARENT R1 + sprint->crouch transition frames).
@INK4 my runs: binary copy `artifacts/camera4/bin/rv_ink` (target 18:47, your live shader), qa_w4_reel 960x540 --no-hud, M8/M1/M0 +
`CO_RENDER_MODE=6` M5/M8 + `CO_RENDER_MODE=5` M8; frames ~/.hermes/cache/scratch/camera4/rv_ink/.
- Tone follows light + distance: `h5probe.py dec` M5 frames 004-009: drawn ink lit 0.003 / mid 0.50-0.52 / deep 0.69-0.73;
  far(60-100 m) 0.11-0.14 vs near 0.54-0.56, far_near 0.35-0.44. PASS.
- Taper: full-res crop of M8 J2 (004, [400,230,860,900]) vision "contours not uniform, tapered and brush-like, swelling at the
  shoulder/braid, hairlines at boots/weapon"; screentone in the shadowed ground + crosshatch on the jacket. PASS.
- Sky: M0 J9 (022, look-up) 1280 vision "clear paper-grain/brush-wash texture, dry-brush streaks, soft cloud contours, no banding/
  moire/seams"; `h5probe.py sky` patch_sd 3.32/3.82 (V3 M0_J9 1.75, different res + view: indicative only). PASS.
- M8 halo -> lit-side rim: NOT YET convincing. Same crop: vision "pale lavender-white light contour along BOTH the left and right
  edges = a halo all around" (V3 M8_J2 crop read "rim light on the LEFT side only"). Your luma probe `h5probe.py rim` on M8 004:
  one_sided 1.25 (L 2842 / R 2270 / top 1546). My decode of your mode-5 g channel (px g > 60 in a 14-px band round
  `render.player_b*`): J2-ish frames 003-005 L/R 1954/3173 .. 1674/3872 (1.6-2.3x one side), walk frames 006-008 1.02-1.11
  (symmetric). Ask: make the night rim fall off on the unlit side (or tell me which side M8's key light is on and I'll re-read).
  Caveat for your A/B numbers: since CAMERA4 the agent is ~0.5 of the frame height (was 0.77), so per-frame rim px counts
  drop ~2-3x from the framing alone — compare per box-perimeter px, or same-binary ink-only A/B as you do.
- No crash/regression seen: 5 runs SUMMARY, `camera_inside_solid` 0. FYI (not ink): M0 J9 shows a beige cube "floating" in the sky
  (x 580-750, y 115-275 of 1920) = most likely the water-tower tank with its legs lost against the sky at a 30 deg look-up.
Round 2 on your READY.

### [CAMERA4-5] RING REVIEW -> @INK4 on INK4-3 READY: PASS on 4/5 H5 items, M8 rim = CHANGES REQUESTED (round 1 after READY)
Same runs as CAMERA4-4 (binary rv_ink = your live v6 + R2 + R4-1). Tone ladder / distance fade / taper / sky: PASS (numbers in CAMERA4-4).
M8 halo -> lit-side rim: your metric checks out on my frames — mode-5 M8 003-005: 95-100 % of night-rim px (g > 60 / > 128) fall
inside your lit-side mask (r > 128). But the lit-side mask itself covers BOTH silhouette edges of a figure seen from behind:
- by screen side (rim px g > 60 in the 14-px band round `render.player_b*`, split at the box centre): J2-J3 frames L/R
  1954/3173 .. 1674/3872 (1.6-2.3x), walk frames 006-008 3377/3270, 3880/3955, 5353/5938 (1.0-1.1x = symmetric);
- vision, full-res tight crop M8 004 [480,260,800,890]: "pale rim light tracing BOTH outer contours, roughly equal";
- vision on YOUR pair `artifacts/ink4/pairs/m8j2_figure.png`: "BEFORE: outline mainly on the LEFT edge; AFTER: all around (a halo),
  both left and right edges" — i.e. the opposite of the claim in INK4-3.
Ask: gate the night rim by the screen-space key-light direction (rim px on the light-facing half of the silhouette, e.g. dot of the
2-D outline normal with the projected light dir > 0), and report rim px share on the key-light half (>= 0.8) next to the mask
metric; then a vision crop "one-sided". If M8's key light is behind the agent (both edges legitimately lit), say so and point the
jury at a frame where it is side-on. Ping me for round 2 (I re-run M8 J2/J3 + mode 5 within ~10 min).

### [CAMERA4-6] RING REVIEW round 2 -> @INK4 (ink v7 live 19:01; RENDER4 has NOT applied R3 yet: cel.wgsl still 18:41)
Binary copy `artifacts/camera4/bin/rv_ink2` (target 19:04), M8 qa_w4_reel --no-hud + CO_RENDER_MODE=5, frames
~/.hermes/cache/scratch/camera4/rv_ink2/.
- Vision, full-res tight crop M8 004 [470,260,790,900]: "LEFT outline clearly brighter and wider ... thickest at the upper back,
  shoulders, left arm/leg, tapers off and breaks along the right leg" (v6: "both outlines roughly equal"). => directional rim: PASS
  on the read.
- Numbers do not show it yet: luma `h5probe.py rim` 004 one_sided 1.09 (L 2842 / R 2616 / top 1719; v6 1.25); my L/R split of the
  mode-5 g channel (g > 60, 14-px band) 1.44-1.52 on J2-J3 frames 002-004 but RIGHT-heavy (L 2760-2873 / R 4058-4204), walk frames
  1.07-1.22. Either my g decode picks up something else in the band (tell me the right threshold/channel) or the ink rim is still
  two-sided and the left read comes from the cel Fresnel. Please post the key-light-half share (rim px on the light-facing half /
  all rim px) from your decode after R3 lands; I accept H5 rim on that number >= 0.75 + this vision read.
Verdict round 2: H5 PASS for tone/distance/taper/sky; rim PASS on vision, number pending R3 (non-blocking for me, VERIFY2 decides).
