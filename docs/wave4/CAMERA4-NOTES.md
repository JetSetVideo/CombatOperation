# CAMERA4 — wave 4 notes (Cinematographer, H4)

File: `crates/co_game/src/plugins/camera.rs` (only code file). Scenario `crates/co_game/scenarios/camera4_intro.json` (shots every
0.25 s, needs `CO_CAMERA_INTRO=1`). Tools `artifacts/camera4/reel.py` (run/show a reel sweep, per-frame table) and
`artifacts/camera4/h4.py` (closure table; `--v3` reads the V3 jury runs). Binaries `artifacts/camera4/bin/c4_*` (final c4_i).
Scratch runs `~/.hermes/cache/scratch/camera4/` (g1 = final gameplay sweep, intro3 = final intro sweep).

## What changed (H4 = J26 #1 #2 #3 #5 #6 #7, J30)
1. **Player 45-55 % of the frame height.** `FrameGoal` gained `feet_row` + `span_w`; `solve_offset` now SOLVES the lens distance
   for a head row + feet row (closed form: z = head_h / (n + m)), clamped 1.6-5.2 m. Stand head 0.28 / feet 0.78 (lens ~3.6 m
   back, ~1.6 m up, spine still on the 1/3 column, head near the upper-third line), crouch 0.31 / 0.76 (the trailing foot draws
   ~0.05 lower), ADS head -0.015 / feet +0.01 (the narrower lens tightens on the target while the agent stays ~0.5), sprint
   head -0.03 / feet -0.05 (lower lens). Prone unchanged (fixed 2.2 m). No player scale change (CHAR4 agreement).
2. **Measured, not assumed:** `body_box`/`body_height` project the agent's 39 hit capsules + the held weapon through the live
   lens -> `camera_player_height_frac` (rows clipped to the frame, 0 when hidden) + `_top_row`/`_bot_row`.
3. **Threat in shot:** per frame `camera_threat_in_shot` = a live bot <= 60 m whose HEAD or CHEST (hit boxes: a bot crouched
   behind a crate shows only its head) is inside the frame, not behind the agent's silhouette, line of sight from the lens.
   `camera_threat_engageable` = a bot <= 45 m in front of the aim (<= 55 deg) that the agent's EYE sees. New **reveal**: when the
   eye sees it but cover hides it from the lens (the lens sits further back now), the lens cranes up 0.4/0.8/1.2 m or slides
   0.5 m in toward the spine until it sees it (eased 4/s, `camera_reveal_m`, `camera_threat_hidden`). No shoulder swap.
4. **One shoulder:** the threat-bias shoulder swap is gone. Swaps only on manual Tab / whisker-blocked / return-once-clear,
   counted `camera_swaps_manual/_blocked/_return`, total `camera_shoulder_swaps`.
5. **Look-up tilts:** past aim pitch 0.05-0.30 rad the framing down-tilt (-9.2 deg) becomes a 4 deg UP-tilt (`LOOKUP_TILT`) and
   the orbit follows 80 % of the pitch (`LOOKUP_ORBIT`): lens >= +20 deg at a 0.30 rad look-up, agent drops to the lower frame,
   reticle row moves to ~0.6 (HUD follows `camera_reticle_y`, clamps 0.2-0.8). Looking down is unchanged.
6. **Sprint kick everywhere:** `SPRINT_FOV` 7 deg; the kick starts on the sprint INPUT for a standing, moving agent (the gait
   reached Sprint ~0.3 s late: V3 frames caught 0.07-0.45 of it), attack 8/s; no threat FOV bias while sprinting (V3 sprint
   frames read +13..+16 deg with the bias).
