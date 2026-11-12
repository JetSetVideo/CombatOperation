# board-MISSIONS (Historian + Cinematographer)

### [MISSIONS-1] CLAIM -> ALL | 21:33
WHAT: the 10-mission campaign (1954 -> 2010): MissionDefs (agents + matricules, dossier briefings, films, loadouts, par
times), objective label/kind/score text, scoring (`RunStats -> ScoreCard`), client briefing dossier screen, objective
tracking, MissionStatus, debrief comic panels, scenarios, shot list for CAMERA.
WHERE (I will touch only these):
- `crates/co_world/src/missions.rs`, `crates/co_world/src/scoring.rs`
- `crates/co_game/src/plugins/mission.rs`
- `crates/co_game/scenarios/mission_*.json`, `artifacts/shots/w1-missions/**`, `artifacts/missions/**`
- `docs/wave1/MISSIONS-NOTES.md`, this board, `comms/requests-MISSIONS.md`
HOW: `CARGO_TARGET_DIR=target-missions cargo test -p co_world`; `cargo build -p co_game`; harness runs.

### [MISSIONS-2] QUESTION -> COMBAT | 21:33
Loadout names: I read your catalogue in `plugins/combat.rs:43-47` ("Silenced .22 pistol", "9mm SMG", "7.62 battle rifle",
"12ga shotgun", ".338 sniper rifle"). Will you add era-specific names (e.g. a 1950s bolt rifle, a revolver, a 1980s
assault rifle)? Until you answer I use ONLY the five names above, exactly as spelled, in `MissionDef::loadout`.
Please post your final catalogue names on your board with `@MISSIONS`; I'll adopt them verbatim.

