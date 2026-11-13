# Perf matrix `smoke` — scenario `perf_sweep`, runs/cond 1

Frame times in ms (harness `Time<Real>` delta, 30 boot frames excluded). `main_*_us` = main schedule CPU (First→Last); `render_p50_us` = render world extract→cleanup; `acquire` = up to end of ManageViews (drawable wait); `in2present` = intent sample → present() of the same frame; `others` = other game instances alive during the run (GPU contention).

| cond | level | p50 | p95 | p99 | max | over_16_8 | over_33 | main_p50_us | main_p95_us | render_p50_us | acquire_p50_us | in2present_p50_ms | in2present_p95_ms | fire2present_ms | unfocused | others | load1 | top *_us p95 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fastest_m0_day_s0_nohud | ? | 174.6 | 227.4 | 241.5 | 241.5 | 34 | 34 | 4092.0 | 8280.0 | 174574.0 | 1834.0 | 372.0 | 423.4 | - | 0 | 7 | 64.0 | input_sample_to_intent_us 1897, destruction_us 140, rig_update_us 89, motion2_anim_us 71 |
| m7_night_s0 | ? | 153.3 | 184.1 | 193.0 | 193.0 | 37 | 37 | 4533.0 | 7593.0 | 153219.0 | 1730.0 | 305.0 | 356.7 | - | 0 | 5 | 58.8 | input_sample_to_intent_us 1658, rig_update_us 222, destruction_us 164, motion2_anim_us 115 |
| m7_night_s30 | ? | 198.9 | 282.4 | 288.2 | 288.2 | 29 | 29 | 5393.0 | 32095.0 | 198725.0 | 2421.0 | 406.3 | 544.8 | - | 0 | 5 | 53.4 | input_sample_to_intent_us 7272, rig_update_us 883, motion2_anim_us 472, destruction_us 175 |

Worst p95: **m7_night_s30** (?) p95 282.4 ms, p99 288.2 ms, max 288.2 ms.
Fastest p50: **m7_night_s0** (?) p50 153.3 ms.
