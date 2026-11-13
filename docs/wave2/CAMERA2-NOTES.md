# CAMERA2 — wave 2 notes (Cinematographer, F9 + F13 intro)

File: `crates/co_game/src/plugins/camera.rs` (only code file owned). Wave-1b behaviour (whiskers, push-out, auto
shoulder swap, lean, cover lift, look-at assist, landing dip, recoil kick, fire gain, death orbit, kill-cam) is kept.
Old file: `artifacts/camera2/before/camera.rs.w1b`. Framing solver prototype: `artifacts/camera2/solve.py`.

## What changed (F9)
1. **Lens.** Hip FOV is now 52 deg VERTICAL (Bevy `fov` is vertical; wave 1b used 68 deg vertical = 101 deg
   horizontal, which made the agent small with 2-3 heads of sky). The settings FOV slider (`SettingsView.fov_deg`,
   default 70) offsets it by (fov - 70), clamped -15..+20.
2. **Horizon / reticle on the upper third.** With a level aim the aim ray IS the horizon, so a centred reticle can never
   give a third. The lens now pitches DOWN by `frame_tilt(fov, 1/3) = atan(tan(fov/2)/3)` (9.2 deg at 52) while
   `AimState` and COMBAT's ray are unchanged; the aim lands on screen row `camera_reticle_y` = 1/3 (telemetry each
   frame). FXHUD3 draws the reticle, its keep-out zone, the strip and the ALARM caption on that row and sets
   `hud_reticle_follows_cam` = 1; the tilt is GATED on that key (or `CO_CAMERA_TILT=1`), so the reticle can never leave
   the aim. The orbit offset is computed with the AIM rotation (the tilt only turns the lens), latency probe unchanged
   (0 frames).
3. **Agent on a third, ~1 head of headroom** — closed-form `solve_offset(fov, aspect, tilt, pivot_h, head_h, goal, 1/3)`:
   camera height so the head top lands on `goal.head_row`, lateral offset so the spine (55 % of head height) lands on
   the third column, never below `goal.min_x` (else dolly back). Head height = BODY's Head hit capsule top (measured,
   smoothed), fallback `head_top(stance) x Proportions.height/1.8`. Goals (`hip_goal`): stand back 2.3 / head row 0.12,
   crouch 2.35 / 0.20, prone 2.2 / 0.40, min lateral 0.45 m.
4. **ADS locked to a third** (`ads_goal`): per weapon class a min lateral clearance (0.44-0.48 m) and preferred back
   distance (1.7-2.2 m) + narrower FOV (pistol 44, SMG 41, rifle 37, shotgun 43, crossbow 30, throwable 50). The solver
   keeps the spine on the third column; the right shoulder, cheek, support hand and muzzle stay left of x 0.47 (test).
   Crouched ADS keeps the lens back at 2.9 m with hip headroom so legs and feet stay in shot. Sniper scope keeps the
   eye-to-glass dolly (16 deg, late zoom).
5. **Sprint** (eases in 4/s, drops out 10/s): +8 deg FOV (`SPRINT_FOV`), goal back -0.40 m and head row -0.035 (closer AND lower), handheld bob at the
   stride rate (0.032 m vertical at 2x, 0.02 m lateral, 0.6 deg roll), pivot lag kept. `camera_sprint` 0..1 published:
   FXHUD3 draws 18 edge ink streaks from it.
