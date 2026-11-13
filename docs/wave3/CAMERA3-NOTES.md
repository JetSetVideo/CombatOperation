# CAMERA3 — wave 3 notes (Cinematographer, G7 + the G4 "M9 crouch void")

File: `crates/co_game/src/plugins/camera.rs` (only code file owned). Scenarios `camera3_intro.json`, `camera3_close.json`.
Tools `artifacts/camera3/` (`probe.py` void/delta, `intro_sweep.py`, `cs.py`/`summ.py` metric dumps). Scratch runs
`~/.hermes/cache/scratch/camera3/`. Wave-2 behaviour (framing tilt, thirds, sprint, ADS goals, threat bias, intro,
whiskers, death/kill-cam) is kept.

## What changed
1. **Reticle keep-out, measured on the real body** (J16 "reticle on the player's own sleeve").
   `box_cover()`: a SQUARE box (side `RETICLE_BOX` = 6 % of the window width) around the reticle, a 12x12 grid of exact
   lens rays against the agent's 39 hit capsules + the held weapon (right hand -> `WeaponGrip.muzzle_world`); capsules
   whose projected bounds miss the box are culled. A controller slides the lens out (`CamRig.keepout`, <= 0.5 m) while
   anything enters a 1.7x box and relaxes once a 2.4x box is clear (frozen mid-swap).
   Root cause found with `CO_CAMERA_TRACE=1` (per-frame trace): every hit was a SHOULDER SWAP — the old 8/s slide put the
   agent's back on the reticle for ~0.3 s (19 frames M9, 32 frames M4, worst 94-96 % of the box). The swap is now a
   ~0.2 s crossing that cranes the lens over the head (head top + 0.32 m) while |side| < 0.96.
2. **Scripted lenses**: `camera_reticle_x/_y/_vis` = where the agent's aim (eye + aim_dir x 40 m) crosses the live lens;
   vis 0 when it points away (V2 `features/grip_front_2` is a harness FRONT cam: the HUD drew the reticle at the screen
   centre = on the agent's back). FXHUD4 draws at x/y and hides on vis 0 (hud.rs 1674).
3. **Wall pushes the lens in** (J16/J18 V2 `full/M4_J9`, body = left 35-45 % of the frame): the lens FOV widens by the
   pull-in ratio (<= 1.65, <= +24 deg: framed size kept), cranes up to 0.95 m over the shoulder (`camera_crane_m`), and the
   agent is HIDDEN while `CamRig.fade` > 0.45 (`fade_player`: `Visibility::Hidden` on the Player root, rig pieces inherit;
   CHAR3's gear.rs hides the gear items on `camera_player_hidden`). Fade = max(lens-to-body 0.85 -> 0.40 m, on-screen
   width 0.22 -> 0.32), instant attack, smooth release. `body_extent()` counts only capsule parts really in the frame.
4. **Aim framing keeps the threat**: the threat search + FOV bias now also run while aiming (ADS > 0.3) and once the alarm
   is up (not only while firing); shoulder swaps for the threat only while aiming/firing; `camera_threat_onscreen_pct`
   counts aim/fire frames.
5. **Intros: 3 distinct panels on every level.** Shot 2 = the level's set piece when it has one (`SHOT2_KEYS`: M1 the
   cable car — lens on the far side of the cabin from the Bergfried so the castle stands behind it; M8 the plaza Christmas
   tree; M10 the start stair to the roof line), else a HIGH-angle medium on the nearest guard (lens 3.6 m up: the cut from
   the level establishing shot and into the low hand-off changes the whole page). `shots_distinct()` (>= 35 deg between
   end look directions or >= 30 m apart) swings shot 2 round its subject when it would repeat shot 1 or 3. Captions <= 36
   characters (a wrapped 2nd line fell out of the yellow box at 960 px — VERIFY BUG-012; test
   `intro_captions_fit_one_line_of_the_caption_box`), max width 60 %. The M1 cabin is framed from 15-28 m, lens 2.4 m below
   it, so it hangs in open air (VERIFY: at 11 m it filled the frame and read as a building).
   V2's m6_1/m6_2 duplicate was ALSO a capture artefact: the reel kept frames 2.6/4.6 s, both inside shot 1 -> PARENT R1.
6. **M9 "crouch black void" (G4, J15)**: not a near-clip. Lens at (-0.23, 1.10, 40.55), nothing within 2 m; the black
   ellipse with the cyan strip was l09's PUDDLE prop under the agent (`Sphere (0, 0.02, 38) 5 x 3 m [0.10,0.12,0.16]` + its
   "neon reflection" glow). SETS-C2 moved that puddle off the spawn line and lifted every M9 puddle to [0.20,0.23,0.30].

## Telemetry (counters, every frame)
`camera_reticle_player_pct/_px` (-1 = not measured), `_frames`, `camera_reticle_measured_frames`, `_max_pct`,
`camera_reticle_box_px`, `camera_keepout_m`; `camera_player_width_frac` (shown; 0 when hidden) + `_max`, `_width_raw`,
`camera_player_near_m` + `_near_min_m`, `camera_player_fade`, `camera_player_hidden`, `camera_crane_m`,
`camera_fov_pull_deg`; `camera_reticle_x/_y/_vis`; intro `camera_intro` (1/2/3), `camera_intro_turn_12_deg/_23_deg`,
`camera_intro_move_12_m/_23_m`, `camera_intro_set_piece`. Debug: `CO_CAMERA_TRACE=1` (stderr line per frame with an
agent pixel in the box or width > 0.19).

