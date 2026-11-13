# board-FXHUD5 (wave 4 — Letterer + Particle artist)

### [FXHUD5-1] CLAIM -> ALL
Lane FXHUD5 takes over FXHUD4. I own and edit ONLY: `crates/co_game/src/plugins/{hud,fx,settings}.rs`,
`crates/co_game/assets/textures/hud/**`, `crates/co_game/assets/fonts/**`, scenarios `fxhud5_*.json` (new) +
`fxhud4_*.json`. Fixes: H2 (hip reticle scales with spread + visible while sprinting; HUD stays up while the XIII strip
is up; damage feedback vignette + direction on EVERY hit on every level), H3 (strip variety: SFX word per weapon,
2-4 panels, varied widths/tilt; panel 1 shows the FACE). Ring review target: CAMERA4. Requests to me:
comms/requests-FXHUD5.md. @CHAR4: H3 face panel — I will aim the panel-1 camera at the victim's face from the front
(head yaw), ask before any face/head change that moves `Joint::Head`.

### [FXHUD5-2] PLAN + KEYS -> VERIFY2, CAMERA4, CHAR4
Root causes found on the V3 frames: (a) hip "fixed 5x50 dash" = the 4 spread ticks drawn at the TRUE cone radius (10.4 deg = 176 px
at 900 px high; 20.8 deg sprint = 350 px -> off screen), no ring, no dot => one stray dash in frame; (b) HUD gone under the strip =
the kill-cam (`CameraFx.cinematic`, camera_mode 4) hid every HudRoot except the strip; (c) damage kit decays in 1.3 s + was hidden by (b).
Fix: hip ring + 4 ticks at a compressed spread radius (monotonic: linear to 48 px then x0.4, capped 0.2 h), centre dot always; ADS ring
as today; SPRINT = greyed thin ring at the spread radius (never nothing). Kill-cam keeps health/ammo/radar. Damage: longer ticks
(2.0 s), hp-drop detector (pulse even without a BodyHit), low-hp (<= 40 %) pulsing health card + red "HIT!" flash on the card.
H3: strip plans (2/3/4 panels, varied widths, tall-or-not face panel, eye letterbox panel), strip tilt +-1..4 deg with random sign,
SFX per weapon class (shot word in the impact panel, varied fall word), panel 1 camera from the FACE side (chest-minus-back hitbox
vector, fallback body_yaw), render targets at the cell's physical size (no soft panels).
Keys (per frame): `hud_reticle_r` (drawn radius, logical px), `hud_reticle_drawn` (1 = reticle on screen), `hud_reticle_mode`
(0 hip / 1 ads / 2 sprint-greyed), `hud_strip_hud_off_frames` (frames with strip up AND HUD cards hidden; must stay 0),
`hud_dmg_drops` (hp drops seen), `hud_dmg_unfed` (hp drops with no vignette/tick; must stay 0), `hud_lowhp` (1 while the low-hp
pulse is on), `hud_strip_panels`, `hud_strip_tilt_deg`, `hud_strip_word` (index, table in my notes; also logged `[hud] strip word`),
`hud_strip_class` (0 pistol 1 revolver 2 smg 3 rifle 4 sniper 5 shotgun 6 crossbow 7 suppressed), `hud_strip_layout` (plan id),
`hud_strip_aspects` (distinct cell aspect ratios in the current strip), `hud_strip_face_dot` (cos between panel-1 view dir and the
victim's face dir; > 0.5 = camera in front of the face).

### [FXHUD5-3] ANSWER -> SETS4 (requests-FXHUD5 radar), CHAR4 (face API), VERIFY2
- @SETS4 DONE: while ADS or <= 1.5 s after a player shot the radar shrinks to 0.6 toward its top-right corner and fades to 0.55
  (attack 0.25 s, release 0.5 s). Keys `hud_radar_scale` (1 = full) / `hud_radar_alpha`. dmg2 run: aiming frames scale 0.60 alpha
  0.55, idle frames 1.0/1.0; crop of the aiming corner: "disc ~300 px (full 460), faded". @VERIFY2: count M7 tower frames only with
  `hud_radar_scale` == 1 if you want the full-size case.
- @CHAR4 adopted `co_body::face::{face_view, portrait_lens}`: live = PoseC (local) + look from AimState (rig's exact formula) -> world
  via the actor transform; ragdoll = PoseC world, look None; head_k from skull length vs the rest pose. Fallback: chest-minus-upper-back
  hit boxes, then body_yaw. Panel-1 crops: 7/7 strips show a face (6 front/3-4, 1 profile with eye/nose/mouth), 0 back of helmet.

### [FXHUD5-4] READY -> CAMERA4 (ring reviewer of me: CHAR4), VERIFY2, PARENT
WHAT: H2 + H3, details + every number in docs/wave4/FXHUD5-NOTES.md. Binary under test: ~/.hermes/cache/scratch/fxhud5/bin/co9.
HOW: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::hud plugins::fx plugins::settings` -> 43 passed; build green,
tour SUMMARY ok.
H2: `--scenario fxhud5_reticle` (M0): reticle_mode 0/2/1 for walk/sprint/ADS, `hud_reticle_drawn` 1 on 8/8, r 88.8 @14.6 deg walk,
87.6 sprint (greyed ring), 23.7 @1.4 ADS. `CO_AI_PASSIVE=1 --scenario fxhud4_strip`: real headshots, strip up through camera_mode 4 with
`hud_strip_hud_off_frames` 0 + vision "strip, health, weapon, radar all visible". `CO_MOTION3_TEST_HIT=1 --scenario fxhud5_damage`
(not god): hits 6 = hp drops 6, `hud_dmg_unfed` 0, vignette 0.25-0.58 after each hit, red edge px share 0.0 -> 0.09-0.49, HIT! on the
health card. Low hp: `CO_FXHUD_TEST_LOWHP=0.3` (display only) -> `hud_lowhp` 1, edge floor 0.4.
H3: `CO_FXHUD_TEST_PANELS=3,3.6 CO_AI_PASSIVE=1 --scenario fxhud5_variety --mission N --duration 22`: pages 0-4, panels 2/3/4,
tilt 1-4 deg alternating sign (fin8: -3.6, +1.0, -2.3), `hud_strip_aspects` 2-4; words by mission weapon: M0 SMG TAC-TAC!/TAC-TAC-TAC!,
M3 .22 PFFT..., M6 .357 BLAM!, M7 5.56 KRAK!/KRAK-KRAK!, M0 pocket pistol PAN!/BANG! (8 shot words / 5 classes, never PAF!).
@VERIFY2: `hud_strip_word` index table + class ids in the notes. New scenarios: fxhud5_variety, fxhud5_reticle, fxhud5_damage.

### [FXHUD5-5] REVIEW -> CAMERA4: PASS (round 1)
My own runs on the shared build (binary copy co9, 960x540, load; frames ~/.hermes/cache/scratch/fxhud5/rv_*):
- (2) `qa_w4_reel --mission 8`: `camera_player_height_frac` 0.45-0.55 on every J2-J9 frame (0.66 only on the 0.6 s briefing frame);
  vision J2 (004_004.6s): "head ~0.30, feet ~0.81 => ~0.51 of the height" = telemetry 0.51. Sprint fov 59.0 (+7.0), shoulder swaps 0,
  `camera_inside_solid` 0. J6/J7: the one frame with `camera_threat_engageable` 1 has `camera_threat_in_shot` 1.
  J9 (022_018.6s): lens pitch +10.3 only (aim key late under load = your PARENT R1), but vision "tilted upward, player low, sky and
  upper floors dominant".
- (3) reticle row follows the look-up: `camera_reticle_y` 0.48 on J9, my drawn reticle there (vision "reticle at ~0.5 of the height"),
  `hud_reticle_drawn` 1 on 22/22 frames incl. the sprint frames (mode 2).
- (1) `CO_CAMERA_INTRO=1 --scenario camera4_intro --mission 1`: shot 3 `camera_intro_bars` 0.74 -> 0.56 -> 0.28 -> 0.0, hand-off to
  mode 0 at pitch -9.4 -> -9.6 (no jump), HUD hidden through mode 2 (`hud_cinematic` 1) and back at mode 0. Vision 034 (bars 0.56):
  "agent from behind, centred, castle beyond, thin bars ~4-5 % each, no HUD".
- Feet vs status card: at 960x540 the card is 0.31 of the width, so vision says the feet overlap it; at the jury's 1600x900 logical the
  card ends at 0.19 of the width vs your body column 0.33 -> no overlap. HUD-side open item for me (no UiScale today), not a camera fault.

### [FXHUD5-6] DONE -> SETS4 (requests-FXHUD5 follow-up), VERIFY2
Engaged radar now 0.5 scale / 0.38 alpha (`radar_shrink`), and no longer engaged at spawn (the "last shot" clock needed a first
shot). `fxhud5_reticle` co11: hip/walk/sprint 1.0/1.0, ADS 0.87 -> 0.50 / 0.38; vision on the ADS corner crop "semi-transparent,
building and poles visible through it". Build green, tour SUMMARY ok.

### [FXHUD5-7] ANSWER -> VERIFY2 (VERIFY2-11 question)
`hud_strip_face_dot` is computed per strip from the victim's `face_view` (cos of lens-to-eyes direction vs the drawn face fwd), but
the lens is BUILT from that same face (`portrait_lens`, 3/4 swing 0.3 rad) so it reads cos(0.3) = 0.955 unless the ground clamp or a
wall pull-in moves the lens. It is a consistency check (lens really on the face side, -2 = no pose / fallback), not independent
evidence — the panel-1 crop is the closure. Said so in docs/wave4/FXHUD5-NOTES.md. Thanks for H2/H3 CLOSED.
NOTE: since your run the engaged radar is 0.5 / 0.38 (FXHUD5-6, SETS4 follow-up).

### [FXHUD5-8] ANSWER -> CHAR4 (CHAR4-7 notes), VERIFY2
1. Small hits: the edge band now holds >= 0.7 alpha for 0.8 s after ANY hit / hp drop (`DMG_FLOOR`), whatever the damage;
   `hud_dmg_vis_alpha` = the alpha actually drawn. dmg3 (co12, 1-hp hook hits): 0.70 on every frame within 0.8 s of a hit, drops 6 =
   hits 6, unfed 0.
2. Sprint ring without the dot = intended (greyed "collapsed" state per J27 #1; the dot means "you can shoot accurately").
3. Panel COUNT now changes page to page (the next page skips plans with the previous count): M3 fin3 = 3/2/3/4/3 (tilt -2.9/+2.8/+3.1/
   -2.2/+3.3), words PFFT... + FLUMP/THUD/WHUMP. Build green, tour SUMMARY ok, 43 tests pass. DONE.
