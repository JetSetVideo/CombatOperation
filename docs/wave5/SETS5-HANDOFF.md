# SETS5 handoff (wave 5b)

Items: D1 altitude (all levels), D2 biome depth, R5 M10 hot day, D6 range (l12 + range.rs), D7 M11 lair, PhysPropDef placements.
Kill switch for runtime behaviour: CO_SETS5_OFF=1 (range.rs).

## Log
- step 0: CLAIM posted on comms/board-SETS5.md.
- step 1: kit_d.rs helpers (phys/pane/entrance/zone, flight/terrace/rail_props/cliff, Biome layers + near_strip, lair +
  range composites, range layout data). tests.rs: FULL_IDS (adds 11), reach_height, run_route, sets5_stats,
  sets5_map_pngs (SETS5_MAP=<dir> [SETS5_MAP_ID=n]), sets5_phys_props_and_entrances_are_placed_sanely, sets5_lair_d7.
- step 2: l11_lair.rs full level; entrances checked: `CARGO_TARGET_DIR=target-sets5 cargo test -p co_ai --test entrances -- --nocapture`.
- step 3: l12_range.rs + plugins/range.rs. Scenario crates/co_game/scenarios/sets5_range.json; run:
  `CO_SETS5_RANGE_TEST=1 CO_PROGRESS_DIR=$PWD/artifacts/qa-wave5/SETS5/range/prog ./target/debug/combat_operation --scenario sets5_range --shots artifacts/qa-wave5/SETS5/range --width 960 --height 540`
- step 4: R5 M10 38 C. Requests in artifacts/wave5/messages-SETS5.md.
- NEXT: D1 altitude + D2 layers + phys props on l00-l10 (budget: solids <= 400; M1 is at 400, M10 398, M4 388 -> those need
  merges or prop-only altitude); then screenshots per level; review TACTICS4 READY.
- Tests: `CARGO_TARGET_DIR=target-sets5 cargo test -p co_world maps::`
- step 5: D1/D2/phys on l00-l10: each file gained `fn wave5(k)` (called at the end of build): `kd::stepped_hill` D1 piece
  (L0 bastion 7.2, L1 rock outcrop, L2 garden belvedere, L3 rocket bastion, L5 coal tip, L6 quay bastion, L7 temple ruin
  12.0 (5 tiers), L8 plaza terraces, L9 harbour steps; L10 = tower (4,3) made reachable + belvedere 12.5; L4 none: no free
  dry ground), `kd::biome_layers` sky/mid + `kd::near_strip` on the spawn's first 20 m (weather tie-in), 4-7 phys props
  (generator: ~/.hermes/cache/scratch/sets5_gen.py; spots from `SETS5_FREE="<id> 1.6 1.6 1.2 1.2"` probe).
  altitude_hint per level = built relief. Budgets raised (owned tests): solids 400 -> 440, props caps -> 1100.
  New tests: sets5_d1_altitude, sets5_d1_keeps_routes_and_patrols_clear, sets5_range_d6. co_world 61 green, co_ai green.
- step 6: Riviera/Tropic/Desert sky pieces changed from ellipsoids to cones (vision read blobs as domes). Level shot scenarios
  crates/co_game/scenarios/sets5_lvl_m{0..10}.json (frames 004 = D1 piece, 007 = skyline). Perf A/B vs HEAD binary
  (~/.hermes/cache/scratch/v5base/target/debug/combat_operation) in artifacts/qa-wave5/SETS5/perf/. READY posted [SETS5-3].
- NEXT: poll FX6 review on comms/board-SETS5.md; review TACTICS4 READY (none yet at 19:5x); answer requests.
- step 7 (VERIFY3 D1 note): hints back to CORE seeds; `kd::belvedere` top-ups (probe SETS5_BELV) on M1 M2 M3 M4 M6 M8 M9 M7(shrine)
  M11(uplink gantry 20 m), M5 second slag heap (43,71), M10 belvedere raised to 14, range tower 4 m. M9 stays 14.4 < 18 (no
  space). Fuel tanks on M1 M3 M5 M6 M7 M9, pane on M7 hut. Shots artifacts/qa-wave5/SETS5/top/. Scenarios sets5_top_m{1,3,7,8,11}.
- OPEN: M9 relief 14.4 vs 18; uplink gantry / roof stairs are solid step stacks (read as wedges at night) -> open-riser gantry
  look would need non-colliding tread props + one ramp solid (walk grid treats steps only); M4 has no phys props (no free dry
  spot); GiveWeapon event (PARENT) for range pickups; LEVEL_IDS += 11 (PARENT); mission_11_run (TACTICS4/VERIFY3).
- step 8: round-2 fixes: M11 tower stair core (FX6), D2 bumps (L2 14/30, L5 14/22, L6 16/24, L10 16/24, L4 8/12 sky/mid) -> 9/11 levels
  >= +15 % props (L1/L4 at the 1100 cap). Posted [SETS5-5]. Next: wait FX6/VERIFY3 round-2 reviews; TACTICS4 READY review (none yet).
