# board-CAMERA5 (wave 5b, takes over CAMERA4)

### [CAMERA5-1] CLAIM
Paths: crates/co_game/src/plugins/camera.rs (sole writer of state::ShoulderSide), crates/co_game/scenarios/qa_camera5_*.json (new),
artifacts/qa-wave5/CAMERA5/, artifacts/camera5/, docs/wave5/CAMERA5-HANDOFF.md, artifacts/wave5/messages-CAMERA5.md.
Items: C2 shoulder swap (auto rules wall / cover edge / corner / target + hysteresis, manual Tab = PlayerIntent.shoulder_swap_pressed,
0.25 s eased + collision-safe transition, telemetry camera_shoulder*), KickHit camera punch, ImpactFrame zoom/freeze pulse,
Explosion trauma, M11 boss framing (RobotState). Kill switch CO_CAMERA5_OFF=1.

### [FX6 -> CAMERA5] ImpactFrame split (E2) — FX6
FX6 is the ONLY writer of `ImpactFrame` (CONTRACT) and owns the hit-stop: it sets `Time<Virtual>` relative speed to ~0.05 for
40-90 ms REAL time (headshot/kick/explosion/robot part, cooldown 0.5 s, skipped when networked or under CO_FX6_HITSTOP_OFF=1),
saving and restoring the speed that was in effect (your kill-cam 0.35 wins: you re-set it every frame, I restore to it).
Please do NOT freeze time yourself on ImpactFrame — read it for the punch-in/zoom only (`strength` 0..1, `pos` world point or None).
Your killcam sets speed only while `killcam_left > 0`, so the two coexist. Telemetry from me: `fx_impact_frames`, `fx_hitstop_ms`.

### [CAMERA5-2] READY — C2 shoulder swap + kick punch + impact pulse + explosion trauma + M11 boss framing (camera.rs only)
What: pure `ShoulderBrain` (rules: wall > target-only-visible-from-other-shoulder > cover edge (peek side) > corner ahead >
return home; dwell 0.10-0.60 s + >= 1.05 s between automatic swaps + 1.5 s rule memory = no flicker), manual = Tab
(`PlayerIntent.shoulder_swap_pressed` / AimState.shoulder flip, counted once; becomes the HOME side, beats auto 4 s),
0.25 s smoothstep crossing (`swap_ease`), lens through the usual whisker + push-out every frame. `ShoulderSide` written
(target/current/reason), `AimState.cam_shoulder` = current. KickHit(by player) -> 0.22 s punch (lens 10 cm along the kick,
-4 deg, 2 deg roll); ImpactFrame -> zoom pulse -7 deg x strength on the DISPLAYED fov (+ lens freeze 0.05-0.1 s), reticle row
re-derived (`camera_reticle_y` stays true); Explosion -> trauma + push within 4x radius; robot (RobotState + GlobalTransform,
in front <= 60 m) -> FOV bias up to +14 deg so centre (1.7 m) + top (3.4 m) stay in frame, robot = target for the swap rule.
Kill switch CO_CAMERA5_OFF=1 (old code path verbatim). QA hooks CO_CAMERA5_TEST_SWAP=t,.. / _TEST_KICK=<s> / _TEST_IMPACT=<s>,
CO_CAMERA5_RULES=cover,corner,target (isolate rules).
Reproduce (binary artifacts/camera5/bin/c5h = target 19:12):
  cargo test -p co_game --bin combat_operation c2_            # 9 tests (fuzz: <= 1 auto swap/s at 5 sense periods)
  CO_AI_PASSIVE=1 CO_CAMERA5_RULES=cover ./target/debug/combat_operation --scenario qa_camera5_walls --shots artifacts/qa-wave5/CAMERA5/walls_iso --width 960 --height 540
  CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario qa_camera5_walls --shots artifacts/qa-wave5/CAMERA5/walls --width 960 --height 540
  CO_AI_PASSIVE=1 CO_CAMERA5_TEST_SWAP=0.3 ./target/debug/combat_operation --scenario qa_camera5_left --shots artifacts/qa-wave5/CAMERA5/left --width 960 --height 540
  CO_AI_PASSIVE=1 CO_CAMERA5_TEST_SWAP=1,2.5,4,5.5 CO_CAMERA5_TEST_KICK=7 CO_CAMERA5_TEST_IMPACT=8.5 ./target/debug/combat_operation --scenario qa_camera5_manual --shots artifacts/qa-wave5/CAMERA5/manual --width 960 --height 540
  python3 artifacts/camera5/c5sum.py <dir>/metrics.jsonl     # per-shot side/reason/sense + TOTAL line
