# perf: review_cam

`/Users/macmax/Desktop/CombatOperation/target/debug/combat_operation --scenario tour --shots /Users/macmax/Desktop/CombatOperation/artifacts/perf/review_cam/run_0 --shot-every 0 --duration 6.0` env={}

| run | p50 | p95 | p99 | max | over_16_8 | over_33 | frames | main_p50_us | main_p95_us | gap_p50_us | render_p50_us | acquire_p50_us | prepare_p50_us | encode_p50_us | in2present_p50_ms | in2present_p95_ms | in2present_frames_p50 | fire2present_ms | focused | unfocused | occluded | load1 | others | gpu_pre | gpu_run | valid | rc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 30.9 | 51.7 | 73.2 | 76.6 | 196 | 85 | 210 | 3642.0 | 16037.0 | 25754.0 | 30563.0 | 1447.0 | 1370.0 | 27136.0 | 60.7 | 93.6 | 2.00 | - | 210 | 0 | 0 | 5.29 | 1 | 99.7 | 100 | False | 0 |
| median | 30.9 | 51.7 | 73.2 | 76.6 | 196 | 85 | 210 | 3642.0 | 16037.0 | 25754.0 | 30563.0 | 1447.0 | 1370.0 | 27136.0 | 60.7 | 93.6 | 2.00 | 0 | 210 | 0 | 0 | 5.29 | 1 | 99.7 | 100 | False | 0 |

## `*_us` telemetry (mean over runs of per-run stats)

| counter | mean µs | p50 µs | p95 µs | max µs |
|---|---|---|---|---|
| input_sample_to_intent_us | 1547.4 | 267.4 | 774.5 | 89666.5 |
| destruction_us | 69.2 | 60.2 | 154.7 | 223.9 |
| rig_update_us | 57.0 | 49.3 | 113.4 | 181.0 |
| motion2_anim_us | 42.5 | 38.8 | 71.2 | 128.8 |
| ai_perception_us | 39.3 | 34.9 | 65.6 | 103.3 |
| input_system_us | 20.9 | 19.1 | 32.9 | 57.2 |
| combat_us | 20.4 | 18.3 | 33.7 | 64.6 |
| gear_us | 19.3 | 17.3 | 32.3 | 83.0 |
| camera_us | 14.9 | 13.9 | 26.7 | 40.0 |
| campaign_mission_us | 8.8 | 7.8 | 13.7 | 33.2 |
| ai_light_us | 7.5 | 6.3 | 15.5 | 32.9 |
| destruction_sim_us | 4.0 | 3.5 | 6.3 | 23.6 |
| ai_nav_plan_us | 0.4 | 0.0 | 0.0 | 58.4 |
| ai_nav_rebuild_us | 0.0 | 0.0 | 0.0 | 0.0 |
