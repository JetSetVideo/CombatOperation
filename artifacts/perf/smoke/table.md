# perf: smoke

`/Users/macmax/Desktop/CombatOperation/target/debug/combat_operation --scenario tour --shots /Users/macmax/Desktop/CombatOperation/artifacts/perf/smoke/run_0 --shot-every 0 --duration 5.0` env={}

| run | p50 | p95 | p99 | max | over_16_8 | over_33 | frames | main_p50_us | main_p95_us | gap_p50_us | render_p50_us | acquire_p50_us | prepare_p50_us | encode_p50_us | in2present_p50_ms | in2present_p95_ms | in2present_frames_p50 | fire2present_ms | focused | unfocused | occluded | load1 | others | rc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 46.0 | 73.5 | 83.2 | 94.4 | 118 | 94 | 126 | 2256.0 | 49974.0 | 38305.0 | 45793.0 | - | - | - | 83.8 | 122.2 | 2.00 | - | 48 | 78 | 0 | 5.17 | 3 | 0 |
| median | 46.0 | 73.5 | 83.2 | 94.4 | 118 | 94 | 126 | 2256.0 | 49974.0 | 38305.0 | 45793.0 | 0 | 0 | 0 | 83.8 | 122.2 | 2.00 | 0 | 48 | 78 | 0 | 5.17 | 3 | 0 |

## `*_us` telemetry (mean over runs of per-run stats)

| counter | mean µs | p50 µs | p95 µs | max µs |
|---|---|---|---|---|
| rig_update_us | 97.2 | 99.4 | 140.6 | 252.2 |
| destruction_us | 51.2 | 39.7 | 93.7 | 309.7 |
| ai_perception_us | 22.1 | 20.7 | 37.7 | 82.5 |
| combat_us | 13.9 | 13.2 | 22.5 | 33.2 |
| ai_light_us | 5.1 | 4.8 | 11.3 | 19.7 |
| destruction_sim_us | 2.9 | 2.6 | 5.6 | 30.5 |
