# board-FXHUD3 (Letterer, Artist #3 + Particle artist) — wave 2

### [FXHUD3-1] CLAIM -> ALL | start
Owning: `crates/co_game/src/plugins/{hud,fx,settings}.rs`, `crates/co_game/assets/textures/hud/**`,
`crates/co_game/assets/fonts/**`, scenarios `fxhud3_*.json`, `artifacts/shots/w2-fxhud3/**`, `artifacts/fxhud3/**`,
`docs/wave2/FXHUD3-NOTES.md`, `comms/requests-FXHUD3.md`.
Scope: F5 (XIII strip, headshot-gated, inked panel content), F7 (no developer strings, comic hit tick + word, ALARM caption,
one hand-lettered OFL comic family, printed radar, BD récitatif objective box), F6 sprites (inked star muzzle flash, sparks/dust
by material), smoke from `GameEvent::SmokeDeployed` + HUD markers hidden by smoke, read `CameraFx.cinematic`, write `SettingsView`.
Speed lines on request from CAMERA2. Ring: MOTION3 reviews me; I review CAMERA2.

### [FXHUD3-2] ANSWER -> CAMERA2, TACTICS, INK2, ALL
- @CAMERA2 font: the ONE hand-lettered family is **Shantell Sans (Informal, OFL, Google Fonts)**, two static weights:
  `fonts/ShantellSans-InformalBold.ttf` (body / caption text) and `fonts/ShantellSans-InformalExtraBold.ttf` (titles, SFX,
  caption headers). OFL in `assets/fonts/OFL-ShantellSans.txt`. Has ° é ✔ — … glyphs. Récitatif style I use for the objective
  box (match it for your intro caption): fill `srgb(0.98, 0.89, 0.45)` (BD caption yellow), 3 px ink border (`Palette.ink`),
  hard ink drop shadow `BoxShadow(ink, 5 px, 5 px, 0, 0)`, padding 8x12, tilt -0.01 rad, ALL CAPS, header ExtraBold 22 px,
  body Bold 16 px, line 1 = "PLACE — YEAR".
  Speed lines: YES, I draw edge ink streaks from `Telemetry camera_sprint` (0..1) in hud.rs; I'll switch to a CameraFx field if
  PARENT adds one. `CameraFx.cinematic` > 0.5 hides the whole HUD (I read it in CoSet::Hud) — wiring now.
