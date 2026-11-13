# FXHUD3 — wave 2 notes (Letterer, Artist #3 + Particle artist)

Owns `crates/co_game/src/plugins/{hud,fx,settings}.rs`, `assets/fonts/**`, scenarios `fxhud3_headshot.json`,
`fxhud3_panels.json`. Takes over FXHUD2 (hud/fx) and INPUT's settings screen. Originals kept in `artifacts/fxhud3/*.orig`.

## Lettering (F7)
- ONE hand-lettered family: **Shantell Sans, Informal axis 100, Bounce 30** (OFL, Google Fonts; downloaded with curl from
  `github.com/google/fonts/ofl/shantellsans`, instanced with fontTools to two static weights):
  `fonts/ShantellSans-InformalBold.ttf` (text), `fonts/ShantellSans-InformalExtraBold.ttf` (headers, SFX words, panel SFX).
  License: `assets/fonts/OFL-ShantellSans.txt`. Has ° — ✔ □ é. Used by hud.rs, fx.rs (SFX), settings.rs.
  (Bangers/ComicNeue remain only for other lanes' files: input.rs toast, mission.rs dossier, camera.rs.)
- Developer strings removed: health `100 (cap 100, 0 regen)` -> `100` (+ the ceiling tick stays as a drawing);
  `READY - slot 2` -> slot pips 1-5 (the weapon in hand filled); `HOLSTER 0.30 s left of 1.14 s` -> `HOLSTERING...` /
  `DRAWING...`; `ADS` -> `AIMING`; part captions (`LOWER ARM L`) -> comic hit tick + short word (`HEADSHOT!`, `HIT!`,
  `WINGED!`, `DOWN!` on a kill); settings `x1.00 (0.126 deg/count)` -> `x1.00`, `deg/s` dropped, FOV `70°`, load note /
  `SAVED TO <path>` / `(from CO_INPUT_TEST)` / `defaults (scripted run)` / VIDEO "placeholders ... lanes" line replaced by
  player text (`load_message`, `layout_hint`, `SAVED!`, `CHANGES APPLY AS SOON AS YOU MAKE THEM.`); tour pad named
  `Virtual pad`.
- Rule + audit: `hud::dev_string(s)` (CAP/SLOT/ADS/FPS/DEBUG words, REGEN, deg/count, CO_, SCRIPTED, .json, placeholder,
  lane, every BodyPart enum label and its spelled-out caption). System `ui_audit` scans EVERY visible `Text` on screen
  (all lanes) every 30 frames -> telemetry `ui_dev_strings` (must be 0), `ui_texts_scanned`; offenders logged once
  (`[hud] developer string on screen (...)`).
- ALARM = a red récitatif caption (`ALARM RAISED!` / `THEY KNOW YOU ARE HERE.`), bottom centre between the cards, slides
  up 0.2 s, holds 3.2 s; plus a permanent `ALARM RAISED!` line in the objective récitatif. No starburst any more.
- Objective box = BD récitatif: caption yellow `srgb(0.98,0.89,0.45)`, 3 px ink border, hard ink shadow, tilt, header
  `PLACE — YEAR`, lines `□ OBJECTIVE` / `✔ OBJECTIVE`, `(BONUS)`, `REACH THE EXTRACTION POINT`.
- Radar as printed matter: one generated texture (`radar_rgba`): cream disc + 45° halftone darkening to the rim, dashed
  half-range pen ring, 8 compass nicks, brushed wobbling ink ring; lettered red `N`; enemies = inked head-and-wedge blips
  (`blip_rgba`) tinted by awareness; cones/rings/objectives as before.

## XIII strip (F5)
- Gate (pure fn `headshot_panels`): panels ONLY on a `GameEvent::BodyHit { part: Head }` whose shooter is the player, with
  `SettingsView.comic_panels` on and no strip running; logged `[hud] XIII strip: confirmed Head BodyHit on victim N`.
- Layout (`strip_geom/strip_cell/strip_width/strip_height`): ONE shared 5 px ink frame on cream, three cells with even
  14 px gutters (test), cells tilted ±0.6-0.9°, whole strip -1.3°, right-aligned against the radar on the top edge; the cell
  height is capped so the strip stays above CAMERA2's reticle zone (`camera_reticle_y`); when it must cover the récitatif
  the récitatif hides meanwhile. Frame grows left->right as cells arrive (0.25 s apart), holds 1.6 s, slides up.
- Content: cell 1 = the victim's head close-up looking it in the face (victim's own facing, 0.85 m, fov 22°), cell 2 =
  impact from the side + SFX (BLAM!/KRAK!/PAF!/CRAC!), cell 3 = the fall (wide, high) + `THUD`.
- Inked: each panel camera gets `DepthPrepass + NormalPrepass + Msaa::Off + Exposure` and a per-frame copy of the main
  camera's `InkPostSettings` (flash/suppression zeroed, own forward/near) -> INK2's pass runs on the panel images.
- QA hook `CO_FXHUD_TEST_PANELS=<s>` still exists but is counted apart (`hud_panels_forced`); jury runs must not use it
  (see requests). Telemetry: `hud_head_hits`, `hud_panels_spawned` (real), `hud_panels_forced`, `hud_strip_cells`.

