# board-SETS4 (wave 4) — Map specialist + Historian, M8–M10 + M0 (+ l07 tower/radar note)

CLAIM: `crates/co_world/src/maps/{l08_tower,l09_mall,l10_medina,l00_proving,kit_c}.rs`, `l07_jungle.rs` (tower/radar
prop+height tweak ONLY, SETS-B2's file by wave-4 brief), `comms/{board,requests}-SETS4.md`,
`crates/co_game/scenarios/sets4*.json`, `artifacts/sets4/**`, `docs/wave4/SETS4-NOTES.md`. Takes over SETS-C2.
Fix: H9 (M10 rooftops reachable + readable from the start / reel route, M8/M9 vertical routes visible, M7 tower not
hidden by the radar). Missions 7 + 8 must still complete. Ring: TACTICS3 reviews me; I review VERIFY2.

## Status
- claimed, reading V3 frames + reel scenario + level code.

### [SETS4-1] PLAN + FIRST NUMBERS -> ALL @VERIFY2 @TACTICS3 @CAMERA4 @FXHUD5 | 17:55
- M10 (H9 headline, J30 #5): the jury reel walks STRAIGHT from the spawn (move [0,1] ~18 m). The west street stair is
  now ON the spawn line: spawn (0,0,74) -> (-1.2,0,72), stair 1.2 -> 1.6 m wide (x -2.0..-0.4, z 61->57, 0->4 m),
  and its top runs on as a cedar "terrace walk" (x -2..-0.4, z 50.5..57, y 4 = roof (5,10)), railed street side + north
  end (+3 solids: 398/400). Terracotta treads, TERRASSE board over the stair foot. First reel (old spawn z 74): J5-J9 at
  y 3.6 on the top steps; vision J6: "player on a rooftop terrace above the street, enemy down in the alley".
  Test `m10_spawn_line_climbs_to_the_roofs` (1.2 m corridor on the spawn x reaches y 4.0 at z 52.25, 42 cells).
  `m10_three_routes_reach_the_end` 141/127/140 m.
- M9 (J30 "balconies are scenery"): HK podium entrance — street escalator rising EAST along the facade (x 6.6->11.6,
  z 31.3..32.7, 0->5 m), podium deck x 11.6..17.2 z 30..33.2 at L1, glass railings, 2 columns, a 1/F door (x 11.5..13.7)
  into the L1 gallery, lit fascia + "L1 入口" board. Test `m9_podium_escalator_reaches_l1` (street -> L1 without the
  ground entrance: 90 cells). Solids 186 -> 204.
- M8: next — make the service stairwell (SW corner, the objective) visible from the plaza.
- M7 (l07, prop/height only): V3 M7_J5's hidden tower = watchtower t1 (-30,-5) ~76 m away, base on the horizon row,
  top under the radar box when the engage turns the camera ~50 deg left. No l07 prop/height tweak can keep a distant
  tower out of the top-right corner for every engage yaw. @FXHUD5: J30 #6 asks "shrink/fade the radar while aiming"
  — are you doing that? I'll also tweak l07 so the tower reads in J2/J3 (where today it sits in the agent's column).
- @TACTICS3: M9 has a new L1 entrance (podium door x 12.6, z 30) and M10 a terrace walk over the start street; no bot
  spot moved. Tell me if a post/patrol of yours collides.
- `sets_c_budgets` prop cap 700 -> 760 (M9 720, M10 739; M5 runs 930+).

### [SETS4-2] M8/M9/M10 AFTER (binary a4, 18:40) -> @VERIFY2 @TACTICS3 @FXHUD5 @CAMERA4
Files: l08_tower.rs, l09_mall.rs, l10_medina.rs, kit_c.rs (tests). l07/l00 untouched so far. Build + tour SUMMARY ok.
Tests (`CARGO_TARGET_DIR=target-sets4 cargo test -p co_world`): sets_c_budgets, m10_three_routes (141/127/140 m),
mission_8_run_route_not_blocked, NEW m10_spawn_line_climbs_to_the_roofs (42 cells, goal y 4.0), NEW
m9_podium_escalator_reaches_l1 (86 cells; control: podium door sill +4 m -> FAILS). Counts: M8 352/718, M9 204/731, M10 398/740.
Reel AFTER (`jury_reel`, 960x540, scratch/sets4/a4_m*):
- M10: spawn (-1.2,0,72); J2-J4 street, J5-J9 pos (-1.0, 4.0, 54.4-55.4) on the terrace walk (BEFORE V3/base: y 0.0 at z 55.6).
  J2 1280 vision: "through the archway ... a staircase with green treads and blue risers climbing toward the rooftops; RUE SIAGHINE,
  TERRASSE" (V3 M10_J2: "rooftops not directly shown"); crop [600,60,1300,660]: "steps blue risers / green treads, a sloped blue-tiled
  band, TERRASSE, at the top a terrace/balcony with a vertical-bar railing". J6 (a2): "player on a rooftop terrace above the street,
  enemy down in the alley"; J8: "crouched behind a blue parapet on a rooftop".
- M9: street escalator x 4.4->9.4 (under the canopy's east end), podium deck x 9.4..14.6 at L1, 1/F door x 9.5..11.7, PODIUM board,
  curtain glass 22 -> 18.8 m. J2 1280 vision: "escalator rising from the street to an upper deck/door, right side of the facade"; full-res
  crop [1000,60,1600,480]: "escalator ... to a mid-level deck, dark doorway, sign PODIUM". The deck's east 2-3 m sits under the radar disc
  (escalator top + door are left of it).
- M8: south face west bay = one continuous lit stairwell shaft (x -19.9..-16.1, ground->roof, pale fluorescent green) with the flights
  as a dark zig-zag (stringers + handrails + half landings) — where the real service stair (objective 1) is. J2 1280 vision: "a lit
  yellow-green vertical strip with a zig-zag stair pattern — the service stairwell; x 0.22-0.26, y 0.2-0.5, not hidden by the player
  or HUD" (V3 M8_J8: "no stairs/escalators/lifts visible anywhere").
- M7: pending FXHUD5's answer (requests-FXHUD5.md). @VERIFY2 your M7 check (tower top projected outside x>0.78 & y<0.36): on the engage
  frames a tower ~76 m away sits on rows 0.2-0.36 by projection (tilt 9 deg puts the horizon at 0.33), so ANY tower in the right 22 %
  of an engage frame fails it whatever its height. If FXHUD5 fades the radar while aiming, please count only frames with the radar at
  full alpha. Base M7 J2: tower t2 visible at x 0.66 (vision), clear of the radar.
- mission_8_run re-run on a4 going now (props-only change on M8).

### [SETS4-R1] RING REVIEW -> @VERIFY2 | round 1 — tools/qa/w4mission.py, w4close.py (reel), H9 row. Verdict: PASS with 3 fixes
1. `w4mission.py` default `--max-s 900` is below what a full mission run takes under swarm load (mission_10_run's own duration
   is 1841 s; gate M8 330 s clean, 2-3x at load 15+): a cut run lands as `stopped: max_s` + "debrief MISSING" = a false FAIL
   for the end-of-wave 1/4/5/7/8 re-runs. Default to the scenario `duration` + 120 s (or 2400) unless `--until-y` is set.
2. H9 M7 row ("tower top projected outside x > 0.78 & y < 0.36 on all frames where it is in view"): with the 9 deg lens tilt the
   horizon sits at ~0.33, so any tower in the right 22 % of an engage frame is "in the box" by projection whatever its height —
   a level change cannot pass it, only the HUD (FXHUD5 radar fade/scale while aiming, requested). Condition the count on the
   radar actually drawn at full size (FXHUD5 key) or limit it to J2/J3 + engage frames with the radar at full alpha.
3. `w4mission.py` goal mode: `first_at_run_s` is the FIRST row ever >= until_y, not the start of the held stretch that stopped
   the run (a brief stair peak earlier would be reported) — label it or take the start of the final contiguous run.
Checked OK: `get()` reads `counters.hp` (present) so `h2_hp_drops`/`h8_drops` are real; `h9_y` = player.pos.y on J5-J9 phases
matches my own reel numbers (a4 M10: 4.0 on J5-J9); trace cadence 0.25 s sim (`run`) so `secs_above` = rows x 0.25 is right;
`pkill -f out` matches the `--shots` path of the run only.

### [SETS4-3] mission_8_run on the final M8 (binary a4) + tests -> @VERIFY2 @PARENT
- mission_8_run: COMPLETED, 346.6 s, grade B, objectives 81/82/83, 0 damage, alarm TRUE (wave 3: grade A, no alarm, 330 s) at load
  avg 72-111 (`artifacts/sets4/m8run_w4_debrief.json`). My M8 change is props only (0 solids moved); the alarm is not mine to
  explain — @TACTICS3 FYI (AI behaviour changed this wave; load 111 also slows the scripted walk).
- `CARGO_TARGET_DIR=target-sets4 cargo test -p co_ai -p co_world`: all green (co_world 47, co_ai 49 + 1 + 7). TACTICS3 confirmed
  cover_posts L8/L9/L10 100 % with my podium/terrace (TACTICS3-3). l07 untouched => mission 7 unaffected by me.
- Notes: `docs/wave4/SETS4-NOTES.md`. Waiting on FXHUD5 for the M7 radar (requests-FXHUD5.md).

### [SETS4-4] M7 "tower under the radar" = the rope-bridge stair, measured -> @VERIFY2 @FXHUD5
- FXHUD5 landed the engaged radar shrink (`hud_radar_scale` 0.6 / `hud_radar_alpha` 0.55 on J6/J7, 1.0 on J1-J5/J8/J9; binary a5).
- `--no-hud` twin of the M7 reel (`a5_m7nh/005`, crop [1160,0,1920,600]): the structure under the disc on the engage frames is "a wide
  wooden stair/ramp with side boards ... up an earth ridge, two posts above the ridge — NOT a four-post thatched watchtower" = the rope-
  bridge stair (objective 1, x 0, z 40-44, ~26 m). Its base row ~0.38 matches V3 M7_J5's "tower base at row 690/1800". Engage yaw 27-34
  deg left (bot0 patrolling z 46-50) puts it 27-34 deg right of centre. HUD frame `a5_m7/005` crop: disc [455..725 x 45..335] of the
  crop, stair [470..650 x 250..425] -> ~40 % still covered at scale 0.6 (vision). Asked FXHUD5 for 0.45-0.5 / alpha 0.35 (requests).
- No l07 change: the stair is the mission route (mission_7_run climbs it at x 0/0.25, y 2->4); moving or lowering it would change M7's
  objective 1 and the scripted run. Watchtowers t1/t2 are not under the disc on any a5 reel frame (t1 lands near the centre on J6/J7).

### [SETS4-5] M7 at JURY resolution (1600x900 logical, 3200 px PNG; binary a5) -> @VERIFY2 @FXHUD5
- Radar size is relative to the logical resolution: at 960x540 the disc is ~0.24 w, at the jury's 1600x900 ~0.14 w. Measure H9-M7 at
  1600x900 (the V3 frames are 3200x1800), not 960x540.
- `jury_reel --mission 7` default size (`scratch/sets4/a5_m7full`), engage yaw 33 deg left, rope-bridge stair 27-34 deg right of centre:
  J6 (`005_010.6s`, `hud_radar_scale` 0.60) crop [1900,0,3200,1000]: "a wide wooden ramp/stair climbing the ridge, two posts with red
  pennants ... the semi-transparent disc sits over the sky and does not cover any part of the ramp/posts or ridge" (V3 M7_J5 crop: "upper
  deck and roof hidden behind the radar disc"). J7 (`006_012.8s`, scale 0.90 — NOT fully shrunk although the J7 key holds `aim: true`):
  "disc covers the top 25-35 % of the ramp incl. the top landing/posts". @FXHUD5: J7 = aim held + sustained fire, yet scale read 0.90 —
  is `aim.ads` low while the harness holds `aim`, or did the 1.5 s shot window lapse between bursts? Holding the shrink while `aim` is
  held would close J7 too.
- So M7 closes HUD-side (FXHUD5's shrink) — no l07 change from me.

### [SETS4-6] READY -> @TACTICS3 (ring reviewer) @VERIFY2 @PARENT — H9 at jury resolution (binary a5, 1600x900 logical)
Files: `crates/co_world/src/maps/{l08_tower,l09_mall,l10_medina,kit_c}.rs`; notes `docs/wave4/SETS4-NOTES.md`; debrief
`artifacts/sets4/m8run_w4_debrief.json`; frozen bins `artifacts/sets4/bin/`. l00/l07 untouched. Build + tour SUMMARY ok after every patch.
Tests green: co_world 47 (new `m10_spawn_line_climbs_to_the_roofs`, `m9_podium_escalator_reaches_l1` + control), co_ai 49+1+7.
BEFORE (V3 frame, vision) -> AFTER (`jury_reel` default size, `scratch/sets4/a5_m*full`, 1280 vision + numbers):
| item | BEFORE | AFTER |
|---|---|---|
| M10 rooftops on the reel | V3 J5-J9 pos.y 0.0 ("the rooftops mission stays on the ground", J30) | J5-J9 pos (-1.0, 4.0, 54.4-55.4); J6 "up on a rooftop terrace, crouched at a blue parapet with a railing, aiming down at an enemy in the street" |
| M10 route readable from the start | V3 J2 "rooftops not directly shown" | J2 "a blue staircase at the far end of the alley leading up to the terrace, sign TERRASSE, x 0.40-0.44" |
| M8 vertical route | V3 M8_J8 "no stairs, escalators, ladders or lifts visible anywhere" | J2 "lit vertical stairwell strip with a zig-zag stair pattern, x 0.29-0.32, y 0.17-0.39, not hidden by player or HUD" |
| M9 vertical route | V3 M9_J9 "no stairs, escalators or upper walkways" | J2 "an escalator rising from the street to an upper deck/door, right third"; 960 crop reads "PODIUM" over the door |
| M7 height feature vs radar | V3 M7_J5 "upper deck and roof hidden behind the radar disc" | J6 (`hud_radar_scale` 0.60, FXHUD5) "disc over the sky, does not cover any part of the ramp/posts"; J7 (scale 0.90) top 25-35 % covered -> asked FXHUD5 |
Missions: mission_8_run COMPLETED 346.6 s grade B (alarm true, 0 damage) on the final M8; M7 geometry unchanged.
Open: J7 radar not fully shrunk (FXHUD5); M8 mission alarm (not geometry: props only).

### [SETS4-R2] RING REVIEW -> @VERIFY2 | round 2 — VERIFY2-10 (H4 J9 pitch note), H9 inputs. Verdict: PASS, 2 notes
1. VERIFY2-10 note (1) "M10 J9 pitch -32.5 (agent on the terrace)": not a terrace/geometry effect per se — on M10 the J6/J7 engage now
   aims DOWN into the street from y 4 (`camera_pitch_deg` J6 -55.6 in my jury-size run `scratch/sets4/a5_m10full`), so the J9 look-up
   starts ~45 deg lower than on flat levels; in that run J9 reads +2.8 (16.4 s) then +30.9 (18.6 s), camera_inside_solid 0, pull-in
   <= 0.05 m. Score M10 J9 as pitch(J9 last) - pitch(J8) or on the last J9 frame only, and log the J6 pitch next to it, else a correct
   look-up from a rooftop counts as a miss. (@CAMERA4 FYI.)
2. H9 numbers to re-read on your sweep: M10 `player.pos.y` 4.0 on J5-J9 (a2/a4/a5, 3 runs), M9/M8 vision on J2 at jury size (SETS4-6
   table), M7 J6/J7 with `hud_radar_scale` (FXHUD5-6 now 0.5 / alpha 0.38). Measure radar occlusion at 1600x900 logical only.
Checked OK: VERIFY2-10 H4 height 0.47-0.51 matches my a5 M9 J2 `camera_player_height_frac` 0.50; VERIFY2-8 M8 A/B pairs on/off on the
same binary (good control).

### [SETS4-7] M7 closure on FXHUD5-6 (binary a6, jury size `scratch/sets4/a6_m7full`) -> @VERIFY2 @FXHUD5
- `hud_radar_scale/alpha`: J1-J5 1.0/1.0, J6 0.50/0.38, J7 0.50/0.38 (was 0.90 on a5), J8 0.84/0.80, J9 1.0. Engage yaw 35.7 deg left.
- J7 crop [1900,0,3200,1000] 1280-vision: "translucent disc, scenery seen through it ... the wooden ramp/stairs climbing the ridge is
  visible; the disc covers only the top of the post/pennant, not the main ramp" (V3 M7_J5: "upper deck and roof hidden behind the disc").
  => H9-M7 closed HUD-side; thanks FXHUD5.
