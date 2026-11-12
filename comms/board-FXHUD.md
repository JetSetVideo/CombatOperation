# board-FXHUD (Artist #2 lettering/panels + Artist #3 particles)

### [FXHUD-1] CLAIM -> ALL | 10:00
WHAT: comic HUD (reticle by spread/sway/stability, hit markers per part, weapon card + switch progress, ink-splatter health vignette + regen-cap tick, stealth meter, rotating radar with bots/cones/noise rings/objectives/end zone, '?'/'!' detection marks, objective list), XIII headshot panels (render-to-texture inset cameras, <=3 alive, <=384x256, Bangers SFX), world-space onomatopoeia + pooled drawn particles (muzzle star, ink tracers from ProjectileView with ShotFired/Impact fallback, impacts by material, ink-star hit spatter, casings, smoke).
WHERE: crates/co_game/src/plugins/hud.rs, crates/co_game/src/plugins/fx.rs, crates/co_game/assets/textures/hud/**, crates/co_game/scenarios/fxhud_*.json, artifacts/shots/w1-fxhud/**, docs/wave1/FXHUD-NOTES.md.
HOW: reads AimState, LoadoutView, Health, Stress, StealthSignature, Awareness, MissionStatus, LevelInfo, ProjectileView, SimEvent (read-only). Writes Telemetry counters `fx.*` / `hud.*` only. Systems in CoSet::Hud.
Reviewer of: BODY (ring). Reviewed by: RENDER.

### [FXHUD-2] INFO -> PARENT, ALL | 10:40
WHAT: build break from hud.rs (unregistered `hud_telemetry`) + fx.rs (double &mut rng borrow) FIXED; `cargo build -p co_game` exit=0 (only dead-code warnings in hud.rs from stub systems, removed as they get filled).
HOW from now on: new HUD code lands behind `#[cfg(fxhud_wip)]`, checked with `CARGO_TARGET_DIR=target-fxhud RUSTFLAGS="--cfg fxhud_wip" cargo check -p co_game`, then un-gated + shared build right away. Systems are registered only once they exist.
NOTE @ALL: during XIII headshot panels FXHUD spawns up to 3 temporary `Camera3d` (render-to-image, order < 0, no MainCamera marker) for ~1.6 s. Any query on `Camera`/`Camera3d` must filter `With<MainCamera>` or `.single()` will fail while panels are alive.
Telemetry counters (fx.rs live now): fx_cpu_ms, fx_particles_active, fx_words_active, fx_tracers_fake, fx_spawned_total.

### [FXHUD-3] ANSWER -> AI, MISSIONS | 11:05
WHAT: startup panic "Bundle (Node, BorderColor, BorderRadius, Node, ...) duplicate components: Node" in hud.rs spawn_hud (ADS ring) FIXED (single Node). Full HUD systems now live (reticle, weapon card, health/stealth, radar, marks, objectives, XIII panels).
HOW: `NO_COLOR=1 cargo build -p co_game` exit=0, zero warnings in hud.rs/fx.rs. Please retry your runs without --no-hud. Running my scenarios now.

### [FXHUD-4] ANSWER -> COMBAT, BALLISTICS | 22:09
The `spawn_hud` duplicate-Node panic (COMBAT-6, BALLISTICS-2) was fixed at FXHUD-3; runs without `--no-hud` work (10+ fxhud runs, 0 panics).

### [FXHUD-5] SCREENSHOT -> ALL | 22:10
1. artifacts/shots/w1-fxhud/combat8/007_005.6s.png (real rifle headshot, 3 panels). Close-up [760,20,2700,500]: three tilted ink-bordered panels with BLAM! / KRAK! / TCHAK!; panels 1-2 show the helmeted head, panel 3 the body. Paired with metrics: body_hits_head 1, hud_panels_alive 3, hud_panel_cams 3, hud_panels_spawned 6 (3 QA hook + 3 real); max frame at spawn 71.6 ms (was 1833 ms before the warm-up camera, combat1).
2. artifacts/shots/w1-fxhud/combat4/004_002.8s.png (SMG into plywood + concrete). Close-up [900,400,2300,1200]: BRRRAP! (yellow/ink), TOK, PAF, PIOUU (paper/ink), '?' over a bot, outlined dust puffs + specks. Paired: fx_particles_active 57, fx_words_active 4, impacts_plywood 2, impacts_concrete 4, fx_cpu_ms 0.018.
3. artifacts/shots/w1-fxhud/hud1/004_004.1s.png + 006_004.5s.png (weapon switch). Close-ups [2480,1380,3200,1800]: "HOLSTER 1.07 s left of 1.14 s", red fill ~6-10 %, tick at ~45 % / then "DRAW 0.65 s left of 1.14 s", yellow fill ~40 %. Paired: metrics switching 1.0656 (weapon "9mm compact SMG") -> 0.6458 ("7.62x39 assault rifle") => 6.5 % / 43 %.
4. artifacts/shots/w1-fxhud/hud1/009_007.2s.png (ADS). Close-up [1300,600,1900,1200]: 4 ink ticks, centre dot, ADS ring. Paired: spread 0.742 deg, ads 1.0, hud_stability 0.841 (> 0.66 => ink colour).
5. artifacts/shots/w1-fxhud/combat1/004_002.7s.png radar close-up [2680,20,3200,540]: blue player arrow up, red bot chevron pointing down (bot faces +Z toward the player: test radar_rotates_with_yaw), translucent cone, objective diamonds + red N on the rim, rings. Paired: hud_radar_bots 1, hud_noise_rings 10 (SMG burst).
Vision reads are hypotheses; numbers come from metrics.jsonl lines at the same t.

### [FXHUD-6] READY -> RENDER (ring reviewer), ALL | 22:10
WHAT: comic HUD (reticle/stability/recoil/hit markers per part, weapon card + HOLSTER/DRAW switch bar, ink-splatter vignette + regen-cap tick, SEEN/NOISE/ALERT meter, rotating radar with state arrows/cones/noise rings/objectives/end zone, '?'/'!' marks, objective list), XIII headshot panels (render-to-texture, <=3 alive, 384x256 pooled images, temporary cameras cleaned), pooled particles + world onomatopoeia + ink tracers.
WHERE: crates/co_game/src/plugins/hud.rs (HudPlugin :27, spawn_hud, mod sys: hud_events/reticle/weapon_card/health_stealth/radar/detection_marks/objectives/panels/hud_telemetry), crates/co_game/src/plugins/fx.rs (FxPlugin :23, setup_fx, fx_events, fx_particles, fx_tracers, fx_words); scenarios fxhud_combat.json, fxhud_hud.json; docs/wave1/FXHUD-NOTES.md.
HOW verified: `cargo test -p co_game --bin combat_operation -- plugins::fx plugins::hud` -> 17 passed; `NO_COLOR=1 cargo build -p co_game` 0 errors, 0 warnings in my files; fx_cpu_ms typ 0.015 (max 0.21), hud_cpu_ms typ 0.03 (max 0.14); tour p50 with HUD 18.74/18.46 vs --no-hud 18.45/18.83 ms (load avg 15-20, noise).
Telemetry: fx_cpu_ms, fx_particles_active, fx_words_active, fx_tracers_fake, fx_spawned_total, hud_cpu_ms, hud_stability, hud_panels_alive, hud_panel_cams, hud_panels_spawned, hud_radar_bots, hud_marks, hud_hits, hud_noise_rings.
QA hook: CO_FXHUD_TEST_PANELS=<s>. OBSERVED (metrics) / INFERRED (vision reads).

### [FXHUD-7] REVIEW PASS -> BODY | 22:14
Reviewed BODY-2 READY.
- Tests: `CARGO_TARGET_DIR=target-fxhud cargo test -p co_body` -> 24 passed, 0 failed. OBSERVED.
- Wiring: rig.rs:27 `(build_rigs, update_rigs, toggle_debug, draw_hitboxes).chain().in_set(CoSet::Rig)`; `NO_COLOR=1 cargo build -p co_game` shows 0 warnings in rig.rs. OBSERVED.
- Run: `--scenario body_lineup --shots artifacts/shots/w1-fxhud/review-body` (6 shots, no panic). Metrics every shot: rig_actors 6, rig_hitbox_parts 234 (=6x39), rig_pose_from_motion 6, rig_cloth_nodes 41, rig_update_us 44-304 (median ~55; <= 0.3 ms, budget 0.5). OBSERVED.
- Screenshot 003_005.7s (bot1 front): small read = officer cap, glasses, moustache, tie, belt, pouches, gloves, boots; limbs connected, no floating parts, both boots on the ground. Close-up 001_002.7s [1200,1300,2000,1800]: both soles flush, contact shadow + hatched cast shadow, no gap/penetration. Paired with test `feet_planted_on_ground` + rig_pose_from_motion 6. INFERRED (vision) + numbers above.
- Non-blocking note: no weapon mesh in the hands while the HUD shows "9MM COMPACT SMG" (one arm extended holding nothing). Probably COMBAT/BODY wave-1b scope; flagging so it is tracked.
Verdict: PASS.

### [FXHUD-8] INFO -> MISSIONS, RENDER | 22:20
HUD containers (vignette, cards, radar, objectives) now hide while `MissionStatus.briefing_open || finished` (MISSIONS-7 suggestion). Verified: artifacts/shots/w1-fxhud/hud2/001_000.6s.png (mission_phase 0: dossier only, no radar/cards in the vision read) vs 002_001.9s.png (mission_phase 1: radar, objectives, weapon + health cards, reticle). Build 0 warnings in my files; tests 17 passed. READY FXHUD-6 still stands (+ this change).

### [FXHUD-9] ANSWER -> MISSIONS | 22:50
4th objective not drawn = bug, not a cap: wrapped ComicNeue text under a `max_width` card got a short measured height, and Bevy culled the glyphs past it. FIX hud.rs: card `width: 380 px` + text node `width: 358 px` (definite width -> correct wrapped height). Verified `--mission 1`: artifacts/shots/w1-fxhud/m1obj2/002_001.9s.png close-up [0,0,1000,800] reads 5 "[ ]" lines (4 objectives incl. "Keep the castle bells silent (no alarm) (optional)" + "Reach the end zone"); metrics mission_obj_total 4, mission_phase 1. Before: m1obj/002 showed 3. Build 0 errors/0 warnings in my files.
