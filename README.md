# Combat Operation

A third-person tactical shooter drawn like an ink comic, written in Rust on **Bevy 0.16**: ten covert missions
from 1954 to 2010, each set in the place and year of the spy and action films it borrows from, plus a training range.

**Status:** in development (workspace version 0.1.0). The training range and the ten missions are in the build,
but the game is not finished: the jury reports in [`docs/jury/`](docs/jury/) and the wave closures in [`docs/qa/`](docs/qa/) list what
still fails.

Project page: <https://maximilien-pelletier.vercel.app/en/combat-operation>

## Missions

Mission data: `crates/co_world/src/def.rs` (`CANON`) and `crates/co_world/src/missions.rs`.

| # | Codename | Title | Year | Place |
|---|---|---|---|---|
| 0 | PROVING GROUND | training range | — | — |
| 1 | EDELWEISS | Where the Ravens Nest | 1954 | castle, Werfen (Austria), winter night, snow |
| 2 | OPALE | A Thief on the Corniche | 1959 | villa, Cap Ferrat (France), summer dusk |
| 3 | OBSIDIAN | The Beam over Kingfisher Cay | 1963 | secret base, Kingfisher Cay (Jamaica), spring day |
| 4 | CALYPSO | Night Tide at Port Hercule | 1968 | yacht, Monaco, summer night |
| 5 | KESTREL | Wagon Seven | 1972 | rail yard, Berlin (East Germany), autumn night, fog |
| 6 | MISTRAL | The Aluminium Case | 1977 | docks, Marseille (France), overcast autumn day |
| 7 | TOUCAN | Rain at First Light | 1985 | jungle compound, Costa Sombra (Central America), summer dawn |
| 8 | TINSEL | Silent Night, Halcyon Tower | 1988 | skyscraper, Los Angeles (USA), winter night |
| 9 | LANTERN | Rain on the Glass Atrium | 1997 | commercial centre, Hong Kong, summer dusk, rain |
| 10 | SIROCCO | Rooftops of the White City | 2010 | medina rooftops, Tangier (Morocco), spring day |

## Features

- **Ink rendering**: night grading, lamp pools, world-anchored ink lines, sky grain, muzzle flashes, FXAA, and
  comic-strip kill panels (2–4 tilted panels with a sound word per weapon class).
- **Bodies and motion** (`co_body`, `co_motion`): character archetypes with cloth and faces, gait and footstep
  fitting, two-handed weapon poses, sprint, crouch, prone, lean, ragdolls.
- **Ballistics and destruction** (`co_ballistics`, `co_destruction`): projectile simulation with hit history,
  debris and merged destructible props.
- **State of mind** (`co_combat`): stress from suppression, pain, adrenaline and fatigue moves the agent from Calm
  to Panicked and drives reticle stability and camera effects — see
  [`docs/design/STATE_OF_MIND.md`](docs/design/STATE_OF_MIND.md).
- **Bots** (`co_ai`): behaviours that react to light and noise and fire from cover.
- **Input** (`co_input`): rebindable keyboard, mouse and gamepad actions on physical key positions, with
  QWERTY/AZERTY detection.
- **Multiplayer layer** (`co_net`): protocol with quantised delta snapshots over UDP with a sequence/ack layer,
  client prediction and reconciliation, entity interpolation, lag-compensated hit validation and anti-cheat checks.
- **Test harness**: scripted autoplay scenarios (`crates/co_game/scenarios/*.json`) that write screenshots and
  `metrics.jsonl`, used for QA sweeps and performance runs (`tools/qa`, `tools/perf`).

## Tech stack

- Rust, edition 2021, Cargo workspace of 11 crates (`crates/*`)
- Bevy 0.16 (game client `co_game`), glam 0.29, serde / serde_json
- `co_net` is pure Rust + std (no networking crate)

## Run it locally

Needs a Rust toolchain (`cargo`). From the repository root:

```bash
cargo run --release --bin combat_operation                 # mission 0, the training range
cargo run --release --bin combat_operation -- --mission 6  # any mission 0-10
cargo test --workspace
```

Command-line options (`crates/co_game/src/cli.rs`):

```
--mission N            mission to load (default 0)
--layout qwerty|azerty keyboard layout (default: detected)
--night                force night lighting
--width W --height H   window size (default 1600x900)
--vsync                enable vsync
--seed N               random seed (default 1)
--host PORT            run an authoritative server on this UDP port
--join IP:PORT         join a host as a remote player
--netsim LAT_MS,LOSS   simulated one-way latency and packet loss
--scenario NAME --shots DIR [--duration S] [--shot-every S] [--no-hud] [--stress N]
                       scripted autoplay that saves screenshots + metrics
```

## Controls (defaults, `crates/co_input/src/bindings.rs`)

| Action | Keyboard / mouse | Gamepad |
|---|---|---|
| Move | W A S D (physical positions: Z Q S D on AZERTY) | left stick |
| Look | mouse, or arrow keys | right stick |
| Fire / aim | left / right mouse button | right / left trigger |
| Sprint / sneak | Left Shift / Left Alt (or V) | left stick click / Select |
| Crouch / prone / jump | C (or Left Ctrl) / X / Space | East / D-pad down / South |
| Reload / interact | R / F | West / D-pad right |
| Lean left / right | Q / E | bumpers |
| Next / previous weapon | mouse wheel down / up | North (next) |
| Thermal / night vision | T / N | D-pad up / left |
| Swap shoulder | Tab or middle mouse button | right stick click |
| Pause / help | Escape / F1 | Start (pause) |

## Project structure

```
Cargo.toml          workspace (11 crates)
crates/
  co_core           shared types: bodies, calibres, events
  co_body           character archetypes, cloth, faces
  co_motion         gait, footsteps, pose fitting
  co_ballistics     projectiles and hit history
  co_destruction    debris and destructible props
  co_combat         health, loadouts, state of mind and stability
  co_ai             bot behaviour, light perception
  co_world          missions, map definitions, analysis
  co_input          actions, bindings, intents, settings
  co_net            multiplayer protocol, prediction, lag compensation
  co_game           the Bevy game (binary combat_operation): plugins, CLI, test harness, scenarios
docs/               design notes, per-wave briefs, jury reports, QA and perf reports
tools/              QA and performance scripts (Python)
artifacts/          measurement outputs from QA, perf and map runs
comms/              requests between development lanes
```

## How it is built

The game is developed by a swarm of AI agents with named roles (lanes such as MOTION, INK, NET, TACTICS), working in
waves. Each wave is scored by a jury; the briefs, verdicts and closure reports are kept in `docs/`.

## Links

- Project page: <https://maximilien-pelletier.vercel.app/en/combat-operation>
- State of mind design note: [`docs/design/STATE_OF_MIND.md`](docs/design/STATE_OF_MIND.md)

The workspace manifest declares `license = "MIT"`; no LICENSE file is committed yet.
