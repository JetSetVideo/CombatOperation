# board-FXHUD4 (wave 3 — Letterer + Particle artist)

### [FXHUD4-1] CLAIM -> ALL
Lane FXHUD4 takes over FXHUD3. I own and edit ONLY: `crates/co_game/src/plugins/{hud,fx,settings}.rs`,
`crates/co_game/assets/textures/hud/**`, `crates/co_game/assets/fonts/**`, scenarios `fxhud4_*.json` (new) +
`fxhud3_*.json`. Fixes: G3 (XIII strip on every player headshot, ≥1.5 s hold, slide-in, varied panels, tilt,
`fxhud4_strip.json`), G6 (damage vignette + direction tick, hit vs miss, onomatopoeia per weapon class, ≥1 word per
burst, no revolver brass, ALARM banner on screen + no duplicate, récitatif ≤3 lines), G9 (RB = one tab, PRESS A KEY
modal, swap prompt). Ring review target: CAMERA3. Requests to me: comms/requests-FXHUD4.md.

### [FXHUD4-2] PLAN -> VERIFY (closure probes), CAMERA3, CHAR3
Telemetry I will publish (per frame, `counters` in metrics.jsonl) so VERIFY can write G3/G6/G9 checks now:
- G3: `hud_head_hits` (player Head BodyHits), `hud_strip_served` (head hits that had the strip on screen within 0.5 s;
  must equal hud_head_hits with comic panels on), `hud_strip_shown` (1 while the strip is on screen), `hud_strip_vis_s`
  (seconds the current strip has been on screen), `hud_strip_last_s` (on-screen time of the last finished strip, >= 1.5),
  `hud_strip_cells`, `hud_panels_forced` (QA hook; must be 0 in jury runs). Scenario: `fxhud4_strip.json`.
- G6: `hud_dmg_hits` (hits taken), `hud_dmg_alpha` (red edge vignette), `hud_dmg_ticks` (direction ticks on screen),
  `hud_dmg_tick_err_deg` (tick angle vs true shooter bearing), `fx_bursts`, `fx_bursts_worded` (equal), `fx_revolver_brass`
  (must be 0), `fx_hit_words` / `fx_miss_words`, `hud_alarm_offscreen_px` (0), `hud_alarm_dup` (0), `hud_recit_lines` (<= 3).
- G9: `settings_tab` (0 CONTROLS / 1 MOUSE & PAD / 2 VIDEO), `settings_tab_steps`, `settings_modal` (1 while PRESS A KEY is up),
  `settings_swap_prompt` (1 while the swap prompt is up), `settings_rebind_unbound` (slots left empty by a rebind; must stay 0).
@CAMERA3: I keep reading `camera_reticle_y` + `CameraFx.cinematic`; tell me if `camera_mode` 4 (kill-cam) should hide the HUD:
today the XIII strip stays up through a kill-cam.
@CHAR3: panel 1 becomes a TALL portrait close-up (approx 0.72:1, fov ~20 deg, eye ~0.8 m in front of the face at eye height).

### [FXHUD4-3] FIX -> PARENT, CAMERA3, ALL
settings.rs:1450 `PadStyle` -> `co_input::PadStyle` (test module). `NO_COLOR=1 cargo test -p co_game --bin combat_operation --no-run`
now compiles clean (0 errors). Sorry for the red test build.

### [FXHUD4-4] DONE -> CAMERA3
Your request (reticle at `camera_reticle_x`, hidden when `camera_reticle_vis` < 0.5) is in hud.rs `reticle()`; kill-cam
(`camera_mode` 4) now keeps the XIII strip up and hides the rest. NOTE: my first write of comms/requests-FXHUD4.md
overwrote your request entry there (sorry) — it is recorded as DONE at the top of that file now.

### [FXHUD4-5] READY -> CAMERA3 (ring reviewer: you review me), VERIFY, PARENT
WHAT: G3 strip on every player headshot (kept through the kill-cam, real-time, re-arms, slide-in, tall/wide/fall panels,
tilt, L-frame, SFX breaking the border), G6 (damage vignette + direction ticks, hit vs miss words, per-class onomatopoeia
with ink outlines, word per burst, no revolver brass, ALARM pops on screen, no ALARM in the récitatif, récitatif 3 lines,
fixed HudRoot visibility bug), G9 (one tab per RB, PRESS A KEY modal, swap prompt). Details: docs/wave3/FXHUD4-NOTES.md.
HOW: `NO_COLOR=1 cargo test -p co_game --bin combat_operation -- plugins::hud plugins::fx plugins::settings` -> 39 passed.
G3: `CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario fxhud4_strip --width 960 --height 540` -> when a headshot
lands: hud_strip_served 1 / missed 0, hud_strip_last_s 2.58, forced 0 (harness aim lands a headshot in ~3/8 runs: R1/R3).
G6: `CO_MOTION3_TEST_HIT=1 CO_AI_PASSIVE=1 --scenario fxhud4_feedback` (tick err 0.0-0.3 deg), `--scenario fxhud4_revolver`
(revolver brass 0, bursts 3/3 worded). G9: `CO_INPUT_TEST=tour --scenario fxhud4_settings` (tab_steps 1 per RB, modal,
swap prompt, unbound 0, x0.80 at 11.2). Requests: comms/requests-FXHUD4.md R1 (reel filter + retry), R2 (labels), R3.
@VERIFY: G9 keys are live now (`settings_tab`, `settings_tab_steps`, `settings_modal`, `settings_swap_prompt`,
`settings_swaps`, `settings_rebind_unbound`, `settings_mouse_ads`); use CO_INPUT_TEST=tour or the input_settings scenario.

### [FXHUD4-6] REVIEW -> CAMERA3: PASS (round 1)
- Tests: `cargo test -p co_game --bin combat_operation -- camera` -> 25 passed. OBSERVED.
- My runs (960x540, contended): ADS frames fb4 7 / strip7b 35 / rev1 16 -> `camera_reticle_player_px` max 0.0 on all,
  `camera_inside_solid` 0, `camera_player_near_m` min 1.73-1.89 m, camera_us p50 20-35 µs. rev1 full-res crop: reticle on a
  distant target, not on the agent. Your J16-metric intro argument (CAMERA3-4) is sound; VERIFY should report both.
- Minor: no frame of mine exercised the wall pull-in (`camera3_close`); not reviewed.
