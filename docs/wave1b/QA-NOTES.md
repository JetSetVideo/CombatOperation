# QA — wave 1b notes (Testers A/B/C + Data analyst)

QA writes no game code. Everything here is tooling, scenarios, evidence and bug files.

## Tools (`tools/qa/`, python3 stdlib + macOS `sips`)
| tool | what | example |
|---|---|---|
| `collect.py` | walks `artifacts/shots/**/metrics.jsonl` + `summary.json` -> `artifacts/qa/dashboard.{md,json}`: per-scenario p50/p95/>33 ms (noisy runs excluded), every `*_us` / `*_cpu_ms` cost counter (PERF `counters_us` preferred), gameplay counters (hit_<Part>, kills, penetrations, awareness, scores), w1 vs w1b regression table, 10 worst frames, newest runs with load | `python3 tools/qa/collect.py` |
| `sheet.py` | N PNGs -> one labelled grid PNG (sips -> BMP -> pure-python PNG writer, 5x7 bitmap font; caption = run/png + t, label, window p50/max) | `python3 tools/qa/sheet.py out.png --dir <shots> --cols 4 --width 560 --title T` |
| `matrix.py` | regression matrix runner: rebuild (aborts on red build), run scenarios, store `run.log` (stdout+stderr), `artifacts/qa/runs.jsonl` (scenario, args, env, rc, wall, uptime load, other instances), then `collect.py` | `python3 tools/qa/matrix.py --tag cp1 --set all --rep 2 [--extra "--no-hud"] [--env CO_BAL_DEBUG=1]` |
| `gen_scenarios.py` | writes every `qa_play_*` / `qa_part_*` scenario (routes documented against `l00_proving.rs`) | `python3 tools/qa/gen_scenarios.py` |
| `parts.py` | aimed part vs `[bal] BodyHit` part per player round (needs `CO_BAL_DEBUG=1`; rounds grouped by the `player_shots` counter at each `after <part>` shot) | `python3 tools/qa/parts.py <shots_dir>` |
| `trace.py` | one line per shot: label, pos, hp, stance/gait, weapon, spread + counters that changed | `python3 tools/qa/trace.py <shots_dir>` |
| `pxstat.py` | mean luma / sd / % crushed black / % clipped white for a frame or a full-res region (the number paired with a vision read) | `python3 tools/qa/pxstat.py a.png --region 1000,500,2200,1300` |

## Scenarios (`crates/co_game/scenarios/qa_*.json`, all generated)
- `qa_play_parts_{5m,20m,60m}`: 4 aimed rounds (hand, leg, chest, head) at the static guard bot1 (-14,0,-22) through the door; `god`.
- `qa_part_{5m,20m,60m}_{hand,leg,chest,head}`: ONE round per run at an unalerted bot (run with `CO_AI_PASSIVE=1 CO_BAL_DEBUG=1`).
- `qa_play_switch_spam`, `qa_play_switch_queue` (BUG-001), `qa_play_walls` (jump into walls, crouch/jump under the 3.2 m roof),
  `qa_play_water_trough` (map 0), `qa_play_water_harbour` (map 4: 1.5 m quay drop into 0.8 m water, climb back),
  `qa_play_sprint_fire`, `qa_play_regen` (3 expose/hide cycles), `qa_play_stealth_{day,night}` (8-point 7.5 m ring around bot1).
- Harness slot index is 0-based (BUG-002): `"slot": 2` = third loadout weapon.

## Rules learnt (for every lane)
- Frame time under swarm load is noise: load average 15-20 with 6-9 game instances; harness prints a contention WARNING. Use `*_us`.
- `hit_<Part>` / `body_hits` mix victims and double count (BUG-003): use `CO_BAL_DEBUG=1` logs + `tools/qa/parts.py`.
- Timed `goto` routes without `wait` cut corners; with `wait` they still break while BUG-006 is open (real vs virtual clock).
- Vision reads on contact sheets over-report defects (claimed "black frames" were mean luma 72-84, black 0 %): confirm each with
  `pxstat.py` and a full-res `region=` close-up before filing.
