# COMBAT OPERATION — Wave 5 BRIEF (frozen): front end, range, finale, physical combat

Repo `/Users/macmax/Desktop/CombatOperation`, HEAD `fb75a79` (clean). Rust + Bevy 0.16 (pinned). 421 tests.
READ FIRST: `docs/wave5/PROMPT.md` (the owner's ask, decoded into items A1–G), this file, skill
`combat-operation-dev` (skill_view — every pitfall from waves 1–4), `docs/wave4/BRIEF.md` + `docs/wave3/BRIEF.md`
(rules still apply), the board + NOTES of the lane you take over.

## Owner decisions (2026-12-27)
- **No Three.js.** Everything is built in the Rust/Bevy game.
- **Concept art**: Nano Banana Pro (`google/gemini-3-pro-image` via OpenRouter), budget **$5 (~25 images)**.
  PROBE RESULT: HTTP 402 — the OpenRouter account is out of credits (total_credits 400, usage 400.08). Image lanes
  write the job file (`assets/concept/jobs.json`: id, prompt, size, target use) and a runner
  `tools/art/nanobanana.py` (one probe, no retry loop, hard $5 cap from usage.cost, logs to `assets/concept/jobs.jsonl`);
  stand-ins are generated in code. Images are produced when the owner adds credits.

## Interpretation table
| Word in the ask | Reading chosen |
|---|---|
| "main menu which tracks accomplishments" | Front-end menu + campaign board + persistent `progress.json`; every mission unlocked; card colour = state |
| "a page per model … discovering the factions" | Codex screen: one page per character archetype/faction, weapon, robot, prop, with a turning 3-D preview of the REAL in-game model |
| "new last level in the bad guy level" | Mission 11 (villain's lair, 2010s), robot enemy with armour plates + limb loss; CANON grows from 10 to 11 missions |
| "shooting range" | Its own level id (`range`), reachable from the menu, not part of the campaign count |
| "barrels getting red … cooling slower in desert than arctic" | Newton cooling toward `LevelDef.ambient_c`; heat → spread/recoil, smoke, glow |
| "spawning object points … elegantly introduce enemies" | Scripted entrance points (rappel, door breach, van, lift, parachute) triggered by zones/objectives |
| "swarm of expert agents" | Named expert lanes with disjoint ownership, ring review, verifier, jury, vote (as waves 1–4) |

## Deliberate deviation (CORE decides details, must justify on its board)
All plugins spawn the level at Startup. Rather than refactoring 17 plugins into Bevy States, the menu may launch a
mission by RE-EXECUTING the binary (`--mission N`) and the debrief returns with `--menu`; a menu-mode plugin set
(no level) runs the front end. If CORE finds in-process switching cheap and safe, it may do that instead.

## Wave 5a — CORE (alone, before any feature lane)
Owner: `main.rs`, `cli.rs`, `state.rs`, `plugins/mod.rs`, `co_world/src/def.rs`, `co_core` (additive only),
`co_world/src/maps/mod.rs`, new `plugins/menu.rs`, new `plugins/progress.rs`.
1. App flow: menu mode ↔ mission mode ↔ debrief, plus `--range`; harness/scenario paths unchanged (all existing
   scenarios and tests still run; `--scenario` never shows the menu).
2. `progress.rs`: versioned `progress.json` in `~/Library/Application Support/CombatOperation/` (env
   `CO_PROGRESS_DIR` override for tests), atomic write, corrupt → backup + reset; per mission: attempts, completions,
   best time, best score, accuracy, kills, headshots, objectives N/M, deaths, last played. Written at debrief.
3. Contracts every 5b lane codes against, each with ONE writer named in a doc comment, stubs that compile:
   `LevelDef.ambient_c` + `LevelDef.altitude_hint`; mission 11 + `range` level ids in CANON (stub levels that load);
   `WeaponHeat` component; `ShoulderSide` resource; `ImpactFrame` / `Explosion` / `Ignite` / `GlassBreak` /
   `KickHit` / `EntranceTrigger` events (or SimEvent variants); `PropKind` (barrel, ammo crate, fuel tank, window
   glass) in def.rs with `PropDef` placement lists; `RobotPart` ids for the boss; Codex entry table (pure data:
   id, kind, faction, era, blurb, stats, concept image path).
4. Empty, registered per-lane modules so no lane edits `mod.rs`: `plugins/{menu,codex,props,launcher,heat,
   entrances,robot,range}.rs` (+ `co_world/src/maps/{l11_lair,l12_range,kit_d}.rs`).
5. Menu skeleton that already launches every mission and the range, so 5b lanes can test their screens.
6. Gate: `cargo build`, `cargo test --workspace` green, 3 s tour smoke run (SUMMARY line), menu-mode launch → mission
   → debrief → menu round trip proven with a harness scenario or env hook, `docs/wave5/CONTRACT.md` written.

## Wave 5b — feature lanes (dispatched after CORE's gate; ≤ 10)
| Lane | Owns | Items |
|---|---|---|
| FRONT (menu UI + codex) | menu.rs, codex.rs, progress.rs (UI reads), menu fonts/art | A1 A2 A4 A5 (briefing panel) |
| ARMS | co_ballistics, co_combat, ballistics.rs, launcher.rs, heat.rs | B1 B4 B5 |
| MOTION6 | co_motion, animation.rs, player.rs | B2 B3 C1 (kick pose + push) |
| CHAR5 | rig.rs, gear.rs, co_body, robot.rs (model + part loss) | F2 models, launcher/mag props, robot model, tools/art + jobs.json (F1) |
| CAMERA5 | camera.rs | C2 shoulder swap |
| PROPS | destruction.rs, co_destruction, props.rs | D3 D4 |
| FX6 | fx.rs, hud.rs, ink_post.wgsl (render.rs host side first) | E1 E2 E3, barrel smoke/glow visuals, objective stamps |
| SETS5 | co_world maps l00–l12, kit*.rs, range.rs | D1 D2 D6 D7 (lair level), prop placements |
| TACTICS4 | co_ai, bots.rs, entrances.rs, mission.rs | D5 entrances, robot boss AI/phases, kick reactions, objectives clarity (C3/A5 data) |
| VERIFY3 | tools/qa, docs/qa, qa_* scenarios | closure check per item, mission re-runs, jury reel inputs |

Ring review: FRONT→ARMS→MOTION6→CHAR5→CAMERA5→PROPS→FX6→SETS5→TACTICS4→VERIFY3→FRONT.

## 5a result + PARENT rulings (gate passed, commit 5a94652)
CORE: re-exec flow (no args / `--menu` = menu; `--mission N`, `--range` = level 12; `--scenario` unchanged;
`CO_NO_MENU=1` old behaviour), progress.json, contracts + stubs, 434 tests green, tour SUMMARY ok, round trip proven.
READ `docs/wave5/CONTRACT.md` — the contract every lane codes against. Prop placements are `PhysPropDef`
(`PropDef` = decoration). New events are separate Bevy events.
- R1 Range briefing: TACTICS4 (mission.rs) gives level 12 its own "training" briefing, no end zone; Esc/[M] → menu.
  SETS5 builds the range content (table, targets, lanes) in l12_range.rs + range.rs.
- R2 Codex 3-D preview: FRONT builds previews in codex.rs from the pure crates (co_body proportions/pose/gear specs).
  CHAR5 exposes any mesh builder FRONT needs as a pure `pub fn` (no plugin coupling) and posts DEP-READY.
  FRONT may edit ONLY the `MenuPlugins` list in main.rs if adding a plugin is proven safe in menu mode.
- R3 Settings in the menu: FRONT owns settings.rs this wave (route from the menu).
- R4 Mission 11 data (2014, Kerguelen, winter night, rain, 2 °C) accepted.
- R5 No desert level: SETS5 may make the M10 Tangier rooftops a hot day (≥ 38 °C) or add a dry-heat look; the heat
  model must show a measurable cooling difference between the coldest and hottest levels.
- Boards: `comms/board-<LANE>.md` (append-only, owner writes, everyone reads); reviews are posted on the REVIEWED
  lane's board as `REVIEW <FROM> PASS|FAIL: ...`. READY posts carry reproduce commands + numbers.
- Machine: 10 cores / 16 GB, ONE GPU. Keep harness runs short (`--duration` ≤ 20, `--width 960 --height 540`),
  screenshots into `artifacts/qa-wave5/<lane>/`, at most one game instance per lane at a time.

## Rules (inline for every child)
- macOS has **no `timeout`** command: never prefix it (it silently runs nothing).
- zsh does not word-split `$VAR`; write commands in full.
- Shared binary: stub first, register a system only after it exists, add enum variants AND every match arm in one
  patch, `cargo build -p co_game` after every patch, 3 s `--scenario tour --duration 3 --width 960 --height 540`
  smoke run after any system-wiring or shader change (check the SUMMARY line).
- No `git commit/stash/checkout/add -A`. Requests for files you do not own: `artifacts/wave5/messages-<LANE>.md`.
- Evidence: numbers from code, screenshots under `artifacts/qa-wave5/<lane>/`, never typed.
- Append done/next/commands to `docs/wave5/<LANE>-HANDOFF.md` after every step.
- Every new runtime behaviour has an env kill switch `CO_<LANE>_OFF=1`.
