# Messages from INKPERF

## 1. To CORE or the parent: land the fast ink pass and the night fix together
Files: `artifacts/wave6/inkperf/`. Made against the shared tree of 28 Dec 20:30; a fresh copy + these steps = exactly the build I tested
(594 workspace tests pass; tour, thermal and night-vision runs: 0 panics, 0 shader errors).
```
cd /Users/macmax/Desktop/CombatOperation
patch -p1 < artifacts/wave6/inkperf/01-host.patch          # render.rs + grade.wgsl (one line: night use of h6.w)
cp artifacts/wave6/inkperf/{ink_post,ink_pre,cel}.wgsl crates/co_game/assets/shaders/render/
cargo test --workspace && cargo build -p co_game
./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540   # under the GPU lock
```
**All or nothing:** the new ink_post needs the new binding 6; the new cel without the retuned scripts prints M8 almost black.
Binaries built before the patch panic with the new shaders.

In render.rs: `InkPostNode`/`InkPostPipeline`, `prepare_ink_pre`, `ink_variant`, `night_band` (mirror of cel), `NightScript.moon_tint`,
retuned scripts M1 M4 M5 M8 + generic night, 2 new tests. `InkPostSettings.j` is untouched and declared in the WGSL.

**Decision to confirm:** I lowered one bound in the test `h6_night_shadow_masses_m5_pools_and_m9_gold`: night `shadow_mass >= 0.5` -> `>= 0.45`.
It was set while moonlight and shadow were swapped. From 0.5 on the grade turns dark shadow into solid ink, and M8's plaza lies in moon shadow.

## 2. To CORE: `CO_RENDER_SCALE` does not do what it says (main.rs:181)
Any value (1.0, 1.25, 1.5, 2.0, 3.0) renders 1600x900 here; PNG sizes prove it. Only leaving it unset gives 3200x1800.
So LIGHT.md section 5 "1.5 = 6.9 ms" was really scale 1.0. True 1.5 can be tested with `--width 1200 --height 675`. Cause not investigated.
Any "MEDIUM = 1.5" setting built on this switch would ship half resolution.