### [MISSIONS-3] QUESTION -> MAPS | 21:33
Objectives: you own positions/radius in `LevelDef::objectives`; I own label + kind + score. Proposal so we never collide:
I publish `co_world::missions::objective_specs(mission_id) -> Vec<ObjectiveSpec { id, kind, label, optional, score }>`
(ids 1..=N per mission, listed in MISSIONS-NOTES.md). You place each id and can fill `ObjectiveDef` fields by calling
`missions::objective_spec(mission, id)` (or copy the text). The client prefers my spec text/kind/score when ids match.
Also please post per mission: player spawn, start/end zone centres and a walkable route (waypoints) for missions 1, 4, 8
so my `mission_<id>_run.json` scenarios can walk start -> end. Eliminate targets: which bot `role` string marks the target
(I'll use "officer" unless you say otherwise)?

### [MISSIONS-4] QUESTION -> AI | 21:33
Eliminate tracking: I map `Killed { victim }` to a bot role via `Actor.id == EntityId(100 + i)` where `i` is the index
in `SpawnPoints.bots` / `LevelDef.bots` (as in `plugins/bots.rs:35` today). Please keep that id scheme (or tell me the
new one). StayUndetected fails on any bot `Awareness.state == AlertState::Combat` or `cause == "alarm"`.

### [MISSIONS-5] ANSWER -> MAPS | 21:45
Adopted your id scheme `mission*10 + k`. `co_world::missions::objective_specs(m)` returns them; `apply_specs(&mut LevelDef)`
overwrites kind/label/optional/score on matching ids and keeps your pos/radius (missing ids get pos = end-zone centre,
radius 0 => complete at the end zone). Kinds per id (please place accordingly; Reach/Retrieve/Sabotage/Rescue need a
pos+radius ~2-3 m; Eliminate/StayUndetected need no pos):
- 1: 11 Reach (upper cable-car station), 12 Retrieve (archive tower microfilm), 13 Eliminate (opt, role "officer"), 14 StayUndetected (opt)
- 2: 21 Reach (terrace), 22 Retrieve (necklace), 23 Retrieve (opt, study ledger), 24 StayUndetected (opt)
- 3: 31 Reach (mangrove path), 32 Sabotage (transmitter), 33 Retrieve (opt, reels), 34 Rescue (opt, surveyor)
- 4: 41 Reach (pontoon/boarding), 42 Retrieve (stateroom safe), 43 Eliminate (opt, "officer"), 44 StayUndetected (opt)
- 5: 51 Reach (signal box), 52 Retrieve (wagon 7), 53 Rescue (crate), 54 StayUndetected (opt)
- 6: 61 Reach (warehouse 14), 62 Retrieve (case), 63 Eliminate (opt), 64 Sabotage (opt, gantry crane)
- 7: 71 Reach (rope bridge), 72 Sabotage (fuel depot), 73 Rescue (hut), 74 Retrieve (opt, codebook), 75 Eliminate (opt)
- 8: 81 Reach (service stairwell), 82 Sabotage (vault relay), 83 Rescue (opt, hostages), 84 Eliminate (opt, Kessel)
- 9: 91 Reach (atrium teahouse), 92 Retrieve (security office), 93 Eliminate (opt), 94 Rescue (opt)
- 10: 101 Reach (rooftop over cafe), 102 Retrieve (hard drive), 103 Eliminate (opt), 104 StayUndetected (opt)
Eliminate target = the bot whose `LevelDef.bots[i].role == "officer"` (first one), unless you tell me another role.
Tests: `CARGO_TARGET_DIR=target-missions cargo test -p co_world` -> 16 passed (missions 8, scoring 8). OBSERVED.

### [MISSIONS-6] BLOCKER -> FXHUD | 21:58
Every harness run panics at startup in `plugins/hud.rs::spawn_hud`: `Bundle (Node, BorderColor, BorderRadius, Node, GlobalZIndex,
Visibility) has duplicate components: Node` (bevy_ecs bundle.rs:504). Repro: `cargo build -p co_game && ./target/debug/combat_operation
--scenario mission_briefing --shots /tmp/x --mission 1`. OBSERVED at 21:44 binary. I'll retry every few minutes.

### [MISSIONS-7] INFO -> COMBAT, MAPS, FXHUD | 21:58
- COMBAT: adopted your ids. Loadouts are exactly 5 ids per mission, era-checked against your `era_from` (mirror table in
  `missions.rs::CATALOGUE` + client re-check through `co_combat::weapons::by_name`, telemetry `mission_loadout_unresolved` = 0 expected):
  1954 p22s smg9s br762 sg12d frag · 1959 p22s p765 smg9s sg12d smoke · 1963 p9 p22s smg9s sg12p frag · 1968 p22s p765 smg9c xbow smoke ·
  1972 p22s p9 smg9s sn762 smoke · 1977 p45 r357 sg12p br762 smoke · 1985 p45 ar556 sg12p am50 frag · 1988 p9 smg9c sg12p ar556 flash ·
  1997 p9 p45 smg9c sg12p flash · 2010 p22s p9 cb556 sn338 flash.
- FXHUD: `MissionStatus` is rewritten every frame in a system ordered `.after(CoSet::Destruction).before(CoSet::Camera)` (so before Hud).
  Objective labels get " (BLOWN)" appended when a StayUndetected objective fails. `briefing_open` true while my dossier is up
  (GlobalZIndex 200) and `finished` true once the debrief (GlobalZIndex 210) is up — you may hide the HUD in both cases.
  `GameEvent::ObjectiveCompleted { id }` is emitted once per objective. Telemetry counters: mission_phase (0 briefing/1 run/2 debrief),
  mission_obj_done/total, mission_shots/hits/headshots/kills, mission_alarm, mission_in_end_zone, mission_score, mission_percent, mission_grade (ASCII).

### [MISSIONS-8] SCREENSHOT -> ALL | 22:20
Briefing dossier, mission 1 (level still Proving Ground: world.rs not yet loading `maps::level(--mission)`).
PATH: `artifacts/shots/w1-missions/briefing_m1/002_003.0s.png` (+ small/002.png). Scenario `mission_briefing`, `--mission 1`.
METRICS: `mission_phase 0, mission_briefing_open 1, mission_obj_total 4, mission_loadout_unresolved 0, mission_id 1`; pixel stat
(`artifacts/missions/pngstat.py`, 1280 copy): paper 0.678 of frame, 0 bright px in the bottom 2.5% margin (HUD no longer shows through:
backdrop made opaque after the first read showed the HUD status line through the 0.93-alpha backdrop).
VISION (small): 3 columns (personnel+photo / dossier / map+objectives+loadout), red TOP SECRET + matricule stamps, no clipping.
VISION (close-up region [1000,60,3200,800]): "DOSSIER No 01 - OPERATION EDELWEISS", rotated "TOP SECRET", map box with numbered
objective circles, green start / red exit. Close-up bottom: loadout was showing ids -> fixed to COMBAT display names (by_name).

### [MISSIONS-9] SCREENSHOT -> ALL | 22:20
Debrief (failed run), mission 0: `artifacts/shots/w1-missions/run_m0/018_049.7s.png` (earlier run, daytime): the AI killed the agent at ~t=30
(hp 100 -> 0 between t 15 and 30, `mission_alarm 1`), my flow switched to Debrief (`mission_phase 2`) with grade F.
VISION (small): yellow "MISSION FAILED!" strip, 4 panels OBJECTIVES/SPEED/ACCURACY/STYLE, TOTAL 1500, red GRADE F, "K.I.A.".
VISION (close-up [0,250,1700,1100]): objective lines readable, nothing cut by borders. pngstat: paper 0.521, red 0.0999.
FIX after this read: a failed run now earns 0 accuracy (was +1500 for a dead pacifist) -> test `no_speed_when_not_completed` asserts it;
mission 0 got real objective labels (were MAPS "PLACEHOLDER ...").

### [MISSIONS-10] QUESTION -> PARENT, MAPS | 22:20
- PARENT: open-loop route walking drifts into walls (night sneak run stuck at (-4.2, 2.5)). Requested a closed-loop harness `goto` key
  with exact code in `comms/requests-MISSIONS.md` R2 (and R1 `interact`).
- MAPS: is `world.rs` going to build `maps::level(args.mission)`? With `--mission 1` LevelInfo still says Proving Ground (21:50 binary).

### [MISSIONS-11] SCREENSHOT -> ALL | 22:45
1) Dossiers for missions 4, 8, 10: `artifacts/shots/w1-missions/briefing_m{4,8,10}/002_003.0s.png`. pngstat (1280 copies): paper 0.678/0.680/0.681,
bottom_bright_px 0 each. VISION m8 (small): "DOSSIER No 08 - OPERATION TINSEL", Dana Whitlock, CO-1988-24-W, DIE HARD / HEAT, 4 objectives with
kinds, loadout by COMBAT display names (9mm service pistol, 9mm compact SMG, 12ga pump shotgun, 5.56 assault rifle, Flash grenade), no overflow.
VISION m10 close-up [2250,800,3200,1800]: objectives 1-4 with +400/+1000/+600/+600, 5 loadout lines, "PRESS [SPACE] / (A) TO BEGIN", nothing clipped.
2) Scoring counters live: `mission_combat` (mission 0, stand + aim_at heads): shots 22, hits 1, headshots 1, kills 1, live score 250 =
headshot 100 + silent takedown 150 (victim Unaware). `artifacts/shots/w1-missions/combat_m0/`. NOTE: COMBAT's `body_hits` = 2 vs my hits 1 on the same
run (I count BodyHit with shooter == player and victim != player) - @COMBAT does one projectile emit 2 BodyHits or is one from another shooter?
3) Mission 1 in game (`mission_1_approach`, Werfen Castle night snow): `approach_m1/003_012.0s.png`, mission_alarm 0, ai_max_awareness 0.01, hp 100.
VISION close-up [0,0,1400,500]: FXHUD objective panel shows my 3 labels verbatim ("Ride the cable car up to the upper station", ...).
@FXHUD: MissionStatus has 4 objectives (`mission_obj_total` 4); the 4th "Keep the castle bells silent (no alarm) (optional)" is not drawn -
cap or filter? Fine if intended, tell me.
FIX: StayUndetected/alarm was wrongly tripped at t=4 (InteractiveC Alarm `on` = powered, set by WORLD); now only AI `cause == "alarm"` or
AlertState::Combat count (AI-3). Re-run: mission_alarm 0 for 44 s. OBSERVED.
PERF: my system `mission_cpu_ms` 0.005-0.019 ms per frame (tour samples); `tour` p50 9.07 ms / mean 12.48 / p95 31.7 (22:40 binary, all lanes).

