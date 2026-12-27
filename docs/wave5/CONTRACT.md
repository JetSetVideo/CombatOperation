# Wave 5 CONTRACT (CORE, wave 5a)

Every 5b lane codes against this. One writer per field/type (named here and in the doc comment). Contracts land
BEFORE their writers: unused ones compile under `#[allow(dead_code)]` (`state::wave5`). Everything here is additive:
existing levels, scenarios and harness tooling behave exactly as at HEAD `10c84aa`.

## 1. App flow (menu <-> mission <-> debrief, range)

| Launch | Mode (`state::AppMode`) | Plugin set |
|---|---|---|
| `combat_operation` (no launch flag), `--menu` | `Menu` | `StatePlugin` + `plugins::MenuPlugins` (progress store, menu, codex). No level, no harness. |
| `--mission N`, `--range` (= level 12), `--host`, `--join`, `--night`, `--stress` | `Mission` | `GamePlugins` (+ `ProgressPlugin`) + `HarnessPlugin` (inert without a scenario) |
| `--scenario NAME` (any other flags) | `Scenario` | exactly as before wave 5; never the menu, never relaunches |
| `CO_NO_MENU=1` + bare launch | `Mission` (level 0) | pre-wave-5 behaviour for old scripts |

Window flags (`--width --height --vsync --layout`) are forwarded on every relaunch (`Args::passthrough`).

