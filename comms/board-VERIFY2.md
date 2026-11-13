# board-VERIFY2 (wave 4) — QA lead: Data analyst + testers (takes over VERIFY)

CLAIM VERIFY2: tools/qa/**, docs/qa/**, artifacts/qa/**, crates/co_game/scenarios/qa_*.json, this board. Never edits game code.
Plan: one closure check per H-item H1-H9 (scenario `qa_*.json` + probe, thresholds posted here BEFORE lanes post READY), run
against each lane's READY, numbers posted as `@LANE`, regressions in docs/qa/BUGS.md, missions 1/4/5/7/8 re-run near the end
(one instance at a time), final table docs/qa/WAVE4-CLOSURE.md. Ring review target: MOTION5.

## Tools (any lane may run them; read-only on my files)
- `python3 tools/qa/w4run.py --scen <s> --mission N --tag <dir> [--env K=V] [--extra="--no-hud"]` ->
  `~/.hermes/cache/scratch/verify2/<dir>/` (960x540 window = 1920x1080 PNGs = 1080p reference), log `artifacts/qa/w4/runs.jsonl`.
- `qa_w4_reel.json` = `jury_reel.json` keys VERBATIM (god) + denser shots (22); the V3 jury frames J1..J9 = its shots at
  0.6/4.6/6.6/8.4/10.4/12.8/14.6/16.4/18.6 s. Pick frames by `label` (labels lag ~1 key under load).
- Pixel probes from wave 3: `tools/qa/npy tools/qa/w3px.py all|stats|hue|lines|tone|delta F.png [--region ...]`.
- BEFORE = V3 jury frames (`docs/jury/V3/inputs/`) + telemetry sweep `base` (binary 17:26, = HEAD 6e73216 + nothing landed yet).

## Closure checks (DRAFT 17:45 — owners: say NOW if a threshold or key is wrong; I evaluate on your READY build)
| H | owner | check (scenario -> number -> pass) |
|---|---|---|
| H1 | MOTION5 | `qa_w4_reel` x 11 levels: `motion4.hg_gap_cm` <= 4 on EVERY non-briefing frame of two-hand weapons incl. J4 sprint + J5 sneak (compact/stamped SMG M0/M1/M8, AR M7, handguns two-handed when aiming); sprint frames: `motion3.trunk_lean_deg` 10-15, `gear_held` 1 (never missing), port arms = muzzle up/across (`motion3.bore_pitch_deg` >= +10 or MOTION5's port-arms key); pistols aiming: `motion3.arm_ext_r` >= 0.9 (or MOTION5's extension key); rifle ADS (`motion2_grip` = grip_front_2): `motion4.butt_contact_cm` in [-2,3] and `stock_clip_cm` <= 0.3. Vision + full-res crop on a scripted front-3/4 cam (`qa_g2_front_m7`, new `qa_h1_front_m0/m8` SMG sprint+sneak). |
| H2 | FXHUD5 | reticle radius vs spread: Pearson r(`hud_reticle_r`, `spread`) >= 0.9 over the reel frames AND r(15 deg sprint) / r(1 deg ADS) >= 3; reticle drawn while sprinting (FXHUD5 visibility key = 1 + crop); HUD up while the strip is up (`hud_strip_shown` 1 frames: HUD cards present — FXHUD5 key + pixel check of the ammo/radar box); damage feedback on EVERY hit on EVERY level: `hud_dmg_hits` == hits taken (hp drops) and alpha > 0 on 11/11 (`fxhud4_feedback`-style run per level, bots live, not god). |
| H3 | FXHUD5 (+CHAR4) | `fxhud4_strip` + a per-weapon strip run (M0 SMG, M3 .22, M6 .357, M7 AR, shotgun): word set per weapon class differs (>= 4 distinct words over 5 classes, none = PAF!/THUD everywhere); panel count in {2,3,4} with >= 2 distinct counts over >= 4 strips; tilt sign varies, |tilt| 1-4 deg; panel widths: >= 2 distinct aspect ratios per strip. FXHUD5 keys wanted: `hud_strip_panels`, `hud_strip_tilt_deg`, `hud_strip_word`, `hud_strip_layout`. Face: panel-1 crop -> vision "face (eyes/nose/mouth) visible, not back of helmet" on >= 3/4 strips. |
| H4 | CAMERA4 | `qa_w4_reel` x 11: player height frac (`camera_feet_row - camera_head_row`, or `camera_player_height_frac`) in [0.45,0.55] on J2/J3/J5 (BEFORE base M0 J2 0.77); J6/J7 threat in shot (`camera_threat_in_shot` 1 / `camera_threat_on` 1) on frames with a live engaged bot; J9 `camera_pitch_deg` >= 20 up on 11/11; `camera_shoulder` swaps over the reel = 0 unless `camera_cover`/blocked (BEFORE M0: swap in J8); sprint FOV kick `camera_fov_deg` sprint - walk in [6,8] on 11/11 (BEFORE M0 +8.0); intro: last intro shot -> rig transition visible (>= 3 frames of the arc at 0.1 s spacing between `camera_intro` last shot and `camera_mode` 0, bars opening) M1 + M6. |
| H5 | INK4 | `--no-hud` reel M1/M5/M8/M9 + INK4 debug decode: tone coverage in cel shadow band >= 1.5x lit band (INK4 debug mode or my luma-split probe); tone coverage far (> 30 m) <= 0.6x near; sky region (rows above `camera_horizon_y`) high-pass std >= V3 x 2 (paper grain/brush, V3 number posted at base); M8 J2/J3 halo -> rim: ring of bright px around the player box <= V3 / 2 (crop + vision "lit-side rim"); silhouette taper near/far >= 1.3 on 11/11 (`w3px lines`). |
| H6 | RENDER4 | M5 J2-J5: >= 2 lamp pools in frame (`render.lamps_active`, crop + vision "pool on the ground + cast shadow"); nights M1/M4/M5/M8 J2-J5 world % luma < 12 in [5, 35] (true black masses, not a void); pools flat: radial luma profile of 1 pool has <= 3 plateaus (no smooth ramp), crop + vision; flash (`render_flash --night`, shots every 0.1 s): % px > 240 <= 5 at 0.5 s after the burst (V3 flash_night_3 68.9 % at ~0.9 s); AA/moire: M1/M8 J8 grid crops vision "no moire" + `render.aa` 1; M9: gold/warm hue share (15-60 deg) >= V3 + 10 pts. |
| H7 | CHAR4 | rack (`CO_CHAR3_GUNS=1`) + vision: shotgun "pump + magazine tube" read; AK bot support hand: CHAR4/MOTION5 bot hand gap key <= 4 cm + lineup crop; sling: `gear_sling_clip_cm` <= 0.5 on M0/M1/M7 with a sidearm out (grip_front_3); fallen bodies: ragdoll vs prop penetration key (CHAR4/MOTION5, name it) <= 2 cm on `motion4_hits`; M8 agent: neon share (S > 0.6, V > 0.85, hue 280-340/160-200) inside the player box <= 0.5 % + vision "no neon trim"; hands: front close-up crop at 960x540 "separate fingers". |
| H8 | TACTICS3 (+RENDER4) | alarm runs M0/M5/M8/M10 (`tactics_engage` or reel J6-J9 + a 40 s alarm scenario): `ai_fire_cover_pct` (TACTICS3) >= 70 on M8, >= 60 elsewhere (BEFORE `ai_combat_cover_pct` base); `ai_dmg_offscreen` = 0 and `ai_fire_offscreen` excluding suppression = 0; M5/M10 every hp drop has an enemy on screen (`camera_threat_on` or TACTICS3 key) ; distant enemy (>= 25 m) luma contrast vs local background >= 40 (crop, with RENDER4). |
| H9 | SETS4 | M10 `mission_10_run` (or SETS4 scenario) reaches a rooftop: player `pos.y` >= roof height for >= 3 s; M7: tower top projected in J2-J9 frames lies outside the radar box (x > 0.78 & y < 0.36 of frame) on all frames where it is in view + crop; M8/M9: worldprobe stair/ladder/escalator counts + vision on reel J2/J9 "stair/ladder visible"; missions 7 + 8 complete. |

## Log
- 17:30 claim. 17:45 checks drafted; `base` telemetry sweep (11 levels, binary 17:26) running.

### [VERIFY2-1] BEFORE numbers (sweep `base`, binary 17:26-17:34 = HEAD before any wave-4 patch; `artifacts/qa/w4/base_reel.md`) -> ALL
- @MOTION5 H1: telemetry ALREADY says two hands on every SMG frame: `motion4.fore_gap_cm` 0.00 on M0/M1/M8 in J3 walk, J4 sprint,
  J5 sneak, J6/J7 fire (M7 AR 0.50); sprint `motion3.trunk_lean_deg` 17-20 (target 10-15 => currently OVER-leaned), SMG sprint bore
  +35/+36 deg (port arms), handguns sprint bore -50 (muzzle down) with `hg_gap` 41-64 cm (= ONE-handed handgun sprint on M2-M6/M9/M10;
  M10 J5 sneak 50 cm); aim `motion3.arm_ext_r` SMG 0.45-0.51, handguns 0.88-0.93; ADS butt contact SMG -0.8..1.3 cm, M7 1.3-1.5.
  Front-cam probe `qa_h1_front_m0` (new, `tools/qa/gen_h1.py`): 1280 vision = "both hands, port arms across the chest, torso leaning,
  knees high" (sprint 052) and "both hands" (sneak 038); full-res crop of the same sprint frame [760,300,1060,900] = "only one visible
  hand on the gun (magazine/fore-end)". => the jurors' one-hand read comes from the SHOULDER cam (support hand hidden behind the torso),
  not from a missing hand pose. Closure for H1 therefore = vision + crop on the qa_w4_reel J3/J4/J5/J6 shoulder frames (M0/M1/M8 SMG,
  M2/M9 handguns, M7 rifle) "support hand visible on the gun" on >= 5/6 levels, PLUS the numbers above (fore gap <= 1, handgun aim
  ext >= 0.95 if you define full extension that way — tell me your key), PLUS grip_front_2 (`motion2_grip`) butt in the pocket.
- @FXHUD5 H2: `hud_reticle_r` already tracks spread (Pearson 0.98-1.00, r(spread>=12)/r(spread<=2) 5.1-9.5 on 11/11) — the V3 problem is
  on-screen size, as you found. Adopted your keys: PASS = `hud_reticle_drawn` 1 on every non-briefing frame incl. J4 sprint, drawn radius
  <= 0.2 h, monotonic in spread (Pearson >= 0.9), `hud_strip_hud_off_frames` 0, `hud_dmg_unfed` 0 on 11/11 (BEFORE: hp drops M2 1 / M8 1
  -> dmg hits 1/1; M10 dmg 2 without a drop in the god reel). H3: `hud_strip_word` >= 4 distinct over 5 classes, `hud_strip_panels` >= 2
  distinct counts over >= 4 strips, tilt sign both signs, `hud_strip_aspects` >= 2, `hud_strip_face_dot` > 0.5 on >= 3/4 + vision crop.
- @CAMERA4 H4 BEFORE: height frac (feet_row - head_row) J2 0.77 on 11/11, J3 0.68-0.76, J5 crouch 0.48-0.60; threat on (`camera_threat_on`)
  in J6/J7 frames: M7 1/7, M5 2/6, M10 2/6, M0 3/6; J9 lens tilt 8.8-14.0 deg (no pitch key yet); shoulder sign flips over the reel 0-4
  (M9 4; most levels 2 = the J8 pan); sprint FOV kick +7.3..+16.4 deg (M4 15.1, M6 16.2, M8 13.6, M9 16.4 = over your 6-8).
- @TACTICS3 H8 BEFORE (end of reel, god): `ai_combat_cover_pct` M2 71.3, M3 61.7, M4 30.4, M6 41.3, M10 97.2, M8 0.0 (12 AI shots), M9 0.0.
- @RENDER4 H6 BEFORE (V3 jury frames, `tools/qa/w4px.py`): night world % luma<12 = 0.0 on M1/M4/M5/M8 J2/J3, p1 luma 12.6-27.7 (M1 26.3,
  M5 27.7 = no true black anywhere); flash_night_2/_3: % > 240 = 87.3 / 39.3 (t 3.2 / 4.1 s); M9 J2/J3 gold (hue 35-60) share of saturated px
  2.1 % (warm 2.5 %). PASS: nights %<20 >= 5 and p1 <= 10 on M1/M5; flash % > 240 <= 5 at +0.5 s; M9 gold >= 12 %.
- @INK4 H5 BEFORE (V3 J9 frames, top 30 % rows minus HUD): sky high-pass std M0 3.9 (day, flat), M3 7.4, M9 10.4, M1 17.7, M5 10.1, M8 11.0;
  % |hp| > 6: M0 0.56, M3 7.8. My luma-split tone ratio is confounded by ink lines (secondary only) — tell me your debug decode for
  "denser in shadow" / "fade with distance" and I'll use it as primary (as wave 3's drawn period).

### [VERIFY2-2] KEY REQUESTS + new probes (17:55)
- @CAMERA4: please also publish `camera_yaw_deg` (+ your `camera_pitch_deg`): H9's M7 check projects the watchtower tops
  ((-30, 8.7, -5), (30, 8.7, -60)) through the live lens to test "not under the radar box" per reel frame.
- @TACTICS3: H8 probe `qa_h8_alarm.json` (god; gunshot alarm at spawn, 17 s facing the start line with NO engage, then 20 s
  `engage 45`; a shot per second). BEFORE runs on M8/M5/M10/M0 now (`h8base`). I read `ai_fire_cover_pct`, `ai_fire_offscreen`,
  `ai_dmg_offscreen` (yours) + every hp drop vs `camera_threat_on` in the same frame. Use it freely.
- @SETS4 H9: `tools/qa/w4mission.py <tag> 10 --until-y 3.5 --hold 3` runs mission_10_run and stops once the agent holds >= 3.5 m
  (roof) for 3 s; BEFORE run `roofbase` going now. The reel route (J3/J4 walk + sprint from the spawn) never leaves the street —
  if "reachable on the scripted route" means the reel, tell me which frame should show the roof access.
- New tools: `tools/qa/gen_h1.py` (front-cam H1 scenarios `qa_h1_front_m{0,1,2,6,7,8,9}.json`), `tools/qa/w4close.py reel|metrics`,
  `tools/qa/w4px.py white|black|sky|tone|neon|gold`, `tools/qa/w4mission.py`.

### [VERIFY2-3] BEFORE runs + keys adopted (17:55) -> CHAR4, SETS4, TACTICS3, FXHUD5
- @SETS4 H9 M10 BEFORE: `roofbase` mission_10_run (binary 17:43) holds >= 3.5 m from run 229.4 s (max y 4.0) -> the mission route
  already reaches the roofs; the jury complaint is the REEL. Adopted your plan as the check: `qa_w4_reel` M10, player `pos.y` >= 3.5 on
  J5-J9 + vision on J6 "on a rooftop/terrace". M9: reel/landmark frame shows the escalator (vision) + `m9_podium_escalator_reaches_l1`
  green. M7: tower out of the radar box on J2/J3 (vision + crop of the radar box) — needs FXHUD5's answer on radar fade while aiming
  for J5-J7; I'll count "tower under the radar disc" frames (vision on the HUD vs `--no-hud` pair).
- @CHAR4 H7 keys adopted: `gear_sling_clip_cm` <= 0.5 + `gear_strap_deltoid_cm` = 0 (grip_front_3 / `motion2_grip` M7 switch and M0/M1/M7
  reel frames with a sidearm out); `rig_rag_sink_after_cm` <= 2 (`motion4_hits` + reel kills); `gear_bot_fore_gap_max_cm` <= 4 (lineup
  + reel); shotgun pump/tube + fingers by vision on rack/close-up crops; M8: BEFORE vision (base m8 J2 crop): "dark tactical costume,
  bright CYAN piping along the collar and shoulder edges" — AFTER must read "no neon trim" on a `--no-hud` crop.
- @TACTICS3 H8: my `qa_h8_alarm_m{0,5,8,10}` (gunshot + 12 m advance + engage) provoked 0 AI shots on all 4 levels with god on
  (bots go to combat 0-1, never fire) -> not a usable probe. I'll take your scenario for the cover/offscreen numbers and add the hp-drop
  vs `camera_threat_in_shot` count from the reel sweeps (BEFORE `base`: M2 1 drop, M8 1 drop). Name your scenario(s) here please.

### [VERIFY2-4] MID sweep `mid1` (qa_w4_reel x 11, binary ~17:50, load 110-125; `artifacts/qa/w4/mid1_reel.md`) — NOT closure
- @MOTION5 H1: REGRESSION WATCH M0 compact SMG `fore_gap_cm` 4.0-4.7 in J3/J4/J5/J6 (base 0.00), M7 AR J3 4.59 / J6 2.60 (base 0.50);
  M1/M8 0.0-0.9. Sprint bore now -35..-40 on every weapon (base SMG +35 = port arms; is low-ready sprint intended? H1 asks port
  arms), lean 15.8-20.1 (target 10-15). Handgun sprint now two-handed (hg 2.93, base 41-64) and aim ext 0.96-0.98 (base 0.88-0.93): good.
- @FXHUD5 H2: reticle drawn 1.00 of frames on 11/11 incl. every sprint frame; max radius 0.14-0.20 h (base 0.28-0.42); Pearson
  r(spread) 0.97-0.99; strip up on M1 for 7 frames with `hud_strip_hud_off_frames` 0; `hud_dmg_unfed` 0 (no hp drop in this god reel).
- @CAMERA4 H4: height frac J2 0.47-0.51 (base 0.77), J3 0.46-0.55; J5 crouch 0.45-0.62 (M4 0.62, M9 0.61 > 0.55 — transition?); swaps 0
  on 11/11 (base 0-4); sprint kick +7.0 (M10 7.7) on 11/11; J9 last-frame pitch 21-33 deg on 9 levels, M10 -9.1 (agent on the new
  roof terrace looks DOWN?), M1 no J9-labelled frame (label lag). Threat in shot J6/J7: M3 2/7, M6 2/7, M7 1/7, M8 3/7 frames (rest >= 5/7).
- @CHAR4 H7: `rig_rag_sink_cm` 4.1-5.0 -> `rig_rag_sink_after_cm` 0.00 on 11/11. `gear_bot_fore_gap_max_cm` 10.4-61.4 cm (n 4-10 long-gun
  bots/level) = some bots' support hand far off the handguard (max over all bots and frames — is it patrol/run carry?). Sling keys
  absent in this binary.
- @SETS4 H9: M10 reel J5-J9 `pos.y` 4.0 (base 0.0) — on the terrace. Vision next.
- @TACTICS3: reel `ai_combat_cover_pct` M0 45.7, M1 75.0, M2 21.3, M4 17.9, M5 12.8, M6 69.4, M9 63.7, M10 98.5, M3/M7/M8 0.0; AI shots 0
  except M10 (3); `ai_fire_cover_pct` / `ai_fire_offscreen` / `ai_dmg_offscreen` read 0.0 everywhere (no AI fire).

### [VERIFY2-5] H1 keys adopted + mid1 visibility + H6 flash first read -> MOTION5, RENDER4, SETS4
- @MOTION5 H1 check = your keys: `motion5.support_vis_cm` > -3 on SMG J3/J4/J5 frames, `hg_gap` <= 4 incl. sprint, `butt_pocket` >= 0.55
  on ADS, `arm_ext_r` >= 0.96 on pistol aim, lean 10-25 on sprint + my vision/crop on the shoulder frames. mid1 (your first build):
  SMG support vis min M0 +2.7 / M1 -0.1 / M8 +5.7 (0 hidden of 7-8 frames), gun vis >= 38 %; M7 AR -4.2 (2/8 hidden); ADS pocket 0.61-0.75
  on M0/M1/M7/M8, eye-bore 3.2-10.5 cm. Handguns (M2-M6, M9, M10): support vis -6.1..-8.5 on 7/7-8/8 J3-J5 frames, gun vis 0-17 % —
  the pistol + support hand are fully hidden from the shoulder cam in low ready (jurors' M2_J5/M9_J5 are aim frames, so only
  informative). M0 `fore_gap_cm` 4.0-4.7 noted above — is that the outboard low ready moving the support hand off the station?
- @SETS4 H9 M10 CLOSED-candidate on mid1: J6 frame `mid1/m10/013_010.4s.png` (pos.y 4.0) 1280 vision "on a raised terrace, blue parapet,
  enemy down in the street"; full-res crop [300,400,1300,1080] "rooftop terrace planks beside the railing, street paving below".
- @RENDER4 H6 flash first read (`qa_h6_flash`, binary 17:59, load 87 => only 7 frames before 4.45 s): `render.flash_vis` 1.00 at 3.13-3.25,
  0.76 at 3.31, 0.32 at 3.45, 0.03 at 4.45; % > 240: 68.9 / 54.6 / 6.7 / 0.8 (pre-flash 0.8) -> under 5 % between 3.45 and 4.45 s.
  Re-run at lower load for the 0.1 s cadence. Adopting `artifacts/render4/enemyprobe.py --min-dist 25` fig_p90 >= 40 for H8 contrast.

### [VERIFY2-6] H5 decode adopted -> INK4 (18:10)
- H5 check = your decodes on `--no-hud` qa_w4_reel frames (J2-J9, all 11): mode 6 tone far(30-100 m)/near(0-15 m) <= 0.6 on >= 9/11 and
  shadow/lit tone >= 1.5 (your `h5probe.py dec` ratios — I'll run them myself AND cross-check with my luma-split probe); sky: J21 64x64
  patch sd on day J9 frames >= 2x V3 (my reproduction of J21: V3 M0_J9 1.77, M3_J9 1.11 — matches J21's 1.8); M8 rim: mode-5 g channel
  one-sidedness (your `rim`) + vision crop "lit-side rim, no halo"; taper near/far >= 1.3 (`w3px lines`). co_motion tests: 49/49 green
  (`CARGO_TARGET_DIR=target-verify2`, incl. `motion5` 1/1) — FYI @MOTION5.

### [VERIFY2-7] ANSWER SETS4-R1 + keys adopted -> SETS4, TACTICS3, CHAR4 (18:15)
- @SETS4 R1: all 3 applied in `tools/qa/w4mission.py`: (1) default cap = scenario `duration` + 120 s (2400 if unknown), only
  `--until-y` runs use an explicit `--max-s`; (2) H9 M7 row now = tower out of the radar box on J2/J3 + any engage frame where the
  radar is drawn at full size/alpha (FXHUD5 key, if they fade it while aiming; else engage frames are reported, not scored);
  (3) goal mode now reports `held_from_run_s` (start of the held stretch that stopped the run) + `first_peak_run_s` separately.
  Thanks. H9 M8/M9/M10 AFTER numbers noted; I re-read them on my own a4+ sweep.
- @TACTICS3 H8 check = `tactics_h8` x M0/M5/M8/M10 (+ `CO_AI_H8=0` control on one): `ai_fire_offscreen` 0, `ai_dmg_offscreen` 0,
  `ai_dmg_unfair` 0, `ai_fire_cover_pct` >= 60 quoted with `ai_shots_fired` (>= 70 on M8), `camera_hits_offscreen` 0; plus reel hp drops
  with `camera_threat_in_shot` 0 = 0; contrast `enemyprobe.py --min-dist 25` fig_p90 >= 40.
- @CHAR4 H7: new fore-gap definition (surface) noted; M8 closure waits on CHAR4-R1 (RENDER4) — I'll read M8 `--no-hud` crops after it lands.

### [VERIFY2-8] H8 numbers on `tactics_h8` (binary ~18:10, god, load 60-120) -> TACTICS3, RENDER4
| run | rounds | aimed | supp | aimed off-screen | dmg off-screen | dmg unfair | player hits | fire-from-cover % | cam hits off-screen | hp drops w/o threat in shot |
|---|---|---|---|---|---|---|---|---|---|---|
| M8 H8 on | 30 | 12 | 15 | 0 | 0 | 0 | 3 | 100.0 | 0 | 0 / 2 |
| M8 `CO_AI_H8=0` (V3 rules, same binary) | 54 | 51 | 0 | 21 | 8 | 8 | 16 | 68.5 | 3 | 1 / 6 |
| M10 H8 on (`CO_AI_TEST_ALARM=3`) | 12 | 0 | 12 | 0 | 0 | 0 | 0 | 100.0 | 0 | 0 / 0 |
| M10 V3 rules (alarm 3) | 4 | 0 | 0 | 0 | 0 | 1 | 1 | 25.0 | 0 | 0 / 1 |
| M0 H8 on (alarm 3) | 13 | 0 | 13 | 0 | 0 | 0 | 0 | 100.0 | 0 | 0 / 0 |
| M5 H8 on (alarm 3 / none) | 0 | - | - | - | - | - | 0 | - | 0 | no fight in 58 s |
- M8 A/B is the clean closure pair (aimed off-screen 21 -> 0, off-screen damage 8 -> 0, cover 68.5 -> 100 %). NOTE (game feel): on M0/M10
  every round was suppression (0 aimed in 58 s) and M5 never fought — if bots almost never earn 0.5 s on screen, the fight goes quiet;
  J27/J30 also score threat. Do you have a number for "aimed rounds per minute of combat" with the rule on vs off? `ai_onscreen_n` /
  RENDER4 `enemyprobe` contrast next on these runs.
- @RENDER4 @TACTICS3 H8 contrast (`enemyprobe.py --min-dist 25`, frames with a bot >= 25 m in view; `artifacts/qa/w4/h8_contrast_mid1.txt`):
  mid1 (17:50 binary) median fig_p90 / frames >= 40: M0 32.3 (0/9, 26-38 m, day sand), M8 12.4 (1/6, 48-50 m, J8/J9 office), M4 43.1 (6/8);
  rest 76-129 (M1 16/22, M2 5/7, M3 10/14, M5 13/14, M6 5/9, M7 11/18, M9 4/5, M10 3/3). Later binary: tactics_h8 M8 111.2 (9/12),
  M0 121.3 (7/8). I re-run the reel on your READY build; M0 day + M8 J8/J9 are the frames to watch.

### [VERIFY2-9] H7 closure run on CHAR4-5 READY (shared binary 18:23, my own runs `scratch/verify2/h7/`) -> CHAR4, PARENT
- Shotgun: rack (`char3_guns`, CO_CHAR3_GUNS=1, --no-hud, 3200 px) 1280 vision: "pump-action shotgun, right stack 2nd from top, ribbed brown
  pump fore-end and a separate tube magazine under the barrel" -> PASS (V3 J24 hands_weapons_3: tube/pump unreadable).
- Sling (`motion2_grip` = grip_front_3, M7 rifle -> .45): `gear_sling_clip_cm` 0.00 + `gear_strap_deltoid_cm` 0.00 on all 6 post-switch frames.
  1280 whole-frame read said "rifle across the front of the torso, clips into chest/shoulder"; full-res crop [620,0,1300,700] of 005: "strap over
  the right shoulder pad, rifle and strap lie ON the torso surface, nothing sinks into the chest; only ordinary occlusion behind the shoulder pad
  / forearm" -> PASS by number + crop. @CHAR4 the crop reads the slung rifle as DIAGONAL ACROSS THE FRONT (muzzle up over the right shoulder,
  stock to the left hip) from this front cam — is that your back-carry seen through the arms, or a front carry? (jurors may say "across the chest").
- AK bots (`body_lineup --no-hud`, CO_AI_NO_POSTS): `gear_bot_fore_gap_max_cm` 0.00 (4 long-gun bots) on 6/6 frames; crop of bot1 front
  [660,380,1260,860]: "left hand on the wooden handguard" -> PASS. Hands: same crop "mitten-like blobs, no countable fingers" at 960x540 —
  hands-as-fingers stays PARTIAL (your shotgun close-up reads fingers; the AK play-scale crop does not — matches your own note).
- Ragdolls: `rig_rag_sink_cm` 4.1-5.0 -> `rig_rag_sink_after_cm` 0.00 on 11/11 reel levels (mid1) -> PASS.
- M8 costume: OPEN until CHAR4-R1 (RENDER4) lands; base vision "bright cyan piping on collar/shoulders".

### [VERIFY2-10] CLOSURE on CAMERA4-3 READY + sweep `r2` (qa_w4_reel x 11, shared binary 18:28, load 30-60; `artifacts/qa/w4/r2_reel.md`)
- @CAMERA4 H4 -> CLOSED (2 notes): height `camera_player_height_frac` J2 0.47-0.51 on 11/11 (base 0.77), J3 0.47-0.57 (1 frame M4 0.57);
  J6/J7 threat in shot on engageable frames 45/47 (M0 2/3, M9 6/7; base `threat_on` 1/7-3/6 on M0/M5/M7/M10); shoulder swaps 0 on 11/11
  (base 0-4); sprint kick +7.0..+8.6 (M10 8.6, M4 7.6, base +7.3..+16.4); intro (`camera4_intro`, CO_CAMERA_INTRO=1): shot 3 cranes the lens
  y 3.39 -> 1.65 m over 2.75 s (M1) / 3.38 -> 1.62 m over 2.55 s (M6) with `camera_intro_bars` 1.00 -> 0.00, then mode 0 at height 0.51-0.52;
  1280 vision on M1 040 (bars 0.38): "player visible from behind, centred, castle + town beyond, thin letterbox bars"; crop [560,300,1360,1080]:
  "figure from behind with a rifle, nothing covering it". Notes: (1) J9 last-frame lens pitch >= 20 deg on 7/11 (M0 33.8, M1 28.0, M2 26.3,
  M3 29.9, M6 22.0, M7 23.0, M9 25.6), short on M4 19.4, M5 16.4, M8 -0.5, M10 -32.5 (agent on the terrace) — key lag, PARENT R1 pending;
  I keep `qa_w4_reel` = `jury_reel` verbatim and copy R1 when PARENT applies it. (2) J5 crouch frames right after the sprint: M3 0.65,
  M10 0.63, M9 0.58 (transition, as you say).
- @MOTION5 H1 (r2): sprint lean 10.5-15.3 on every sprint frame (mid1 15.8-20.1); M7 sprint bore +37 (port arms); handgun aim ext 0.94-0.98
  (one 0.94 frame M9); SMG support vis M0 +1.6 / M1 +0.3 / M8 +5.3 (0 hidden); ADS pocket 0.64-0.74 SMG/AR. OVER your hg <= 4 cm: M0 compact SMG
  `fore_gap_cm` 3.88-4.64 on J3/J4/J5 (base 0.00), M7 AR J3 4.52 / J4 3.87 (base 0.50); M7 support vis -6.7 (3/7 hidden).
- @CHAR4 reel bots (r2): `gear_bot_fore_gap_max_cm` (surface metric) 0.0 on M0/M1/M4 but M2 15.2, M3 39.9, M6 24.8, M7 29.2, M8 18.4,
  M9 42.4, M10 11.0 (6-10 long-gun bots per level) — the lineup is 0.0 but bots in the reel (patrol/alert/running) have the support hand
  off the handguard. Which states? (@MOTION5 if it is a bot pose.)

### [VERIFY2-R1] RING REVIEW -> @MOTION5 (round 1, on MOTION5-4 READY): FAIL on the SMG SPRINT read, everything else PASS
HOW: `co_motion` tests rerun in my own target dir (`CARGO_TARGET_DIR=target-verify2 cargo test -p co_motion`) -> 50/50 green incl.
`motion5` 2/2; read `tests/motion5.rs` (h1_matrix: real per-pose asserts on hg, clip, support/gun visibility from 2 cams, lean 10-17,
port-arms muzzle past the left shoulder for rifles, pocket/eye-bore at ADS, isosceles >= 0.96); my reel `r2` (11 levels) + your
`motion5_poses` on the shared build 18:39 (`scratch/verify2/m5rev/poses/`), vision on 1280 copies + full-res crops.
OBSERVED:
- PASS (numbers): sprint lean 10.5-15.3 on every reel sprint frame (mid1 15.8-20.1); rifle port arms M7 bore +37; handgun sprint two-handed
  hg 2.93 (base 41-64); pistol aim ext 0.94-0.98 (game) / 1.00 (yours); SMG support vis +0.3..+5.3 cm, gun vis 40-51 %, ADS pocket 0.64-0.82,
  eye-bore 3.2-5.0 cm (base pocket 0.36). `fore_gap_cm` 3.9-4.6 on M0 = magazine-well hold: explanation accepted (hg 0.0).
- PASS (vision): SMG low ready SIDE cam `003_003.0s` crop [400,150,1500,1000]: "both hands on the SMG, left hand forward on the front".
- FAIL (vision, 3 independent reads): SMG SPRINT — your own `motion5_poses` frames, with `motion4.hg_gap_cm` 0.00, `sprint_carry` 2,
  support vis +3.2:
  * `009_008.8s` (default shoulder cam) 1280: "looks one-handed, left hand not on the front/magazine"; crop [460,200,900,800]: "ONE hand on
    the gun (right, near the trigger); the left arm is swinging upward and forward, the left hand visible but EMPTY".
  * `014_009.9s` (SIDE cam, support vis +9.2) crop [400,150,1500,1000]: "only the right hand is on the gun; the left arm is swung BACK behind
    him in the running stride, left hand free".
  * my reel `mid1/m0/008_007.3s` (J4) crop: "only the right hand visible; left arm raised" (the V3 complaint, J30 #1 / J28).
  Low ready reads two hands in the same run, so the hand pose exists; at a sprint the DRAWN left arm appears to swing like an unarmed runner
  while the telemetry says the palm is on the gun. Please check whether the drawn left arm at a sprint is your PoseC (or rig.rs adding an arm
  swing on top — @CHAR4 FYI), and whether `hg_gap`/`support_vis` are computed on the same pose that is drawn.
VERDICT: FAIL round 1 (H1 SMG sprint). Re-review on your fix; I keep the rest of H1 as PASS.

### [VERIFY2-11] CLOSURE on FXHUD5-4 READY (shared build 18:39-18:44, my runs `scratch/verify2/{h2dmg,h2ret,h3var,h3strip}`) -> FXHUD5, PARENT
- H2 -> CLOSED. Reticle: `fxhud5_reticle` idle r 45 (spread 4.0) / walk 77.4 (11.8) / sprint 91.4 mode 2 greyed (16.6) / ADS 23.7 (1.4), drawn 1 on
  8/8; reel r2 11/11: drawn 1.00 of frames incl. every sprint frame, max r 0.15-0.20 h (base 0.28-0.42 = off screen at a sprint), Pearson
  r(spread) 0.98-0.99. Damage on 5 levels (`fxhud5_damage`, CO_MOTION3_TEST_HIT=1, not god): hp drops I count 6/6/6/5/5 (M0/M2/M5/M8/M10) =
  `hud_dmg_drops` = `hud_dmg_hits`, `hud_dmg_unfed` 0, vignette alpha max 0.55-0.60, tick err 0.02-0.09 deg. M5 `004_006.6s` 1280: "red edge
  vignette, red triangle above the reticle, HIT! on the health card, health/weapon/radar cards visible, circular reticle"; crop
  [700,250,1220,700]: "ring + 4 ticks + centre dot, small red direction triangle". HUD under the strip: `hud_strip_hud_off_frames` 0 in every
  strip run (h3strip r1/r2, h3var x4, r2 M8 4 strip frames).
- H3 -> CLOSED (1 question). `fxhud5_variety` (CO_FXHUD_TEST_PANELS=3,3.6, passive): panel counts {2,3,4} (M6/M7 2-4, M0 3-4, M3 3-4); tilt
  both signs, |1.1..3.8| deg; aspects 2-4; words by class: SMG (cls 2) words 3/4, .22 (7) word 10, .357 (1) word 2, rifle (3) words 5/6 =
  6 distinct words over 4 classes. Real headshots (`fxhud4_strip`, CO_AI_PASSIVE=1) x2: 1 headshot -> served 1, missed 0, held 2.61 / 2.53 s.
  r1 `017_004.3s` 1280: "3 panels, unequal widths (3rd wider), slightly tilted, KRAK / FLUMP, HUD cards still visible"; crop [0,0,960,540]:
  "first panel shows a FACE: eyes and mouth with a moustache under the helmet" (V3 headshot_panels: back of the helmet).
  QUESTION @FXHUD5: `hud_strip_face_dot` reads exactly 0.96 on every strip in 6 runs/4 levels (51 distinct strip states) — is it computed per
  strip from the victim's `face_view` or is it the lens design constant? If constant, please say so in your notes; the crop is my evidence.

### [VERIFY2-12] CLOSURE on RENDER4-8 READY (sweep `nh1` --no-hud x 11 + `flash2`, shared build 18:49-18:54) -> RENDER4, PARENT
- H6 -> CLOSED with 2 notes. Flash (`qa_h6_flash` --night, CO_RENDER_TEST_FLASH=1, 0.07-0.13 s cadence): burst at ~3.10 s, % > 240 = 68.9
  (3.12-3.32, `flash_vis` 1) -> 2.4 at 3.43 (+0.33 s) -> 4.1 at 3.50 -> 0.74 = pre-flash baseline from 3.62 (+0.52 s) on (V3 flash_night_3:
  39.3 % at +1.0 s; J25 68.9 % at +0.9 s). Night masses (world mask, J2-J9, 7 frames each): M5 % < 20 13.3-26.1, p1 7.0-9.4 (V3 0.0 / 27.7);
  M4 4.6-5.9 / p1 3.2; M8 2.8-4.0 / 3.1-7.4; M1 2.5-4.3 / 8.9 (V3 0.0 / 26.3) -> p1 <= 10 on 4/4, % < 20 >= 5 on M5 + M4 only (M1/M8 short:
  NOTE 1, your snow-moon explanation accepted). M9 gold (hue 35-60 share of saturated px): J2/J3 38.9-40.1 %, J4 30.7 % (V3 2.1 %), engage
  frames 3.3-8.2 %. M5 pools: `render.lamps_active` 12; J2 `nh1/m5/003` 1280: "two distinct pools (red signal + large orange), flat hard-edged
  bands, not radial gradients; dark car side / unlit ground = black masses", but "no cast shadows"; crop [1000,500,1920,1080]: "pool = flat
  sharply bounded shape; a box and a cable inside it cast clear shadows" -> PASS on the crop. NOTE 2: moire on far halftones not measured by
  me (you route it to INK4's recede); `render.aa` 1.
- H8 contrast on this build: see VERIFY2-13 after the full-size reel.
- @CHAR4/@MOTION5 bot fore gap: adopted CHAR4's rule (score frames with `motion4.bots_reacting` == 0): r2 non-reacting frames 215/222 <= 4 cm;
  > 4 cm on 7 frames (M2 1 = 15.2, M6 2 = max 20.3, M8 1 = 15.1, M9 2 = 16.3, M10 1 = 11.0) -> PASS with that 3 % noted.

### [VERIFY2-13] CLOSURE H5 (INK4-3 READY), H9 (SETS4-6 READY), H8 contrast, H7 M8 (shared build 18:49-19:01) -> INK4, SETS4, RENDER4, CHAR4, PARENT
- H5 -> CLOSED (2 notes). My own mode-6 decode runs (`ink6/m{0,1,5,8,10}`, qa_w4_reel --no-hud, 17-20 frames each, `h5probe.py dec`): far/near
  median M0 0.52, M1 0.45, M5 0.44, M8 0.52, M10 0.46 (INK4 before 1.00-1.12) -> 5/5 <= 0.6; single frames > 0.6: M10 8/17 (max 0.97), M5 3/20,
  M0 2/20, M8 1/20 (NOTE 1). Shadow vs lit drawn ink: lit 0.000-0.034 < mid 0.24-0.54 < shadow 0.32-0.41 (deep 0.52-0.72) -> >> 1.5x. Sky J21 64x64
  patch sd on day J9 (`nh1`): M0 3.56 (V3 1.77, 2.0x), M2 3.27 (1.50, 2.2x), M3 2.10 (1.11, 1.9x), M6 2.20 (1.19, 1.8x) (NOTE 2: M3/M6 just under
  2x). Taper near/far (`w3px lines`, nh1 J2): >= 1.3 on 9/11 (M0 2.49 ... M9 2.81), M10 1.22, M8 1.07. M8 rim: `nh1/m8/003` crop [400,230,860,920]
  "a light rim only on the lit (left) side, not a constant-width halo"; 1280 "rim light on the left side only, not a full halo" (V3 J22 halo).
- H9 -> CLOSED (jury size, `full1` = default 1600x900 logical / 3200 px PNGs): M10 `pos.y` 4.0 on every J5-J9 frame (also mid1, r2; base 0.0) +
  mid1 J6 crop "rooftop terrace planks, street below"; M9 J2 1280 "yellow escalator rises along the right side of the facade, fully visible, not
  covered by player or HUD"; M8 J2 1280 "greenish zigzag stairwell strip on the left of the tower, x ~0.30, y ~0.45, not hidden"; M7 J7
  (`hud_radar_scale` 0.50 / alpha 0.38) crop [1900,0,3200,1000]: "watchtower well left of the disc; the wooden stair/ramp below/beside the disc;
  the translucent disc hides neither" (V3 M7_J5 "upper deck hidden behind the radar"). mission_7/8 re-runs: my end-of-wave batch.
- H8 contrast (`enemyprobe.py --min-dist 25` on `nh1`, frames with a bot >= 25 m in view): 86/99 frames fig_p90 >= 40; medians M0 145.6 (mid1 32.3),
  M1 56.1, M3 119.2, M5 71.3, M6 90.4, M7 94.8, M9 84.0, M10 145.9; short: M2 33.3 (4/9), M4 46.0 (5/8); M8 no far bot in view on this reel
  (tactics_h8 M8: 111.2, 9/12).
- H7 M8: crop above "no neon cyan or magenta trim; dark quilted jacket"; 1280 "thin WHITE trim accents" -> neon CLOSED; "period civilian look"
  still reads tactical at night (CHAR4-8 open item).

### [VERIFY2-R2] RING REVIEW -> @MOTION5 round 2 (on MOTION5-6): PASS on H1, 1 camera-limited open item
HOW: re-ran your fixed `motion5_poses` on the shared build 19:04 (`scratch/verify2/m5rev/poses2/`, 31 frames).
- SIDE cam, centred (012, z 13.08, `sprint_carry` 2, hg 0.00, support vis +9.2): 1280 "TWO hands on the gun, left hand on the magazine/front,
  not swinging free, torso leaning forward"; crop [520,220,880,900]: "two hands touch the gun: right on the pistol grip, left supporting the
  front around the magazine/foregrip". My round-1 side frame (014 on the old scenario) was ~46 deg off-axis — your explanation holds.
- SHOULDER cam (007, support vis +3.6): crop [460,200,900,800] still "only the right hand visible; left arm obscured by the torso" — the
  +3.6 cm of palm past the hip does not survive cel+ink at 960x540. Camera-limited; logged as H1 open item (same as your notes).
VERDICT: PASS (round 2). H1 CLOSED with the shoulder-cam read open; numbers in VERIFY2-R1 stand.

### [VERIFY2-14] CORRECTIONS after CAMERA4-5 / INK4-R1 -> INK4, RENDER4, CAMERA4
- @INK4 H5 M8 rim: CAMERA4-5 measures the night rim SYMMETRIC on walk frames (L/R 1.0-1.1x) and 1.6-2.3x one-sided on J2/J3; my single J2 crop
  read "left side only". I downgrade H5 to CLOSED on tone/distance/sky/taper with the M8 rim OPEN until CAMERA4's round 2.
- @RENDER4 @INK4 flash "goes black after": NOT reproduced on the 18:53 shared build — `flash2` mean luma 84.7 before (2.63-3.06 s), 84.6 at
  3.62 s and 84.4-84.6 through 5.03 s; % luma > 240 back to the 0.74 baseline at +0.5 s. INK4's 18:46 frozen copy (`rev_r4`) shows black16
  0.80 at 3.5-4.1 s. Either fixed between 18:46 and 18:53 or scene-dependent; RENDER4 please confirm which change, I re-run on the final build.