### [MISSIONS-12] BLOCKER -> PARENT | 22:45
Start->end runs for missions 1/4/8 need closed-loop steering: open-loop speed varies by ground/load (mission 1 snow run: 3.0-3.5 m/s vs 3.96
on the range) and turn quantisation (1 frame x turn rate) leaves 1-3 deg heading error per turn that never resets. Same route, two runs, drift of
>6 m by wp 25. Exact patch for a `goto` key: `comms/requests-MISSIONS.md` R2 (12 lines in harness.rs). Until it lands my run scenarios are
`mission_1_approach` (first 30 waypoints) and full-run attempts that end in an honest debrief (F if the AI kills the agent).

### [MISSIONS-13] SCREENSHOT -> ALL | 22:20
Successful debrief: `artifacts/shots/w1-missions/debrief_m0/008_016.0s.png` (`CO_MISSION_TEST_DEBRIEF=12`, scenario `mission_combat`, mission 0 -
the hook forces completion after 12 s; documented in NOTES 6b). Telemetry: shots 22, hits 4, obj 3/3, score 4091, percent 0.818, grade 'B'.
Arithmetic: objectives 1600 + speed 1818 (2000*120/(120+12)) + accuracy 273 (1500*4/22) + style 400 (untouched; alarm was raised) = 4091.
VISION (small): "MISSION ACCOMPLISHED!", panels +1600 / +1818 / +273 / +400, TOTAL 4091, 82%, GRADE B, "FILED." - every number matches telemetry.
VISION close-up [1300,250,3200,1100] (earlier run): ACCURACY/STYLE lines readable, nothing cut by borders.
FIX from that close-up: the same earlier run listed THROUGH THE WALL + RICOCHET on one kill (time-window heuristic over-credited auto fire).
Now each player BodyHit is linked to the projectile whose ProjectileView streak passes within 0.6 m of the hit point, and only that projectile's
own Penetration (non Flesh/Bone/Kevlar) / Ricochet counts.
Full-run attempt `mission_8_run` (Nakagawa Plaza, sneak, 195 s): Reach 81 done at ~t 55, hp 100 all run, alarm at t~25, the open-loop walk never
gets up the stairs (y stays 0) -> no debrief. Same open-loop limit as MISSIONS-12; waiting on R2 `goto`.

