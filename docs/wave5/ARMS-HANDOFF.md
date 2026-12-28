# ARMS handoff (wave 5b) — B1 grenade launcher, B4 barrel heat, B5 ballistics pass

## Step 0 (claim)
- Read BRIEF/CONTRACT/PROMPT. CLAIM posted on comms/board-ARMS.md. Plan in the CLAIM.

## Step 1 (pure crates, DONE, green)
- co_combat: src/heat.rs (Newton+radiation+sun+wet+wind barrel model, lockout, spread/recoil mults), weapons.rs `gl40` + `WeaponDef.launcher: Option<LauncherSpec>` (`GL40`), tests/b4_heat_levels.rs (co_world dev-dep).
- co_ballistics: src/grenade.rs (round flight, arming, bounce, fuse, preview), src/blast.rs (Kinney-Graham overpressure/impulse, damage falloff, knockback, fragments), src/tracer.rs, projectile.rs `drag_k(caliber)` drag pass, tests/b5_pass.rs (tables -> artifacts/qa-wave5/ARMS/b5_tables.md).
- Verify: `CARGO_TARGET_DIR=target-arms cargo test -p co_ballistics -p co_combat -- --nocapture`
## Step 2 (client, IN PROGRESS): plugins/heat.rs, launcher.rs, ballistics.rs (heat cone, tracers, Explosion fragments)
- Client wired (builds, tour SUMMARY ok 18:51): heat.rs (attach/gate/shots_and_cooling), launcher.rs (detect_and_launch/fly/blasts/draw_preview,
  QA CO_ARMS_TEST_GL=<period>[,pitch], CO_ARMS_TEST_BLAST=t,x,z), ballistics.rs (ArmsCfg: heat cone, tracers, spawn_fragments, draw_tracers).
## Step 3 (harness proof) next: scenario crates/co_game/scenarios/arms_gl.json, shots -> artifacts/qa-wave5/ARMS/
## Step 3 (harness proof, DONE 19:15)
- arms_gl (CO_ARMS_TEST_GL=3.0): 3 rounds, impact detonations, 120 fragments each, launcher cost ~20 us/frame.
- arms_gl_real (real COMBAT fire path, slot 4 = gl40 on mission 0 via era_loadout(1965)): 3 shots/5 presses (reloads between), preview drawn.
- arms_heat: 30 rds full auto ar762 -> heat01 0.65 (235 C), tracers 7/30; CO_ARMS_TEST_HEAT=12 -> lockout at 12 shots, fire gated, cooldown_s counts down 1 s/s.
- arms_blast (CO_ARMS_TEST_BLAST=4,bot,2): blast 54.8 dmg + 2 fragment hits -> kill; FX6 impact frame + BOUM fires on our Explosion.
- Glass deflection (PROPS D4 ask) in solid.rs: median 0.88 deg, p95 1.78 deg.
Next: READY post, messages-ARMS.md, review MOTION6, full workspace tests (bg log ~/.hermes/cache/scratch/arms/ws_test.log).
## Step 4 (DONE 19:25): READY ARMS-1 posted (comms/board-ARMS.md), REVIEW ARMS PASS posted on board-MOTION6, CHAR5 told id `gl40`,
   requests in artifacts/wave5/messages-ARMS.md. CO_ARMS_OFF=1 verified (no arms_* telemetry, SUMMARY ok). Workspace tests: all ARMS/co_game
   green; co_world sets5_d1_altitude red = SETS5 WIP.
Next for a successor: answer FRONT's REVIEW on board-ARMS; if PARENT adds `ProjectileInfo.tracer`, set it in ballistics.rs publish_view
   (`tracer: t.tracer`); tune RECOVER01 (lockout ~18 s on ar556 @20 C) if jurors find it long.
## Step 5 (DONE 19:35): REVIEW FRONT PASS on ARMS-1; nit 2 fixed (lockout ETA cached, re-solved every 0.5 s); FIX+READY posted. Tour ok.