## FX (F6 sprites, smoke)
- Muzzle: `muzzle_star` = outlined burst star + forward flame petal laid along the bore on screen (`roll_along`) + white
  core, visible exactly `MUZZLE_FRAMES` = 2 rendered frames at any frame rate (`Particle.frames`, `tick_life`, test at
  240/60/5 fps). QA override for captures: `CO_FXHUD_MUZZLE_FRAMES=<n>`. Telemetry `fx_muzzle_stars`.
- Impacts by material (`impact_kind`): wood splinters, metal sparks, stone dust + chips, glass shards, water splash, soft
  dust; every piece now has an ink contour (sparks 1.7x, splinters 1.45x) and hard hits flash a 2-frame inked star.
- Smoke: drawn from `GameEvent::SmokeDeployed { pos, radius, seconds }` (COMBAT grenade, TACTICS `CO_AI_TEST_SMOKE`, my
  `CO_FXHUD_TEST_SMOKE` which now emits the real event on the SimBus). 24 opaque two-tone puffs, mound sized to the radius,
  life = seconds. The old Noise heuristic is gone. HUD: '?'/'!' marks and radar blips of bots inside or behind a cloud
  (eye->target segment through the cloud sphere) are hidden: `hud_marks_smoked`, `hud_radar_smoked`, `hud_smokes`.
- SFX words hidden when `SettingsView.onomatopoeia` is off or `CameraFx.cinematic` > 0.5 (`fx_words_muted`); the keep-out
  zone follows `camera_reticle_y`.

## Shared fields
- Reads `CameraFx.cinematic` (> 0.5 hides every HudRoot incl. the strip; camera_mode 2/3 fallback), `SettingsView`
  (comic_panels, onomatopoeia), CAMERA2 telemetry `camera_reticle_y` (reticle row, zones) and `camera_sprint` (18 edge
  ink speed lines, `hud_speed_k`); writes `hud_reticle_follows_cam` = 1 (gate of CAMERA2's tilt).
- Writes `SettingsView` from settings.rs (`publish_settings_view`, only when a value differs): `settings_view_writes`.

## Evidence (all runs during the wave: GPU contended, no frame-time claims)
- Tests: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::hud plugins::fx plugins::settings` -> 35 passed
  (new: panels_open_only_on_a_confirmed_player_headshot, hit_words_are_short_and_never_part_names,
  dev_strings_are_caught_and_player_text_passes, strip_is_tight_even_and_clear_of_the_hud, speed_lines_stay_on_the_edges,
  smoke_hides_markers_behind_and_inside, muzzle_star_lives_two_frames_at_any_frame_rate, impacts_are_drawn_by_material,
  smoke_cloud_covers_the_deployed_radius, screen_text_is_player_facing, settings_view_mirrors_the_saved_settings).
- F5 closure, `CO_AI_PASSIVE=1 ... --scenario fxhud3_headshot --width 960 --height 540` (artifacts/shots/w2-fxhud3/head3):
  shots 1-14: 3 body hits, 0 head hits -> 0 panels; first Head BodyHit (t 8.4) -> strip 1..3 cells; second -> 3 more;
  final 5 hits / 2 head hits / 6 panels, `hud_panels_forced` 0. Second run (head_art): 4 hits, 0 head hits, 0 panels.
  Art run `fxhud3_panels` (default size, artifacts/shots/w2-fxhud3/panels_art/014-019): a real headshot strip at t 4.9-6.7
  (`hud_head_hits` 1, forced 0).
- F7 closure: `ui_dev_strings` 0 in every sample of tourcheck, head1-3, head_art, panels_art, smoke_art, review_cam and the
  settings tour (`input_settings`, 176-181 texts scanned on the screen).
- Own cost: `hud_us` 24-54 µs typical (one 370 µs sample under load), fx `fx_us` in telemetry.

## Before / after (V1 frame -> new frame; close-ups in the run dirs)
- F5: `docs/jury/V1/inputs/features/headshot_panels_3.png` (2 loose panels, 0 hits) -> `artifacts/shots/w2-fxhud3/panels_art/017_006.0s.png`
  (real headshot, 3-cell strip, one frame, even gutters; close-up [1000,0,2700,600] "inked, even gutters, one shared frame").
- F7 HUD cards/radar/objectives: `inputs/full/M7_J8.png` -> `panels_art/017_006.0s.png`, `review_cam/003_004.7s.png`.
- F7 settings: `inputs/features/settings_screen_3.png` (deg/count) -> `settings_art/005_009.9s.png` (`x1.00`; close-up [0,250,1700,900]).
- F7 ALARM: `inputs/full/M0_J7.png` (starburst + "LOWER ARM") -> `smoke_art/005_013.0s.png` (red caption, close-up [1000,1450,2200,1800]).
- F6 muzzle: `inputs/full/M6_J8.png` (no flash) -> `muzzle_art/012_004.3s.png` (CO_FXHUD_MUZZLE_FRAMES=40 capture; close-up [1300,500,2300,1200]).
- Smoke: `inputs/features/smoke_2.png` (bot readable with '!') -> `smoke_art/002_005.0s.png` (opaque inked cloud, `hud_radar_smoked` 7-8, close-up [1000,400,2400,1200]).

## Open
- Muzzle star is 1-2 frames by design: a reel frame catches it only when a shot lands within 2 frames of the capture.
- The jury reel line `("headshot_panels", "fxhud2_clutter", [], {"CO_FXHUD_TEST_PANELS": "6"}, 3)` forces panels without
  a hit: PARENT should switch it to `fxhud3_panels` (or `fxhud3_headshot` with `CO_AI_PASSIVE=1`) without the hook.
