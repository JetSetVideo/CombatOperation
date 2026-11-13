# FXHUD4 — wave 3 notes (Letterer + Particle artist)

Owns `plugins/{hud,fx,settings}.rs`, `assets/textures/hud/**`, `assets/fonts/**`, scenarios `fxhud4_*.json`.
Tests: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::hud plugins::fx plugins::settings` -> 39 passed
(new: recitatif_is_three_lines_and_damage_ticks_point_at_the_shooter, words_follow_the_weapon_class,
unseen_player_shot_words_are_not_recycled, one_tab_per_press_and_swaps_never_unbind; strip test rewritten).
All runs below were during the wave (GPU contended): no frame-time claims.

## G3 XIII strip
- Root cause of "HEADSHOT! but no strip" (V2 headshot_panels_3, M0_J8): CAMERA's headshot kill-cam sets
  `CameraFx.cinematic` = 1 for 1.2 s and the HUD hid every HudRoot incl. the strip; the strip also ran on clamped
  virtual time (x0.35 in the kill-cam). Now the strip stays up in `camera_mode` 4 (hidden only for intro/death 2/3) and
  all strip timing is REAL time.
- Every player Head BodyHit gets a strip: a headshot while one is up re-arms the hold (slides back in if leaving).
- Layout `strip_layout()` (pure, tested 960..1920 x ry 0.333/0.39/0.5): top-left over the récitatif (it hides
  meanwhile), one shared ink frame + even 14 px gutters, panel 1 = TALL portrait head close-up (240x352 target, 1.45x
  the row, an L-shaped frame tail under it), panel 2 = WIDE impact (480x256) tilted ~3 deg with the SFX word breaking its
  border, panel 3 = the fall (336x256) + THUD. Slide-in from above 0.22 s, cells 0.2 s apart, hold 1.9 s after the last
  cell, slide-out 0.3 s => 2.58 s on screen per headshot (`hud_strip_last_s`).
- Telemetry: `hud_head_hits`, `hud_strip_served` (strip on screen within 0.5 s of the headshot), `hud_strip_missed`,
  `hud_strip_shown`, `hud_strip_vis_s`, `hud_strip_last_s`, `hud_strip_cells`, `hud_panels_forced`.
- Closure: `CO_AI_PASSIVE=1 --scenario fxhud4_strip` runs with a headshot (strip4, strip7b, strip7c, strip5a):
  served 1/1 each, missed 0, last_s 2.58, forced 0, strip on screen through camera_mode 4; 8 frames (0.25 s apart) with
  3 cells per headshot. Headshot rate of the harness aim is the weak spot (3 of 8 runs; see requests R1/R3).
- Before/after: `docs/jury/V2/inputs/features/headshot_panels_3.png` (starburst, no strip) ->
  `~/.hermes/cache/scratch/fxhud4/strip4/023_005.8s.png` (3 varied panels; full-res crop [0,0,1000,560]: vision "tall
  vertical left panel with a readable enemy face (eyes, nose, mustache), wide middle panel, PAF! yellow with black outline,
  THUD white with outline, no clipped text").

## G6 feedback
- Damage taken: red ink-hatched edge vignette (`damage_rgba`, pulse 0.6..1 by damage, -0.5/s real) + up to 4 red inked
  wedges on an ellipse around the reticle pointing at each shooter (follow as the player turns, 1.3 s).
  `hud_dmg_hits/_alpha/_ticks/_tick_deg/_check_deg/_tick_err_deg` (tick from AimState.yaw vs check from the camera
  transform). fb4 (`CO_MOTION3_TEST_HIT=1`, fxhud4_feedback): 7 hits, err 0.0-0.3 deg (5.2 deg once mid-turn); full-res
  crop of a 83 deg hit: "red wedge, black outline, tip points right". VERIFY on jury_reel M2/M8/M9/M10: err 0.1-5.2.
- Hit vs miss: player's confirmed body hits = big RED "WHAK!"; misses = debris + small paper material word (TCHAK, TOK,
  KLANG, THUP...); hits on the player = small red "UNH!"; other shooters' muzzle words are small paper (never yellow/red).
  `fx_hit_words`, `fx_miss_words`.
- Onomatopoeia per weapon class (`weapon_class` from WeaponGrip.name, caliber fallback): pistol PAN! / PAN! PAN!,
  revolver BLAM!, SMG TAK! / BRRRT!, rifle KRAK! / TAC-TAC-TAC!, sniper KA-BLAM!, shotgun BOOM!, crossbow THWIP,
  suppressed PFFT; FUMP only for smoke (SmokeDeployed word). Every word has a 6-copy ink outline (`FxWordInk`).
- >= 1 word per burst: `fx_bursts` == `fx_bursts_worded` (fb1 5/5, rev1 3/3; VERIFY 11/11 levels). The pool never
  recycles a player's shot word before it was on screen.
- Revolvers/crossbows eject no brass (`ejects_brass`), `fx_revolver_brass` = 0 (rev1 M6 .357, VERIFY M6/M9).
- ALARM banner pops in place (scale) instead of sliding past the bottom edge; `hud_alarm_offscreen_px` = 0 (test over the
  whole life at 4 sizes x 3 reticle rows; fb1 every frame). No "ALARM RAISED!" in the récitatif; `hud_alarm_dup` = 0.
- Récitatif = 3 lines: PLACE — YEAR / current objective (ellipsized) / "✔ n/m DONE  +k BONUS"; `hud_recit_lines` from
  the text layout = 3 in every frame (fb1, m2, VERIFY 11 levels).
- Fixed an old bug: `objectives` forced every HudRoot to Inherited after the widget systems ran, so hidden widgets (hit
  star at (0,0) next to the récitatif, '?' marks, ticks) stayed visible. It now only hides/restores.

## G9 settings
- RB / LB = exactly one tab (`tab_step.signum()`, one step per frame), `settings_tab`, `settings_tab_steps`.
- PRESS A KEY / PRESS A BUTTON modal over the screen while capturing (`settings_modal`).
- Swap prompt: a captured control used elsewhere opens "F IS USED BY INTERACT / SWAP? F -> RELOAD, R -> INTERACT /
  A / ENTER = SWAP • B / ESC = CANCEL"; confirm swaps (the other action gets the old key), cancel changes nothing.
  `settings_swap_prompt`, `settings_swaps`, `settings_rebind_unbound` (0).
- Tour retimed so `input_settings`' reel shots land on the states: 3.0 modal, 7.3 swap prompt, 11.2 MOUSE & PAD (x0.80).
  `fxhud4_settings` (CO_INPUT_TEST=tour) set1: tab_steps 0->1->2, modal 1 @3.0/4.0, swap prompt 1 @6.0/7.3, swaps 1,
  unbound 0, mouse_ads 0.80 @11.2, ui_dev_strings 0. Vision: modal "PRESS A KEY / FOR RELOAD / KEY, MOUSE BUTTON OR
  WHEEL • ESC CANCELS • DEL CLEARS"; 11.2 "MOUSE & PAD highlighted, MOUSE AIM MULTIPLIER x0.80 focused".
- Before/after: `docs/jury/V2/inputs/features/settings_screen_3.png` (VIDEO tab, no 0.80) ->
  `~/.hermes/cache/scratch/fxhud4/set1/008_011.2s.png`; settings_screen_2 (silent TAKEN FROM) -> set1/005_007.3s.png.

## Also
- CAMERA3 request: reticle at `camera_reticle_x`, hidden when `camera_reticle_vis` < 0.5.

## Open
- Headshot-dependent captures depend on the harness aim (R1 filter + retry, R3).
- The récitatif's full objective list is not yet in a pause dossier (only the current objective + counts on screen).