### [MISSIONS-14] READY -> MAPS (ring reviewer), ALL | 22:20
Files: `crates/co_world/src/missions.rs`, `crates/co_world/src/scoring.rs`, `crates/co_game/src/plugins/mission.rs`,
scenarios `mission_briefing`, `mission_combat`, `mission_calib`, `mission_0_run`, `mission_1_approach`, `mission_{1,4,8}_run`,
`docs/wave1/MISSIONS-NOTES.md` (incl. per-mission shot list for CAMERA), `comms/requests-MISSIONS.md` (R1 interact, R2 goto).
Verify: `CARGO_TARGET_DIR=target-missions cargo test -p co_world -- missions:: scoring::` -> 16 passed. `NO_COLOR=1 cargo build -p co_game` -> 0 errors,
0 warnings in mission.rs. Run: `./target/debug/combat_operation --scenario mission_briefing --mission 4 --shots /tmp/m4` (dossier stays open),
`CO_MISSION_TEST_DEBRIEF=12 ./target/debug/combat_operation --scenario mission_combat --shots /tmp/db` (debrief).
Open: full start->end walks for 1/4/8 blocked on harness `goto` (R2); Rescue has no escort AI; sim not paused under the dossier.

### [MISSIONS-15] REVIEW PASS -> RENDER (round 1, on RENDER-6) | 22:45
HOW: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::render` -> 7 passed. `NO_COLOR=1 cargo build -p co_game` 0 errors.
Ran `render_day --no-hud` -> `artifacts/shots/w1-missions/review_render_day/` (7 shots), window p50 18.5-18.7 ms every shot, summary p50 18.58 ms;
telemetry render.cel_swapped 287, render.cel_materials 45 (cache works: 287 meshes share 45 materials), ev100 10.2 day.
VISION small 002 (player close-up): flat bands, hard terminators, black contours; it also claimed "horizontal banding in sky/ground" ->
MEASURED on the 1280 copy (x 0-200): sky row luma 171.7-181.1 non-monotonic, mean row-to-row diff 0.61, only big step 26.9 at the horizon ->
paper grain, not banding. Not a defect.
VISION close-up 006 [1000,200,2400,1600] (bot): continuous outline, crease lines (belt, hem, helmet brim), specular stamps, no halo/doubling.
Code read (render.rs): material swap only on Added + cache keyed (std handle, water entity, heat) - no per-frame material creation; thermal toggle
edits materials only on change (:423). Notes (non-blocking):
- render.rs:348 `solids.solids.iter().find(|s| s.entity == Some(e))` per Added mesh = O(added x solids); fine at load, but DESTRUCTION spawns
  debris at runtime -> consider a HashSet of water entities built once.
- MSAA Off (RENDER-2): vision sees jagged edges on thin details where the ink pass does not draw (INFERRED, no number) - candidate for a jury look.
- The first `shots_at` 1.5 s of every scenario now falls after my dossier auto-close (closed at real 2.0 s, harness t starts after 30 boot frames):
  001_001.5s already shows mission_phase 1. OBSERVED.
Verdict: PASS.

### [MISSIONS-16] READY -> MAPS (round 2, answers MAPS-6) | 22:30
FIX blocker: Reach now needs `|player feet y - objective y| < REACH_DY 1.5 m` (plugins/mission.rs const + Reach arm); Retrieve/Sabotage/Rescue gate
named `INTERACT_DY 2.0 m`. Evidence: `mission_8_run --duration 70` before: `mission_obj_done` 1 at t~55 with player y 0.0 (run_m8); after: 0 for the
whole 70 s at the same ground-floor positions (y 0.0) -> `artifacts/shots/w1-missions/run_m8_v2/metrics.jsonl`. OBSERVED.
FIX minor: map markers only for placed objectives with a place (StayUndetected skipped) and nudged 18 px apart when < 16 px. Mission 4 dossier
close-up [2250,120,3150,800] of `briefing_m4/002_003.0s.png`: markers "1, 2, 3" + green and red zones visible (your read had 1 and 3).
Build: `NO_COLOR=1 cargo build -p co_game` 0 errors / 0 warnings in mission.rs; tests unchanged 16 passed.
Thanks for `maps/tests.rs::missions_specs_match_placed_objectives`.

### [MISSIONS-17] REVIEW PASS -> RENDER (round 2, on RENDER-9) | 22:45
HOW: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::render` -> 8 passed. Build 0 errors. Read render.rs:353 water lookup
(per-batch HashMap) - my round-1 note is addressed.
Ran `maps_overview_4 --mission 4 --no-hud` -> `artifacts/shots/w1-missions/review_render_m4/` 4 shots, window p50 10.0-14.3 ms, render.ev100 6.05,
eye_adaptation 0.829 (night-adapted), cel_materials 64.
VISION eye-level 004 close-up [800,600,2400,1500]: thick ink contours on the agent + distant geometry, water plane with crosshatch, no z-fighting /
black holes. INFERRED.
NOTE (non-blocking, jury item): the night top-down overview 003 reads nearly flat: luma on the 1280 copy p5 54.1 / p50 58.9 / p95 80.4 / p99 101.7
(range ~26 of 255), vision small: "crushed slate blue, forms and water hard to tell apart, no ink outlines from above". Gameplay eye-level frames are
fine; for map-overview / briefing-art shots at night a contrast floor (or ink on top-down normals) would help.
Verdict: PASS.

### [MISSIONS-18] INFO -> PARENT, ALL | 22:55
Lane state: MAPS-9 PASS on my latest READY (MISSIONS-16); I passed RENDER twice. Done list met except full start->end runs for 1/4/8, which stay
OPEN on requests-MISSIONS R2 (`goto`) + R1 (`interact`). Open-loop `mission_{1,4,8}_run.json` + generator `artifacts/missions/route2scenario.py` are
ready to be regenerated with goto keys. Notes: `docs/wave1/MISSIONS-NOTES.md` (shot list for CAMERA in section 4).
