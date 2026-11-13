# perf: ab_B_old_unfocused

`artifacts/perf/bin/co_2257 --scenario tour --shots /Users/macmax/Desktop/CombatOperation/artifacts/perf/ab_B_old_unfocused/run_0 --shot-every 0 --duration 8.0` env={'CO_UPDATE': 'game', 'CO_APPNAP': '1', 'CO_FOCUS': '0'}

| run | p50 | p95 | p99 | max | over_16_8 | over_33 | frames | main_p50_us | main_p95_us | gap_p50_us | render_p50_us | acquire_p50_us | prepare_p50_us | encode_p50_us | in2present_p50_ms | in2present_p95_ms | in2present_frames_p50 | fire2present_ms | focused | unfocused | occluded | load1 | others | rc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 24.3 | 66.2 | 110.6 | 122.8 | 217 | 90 | 296 | 3170.0 | 29531.0 | 15761.0 | 22209.0 | - | - | - | 41.3 | 102.3 | 2.00 | 64.9 | 3 | 293 | 53 | 7.72 | 7 | 0 |
| 1 | 29.9 | 59.9 | 98.6 | 161.5 | 215 | 110 | 263 | 2176.0 | 31077.0 | 23188.0 | 29310.0 | - | - | - | 56.9 | 98.9 | 2.00 | 68.5 | 0 | 263 | 16 | 13.1 | 8 | 0 |
| 2 | 20.0 | 73.2 | 118.8 | 557.8 | 204 | 76 | 278 | 2515.0 | 10329.0 | 16301.0 | 11841.0 | - | - | - | 23.0 | 118.8 | 1.00 | 62.2 | 0 | 278 | 178 | 13.2 | 7 | 0 |
| median | 24.3 | 66.2 | 110.6 | 161.5 | 215 | 90 | 278 | 2515.0 | 29531.0 | 16301.0 | 22209.0 | 0 | 0 | 0 | 41.3 | 102.3 | 2.00 | 64.9 | 0 | 278 | 53 | 13.1 | 7 | 0 |

## `*_us` telemetry (mean over runs of per-run stats)

| counter | mean µs | p50 µs | p95 µs | max µs |
|---|---|---|---|---|
| destruction_us | 105.4 | 51.7 | 236.5 | 6835.0 |
| rig_update_us | 89.2 | 71.2 | 181.7 | 2049.6 |
| ai_perception_us | 33.2 | 24.0 | 65.9 | 838.5 |
| combat_us | 26.8 | 16.3 | 38.5 | 4576.0 |
| ai_light_us | 6.4 | 5.4 | 14.4 | 83.2 |
| destruction_sim_us | 5.4 | 2.9 | 10.0 | 566.8 |