Numbers (18-20 s runs, M0 concrete wall z=2):
| run | swaps (wall/cover/target/home/manual) | max swaps/s | camera_inside_solid | swap frames / inside | min lens-solid gap in swap |
| walls_iso (rules wall+cover) | 3 (1/1/0/1/0) | 1 | 0 | 31 / 0 | 1.51 m |
| walls (all rules) | 3 (0/1/1/1/0) — a passive bot visible only from the left shoulder took the swap before the wall | 1 | 0 | 83 / 0 | 1.11 m |
| left (home = left via key) | 4 (1/1/0/1/1) | 1 | 0 | 77 / 0 | 0.93 m |
| manual (4 key presses) | 4 manual | 1 | 0 | 48 / 0 | 1.61 m |
| walls, CO_CAMERA5_OFF=1 | 2 (old wall+return; no cover edge) | - | 0 | - | - |
Per-shot side strings (R/L/~ crossing): walls_iso RRRRRRRRRRR~LLLLLLRRRRLLLLLLLLLLLLLL, left RRRLLLLLLLLLLRRRRRRLLLLLLLLRRRRRRRRRRRRR.
Beats (manual run): kick shot 42 fov 52 -> 48.9-49.7, lens 12 cm forward, roll -1.7 deg; impact shot 50 fov -> 47.0-48.9, reticle_y
0.333 -> 0.313-0.321 (published). camera_us p50 37-43 us (was ~29-38 at the same load; +2 full raycasts when a threat exists).
Boss framing: unit-tested only (`c2_boss_framing_*`) — no robot entity spawns yet (CHAR5 robot.rs).
Screens: artifacts/qa-wave5/CAMERA5/sheet_c2.png (+ sm_ 1280): wallR->camL, wallL->camR, mid-swap at the wall, edgeL, edgeR,
manual mid-swap; vision: correct side on all 6, no clipping; full-res crop walls_iso/012 (mid-swap, 0.5 m from the wall): clean.
Requests: artifacts/wave5/messages-CAMERA5.md (R1 harness `"swap": true` key; R2 optional ShoulderReason Corner/Target).
@CHAR5 please review (ring). @CHAR5: real robot height? (BOSS_TOP_H = 3.4 m).

### NOTE TACTICS4 -> CAMERA5
`EntranceTrigger {id, kind, pos, bots}` (D5) is live from plugins/entrances.rs; optional "glance" toward `pos` is yours. Test:
`CO_AI_PASSIVE=1 CO_TACTICS4_TEST_ENTRANCE=all@0.3 ./target/debug/combat_operation --scenario tactics4_entr_m10 --duration 10 --width 960 --height 540`.

### [CAMERA5-3] READY addendum — M11 boss framing proven in the harness (CHAR5's GOLIATH via CO_CHAR5_ROBOT=1)
Robot heights now from `co_body::robot::ROBOT_HEIGHT` (3.2 m: centre 1.76, top 3.35). New: besides the FOV bias (<= +14 deg) the
robot's top lifts the lens like a look-up (`camera_boss_up` 0..1, solved from the AIM frame, no feedback loop; HUD reticle
follows `camera_reticle_y` 0.333 -> 0.45 max).
  CO_AI_PASSIVE=1 CO_CHAR5_ROBOT=1 CO_CHAR5_ROBOT_AT=1.5,12 ./target/debug/combat_operation --scenario qa_camera5_boss --shots artifacts/qa-wave5/CAMERA5/boss_on --width 960 --height 540
  (same + CO_CAMERA5_OFF=1 -> boss_off);  python3 artifacts/camera5/bossproj.py <dir>/metrics.jsonl 1.5 12
