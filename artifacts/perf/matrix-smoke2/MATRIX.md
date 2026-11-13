# Perf matrix `smoke2` — scenario `perf_sweep`, runs/cond 1

Frame times in ms (harness `Time<Real>` delta, 30 boot frames excluded). `main_*_us` = main schedule CPU (First→Last); `render_p50_us` = render world extract→cleanup; `acquire` = up to end of ManageViews (drawable wait); `in2present` = intent sample → present() of the same frame; `others` = other game instances alive during the run (GPU contention).

| cond | level | p50 | p95 | p99 | max | over_16_8 | over_33 | main_p50_us | main_p95_us | render_p50_us | acquire_p50_us | in2present_p50_ms | in2present_p95_ms | fire2present_ms | unfocused | others | load1 | valid | top *_us p95 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| fastest_m0_day_s0_nohud | Proving Ground | 157.7 | 221.7 | 238.3 | 238.3 | 28 | 28 | 4892.0 | 40624.0 | 157640.0 | 2512.0 | 310.5 | 430.0 | - | 0 | 4 | 30.9 | False | input_sample_to_intent_us 11579, destruction_us 595, rig_update_us 114, ai_nav_rebuild_us 96 |

Clean conditions (no sibling game instance, GPU < 30 % before start, every run): 0/1. Frame times of non-clean conditions are NOT perf evidence.

Worst p95: **fastest_m0_day_s0_nohud** (Proving Ground) p95 221.7 ms, p99 238.3 ms, max 238.3 ms.
Fastest p50: **fastest_m0_day_s0_nohud** (Proving Ground) p50 157.7 ms.