7. **Intro hand-off:** shot 3 = a crane from high behind the agent (looking toward the landmark / way ahead, agent's hips on
   row ~0.60) down onto the exact shoulder pose; the letterbox bars open over 35-95 % of the shot (`intro_bars`,
   `camera_intro_bars`). M1 shot-3 caption now names the agent ("VALCOURT GOES UP ALONE, BY NIGHT.") — J26 read the V3 hand-off
   as "a guard in profile" under "THE GUARDS WALK THE WALLS ALL NIGHT.". Intro shot-2 swing fallback gained more angles and a
   4 m crane (SETS4's new M10 stair put shot 2 within 22 deg of the hand-off).
8. New per-frame lens keys for probes: `camera_pitch_deg`, `camera_yaw_deg` (aim convention fwd = (-sin, 0, -cos)),
   `camera_roll_lens_deg` — every mode incl. intro/override; `camera_aim_pitch_deg`. Running: `camera_height_frames_lo/_in/_hi`,
   `camera_height_in_band_pct`, `camera_threat_in_shot_pct`, `camera_engageable_in_shot_pct`, `camera_hits_taken`,
   `camera_hits_offscreen` (own BodyHits with no enemy in the shot; H8 uses it).

## Measured (shared build, swarm load: frame times are not evidence)
BEFORE = V3 jury runs (`h4.py x --v3`, analytic feet_row - head_row); AFTER = `g1` (c4_g = final gameplay code; c4_h/c4_i only
change the intro look + one caption), qa_w4_reel x 11 (jury_reel keys, god, live bots, 960x540).
| item | V3 | after (g1) |
|---|---|---|
| J2/J3 standing height share | 0.72-0.77 (J2 0.77 on 11/11) | 0.46-0.55 (capsules): 0.49-0.55 on 10/11, M10 0.46-0.49 |
| J5 crouch sneak share | 0.48-0.62 | 0.43-0.53 on settled frames; sprint->crouch transition frames (8.0 s, not a jury slot) 0.56-0.73 |
| J6/J7 enemy in shot (frames with an engageable bot) | `threat_on` 1/2..3/3, M7 1/7 (VERIFY2 base) | 49/49 (11 levels; M8 0 engageable) |
| J9 lens pitch (last frame) | +6..+15 deg (horizon row), juror: "stays level" | +19..+35 deg on 8/11; M2 +10.6 / M10 +10.3 / M5 -2.5 = J9 key late (sim-time lag) -> PARENT R1 |
| shoulder swaps over the reel | 0-4 (most levels 2 = J8 pan) | 0 on 11/11 |
| sprint FOV kick | +0..+16.4 (M7 +0.1: kick not reached; M9 +16.4 with bias) | +6.4..+7.0 on every full-sprint frame, 11/11 |
| intro hand-off | middle frame of shot 3 = agent from the front read as "a guard, no player", bars fixed | M1/M6: 10-11 frames of crane at 0.25 s, bars 1.0 -> 0.0 over 6 frames; mid frame vision "player from behind, castle courtyard beyond", crop "boots clear of the bar" |
| G7 regressions | — | reticle box 0 frames on 11/11 (237-750 measured each), `camera_inside_solid` 0, look latency 0 |
| `camera_us` p50 | 29-31 (V3, load) | 44-89 (load 15-50; 4 bots x <= 6 brute-force raycasts for the shot measures) |

Vision pairs (1280 copy + full-res crop, paired with the telemetry):
- M9_J2: V3 "player 75-80 % of the height" (analytic 0.77) -> a1 `m9/004_004.6s` "35-40 %" (capsules 0.51); crop: head ~0.1 of
  the crop, a foot behind the bottom-left HUD card.
- M10 firefight: V3 M10_J5 kill-cam frame "60-65 %" (analytic 0.80) -> g1 `m10/013_010.4s` "about 45 %, enemy near the reticle,
  body does not hide the enemy" (capsules 0.44, `camera_threat_in_shot` 1).
- M8_J9: V3 "stays essentially level" -> a1 `m8/022_018.6s` "camera clearly tilted upward, player low at the bottom edge"
  (lens +28 deg).
- M7 sprint: V3 M7_J3 fov 52.1 (no kick) -> g1 `m7/008_007.2s` fov 59.0, vision "reads as a sprint"; crop: head row ~0.31,
  feet ~0.70 (capsules 0.24-0.75), rifle visible in the hands.
- Intro M1 shot 3: intro3 `m1/028_007.8s` (bars 0.82) "player from behind, small full-body, castle courtyard beyond";
  crop "one character from behind holding a weapon, clear gap between boots and the bar".

## Tests (`NO_COLOR=1 cargo test -p co_game camera`: 29 green incl. fx/hud camera-named)
New/changed: `stand_frames_the_agent_at_half_the_frame_height_head_on_the_upper_third` (analytic 0.47-0.53 + capsule
0.44-0.56), crouch analytic + silhouette share, ADS share <= 0.55 for every non-scope class, sprint share + 6-8 deg kick,
`looking_up_tilts_the_lens_past_20_deg_and_drops_the_agent_low`, `intro_hands_off_with_a_crane_to_the_shoulder_while_the_bars_open`.

## Open
- PARENT R1 (`comms/requests-CAMERA4.md`): jury_reel J9 look-up 0.15 -> 0.3 rad/s (the J9 key runs on sim time; a kill-cam
  or load delay left M1/M2/M5 at +6..+12 deg aim pitch).
- The agent's feet (col 1/3, row ~0.78) touch the right edge of the bottom-left HUD status card (FXHUD5's box [0,0.72]x[0,0.31]).
- The capsule height share counts the hit boxes (+ weapon), a little wider than the drawn mesh; vision reads 5-15 points LOWER
  on whole frames and the same on crops.
