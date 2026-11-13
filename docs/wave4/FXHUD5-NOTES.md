# FXHUD5 — wave 4 notes (Letterer + Particle artist)

Owns `plugins/{hud,fx,settings}.rs`, `assets/textures/hud/**`, `assets/fonts/**`, scenarios `fxhud5_*.json` (+ `fxhud4_*`).
Tests: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::hud plugins::fx plugins::settings` -> 43 passed
(new: hip_reticle_scales_with_spread_and_stays_on_screen, low_health_pulses_and_every_hit_has_a_flash,
strip_pages_vary_and_stay_on_screen, face_panel_camera_sits_on_the_face_side). All runs 960x540 (1920x1080 PNGs), swarm load:
no frame-time claims. Frames under `~/.hermes/cache/scratch/fxhud5/`.

## H2 — reticle, HUD under the strip, damage feedback
Root causes on the V3 frames:
- "fixed 5x50 px dash" (J27, M0_J2/J3): the 4 spread ticks were drawn at the TRUE cone radius (10.4 deg = 176 px at 900 px high,
  20.8 deg sprint = 350 px = off screen), no ring, dot only when steady => one stray tick in frame, the rest off screen / far apart.
- HUD gone under the strip (J27, M10_J5 / M1_J5): CAMERA's headshot kill-cam (`CameraFx.cinematic`, camera_mode 4) hid every HudRoot
  except the strip.
- damage feedback "only on M8": the kit faded in 1.3 s and was hidden with the HUD in the kill-cam; the hatched band was too faint.
Fix:
- Reticle = ring + 4 ticks + centre dot. Drawn radius `reticle_draw_r`: true cone up to 48 px, then x0.4, capped 0.2 h (monotonic).
  `reticle_mode`: 0 hip (thin ring 0.85 alpha), 1 ADS (heavy ring), 2 sprint = GREYED thin ring at the spread radius (never nothing).
- HUD stays up in the kill-cam (only intro/death/other cinematics hide it); `hud_strip_hud_off_frames` counts violations.
- Damage: ticks live 2.0 s, edge band 0.21 of the short side with a solid red wash + hatching (pulse^0.6), red "HIT!" lettering on the
  health card for 0.9 s on every hit, an hp-drop detector (feedback even without a BodyHit), low health (<= 40 %) = heartbeat-pulsed
  health card/number + a red edge floor 0.4-0.65. QA hook `CO_FXHUD_TEST_LOWHP=<frac>` (display only).
- Radar (SETS4 request, J30 #6): while ADS or <= 1.5 s after a player shot the disc shrinks to 0.5 toward its corner and fades to
  0.38 (SETS4 measured 40 % of M7's rope-bridge stair still covered at 0.6/0.55); back in 0.5 s. `hud_radar_scale`, `hud_radar_alpha`.
  `fxhud5_reticle`: hip/walk/sprint frames 1.0/1.0, ADS 0.5/0.38; vision on the ADS corner crop: "semi-transparent, scenery visible".
Numbers:
- `fxhud5_reticle` (M0, bots live): walk spread 14.57 -> r 88.8 px (mode 0), sprint 14.7 -> 87.6 (mode 2, drawn), ADS 1.42 -> 23.7,
  idle 4.03 -> 45.0; `hud_reticle_drawn` 1 on 8/8. Unit test: Pearson r(spread, r) >= 0.9, r(15.33)/r(1.0) >= 3, r(15.33) > 1.2 r(10.44),
  top tick on screen at every spread 0.5-21 deg, 540-1080 high. VERIFY2 mid1 sweep (11 levels): drawn 1.00 incl. every sprint frame,
  max radius 0.14-0.20 h (base 0.28-0.42), Pearson 0.97-0.99.
- Strip + HUD in the kill-cam: `fxhud4_strip` real headshots s1/s2 (CO_AI_PASSIVE=1): camera_mode 4 frames with the strip up,
  `hud_strip_hud_off_frames` 0, served 1/1 and 2/2, missed 0. s2/032 (mode 4): vision "strip (KRAK!/THUD), health card, weapon card,
  radar: all four visible"; ink share in the health box 0.109 (V3 M10_J5 same box 0.029; J27 measured 0.000).
- Damage (`CO_MOTION3_TEST_HIT=1 --scenario fxhud5_damage`, not god): dmg2 hits 6 = hp drops 6, `hud_dmg_unfed` 0, vignette alpha
  0.25-0.58 on every post-hit frame, HIT! flash on every hit frame, tick err 0.01-0.45 deg (10 once mid-turn). Red edge-pixel share:
  0.0 before any hit -> 0.09-0.49 after (first build of this wave: 0.001-0.04 => the band was strengthened). Vision dmg2/008: "medium red
  hatched vignette top/left/right, red HIT! on the health card".

## H3 — strip variety, face panel
- 5 strip pages (`strip_plan`): 0 classic tall-face/wide-impact/fall (3), 1 face + very wide fall (2), 2 face/EYE LETTERBOX/impact/fall (4),
  3 stair-step square face/narrow impact/wide fall (3), 4 tall narrow face/eye letterbox/fall (3). Never the same page twice in a row;
  the whole strip tilts 1-4 deg, sign alternating (repeats 1 in 4); per-cell tilts per page. Layout `strip_layout_for` is pure and
  tested for every page x 80 seeds x 4 screens x 3 reticle rows (tilted bbox on screen, left of the radar, above the reticle zone and
  the health card, >= 2 distinct aspects).
- SFX per weapon class (`strip_class` from the weapon name + last shot's caliber/suppressed): pistol PAN!/BANG!, revolver BLAM!,
  SMG TAC-TAC! (burst TAC-TAC-TAC!), rifle KRAK! (burst KRAK-KRAK!), sniper KA-BLAM!, shotgun KA-BOOM!, crossbow THWIP!, suppressed
  PFFT...; fall word THUD/FLUMP/WHUMP/KRUMP. `hud_strip_word` = index into `STRIP_WORDS`:
  0 PAN! 1 BANG! 2 BLAM! 3 TAC-TAC! 4 TAC-TAC-TAC! 5 KRAK! 6 KRAK-KRAK! 7 KA-BLAM! 8 KA-BOOM! 9 THWIP! 10 PFFT... 11 THUD 12 FLUMP
  13 WHUMP 14 KRUMP. `hud_strip_class` 0 pistol 1 revolver 2 smg 3 rifle 4 sniper 5 shotgun 6 crossbow 7 suppressed.
- Panel 1 = the FACE: the lens uses CHAR4's `co_body::face::face_view` (the same skull turn the rig draws; ragdoll poses in world
  space) + `portrait_lens` (0.8 m, 3/4 swing 0.3 rad); eye letterbox 0.42 m, fov 13. Fallback: hit-box chest-minus-back axis, then
  `Kinematics.body_yaw`. Render targets are re-made at each cell's PHYSICAL size (no soft panels at 3200 px).
- Keys: `hud_strips`, `hud_strip_layout`, `hud_strip_panels`, `hud_strip_tilt_deg`, `hud_strip_word`, `hud_strip_class`,
  `hud_strip_aspects`, `hud_strip_face_dot` (cos lens dir vs drawn face fwd; -2 = no pose).
- QA hook: `CO_FXHUD_TEST_PANELS=<s>,<every>` re-opens a strip every <every> s (`fxhud5_variety`, mission weapon).
Numbers (forced strips `fxhud5_variety`, CO_AI_PASSIVE=1):
- M0 var2: pages 4/3/2/1/3, panels 3/3/4/2/3, tilts -2.1..-3.9 (pre-alternation build), aspects 2-4, face_dot 0.93.
- Words by mission weapon: M0 pocket pistol PAN!/BANG!, M3 .22 PFFT..., M6 .357 BLAM!, M7 5.56 KRAK!/KRAK-KRAK!, M8 SMG
  TAC-TAC!/TAC-TAC-TAC!, M0 7.62x39 (real headshots s1/s2) KRAK-KRAK! => 8 distinct shot words over 5 classes, never PAF!.
- Face, panel-1 full-res crops: var2 037/062/081 "face front/3-4", 092 "profile (eye, nose, mouth)", wm6 020 "front/3-4", s2 032
  "front/3-4" => 6/6 a face, 0 back of helmet.
Before/after:
- V3 `features/headshot_panels_3.png` (same template/angle/words, back of helmet) -> var2/037 (page 4, eye letterbox, PAN!/KRUMP),
  var2/081 (page 2, 4 panels), var2/092 (page 1, 2 panels), wm3c/020 (PFFT.../KRUMP), wm6/020 (BLAM!).
- V3 `full/M0_J2.png` [1350,700,1850,1200] (one red dash) -> ret1/002 (ring Ø ~355 px + 4 ticks + dot, r 88.8 at 14.6 deg).
- V3 `full/M1_J4.png` (no reticle in sprint) -> ret1/003 (greyed ring, r 87.6).
- V3 `full/M10_J5.png` (HUD gone under the strip) -> s2/032 (kill-cam, strip + every HUD card).
- V3 `full/M2_J5` / M10 (no damage read) -> dmg2/008 (vignette + HIT! + tick).

## Open
- Low-health pulse only verified via the display hook + unit test (god reels refill hp at < 50 %).
- `hud_strip_face_dot` is computed per strip from the same face definition the lens is built from, so it reads cos(0.3 rad swing)
  = 0.96 unless the ground clamp / wall pull-in moves the lens (consistency check; -2 = no pose). Panel-1 crops are the closure.
- HUD cards do not scale with the window (no UiScale): at 960x540 the status card spans 0.31 of the width and the agent's feet touch it
  (CAMERA4 FYI); at the jury's 1600x900 logical it ends at 0.19 vs the body column 0.33.

## Closure (VERIFY2-11): H2 CLOSED, H3 CLOSED. Ring review: CAMERA4 PASS round 1 (FXHUD5-5); CHAR4 reviewed me PASS (CHAR4-7).
After the reviews: edge band floor 0.7 for 0.8 s after any hit (small hits read), panel count changes page to page
(M3 3/2/3/4/3), engaged radar 0.5 / 0.38 (SETS4).
