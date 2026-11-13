# perf: ab_A_old_focused

`artifacts/perf/bin/co_2257 --scenario tour --shots /Users/macmax/Desktop/CombatOperation/artifacts/perf/ab_A_old_focused/run_0 --shot-every 0 --duration 8.0` env={'CO_UPDATE': 'game', 'CO_APPNAP': '1', 'CO_FOCUS': '0'}

| run | p50 | p95 | p99 | max | over_16_8 | over_33 | frames | main_p50_us | main_p95_us | gap_p50_us | render_p50_us | acquire_p50_us | prepare_p50_us | encode_p50_us | in2present_p50_ms | in2present_p95_ms | in2present_frames_p50 | fire2present_ms | focused | unfocused | occluded | load1 | others | rc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 6.52 | 8.89 | 12.6 | 74.4 | 5 | 5 | 1237 | 1392.0 | 5303.0 | 5038.0 | 6405.0 | - | - | - | 12.2 | 15.7 | 2.00 | 12.4 | 1237 | 0 | 0 | 5.95 | 2 | 0 |
| 1 | 8.94 | 26.5 | 56.2 | 102.2 | 232 | 17 | 645 | 1785.0 | 8298.0 | 7383.0 | 6110.0 | - | - | - | 11.5 | 28.9 | 2.00 | 5.31 | 314 | 331 | 0 | 6.45 | 2 | 0 |
| 2 | 27.8 | 61.1 | 81.9 | 143.8 | 231 | 107 | 278 | 2053.0 | 14873.0 | 21486.0 | 26828.0 | - | - | - | 51.9 | 97.7 | 2.00 | 36.3 | 0 | 278 | 0 | 7.23 | 3 | 0 |
| median | 8.94 | 26.5 | 56.2 | 102.2 | 231 | 17 | 645 | 1785.0 | 8298.0 | 7383.0 | 6405.0 | 0 | 0 | 0 | 12.2 | 28.9 | 2.00 | 12.4 | 314 | 278 | 0 | 6.45 | 2 | 0 |

## `*_us` telemetry (mean over runs of per-run stats)

| counter | mean µs | p50 µs | p95 µs | max µs |
|---|---|---|---|---|
| destruction_us | 51.8 | 35.3 | 84.6 | 4997.0 |
| rig_update_us | 50.5 | 48.0 | 85.2 | 488.1 |
| ai_perception_us | 26.4 | 21.8 | 44.7 | 1629.3 |
| combat_us | 14.9 | 13.8 | 23.7 | 56.3 |
| ai_light_us | 5.6 | 5.2 | 8.6 | 55.6 |
| destruction_sim_us | 3.9 | 2.7 | 9.1 | 54.9 |
