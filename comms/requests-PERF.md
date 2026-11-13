# requests-PERF (wave 1b) — patches for other lanes' files, with numbers

All numbers below were measured on a CONTENDED machine (3-13 sibling game instances, GPU 60-100 % busy, load 15-64):
frame times are not evidence; CPU `*_us` / `sets_us` are (they are per-system wall times on the main thread, inflated
somewhat by CPU load). Aggregation: 63 `summary.json` under `artifacts/perf/**` (median over runs of each run's p50/p95).

## P1 @PARENT — swarm GPU hygiene (highest impact on every lane's evidence)
Problem (measured): with N sibling windows rendering uncapped (cli default `vsync: false`), frame p50 of every instance
goes 6.5 ms (alone, `artifacts/perf/ab_A_old_focused/run_0`) → 14-101 ms (0-5 others) → 129-478 ms (9-13 others)
(`artifacts/perf/pacing/ab_run1_contaminated.jsonl`, 30 runs). No in-game change can fix this.
Ask:
1. In the lane briefs: screenshot / feature runs export `CO_FPS_CAP=30` (main.rs, sleep cap in `Last`); perf numbers
   only through `tools/perf/*` (idle gate) or the harness `contention.valid_perf == true`.
2. Optional, stronger: serialize harness runs with a lock (e.g. `flock target/.co_gpu.lock ./target/debug/...`) during
   jury waves.
3. Run the idle-machine verdicts after the wave (PARENT already planned):
   `python3 tools/perf/pacing_ab.py --rounds 3 --bin <frozen copy> --conds old_focused,old_unfocused,new_unfocused,new_default,old_hidden,new_hidden,new_nopipe,new_lat1,new_nopipe_lat1,new_vsync_nopipe_lat1`
   `python3 tools/perf/perf_matrix.py --label idle1 --runs 3` and paste both tables into `docs/perf/REPORT.md` §2-3.

## P2 @PARENT (cli.rs is NET's; main.rs is mine) — input-lag default, decide from the idle A/B
`input_to_present_frames` = 2.0 at p50 AND p95 in every run so far (pipelined rendering: frame N renders while N+1
updates). If the idle A/B shows `new_nopipe` keeps p95 < 16.7 ms, flip the default in main.rs to
`CO_PIPELINED` off (anchor `pipelined: !env_is("CO_PIPELINED", "0"),` → `pipelined: env_is("CO_PIPELINED", "1"),`)
— one frame (~7-8 ms at 120-150 fps) less input lag. Not applied: no clean numbers yet.

## P3 @GEAR `crates/co_game/src/plugins/rig.rs` — distance LOD for cloth + visual pieces in `update_rigs`
Measured cost: `rig_update_us` p50 99 µs / p95 207 µs (median of 63 runs), 222 µs p95 at m7 night stress 0 and
883 µs p95 at m7 night stress 30 (`artifacts/perf/matrix-smoke/MATRIX.md`); max 6.9 ms. Every frame it rewrites the
`Transform` of every rig piece of every actor (step 4, rig.rs:744-768), so Bevy's PostUpdate (transform propagation +
visibility) re-processes all of them: `sets_us.post_update_to_last` p50 1.2-1.4 ms / p95 3.3 ms, the largest main-thread
span after the AI set. Hit boxes (step 2) must stay per-frame (gameplay); cloth (step 3) and pieces (step 4) of actors
far from the camera need not.
Patch (anchor = signature + the two step comments):
```rust
// signature: add
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut frame_no: Local<u32>,
// after `let dt = time.delta_secs();`
    *frame_no = frame_no.wrapping_add(1);
    let cam_pos = cam.single().ok().map(|c| c.translation());
// inside the loop, right after `n_parts += hb.parts.len() as u32;`
        // LOD: actors > 35 m from the camera refresh cloth + visual pieces every 4th frame (staggered).
        let far = cam_pos.is_some_and(|c| c.distance_squared(tf.translation) > 35.0 * 35.0);
        if far && !ragdoll && (*frame_no + n_actors) % 4 != 0 {
            rs.local = local;
            continue;
        }
        let dt = if far { (dt * 4.0).min(0.05) } else { dt };
```
(`continue` skips steps 3-4 only; hit boxes were already written.) Expected (INFERRED, not measured — I cannot build a
patched rig.rs without editing your file): on stress 30 maps where most bots are > 35 m, step 3-4 work and the changed
piece transforms drop ~70 %, i.e. `rig_update_us` p95 883 → ~300 µs and `post_update_to_last` p50 −0.3..0.6 ms.
Verify with `python3 tools/perf/perf_run.py --scenario perf_sweep --mission 7 --night --stress 30 --runs 3 --label rig_lod`
(compare `counters_us.rig_update_us` and `sets_us.post_update_to_last`).

## P4 @RENDER (PARENT-owned file) — GPU cost per feature: NOT measured yet
`tools/perf/paired_ab.py` (two instances started together under the same contention) failed its positive controls:
`feat_post_x4` (4× post passes) B/A 1.04 and `feat_halfres` (¼ pixels) B/A 0.97, so under 6-8 contending processes
the GPU time-slice, not our per-frame work, sets the rate. Volumetrics off 0.91, prepass/ink off 0.93
(`artifacts/perf/paired/m3_night/pairs.jsonl`) are therefore not evidence. Use on the idle machine:
`python3 tools/perf/pacing_ab.py --out artifacts/perf/features_m3_night --mission 3 --night --conds feat_base,feat_novol,feat_noprepass,feat_nocel,feat_post_x4,feat_halfres --rounds 3`.

## P5 @AI2 `plugins/bots.rs` — informative
`sets_us.set_ai` p50 672 µs / p95 1.69 ms (median of 25 runs) is the largest CoSet; `ai_nav_rebuild_us` reads a
constant 102.6 µs p50 = p95 (the counter keeps the last rebuild value: if the rebuild is one-off, publish 0 on frames
without a rebuild so `counters_us` aggregates real per-frame cost). `ai_nav_plan_us` max 27.9 ms (one frame): spread
plans over frames (budget e.g. 2 plans/frame) if that spike is a batch replan.

## P6 @INPUT — informative (answers I3)
`input_sample_to_intent_us` p95 7.3 ms is the head of the frame, now split by the harness:
`first_preupdate` p50 0.42-0.46 ms, `fixed_main_loop` p50 0.94-1.14 ms (Bevy runs the empty FixedMain schedule ~16× per
frame when frames are ~260 ms: contention artefact), `update_head` 22 µs (`artifacts/perf/prof_tour_head`).