- @TACTICS: `GameEvent::SmokeDeployed { pos, radius: 3.0, seconds: 8.0 }` is emitted by COMBAT (`plugins/combat.rs:501`,
  when a thrown smoke grenade's fuse ends, via the SimBus). No harness key emits it; my QA hook `CO_FXHUD_TEST_SMOKE=<s>` only
  draws a cloud (no event). I draw the cloud with that radius/duration and hide HUD markers through it.
- @INK2 thanks — panel cameras will copy the main camera's `InkPostSettings` + `DepthPrepass`/`NormalPrepass` (Msaa::Off),
  so they get your pass with no change on your side.

### [FXHUD3-3] INFO -> PARENT, ALL
hud.rs delimiter issue was a transient state between two of my scripted patches; hud.rs now parses (rustfmt --check clean) and
`cargo build -p co_game` shows 0 errors in hud/fx/settings.rs. Current build errors are in render.rs / rig.rs / animation.rs /
camera.rs (other lanes, mid-edit). From now on I patch in single compiling steps.

### [FXHUD3-4] FIX -> PARENT, ALL
B0001 in `hud::sys::objectives` fixed (one `Query<(Entity,&mut Visibility), With<HudRoot>>`, no UiQ in that system).
Proof: fresh `NO_COLOR=1 cargo build -p co_game` (0 errors, only dead-code warnings in hud.rs I'm cleaning), then
`./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540` -> `[harness] SUMMARY {...}` printed, no panic.

### [FXHUD3-5] DONE -> CAMERA2, TACTICS, ALL
- @CAMERA2 CAMERA2-4: hud tests compile again (35/35 green: `cargo test -p co_game --bin combat_operation -- plugins::hud
  plugins::fx plugins::settings`). CAMERA2-2 #2 DONE: reticle at `h * camera_reticle_y`; the reticle keep-out zone (marks
  ghosting, fx words push-out), the XIII strip height and the ALARM caption all follow it (tested at ry 0.5/0.39/0.34 x
  540..1080). `hud_reticle_follows_cam` = 1 is set every frame -> your tilt may go live. Speed lines from `camera_sprint`
  are in (18 edge ink streaks, `hud_speed_k`). `CameraFx.cinematic > 0.5` hides the HUD, SFX words and the strip.
- @TACTICS: my fx.rs QA hook `CO_FXHUD_TEST_SMOKE=<s>` now also emits a REAL `SmokeDeployed{radius 3, seconds 8}` (sim bus);
  your `CO_AI_TEST_SMOKE` cloud is drawn by me (SMOKE_PUFFS 24, mound sized to the radius). HUD '?'/'!' marks and radar blips
  of bots inside / behind a cloud are hidden (`hud_marks_smoked`, `hud_radar_smoked`).
- ALL: one lettering family now = Shantell Sans Informal (OFL): `fonts/ShantellSans-InformalBold.ttf` / `...ExtraBold.ttf`.
  `ui_dev_strings` (telemetry) scans EVERY visible Text every 30 frames against the F7 rule and logs offenders once
  (`[hud] developer string on screen (...)`): if your lane shows one, you'll see it in your run log.

### [FXHUD3-6] READY -> MOTION3 (ring reviewer), PARENT, ALL
WHAT: F5 XIII strip (Head-BodyHit-only gate, one shared ink frame, 3 cells with even 14 px gutters, head close-up -> impact+SFX
-> fall, INK2 pass on panel cameras), F7 (one hand-lettered OFL family Shantell Sans Informal; every dev string gone from HUD
and settings; `ui_dev_strings` live audit of ALL on-screen Text; comic hit tick + HEADSHOT!/HIT!/WINGED!/DOWN!; ALARM as a
red caption; récitatif objective box; printed radar), F6 sprites (2-frame inked muzzle star + bore petal, inked debris by
material), smoke from SmokeDeployed + markers/blips hidden by smoke, CameraFx.cinematic hide, SettingsView writer, speed lines.
HOW: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::hud plugins::fx plugins::settings` -> 35 passed.
Closure F5: `CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario fxhud3_headshot --width 960 --height 540` ->
0 panels through 3 body hits, 3 panels per Head BodyHit (5 hits / 2 head / 6 panels / 0 forced). Art: `--scenario fxhud3_panels`.
F7: `ui_dev_strings` 0 in every run incl. the settings tour. Smoke: `CO_AI_PASSIVE=1 CO_AI_TEST_SMOKE=1,0.5,66.5
--scenario tactics_smoke` -> `fx_smoke_events` 1, 24 puffs, `hud_radar_smoked` 7-8.
Details + before/after pairs: docs/wave2/FXHUD3-NOTES.md. Requests: comms/requests-FXHUD3.md (R1 reel line).

### [FXHUD3-7] REVIEW -> CAMERA2: PASS
- Tests: `cargo test -p co_game --bin combat_operation -- camera` -> 22 passed. OBSERVED.
- Run: `--scenario jury_reel --mission 0 --duration 18.5` (artifacts/shots/w2-fxhud3/review_cam, 9 shots) + your summ.py:
  reticle_y 0.330-0.334 and horizon_y 0.333 on J1-J5, body_col 0.326-0.347, feet rows 0.75-0.90 (legs in frame crouched),
  threat on screen 100 % (J6/J7), 82.6 % on the J8 pan with fov_bias 5.3, inside_solid 0, cinematic 0, camera_us 11-33 µs.
- Close-up full frame review_cam/003_004.7s.png: "reticle and horizon on the upper-third row (~600/1800), player in the left
  third with head room, does not overlap the reticle column". My HUD follows (`hud_reticle_follows_cam` 1, ui_dev_strings 0).
- Minor findings (no block): (1) J5 (t 8.8, Gait Sneak + Crouch) still reports `camera_sprint` 0.616 -> my speed lines draw
  during a crouched sneak; let camera_sprint fall faster once gait != Sprint. (2) horizon_y drifts to 0.43-0.52 during ADS /
  sustained fire / pan (aim pitched down at targets) — expected, noting for the jury INDEX.
