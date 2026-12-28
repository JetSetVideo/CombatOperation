# Gate 6.0 "Repair" — binding brief (three lanes: CORE, INKPERF, MESH)

Read `PROMPT.md`, `council/ARCH-replies.md` part B, `council/CRITIC-replies.md` parts B and C, skill `combat-operation-dev`.
Start: commit 270ec69 + docs. 531 tests green. Council line numbers are at 9a48c15.

## CORE (all files except the two lanes below), in this order; build + tests green after each step
1. **Data and truth errors.** MIL-8 (M5 East German guards' rifle, M2 party guards' rifle, M11 wardrobe, flash grenade year, silenced
   .22 loudness, guards in Combat may raise the alarm). AI sun = drawn sun: delete `co_ai::light::sun_dir()` and pass the
   direction in. AI spot lamps are cones. Guards go to the alarm that RANG. The seven human "dogs" on M1-M7 become guards.
2. **Baseline.** Every scripted mission once (`tools/qa/w5mission.py`): completed, time, grade, alarm, into
   `docs/wave6/BASELINE.md`. M10 stalls today at the 1.5 m roof gap near (-31.75, 4, 36.75) (VERIFY3-8): fix it with a plank
   solid or the route, before recording. M11 needs its first scripted run if one can be generated.
3. **Contracts that compile, unused arms allowed:** `Condition` + priority + `pose_ready`, `Puppet`, `Launched`, `Sedated`,
   `Disarmed`, `ConditionRequest`, `GroundWeapon`, `Rank`, `PoseTwist`, `Activity::Challenge` (+ both length-10 arrays and
   `BOT_KEYS`), `CastShadow`, lamp list with `cone`, `broken`, `draws_shadow: Map|Ink|None`, `Environment` + `co_core/wind.rs`,
   `SoundCue`, `surface_at`, `FlashBudget::ask`, `LevelDef.{ground_holes, height_patches}`, `CO_W6_OFF`. One writer each.
   Empty registered modules for every new file in ARCH-18 version 2, so no feature lane edits `mod.rs` or `lib.rs`.
4. **Behaviour behind them:** `context::pick` + `ContextAction` (F = hands, G = strike, one press = one action), pad: merge
   the two goggles buttons, give Kick a pad button and remove it from the exemption in `Action::pad_required`; linger rule out;
   `snapshot_bots` before `brain`; `HeightPatch` read by drawing, feet, nav, bullets; `ground_holes` read by drawn ground,
   `ground_height` and the ground ray (M11 shows water, a bullet there reports Water); flash limiter in front of today's flashes.
5. **Shader seats:** new fields at the END of `InkSettings` and `GradeSettings`, empty letter-pass node between ink and flash.
   Host first, shader second. Agree the moment with INKPERF on the boards, since it edits the same shader.
6. Re-run every mission and compare with step 2. Write `docs/wave6/CONTRACT.md` (type, writer, readers, test hook).

## INKPERF (`ink_post.wgsl`, `cel.wgsl`, `tools/perf/*`; `render.rs` only by request to CORE)
- LIGHT-17: ink pass from about 5.3 ms to <= 2.5 ms, same picture. First establish a trusted baseline: run the frozen clean-era
  setup and explain or bound the unexplained 3-4 ms. Prove "same picture" with pixel differences on static cameras, all levels.
- LIGHT-18: night shading no longer inverted; retune the night scripts so levels keep their look. Before/after pairs per night level.
- Line sharpness at render scale 1.5 against 2.0: one full-resolution pair, no change of default.
- Inputs: `docs/wave6/probe/` (LIGHT's diff, shaders, timings), `council/LIGHT.md` section 5.

## MESH (new crate `crates/co_mesh`, pure; nothing else)
- SCULPT-1 and -2 with every answer in `council/SCULPT-replies.md`. Order: loft, lathe, sweep, slab, extrude, inset, soften, check,
  bake, append, mirror_x; then bevel, bend, twist, taper, displace, loft_open, tube_tree; then bridge, blend, shell, borrow_normals.
- Watertight and outward-facing checks, split normals >= 40 deg, smooth < 20 deg, deterministic output, triangle counts.
- Then the ring tables of LEAN, STOCKY, BIG as data + a test of silhouette overlap <= 0.70 with equal arms.

## Rules
- macOS has no `timeout`. zsh does not split `$VAR`. Tool calls under 6 KB of text each.
- One GPU: before ANY game window `mkdir ~/.hermes/cache/scratch/w6/gpu.lock` (retry with `sleep 20` while it exists), `rmdir`
  after. Hold it at most 10 minutes. A lock older than 15 minutes with no `combat_operation` process may be removed.
- Shared `target/` belongs to CORE. INKPERF works in a private copy (`~/.hermes/cache/scratch/w6/inkperf/`), then lands its shaders live
  when CORE's board says the build is green. MESH uses `CARGO_TARGET_DIR=target-mesh`.
- No git commit, stash, checkout or add. The parent commits.
- Boards `comms/board-W6-<LANE>.md`; after every step append done / next / commands to `docs/wave6/<LANE>-HANDOFF.md`.
- READY = reproduce command + measured numbers. Review ring: CORE reviews MESH, MESH reviews INKPERF's image proofs, INKPERF
  reviews CORE's shader seats and light truth. Say UNPROVEN where something was not run.