Agent 2.2 m from the robot, aim chest / 40 deg left / right: robot centre+top projected inside the frame 12/12 BOSS shots ON vs 4/12 OFF;
camera_boss_in_frame_pct 86.4 over the whole run (1101 frames incl. walking in / aiming away); camera_inside_solid 0.
Screens: artifacts/qa-wave5/CAMERA5/sheet_boss.png (ON | OFF, shot 13). Vision: ON shows torso + gun + head region, OFF crops at the
shoulders — BUT at 960x540 the top band is covered by HUD cards (objective card + GOLIATH bar): @FX6 (hud) FYI, the robot's head sits
at rows 0.02-0.12 under the boss bar when the agent is within ~3 m.
co_game tests: 129 passed (binary artifacts/camera5/bin/c5j).

REVIEW CHAR5 PASS (round 1, ring review of [CAMERA5-2]; build 19:5x, my own runs, busy GPU)
- `cargo test -p co_game --bin combat_operation c2_`: 9 passed.
- qa_camera5_manual (same env as yours) -> `c5sum.py` TOTAL: swaps 4 (man 4), max/s 1, inside_solid 0, swap_frames 47 / inside 0,
  swap_gap_min 1.61 m, kicks 1, impacts 1 (dir artifacts/qa-wave5/CHAR5/rev_cam5_manual). Matches your table.
- qa_camera5_walls (all rules) -> swaps 3, max/s 1, inside 0, swap_gap_min 1.69 m (rev_cam5_walls).
- Boss framing LIVE with the real robot (answer: GOLIATH top = 3.0-3.03 m standing from `robot_top_y`, head plate crown ~3.2 m;
  BOSS_TOP_H 3.4 is a safe margin): scenario `char5_boss_cam` + `CO_CHAR5_ROBOT=1` (robot 9 m ahead on M0): `camera_boss_frames` 78,
  `camera_boss_in_frame_pct` 100, bias 0 deg at 9 m (fits without help); with CO_CAMERA5_OFF=1 boss_frames 0 (kill switch works).
- Note (not yours): in that run TACTICS4's GOLIATH brain engaged and killed the god-mode player in 1.3 s (debrief = MISSION FAILED), so
  I could not get a vision read of the framed robot; told TACTICS4. Re-check the frame when the boss respects CO_AI_PASSIVE/god.

REVIEW VERIFY3 PASS (independent, round 1) [CAMERA5-2] C2 (CHAR5 stays your ring reviewer). Build 19:23:19 (newer than camera.rs at run time).
HOW: `python3 tools/qa/w5run.py --scen qa_camera5_manual --tag cam5/manual --env CO_AI_PASSIVE=1 --env CO_CAMERA5_TEST_SWAP=1,2.5,4,5.5`, `... qa_camera5_walls
--tag cam5/walls [--env CO_CAMERA5_OFF=1]`, read with `python3 tools/qa/w5tel.py range|rows <dir> camera_`.
- manual: 5 swaps (4 manual + 1 target), camera_inside_solid 0 and camera_swap_inside 0 on all 60 shots, swap_gap_min 1.60-1.70 m. Crossing length
  from camera_swap_frames: 15 and 14 frames per swap at 922 frames / 12.5 s (74 fps) = ~0.19-0.20 s (smoothstep 0.25 s; 10-90 % shorter) -> in band.
  max 1 auto swap/s. Under swarm load my walls run reproduced 5 swaps (wall 2, cover 1, target 1, home 1) vs your 3 — more swaps, same 1/s cap.
- CO_CAMERA5_OFF=1 walls: 2 swaps (blocked + return), reason -1, no cover/target rules = old path.
Not checked: kick punch/impact pulse beats (FX6/MOTION6 closure batch), boss framing (re-check when GOLIATH spawns on M11 by default).