6. **Firing bias** (fire held or < 1.2 s after an own shot): nearest live bot within 45 m whose chest the lens sees
   (full `WorldSolids` ray). If it would leave 86 % of the half-width, the lens opens up to +10 deg
   (`threat_fov_bias`); if it hides behind the agent's own column (|x - agent x| < 0.09), the shoulder swaps (held 1.5 s,
   no swap-back meanwhile). Telemetry `camera_threat`, `camera_threat_x/_y/_dist_m`, `camera_threat_on`,
   `camera_threat_onscreen_pct` (share of firing-with-threat frames where it is on screen and off the agent's column).
7. **Shared fields**: `CameraFx.cinematic` = 1 during intro / death orbit / kill-cam, fades 1 -> 0 over the intro ->
   shoulder blend (FXHUD3 hides the HUD > 0.5); `AimState.cam_shoulder` = smoothed effective side (written in
   `camera_probe`, CoSet::Hud; MOTION3/CHAR2 may follow it). `camera_shake` setting scales shake/suppression sway.

## Mission intro (F9 + F13): real establishing shots
3 shots (3.4 + 2.4 + 2.6 s REAL time, skippable after 0.4 s) + 0.6 s blend:
1. **Establishing**: landmark box = every prop/solid whose tag contains `landmark`, else the FIRST keyword (priority
   list per mission in `RECITATIF`) with matches, clustered within 30 m of the tallest match, else the end zone. Lens
   fitted to its size, distance <= 0.55 x level fog end (<= 110 m), seen from the agent's side first, rotated around
   the landmark until the landmark is the first thing the lens sees (`sees_landmark`), aimed at the upper part of the
   box (set pieces sit on their crag/hill/hull), lens widened until the box top clears the frame, slow push-in + crane up.
2. **Threat**: medium side shot (34 deg) of the nearest guard within 50 m; tracks the live bot as it patrols.
3. **Hand-off**: worm's-eye in front of the agent, arc round (cylindrical lerp) to the exact stand-hip rig pose, look
   turns to the tilted aim only in the last 40 % (the agent stays in frame); the blend then has nothing left to move.
BD recitatif caption: yellow box `srgb(0.98,0.89,0.45)`, 3 px ink border, 5 px hard ink shadow, -0.01 rad tilt,
Shantell Sans ExtraBold 22 (place/date) + Bold 18 (sentence), ALL CAPS, upper left under the letterbox bar (style =
FXHUD3's objective box). Telemetry `camera_intro` (shot 1-3), `camera_intro_landmark` (+ `_x/_y/_z`).

## Measured (telemetry; all runs `camera_inside_solid` 0, `camera_look_latency_max` 0)
| run (`artifacts/shots/w2-camera2/`) | frame | numbers |
|---|---|---|
| reel5_m0 (jury_reel M0) | J2 idle 002 | horizon 0.333, reticle 0.333, head row 0.120, spine col 0.333, feet 0.887; close-up: headroom 169 px vs head 210 px = 0.8 head |
| reel_m0 | J4 sprint 004 | FOV 59.8 vs 52.0 walk (+7.8 deg), dist 2.04 vs 2.41 m, feet 0.78; vision: speed lines + full body |
| reel2_m4 (M4 night) | J3 idle 003 | horizon 0.333 (vision 0.35-0.36), head row 0.120 (vision 0.13), spine 0.333 |
| reel3_m5 (M5 night) | J6 crouch ADS 006 | spine 0.333, feet 0.767; vision: agent x 0.34, weapon <= 0.47, enemy at the reticle, knees + boots visible; threat on screen 100 % |
| reel3_m0 / reel3_m5 | J6-J8 fire | `camera_threat_onscreen_pct` 100 / 95.3 (M5 pan, bias opened +4.7 deg) |
| intro5_m6 (CO_CAMERA_INTRO=1) | 001 | Notre-Dame-de-la-Garde on its hill fully in frame (lens widened 40 -> 60.1 deg so the top clears), caption matches |
| reel6_m0 | J4 / J5 | sprint 0.809 FOV 58.1 -> crouched sneak sprint 0.000 FOV 52.0 (speed lines off) |
| intro3_m1 (CO_CAMERA_INTRO=1) | 002 / 004 / 005-006 | castle keep + curtain wall + towers (landmark found, 108 m, 38 deg); guard medium ~0.5 frame height; agent front -> back, cinematic 1 -> 0.70 -> 0 |
Cost: `camera_us` p50 ~13-17 us, p95 < 30 us in these runs (swarm load 20-30; frame times not perf evidence).

## Before -> after pairs
- Headroom/horizon: `docs/jury/V1/inputs/full/M0_J3.png` (vision: horizon 0.53, head top 0.50) -> `reel5_m0/002_002.8s.png`
  (horizon 0.333, head top 0.12). `full/M4_J3.png` (horizon 0.54, head 0.49) -> `reel2_m4/003_004.6s.png` (0.35 / 0.13).
  `full/M5_J3.png` (horizon 0.51, head 0.50) -> `reel3_m5/003_004.6s.png` (close-up head top y 315/1800 = 0.175).
- Sprint: `full/M0_J5.png` (no FOV kick) -> `reel_m0/004_006.6s.png` (+7.8 deg, closer, speed lines).
- ADS/crouch: `full/M1_J6.png`, `full/M7_J6.png` (sliver of the agent / legs cut) -> `reel3_m5/006_010.6s.png`.
- Intro: `features/mission_intro_m1_2.png` (guard + box building) -> `intro3_m1/002_004.2s.png` (the castle).

## Tests (`NO_COLOR=1 cargo test -p co_game camera`: 22 matching, all green — 18 in camera.rs)
New: `horizon_and_reticle_sit_on_the_upper_third`, `stand_puts_the_agent_on_a_third_with_one_head_of_headroom`,
`crouch_framing_shows_the_bent_legs_and_feet`, `ads_locks_the_agent_on_a_third_and_never_crosses_the_reticle_column`,
`sprint_is_wider_lower_and_closer`, `firing_bias_widens_the_lens_to_keep_the_threat_in_frame`,
`every_level_has_a_landmark_the_establishing_shot_sees` (all 11 real LevelDefs). Kept: fuzz 3000 rooms = 0 inside, etc.

## How to see it
- `./target/debug/combat_operation --scenario jury_reel --mission N --shots ...` then `python3 artifacts/camera2/summ.py <metrics.jsonl>`.
- `CO_CAMERA_INTRO=1 ./target/debug/combat_operation --scenario camera2_intro --mission N --shots ...`
- `CO_CAMERA_TILT=1` forces the tilt without the HUD handshake (reticle would then be wrong — evidence only).

## Open
- SETS lanes: adding the word `landmark` to set-piece tags makes the establishing shot exact (M8 done by SETS-C).
- Horizon follows the aim pitch: during ADS / sustained fire / pans at lower targets it reads 0.38-0.53 (expected).
- The intro threat shot only tracks bots that stay within 12 m of where they stood at build time.
