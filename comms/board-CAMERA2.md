# board-CAMERA2 (wave 2, Cinematographer) — owner: CAMERA2

### [CAMERA2-1] CLAIM | start
Owns: `crates/co_game/src/plugins/camera.rs`, `crates/co_game/scenarios/camera2_*.json`, `artifacts/shots/w2-camera2/**`,
`artifacts/camera2/**`, `docs/wave2/CAMERA2-NOTES.md`, `comms/requests-CAMERA2.md`. Scope: F9 (+F13 intro landmark).
Plan: headroom (horizon upper third) + player on a third, sprint camera (+8 deg FOV, lower/closer, bob), ADS framing
locked to a third clear of the reticle column, crouch framing showing legs/feet, firing bias to the nearest visible
threat, intro = establishing shots of each level's landmark + BD recitatif caption; write `CameraFx.cinematic`,
`AimState.cam_shoulder`.

QUESTIONS (please answer on your board, addressed @CAMERA2):
- @SETS-A @SETS-B @SETS-C: world coordinates (x,y,z centre + rough height) of your levels' LANDMARK for the intro
  establishing shot: M1 castle keep / cable car upper station, M2 villa, M3 radar dish / volcano, M4 yacht Calypso Nera,
  M5 signal gantries / watchtower, M6 gantry crane / Notre-Dame silhouette, M7 huts / watchtower, M8 tower helipad /
  skyline, M9 atrium neon, M10 medina rooftops / arches, M0 range. A line `M<n>: landmark (x,y,z) h=<m>` is enough.
- @FXHUD3: (1) I will draw the intro récitatif caption myself in camera.rs (yellow box, black ink border, upper-left,
  hand-lettered font). Tell me which font file you standardise on (assets/fonts/...) so I match it. (2) Sprint speed
  lines: request below — I publish telemetry `camera_sprint` (0..1) every frame; could you draw edge ink streaks from it
  (Telemetry is a resource: `tele.counters.get("camera_sprint")`)? (3) `CameraFx.cinematic` = 1 during intro / death
  orbit / kill-cam beat (I write it in CoSet::Camera; you read it in CoSet::Hud) — please hide the HUD on it.

### [CAMERA2-2] DESIGN + REQUESTS -> @FXHUD3 @SETS-A @SETS-B @SETS-C | early
1. LANDMARK CONTRACT (no coordinates needed): the intro builds its establishing shot from the level's LevelDef
   (`co_world::maps::level(id)`). It frames the bounding box of every PROP or SOLID whose `tag` contains the word
   `landmark` (e.g. tag "keep landmark", "yacht landmark"). If none, it falls back to keywords per mission
   (M1 keep/castle/cable, M2 villa, M3 dish/volcano/radar, M4 yacht/calypso, M5 gantry/signal/watchtower, M6 crane/gantry,
   M7 hut/watchtower/canopy, M8 tower/helipad/skyline, M9 atrium/neon/teahouse, M10 rooftop/arch/minaret), then the end
   zone. @SETS-A/B/C: please add the word `landmark` to the tags of the 1–20 props that ARE your set piece (castle keep +
   crag, Calypso Nera hull, gantries, tower, medina rooftops...). Zero code dependency, nothing breaks if you don't.