## Measured (shared build, swarm load 20-125: frame times are not evidence)
| item | before | after |
|---|---|---|
| reticle box, gameplay (jury_reel, all frames) | M9 19 / M4 32 frames hit, max 94-96 % (a1, wave-2 swap) | 0 / 2287 (M9), 0 / 2425 (M4), 0 / 1824 (M7 rifle), 0 on camera3_close; FXHUD4 review: 0 on 58 ADS frames |
| reticle on a scripted front cam | V2 `features/grip_front_2` reticle on the agent's back | motion2_grip: `camera_reticle_vis` 0 on 10/10 frames -> HUD hides it |
| wall behind the back (camera3_close) | d1: lens 0.95 m, agent 44-52 % of the width | m1/l1: craned + FOV 76 -> agent out of frame or hidden (`camera_player_hidden` 1 + `gear_hidden_with_rig` 1); pan-left frame near 1.14 m width 0.15 |
| M9 crouch bottom band luma<12 (rows 72-100 %) | base 38.1 % (J7) / 54.1 % (J8); V2 M9_J6 21.6, J9 33.2 | j1/m9p 1.3 % on J6-J9 (same spot); vision crop: "blue-grey hatched ground, no void" |
| intro pixel delta (J16 metric, mid frame per shot) | V2 m6_1->m6_2 17.1 % | final sweep 11/11 levels >= 46.8 % (min M8 1->2), see below |
| M1 intro shot 2 | guard on the wall (V2 m1_2/m1_3 same caption) | the cable car, castle behind, "ONE CABLE LINE CROSSES THE VALLEY." (vision) |

Final intro sweep (`artifacts/camera3/intro_sweep.py artifacts/camera3/cam3_j`, `final_intro/intro_sweep.json`),
J16 metric 1->2 / 2->3 (VERIFY w3px max-channel>40 in brackets): M0 73.7/72.2 (65.9/58.1) · M1 55.7/60.0 (22.8/22.9) ·
M2 71.3/70.5 (58.4/60.0) · M3 71.7/72.4 (63.4/66.6) · M4 56.9/57.1 (18.9/16.2) · M5 53.3/65.4 (13.1/27.0) ·
M6 74.5/71.7 (58.9/54.7) · M7 67.6/65.5 (50.8/43.7) · M8 46.8/49.5 (25.3/29.2) · M9 72.8/69.5 (58.5/40.7) ·
M10 72.8/73.5 (62.5/61.1). After the cabin-distance + caption fix (cam3_n): M1 53.2/56.6, M5 52.7/61.7, M8 48.3/51.3,
M10 75.0/73.7; vision: M1 "cabin suspended by cables ... clearly a cable car rather than a building", M5/M10 captions whole
("PATROLS BETWEEN THE WAGONS.", "EVERY ROOF IS A ROAD."). VERIFY's own sweep intro_2 on the J16 metric: 11/11 PASS. The w3px bar mostly measures exposure on night/sepia levels (M1/M4/M5/M8); reported both.
Cost: `camera_us` p50 ~20-35 us under load (was 13-17 in wave 2; the box test is culled to ~0 capsules most frames).

## Tests (`NO_COLOR=1 cargo test -p co_game camera`: 26 green)
New: `reticle_box_never_holds_the_agents_sleeve_or_weapon` (mannequin, every non-scope class, stand/crouch, hip/ADS;
and the probe is live on the spine), `a_lens_pushed_into_the_agent_fades_it_and_reports_the_width`,
`every_level_intro_has_three_distinct_panels_and_m1_shows_the_cable_car` (all 11 real LevelDefs + bot spawns),
`intro_captions_fit_one_line_of_the_caption_box`.

## How to see it
- `CO_CAMERA_INTRO=1 ./target/debug/combat_operation --scenario camera3_intro --mission N --width 960 --height 540 --shots ...`
  or `python3 artifacts/camera3/intro_sweep.py target/debug/combat_operation <out> [missions]`.
- `./target/debug/combat_operation --scenario camera3_close --width 960 --height 540 --shots ...` + `python3 artifacts/camera3/cs.py <metrics>`.
- `python3 artifacts/camera3/probe.py void <png...>` / `probe.py delta a.png b.png ...` (prints both metrics).

## Open
- PARENT R1 (`comms/requests-CAMERA3.md`): the jury reel must pick intro frames by `camera_intro`, else it can again
  show two frames of shot 1 (the intro runs on REAL time capped at 0.1 s/frame: under load it stretches).
- The intro clock uses real dt capped at 0.1 s: at 5-10 fps (swarm) the 8.4 s intro lasts ~15 s. Fine on the gate.
- Look-up while crouched pulls the lens toward the floor: width up to ~0.21 at 1.4-1.6 m (FOV compensation now to 1.65x).
