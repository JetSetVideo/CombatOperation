# perf: prof_tour_head

`/Users/macmax/Desktop/CombatOperation/target/debug/combat_operation --scenario tour --shots /Users/macmax/Desktop/CombatOperation/artifacts/perf/prof_tour_head/run_0 --shot-every 0 --duration 8.0` env={}

| run | p50 | p95 | p99 | max | over_16_8 | over_33 | frames | main_p50_us | main_p95_us | gap_p50_us | render_p50_us | acquire_p50_us | prepare_p50_us | encode_p50_us | in2present_p50_ms | in2present_p95_ms | in2present_frames_p50 | fire2present_ms | focused | unfocused | occluded | load1 | others | gpu_pre | gpu_run | valid | rc |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 258.4 | 570.5 | 720.2 | 720.2 | 51 | 51 | 51 | 5385.0 | 95601.0 | 248391.0 | 258314.0 | 3131.0 | 2119.0 | 254913.0 | 521.4 | 1103.5 | 2.00 | 433.7 | 51 | 0 | 0 | 21.4 | 7 | 61.7 | 94.1 | False | 0 |
| 1 | 283.7 | 382.7 | 408.9 | 408.9 | 49 | 49 | 49 | 5858.0 | 83603.0 | 271049.0 | 283514.0 | 2980.0 | 2121.0 | 277849.0 | 566.6 | 711.6 | 2.00 | 497.5 | 49 | 0 | 0 | 17.6 | 7 | 93.7 | 92.9 | False | 0 |
| median | 271.1 | 476.6 | 564.6 | 564.6 | 50.0 | 50.0 | 50.0 | 5621.5 | 89602.0 | 259720.0 | 270914.0 | 3055.5 | 2120.0 | 266381.0 | 544.0 | 907.6 | 2.00 | 465.6 | 50.0 | 0.00 | 0.00 | 19.5 | 7.00 | 77.7 | 93.5 | 0.00 | 0.00 |

## `*_us` telemetry (mean over runs of per-run stats)

| counter | mean µs | p50 µs | p95 µs | max µs |
|---|---|---|---|---|
| input_sample_to_intent_us | 8414.0 | 1267.0 | 92431.0 | 136166.1 |
| ai_perception_us | 262.1 | 30.3 | 1611.7 | 6396.4 |
| ai_nav_plan_us | 221.2 | 0.0 | 1555.0 | 6180.6 |
| destruction_us | 86.8 | 63.4 | 224.6 | 735.5 |
| rig_update_us | 86.7 | 69.7 | 131.5 | 986.3 |
| motion2_anim_us | 67.8 | 33.9 | 162.1 | 329.9 |
| ai_nav_rebuild_us | 63.2 | 83.3 | 83.3 | 91.4 |
| input_system_us | 50.2 | 17.5 | 47.0 | 2897.8 |
| gear_us | 22.8 | 15.5 | 56.5 | 315.8 |
| combat_us | 21.8 | 19.6 | 35.2 | 77.7 |
| camera_us | 17.4 | 12.3 | 31.2 | 231.4 |
| destruction_sim_us | 10.8 | 3.7 | 30.7 | 249.9 |
| campaign_mission_us | 9.9 | 7.7 | 19.1 | 41.9 |
| ai_light_us | 6.4 | 5.8 | 12.7 | 16.0 |
