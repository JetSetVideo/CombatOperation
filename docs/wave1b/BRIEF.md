# COMBAT OPERATION — Wave 1b BRIEF (frozen)

Repo `/Users/macmax/Desktop/CombatOperation`, HEAD `4120f65`. Bevy 0.16 pinned.
READ FIRST: `docs/wave1/BRIEF.md` §1 (the owner's decoded ask) + §3 (contracts) + §4 (board protocol) + §5 (build /
run / screenshot / perf rules), `docs/wave1/BEVY.md`, then the wave-1 notes of the lane you take over
(`docs/wave1/<LANE>-NOTES.md`) and its board (`comms/board-<LANE>.md`). Everything there still applies unless this
file changes it.

## 0. State after wave 1 (measured by PARENT, HEAD 663293a → ff64cde)
- 201 tests pass (`cargo test --workspace`), client builds with 0 errors.
- Built: 39-part hit boxes + comic mannequin + cloth; procedural gaits with planted feet + landing compression +
  ragdoll; tracked ballistics (penetration/ricochet/spall/armour); cell destruction + fire + power + explosions;
  22 era weapons, switch = holster+draw, stability-driven reticle, regen cap, state of mind → camera FX; bot sight /
  hearing / light / suspicion / cover / fair fire; 11 maps + height/LOS/concentration PNGs; 10 missions with
  briefings, matricules, scoring, debrief; cel shading + ink post (outlines, halftone, hatching, paper) + retina
  adaptation + thermal + night vision + volumetrics; comic HUD + radar + XIII panels + onomatopoeia + particles.
- PARENT integrated the wave-1 requests (`git show ff64cde`): harness keys `prone`, `interact`, `goto:[x,y,z]`,
  `aim_at:"point:x,y,z"`; scenario `mission`/`night`/`stress` now honoured; `CameraFx.desaturation`;
  `LoadoutView.{speed,accel,jump,stride,sway}_mult, limp, armour_m, switch_phase, switch_progress`;
  `HitboxHistoryRes` (shared); `GameEvent::AlarmRaised`; `NoiseKind::Crack`; `NeedsRig.archetype`;
  new `WeaponGrip` component + `GearActive` resource (`git show 4120f65`).
- Known defects (vision + metrics, PARENT tour run): no weapon model in the hands (placeholder dark bar); smoke
  puffs / casings drawn huge right in front of the camera; reticle small/low contrast on busy backgrounds; comic
  panels + words clutter the centre; nobody emits footstep `Noise` (no TAP TAP, AI hears no steps); bots patrol in
  straight lines, slide on walls; mission runs 1..10 never reached the end zone (open-loop routes); frame time
  flips between ~6.6 ms and ~18.5 ms p50 on IDENTICAL code (pacing problem, see PERF).

## 1. Lessons from wave 1 (rules)
- macOS has NO `timeout` command: `timeout N cmd` runs nothing and prints nothing. Never use it.
- Client builds use ONLY the shared target: `NO_COLOR=1 cargo build -p co_game`. No custom CARGO_TARGET_DIR /
  RUSTFLAGS for co_game (forces a 4-min Bevy rebuild). `CARGO_TARGET_DIR=target-<lane>` only for pure-crate tests.
- Stub first: a system goes into `add_systems` only after it exists; rebuild after every patch; never leave your
  file non-compiling (the shared build breaks for 9 other lanes).
- Scenario determinism: use `goto` and `aim_at:"point:..."` instead of open-loop look rates.
- Frame-time numbers from a busy machine are noise: report your own system cost (µs, measured with
  `std::time::Instant` around your systems, published via Telemetry) plus tour p50 with `uptime` load.

## 2. Lanes (10 in parallel) — DISJOINT write ownership
| Lane | Roles | Owns (write) |
|---|---|---|
| INPUT | Controller | `crates/co_input/**`, `plugins/input.rs`, `plugins/settings.rs` |
| NET | Network specialist + Hacker | `crates/co_net/**`, `plugins/net.rs`, `crates/co_game/src/cli.rs` (add flags only) |
| CAMERA | Cinematographer | `plugins/camera.rs` |
| PERF | Optimiser | `crates/co_game/src/main.rs`, `crates/co_game/src/harness.rs`, `tools/perf/**`, `docs/perf/**` |
| GEAR | 3D artist (weapons) | `plugins/gear.rs`, `plugins/rig.rs`, `crates/co_body/**` |
| MOTION2 | Stunt specialist + Programmer #1 | `crates/co_motion/**`, `plugins/animation.rs`, `plugins/player.rs` |
| FXHUD2 | Artists #2/#3 | `plugins/hud.rs`, `plugins/fx.rs`, `assets/textures/hud/**` |
| CAMPAIGN | Historian + Cinematographer #2 | `crates/co_world/src/{missions,scoring}.rs`, `plugins/mission.rs` |
| AI2 | Neurologist + Programmer #2 | `crates/co_ai/**`, `plugins/bots.rs` |
| QA | Testers ×3 + Data analyst | `tools/qa/**`, `docs/qa/**` (incl. `docs/qa/BUGS.md`), `artifacts/qa/**` |
(`plugins/` = `crates/co_game/src/plugins/`.) Each lane also owns `comms/board-<LANE>.md`, `comms/requests-<LANE>.md`,
`crates/co_game/scenarios/<lane>_*.json` (lowercase lane name), `artifacts/shots/w1b-<lane>/**`,
`artifacts/<lane>/**`, `docs/wave1b/<LANE>-NOTES.md`. MOTION2 also keeps `motion_*.json`, FXHUD2 `fxhud_*.json`,
CAMPAIGN `mission_*.json`, AI2 `ai_*.json`, GEAR `body_*.json` (the files the wave-1 lane wrote).
PARENT-only (requests file, never edit): `co_core/**`, `state.rs`, `plugins/mod.rs`, `Cargo.toml`s (except your own
crate), `plugins/{combat,ballistics,destruction,render,world}.rs`, `co_combat/**`, `co_ballistics/**`,
`co_destruction/**`, `co_world/src/{lib,def,analysis}.rs`, `co_world/src/maps/**`.
Exception: PERF may propose patches to ANY file in `comms/requests-PERF.md` with before/after numbers.

## 3. Ring review
INPUT→NET→CAMERA→PERF→GEAR→MOTION2→FXHUD2→CAMPAIGN→AI2→QA→INPUT. QA additionally files every defect it finds in
`docs/qa/BUGS.md` (id, severity, owner lane, repro scenario + command, screenshot path + region, metrics line) and posts
`BUG-<id> @<OWNER>` on its board; owners answer with FIX + READY or WONTFIX + reason.
Re-read ALL boards (`comms/board-*.md`, including the wave-1 ones for context) after about every 10 tool calls.

## 4. Done (per lane) = wave-1 BRIEF §6, plus: your scenario(s) run with screenshots + one close-up each, paired
with numbers; final message lists files, tests, scenarios, screenshots, perf, open items, and requests to PARENT.
