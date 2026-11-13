# perf: prof_m3_night_s30

`/Users/macmax/Desktop/CombatOperation/target/debug/combat_operation --scenario perf_sweep --shots /Users/macmax/Desktop/CombatOperation/artifacts/perf/prof_m3_night_s30/run_0 --shot-every 0 --mission 3 --night --stress 30` env={}

| run | p50 | p95 | p99 | max | over_16_8 | over_33 | frames | main_p50_us | main_p95_us | gap_p50_us | render_p50_us | acquire_p50_us | prepare_p50_us | encode_p50_us | in2present_p50_ms | in2present_p95_ms | in2present_frames_p50 | fire2present_ms | focused | unfocused | occluded | load1 | others | gpu_pre | gpu_run | rc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 125.7 | 193.3 | 265.2 | 273.5 | 94 | 94 | 94 | 4313.0 | 8934.0 | 120636.0 | 125613.0 | 2120.0 | 1673.0 | 121760.0 | 248.7 | 379.5 | 2.00 | 353.2 | 94 | 0 | 0 | 20.8 | 8 | 83.7 | 93.2 | 0 |
| median | 125.7 | 193.3 | 265.2 | 273.5 | 94 | 94 | 94 | 4313.0 | 8934.0 | 120636.0 | 125613.0 | 2120.0 | 1673.0 | 121760.0 | 248.7 | 379.5 | 2.00 | 353.2 | 94 | 0 | 0 | 20.8 | 8 | 83.7 | 93.2 | 0 |

## `*_us` telemetry (mean over runs of per-run stats)

| counter | mean µs | p50 µs | p95 µs | max µs |
|---|---|---|---|---|
| input_sample_to_intent_us | 1617.1 | 621.8 | 1982.8 | 80435.8 |
| ai_nav_rebuild_us | 245.2 | 245.2 | 245.2 | 245.2 |
| motion2_anim_us | 174.4 | 155.1 | 254.2 | 571.4 |
| rig_update_us | 154.9 | 136.3 | 203.0 | 603.9 |
| ai_perception_us | 91.2 | 30.4 | 187.5 | 2617.1 |
| destruction_us | 68.5 | 56.0 | 129.8 | 320.2 |
| ai_nav_plan_us | 53.0 | 0.0 | 101.1 | 2358.5 |
| ai_light_us | 38.7 | 33.8 | 80.5 | 96.2 |
| gear_us | 37.2 | 27.3 | 57.3 | 493.6 |
| combat_us | 25.3 | 21.7 | 41.8 | 112.8 |
| input_system_us | 18.8 | 14.9 | 42.0 | 84.6 |
| camera_us | 15.9 | 11.9 | 26.3 | 154.6 |
| campaign_mission_us | 7.9 | 7.1 | 10.6 | 26.3 |
| destruction_sim_us | 3.9 | 3.0 | 6.1 | 44.2 |