**Why re-exec (not in-process states).** All 17 gameplay plugins build the level in PreStartup/Startup/PostStartup
and keep per-level state in resources and `Local`s (MissionRt, camera intro, bots' nav, HUD caches, render pools…).
Moving them into Bevy `States` with `OnEnter/OnExit` and full teardown would touch every lane's file the moment 10
lanes start editing them, and any missed `Local` would leak between missions. Re-executing the binary gives a
guaranteed clean world per mission at the cost of a window re-open (~1-2 s in debug), needs ZERO edits to the
gameplay plugins' startup, and keeps the harness path byte-identical. `flow::relaunch` = `current_exe` + args,
the caller then writes `AppExit` (the existing `fast_exit` skips the GPU teardown).

- Menu card / key -> `flow::relaunch(["--mission", N] | ["--range"])` -> exit.
- Debrief (interactive mission only): `progress.rs` writes `progress.json` when `MissionStatus.finished` rises, shows
  a strip `[M] / ENTER RETURN TO MENU   [R] RETRY` (pad South / West) -> relaunch `--menu` or the same mission.
- Quitting the window mid-mission records nothing (attempts are counted at the debrief).

## 2. Progress (`crates/co_game/src/flow.rs` + `plugins/progress.rs`)

- File `~/Library/Application Support/CombatOperation/progress.json`; `CO_PROGRESS_DIR` overrides the directory.
- Atomic save (`progress.json.tmp` + fsync + rename). Corrupt / unreadable / newer `version` -> renamed to
  `progress.corrupt-<unix>.json`, state reset, the menu shows a red "Save file was unreadable" line. Never panics.
- Schema v1: `{version, missions: {"<level id>": MissionProgress}}`; `MissionProgress` = attempts, completions,
  best_time_s (completed runs only), best_score, accuracy (best hits/shots), kills (best), headshots (best),
  objectives_done/total (best run), deaths (total), last_played (unix s). `#[serde(default)]` on every field.
- `flow::CardState` {NeverPlayed, Attempted, Completed, AllObjectives} = the A2 card colour.
- Writer: `plugins/progress.rs` (CORE -> FRONT). Readers: `menu.rs`, `codex.rs` (FRONT) via `flow::ProgressRes`.
- Harness runs write only when `CO_PROGRESS_DIR` is set (QA never touches the owner's save); `CO_PROGRESS_OFF=1`
  disables writing.
- Run outcome source: `state::MissionStatus` gained `kills, elapsed_s, completed, player_dead, aborted`
  (writer MISSIONS, `mission.rs::write_status`).

## 3. Level data (`co_world/src/def.rs`, all `#[serde(default)]`, existing levels unchanged)

| Field / type | Writer | Readers |
|---|---|---|
| `LevelDef.ambient_c: f32` (deg C) — seeded by `Kit::new` from `maps::climate(id)`: M1 -9, M5 4, M11 2, M6/M8 13, M2/M7 27, M9 29, M3 31, M10 33 (hottest), range 18 | SETS5 | ARMS (heat.rs Newton cooling), FX6 (breath / haze) |
| `LevelDef.altitude_hint: f32` (target vertical relief, m) — same seed | SETS5 | VERIFY3 (D1 check), CAMERA5 |
| `PropKind {ExplosiveBarrel, AmmoCrate, FuelTank, WindowGlass}` (+`ALL`, `default_size`) | CORE (enum) | PROPS, SETS5, codex |
| `LevelDef.phys_props: Vec<PhysPropDef {kind, pos, yaw, size (0 = default), tag}>` | SETS5 (placements) | PROPS (spawn + simulate), TACTICS4 |
| `LevelDef.entrances: Vec<EntranceDef {id, kind, pos, yaw, cue, roles}>`, `EntranceKind {Rappel, DoorBreach, Van, Lift, Parachute}`, `EntranceCue {Zone(Aabb), Objective(u32), Alarm, Time(f32)}` | SETS5 / TACTICS4 | TACTICS4 (entrances.rs), FX6 |
| `CANON` = 11 entries: `(11, 2014, "villain lair", "Port-aux-Francais", "Kerguelen Islands", Winter, Night, Rain, …)` | CORE | everyone |
| `FINALE_MISSION_ID = 11`, `RANGE_LEVEL_ID = 12`, `campaign_ids()` | CORE | menu, flow, SETS5 |

`PropDef` was already taken (decoration), so the physical-prop placement type is `PhysPropDef`.

Levels: `maps::LEVEL_IDS` stays 0..=10 (full-level tests). `maps::STUB_LEVEL_IDS = [11, 12]`, `all_level_ids()`.
Stubs `maps/l11_lair.rs` (apron, cover, gantry + stairs, 5 lamps) and `maps/l12_range.rs` (firing line, table,
backstops 10/25/50/100 m, berm) load and are walkable (test `stub_levels_load_and_are_walkable`). SETS5 moves an id
into `LEVEL_IDS` once the level passes the full-level tests. Level 12 keeps its own sky (not CANON).
Mission 11 story (`missions.rs`, TACTICS4 may rewrite): TERMINUS / Idris Valcourt CO-2014-11-Z / villain Alaric Voss /
robot GOLIATH; objectives 111 Reach, 112 Sabotage, 113 Eliminate GOLIATH (optional), 114 StayUndetected (optional);
unplaced objectives complete at the end zone (existing `apply_specs` rule).

## 4. Client contracts (`co_game/src/state.rs`, module `wave5`, re-exported)

All events are registered in `StatePlugin` and the resource initialised there.

| Type | Kind | Writer | Readers |
|---|---|---|---|
| `AppMode {Menu, Mission, Scenario}` | resource | CORE (`main`) | all |
| `EventBus<E>` | SystemParam | — | any system that reads AND writes the same event (generic `SimBus`) |
| `WeaponHeat {temp_c: [f32;5], ambient_c, heat01, overheated, cooldown_s}` | component on actors | ARMS (heat.rs) | ARMS, FX6, CHAR5/GEAR, HUD |
| `ShoulderSide {target, current, reason: ShoulderReason}` | resource | CAMERA5 | MOTION6, CHAR5/GEAR, HUD (`AimState.cam_shoulder` kept) |
| `ImpactFrame {kind: ImpactKind, strength, pos}` | event | FX6 (decides + owns hit-stop) | FX6, CAMERA5 |
| `Explosion {pos, radius, energy_j, source: ExplosionSource, by}` | event | per source: ARMS `Grenade`, PROPS `Barrel/FuelTank/AmmoCrate`, CHAR5 `Robot` | ARMS (blast BodyHits), PROPS, FX6, TACTICS4, CAMERA5 |
| `Ignite {pos, radius, seconds, jet_dir}` | event | PROPS | PROPS, FX6, TACTICS4 |
| `GlassBreak {pos, normal, size, crack_only, crunch}` | event | PROPS | FX6, TACTICS4 |
| `KickHit {by, target: KickTarget, pos, dir, impulse}` | event | MOTION6 | TACTICS4, PROPS, FX6, ARMS |
| `EntranceTrigger {id, kind, pos, bots}` | event | TACTICS4 | FX6, CAMERA5, HUD |
| `RobotState {hp[15], attached[15], phase}` + `health01()` | component | CHAR5 (robot.rs) | TACTICS4, FX6 |
| `MissionStatus.{kills, elapsed_s, completed, player_dead, aborted}` | resource fields | MISSIONS (mission.rs) | progress.rs |

`co_core::RobotPart` (co_core/src/robot.rs, additive): Head, Torso, Core, Pelvis, ArmL/R, LegL/R + 7 plates;
`is_plate`, `is_limb`, `covers`, `plate`, `base_hp`, `index`, `from_body_part(BodyPart)` (the robot wears an ordinary
`HitboxSet`, so ballistics needs no change).

Codex table: `co_game/src/codex_data.rs::entries()` -> `CodexEntry {id, kind: CodexKind, name, faction, era, blurb,
stats, concept ("concept/<id>.png"), model: CodexModel}`: 11 agents, 11 factions (`FACTIONS`), 22 catalogue weapons
(stats from `co_combat::weapons`), GOLIATH, 4 props. Writer FRONT (+CHAR5 concept paths). Readers codex.rs, VERIFY3.

## 5. Registered empty modules (no lane edits `plugins/mod.rs`)

| Module | Plugin | Group | Owner |
|---|---|---|---|
| `plugins/menu.rs` | `MenuPlugin` (working skeleton) | MenuPlugins | FRONT |
| `plugins/codex.rs` | `CodexPlugin` (empty) | MenuPlugins | FRONT |
| `plugins/progress.rs` | `ProgressPlugin` / `ProgressStorePlugin` | GamePlugins / MenuPlugins | CORE -> FRONT |
| `plugins/props.rs` | `PropsPlugin` | GamePlugins | PROPS |
| `plugins/launcher.rs` | `LauncherPlugin` | GamePlugins | ARMS |
| `plugins/heat.rs` | `HeatPlugin` | GamePlugins | ARMS |
| `plugins/entrances.rs` | `EntrancesPlugin` | GamePlugins | TACTICS4 |
| `plugins/robot.rs` | `RobotPlugin` | GamePlugins | CHAR5 |
| `plugins/range.rs` | `RangePlugin` (must no-op unless level 12) | GamePlugins | SETS5 |
| `co_world/src/maps/{l11_lair,l12_range,kit_d}.rs` | stub levels / helpers | — | SETS5 |

Each stub's doc names its kill switch (`CO_<LANE>_OFF=1`).

## 6. Edits in files other lanes own (keep in mind when you take them over)

| File:line | Edit |
|---|---|
| `crates/co_game/src/plugins/mission.rs:673-675` (`write_status`) | +3 lines: copy `rt.stats.{kills, elapsed_s, completed}`, `rt.player_dead`, `rt.aborted` into `MissionStatus` |
| `crates/co_world/src/maps/kit.rs:195-199` (`Kit::new`) | +5 lines: `ambient_c`/`altitude_hint` from `super::climate(mission_id)`, empty `phys_props`/`entrances` |
| `crates/co_world/src/missions.rs:353-389` | `STORY_FINALE` (mission 11) + `story()` arm `11` |
| `crates/co_world/src/missions.rs` tests | 11 missions: `len == CANON.len()`, last year 2014 (mission 10 still 2010), matricules unique `== ms.len()`, objectives loop `1..=11`, `objective_specs(12)` empty; apply_specs literal +4 fields (`:653-656`) |
| `crates/co_world/src/maps/tests.rs:35-77` | `level(11).is_none()` -> `level(13)`; +3 tests (stub levels walkable, climate, pre-wave-5 JSON loads) |

No edit to any gameplay plugin's Startup: menu mode simply does not add `GamePlugins`.

## 7. QA hooks (CORE)

- `CO_MENU_SHOT=<png>`: menu mode screenshots after 60 frames and exits.
- `CO_FLOW_TEST=<dir>` (+ `CO_FLOW_TEST_MISSION=N`, default 1; set `CO_PROGRESS_DIR`): menu -> `menu.png` -> launches
  N like a click (child env `CO_MISSION_TEST_DEBRIEF=1`) -> child closes the briefing with an injected Space,
  debriefs at 1 s, writes progress, `debrief.png`, relaunches `--menu` (`CO_FLOW_STAGE=menu2`) -> `menu_after.png`,
  `<dir>/flow_done.json` = the progress.json it loaded, prints `[flow] ROUND TRIP DONE ...`, exits.

```sh
D=$HOME/.hermes/cache/scratch/core_flow; rm -rf $D; mkdir -p $D
CO_FLOW_TEST=$D CO_PROGRESS_DIR=$D/prog ./target/debug/combat_operation --width 960 --height 540 > $D/run.log 2>&1 &
# poll for $D/flow_done.json (~10 s)
```
Evidence: `artifacts/qa-wave5/CORE/` (menu_empty.png, menu_states.png, menu_corrupt_save.png, m11/m12 stub frames,
roundtrip/{menu,debrief,menu_after}.png + flow_done*.json for missions 1, 11 and the range).

## 8. Open questions for the parent / 5b

1. Range (12) has no CANON entry: mission.rs falls back to the Proving Ground dossier and no objectives (the run
   ends in the end zone behind the firing line). SETS5/TACTICS4 should give it its own dossier or skip the briefing.
2. FRONT's Codex wants a turning preview of the REAL model; MenuPlugins has no RIG/GEAR/RENDER. FRONT either spawns
   the models itself from the pure crates (`co_body`, `co_body::gear`) in codex.rs, or asks PARENT to add specific
   plugins to `MenuPlugins` (RigPlugin's Startup assumptions must be checked first).
3. A1 "Settings" in the menu: the settings screen lives in `settings.rs` (FXHUD3), a GamePlugins member. FRONT needs a
   menu-mode path (request to the settings owner, or PARENT adds `SettingsPlugin` to MenuPlugins after a check).
4. Mission 11 night + Rain at Kerguelen was chosen for mood; SETS5/jury may prefer Storm/Snow (CANON is CORE's file:
   ask PARENT).