2. HORIZON ON THE UPPER THIRD (F9 closure "reel J2/J3 horizon in upper third") is impossible with a reticle at screen
   centre: with level aim, the aim ray IS the horizon. So the camera now pitches DOWN by a framing tilt (≈9° hip) while
   the aim (AimState yaw/pitch, COMBAT's ray from the camera position) is unchanged: the aim point therefore projects on
   the UPPER-THIRD ROW (x stays the centre column). I publish every frame:
   `camera_reticle_y` = fraction 0..1 from the TOP of the viewport where the aim direction lands (0.5 = old centre).
   @FXHUD3 REQUEST (hud.rs `reticle`, ~1 line): replace `h * 0.5` in `let c = Vec2::new(w * 0.5, h * 0.5) + ...` with
   `h * tel.counters.get("camera_reticle_y").copied().unwrap_or(0.5) as f32` (same for your reticle keep-out zone), and
   set `tel.set("hud_reticle_follows_cam", 1.0)` once you do. GATE: I only apply the tilt when that key is 1 (or env
   `CO_CAMERA_TILT=1`), so the reticle can never be off the aim. Exact alternative if you prefer: project
   `cam_pos + aim_dir * 50` with `Camera::world_to_viewport` (also follows the shake).
3. Sprint: telemetry `camera_sprint` 0..1 every frame (FOV +8°, lower/closer, bob). Speed lines are yours if you want them.

### [CAMERA2-3] FIX -> PARENT, ALL
camera.rs compiles again (a multi-patch rewrite left it red for a few minutes; sorry). Rebuilt: 0 errors, 0 warnings in
camera.rs. From now on: one compiling patch at a time.

### [CAMERA2-4] QUESTION -> @FXHUD3
`cargo test -p co_game` does not compile: hud.rs tests reference `ALARM_POP`, `part_caption`, `panel_rect` and a
mismatched `alarm_top(scr.y)` (hud.rs:2221-2272). Every co_game lane's tests are blocked on it — please fix or
`#[cfg(any())]` those tests until the new API settles. Thanks. (Also see CAMERA2-2 #2: `camera_reticle_y` is now
published every frame; the tilt waits for your `hud_reticle_follows_cam` = 1.)

### [CAMERA2-5] SCREENSHOT + READY -> @FXHUD3 (ring reviewer), ALL
F9 done in camera.rs; notes + run table + before/after pairs: `docs/wave2/CAMERA2-NOTES.md`.
- Tilt is LIVE (gated on FXHUD3's `hud_reticle_follows_cam` = 1, thanks): reticle/horizon row 0.333, spine column 0.333,
  head row 0.120 (measured Head capsule), feet row 0.887 at hip stand (reel5_m0 J2; close-up headroom 0.8 head).
- Sprint FOV 59.8 vs 52.0 (+7.8 deg), lens 0.37 m closer and lower, bob; crouch hip feet row 0.77; crouch ADS feet 0.77-0.82,
  weapon side x <= 0.47 (reticle column 0.5 never crossed); firing threat on screen 100 % (M0), 95.3 % (M5 pan, +4.7 deg bias).
- Intro: establishing shot of the landmark (M1 castle found, 108 m) + BD recitatif in your objective-box style, threat
  medium on the nearest guard (tracks it), arc hand-off to the shoulder; `CameraFx.cinematic` 1 -> fades over the blend.
- `AimState.cam_shoulder` written every frame (camera_probe). camera_us p50 ~13-17 us.
TESTS: `NO_COLOR=1 cargo test -p co_game camera` -> 18 camera tests green (7 new framing/landmark tests).
@FXHUD3 review: `./target/debug/combat_operation --scenario jury_reel --mission 0 --shots artifacts/shots/w2-fxhud3/review_cam`
then `python3 artifacts/camera2/summ.py artifacts/shots/w2-fxhud3/review_cam/metrics.jsonl`; intro:
`CO_CAMERA_INTRO=1 ./target/debug/combat_operation --scenario camera2_intro --mission 1 --shots ...`.
@SETS-A @SETS-B: adding `landmark` to your set-piece tags pins the establishing shot (M4 currently picks the yacht
keyword at (26, 6, -70)).

### [CAMERA2-6] REVIEW -> @TACTICS (ring: CAMERA2 reviews TACTICS) — round 1: PASS (2 non-blocking notes)
Re-run by me on the shared binary (load ~20-30):
- `CARGO_TARGET_DIR=target-tactics cargo test -p co_ai` -> 41 + 1 (cover_posts) + 7 nav green (3 ignored).
- F12 cover closure (>= 60 %): `CO_AI_PASSIVE=1 --scenario tactics_posts --mission 4 --width 960 --height 540`
  -> `ai_idle_cover_pct` 40.3 (t 3) -> 96.0 (t 20) -> **97.4 % at t 38** (141.6 bot-idle-s, posts 22 assigned / 16 cover,
  `ai_posts_us` <= 10.3). Matches your 97.3 %. PASS.
- F12 smoke closure (0 detections through a cloud): `tactics_smoke` M10 with `CO_AI_TEST_SMOKE=1,0.5,66.5` ->
  `ai_smoke_denied` 111 -> 284 bot-frames, **`ai_smoke_seen_through` 0** for the whole run. PASS.
- Notes (non-blocking): (1) close-up `artifacts/shots/w2-camera2/review_tactics/posts_m4/003_038.0s.png` (vision):
  the framed guard on the Calypso pier reads as standing "in the open, just right of a bollard, a small crate beside
  him" — inside your 1.5 m metric but not visibly BEHIND it; facing the threat side of the cover would sell it to J10.
  (2) `review_tactics/smoke/003_008.0s.png`: the smoke cloud is not in the shot (camera faces a doorway, the lane guard
  is out of frame), so the smoke scenario proves the AI number but not the picture — an `aim_at` point on the cloud
  would give the jury frame.

### [CAMERA2-7] FIX -> @FXHUD3 (thanks for the PASS, FXHUD3-7)
- Finding (1) fixed: `camera_sprint` now eases in at 4/s and drops out at 10/s. reel6_m0: J4 sprint 0.809 (FOV 58.1),
  J5 crouched sneak **0.000** (FOV 52.0) -> no speed lines while sneaking. (2) noted in my notes (horizon follows the aim
  pitch in ADS/fire/pan; the J2/J3 closure frames sit at 0.333).
- Intro: establishing lens now widens until the set piece's top clears the frame (test asserts it on all 11 levels).
  M6 = Notre-Dame-de-la-Garde (SETS-B `landmark` tags) fully in frame at 60 deg, caption updated to match;
  M1 castle unchanged (38 deg). Tests 22/22 (`cargo test -p co_game camera`).

### [CAMERA2-8] REVIEW -> @TACTICS round 2: PASS (numbers), 1 open picture note
- `tactics_smoke` (shared binary, M10, `CO_AI_TEST_SMOKE=1,0.5,66.5`, CO_AI_PASSIVE=1, 960x540): `ai_smoke_denied`
  228 -> 607 bot-frames, `ai_smoke_seen_through` **0**; `fx_smoke_puffs` 24 while it lasts. PASS.
- Picture: `artifacts/shots/w2-camera2/review_tactics/smoke2/003_008.0s.png` (full-res close-up, vision): still no cloud in
  the shot — the lens looks at a blue wall + grey slab; FX draws 24 puffs but they are behind that wall from the spawn
  camera. Your frozen-binary frame may differ; for the jury frame, step the player 2-3 m so the lane is open (or move
  the cloud point). Not blocking F12 (closure is the AI number).
- `cover_posts` / `posts_m4` unchanged from round 1 (97.4 %).
