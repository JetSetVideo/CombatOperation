# CORE handoff (wave 5a)

## Step 0 — design (done)
- App flow = RE-EXEC. `combat_operation` (no launch flags) or `--menu` = MENU mode: DefaultPlugins + StatePlugin +
  `plugins::MenuPlugins` only (no level, no harness). A card click spawns `current_exe --mission N` (or `--range`)
  and exits. Mission mode = today's `GamePlugins` + new `progress::ProgressPlugin` (debrief -> progress.json ->
  "return to menu" re-exec `--menu`). `--scenario` = mission mode, never the menu, no progress write unless
  `CO_PROGRESS_DIR` is set.
- Range = level id 12 (`--range` == `--mission 12`), mission 11 = lair (CANON 11 entries).
- Stub levels 11/12 live in `maps::STUB_LEVEL_IDS` (not `LEVEL_IDS`, whose full-level tests need 6+ bots etc.).

## Next
- def.rs contracts, maps stubs, co_core robot ids, state.rs contracts, cli/main flow, menu, progress, docs.

## Step 1 — contracts + flow + menu + progress (done, builds, tour SUMMARY ok)
- Files: co_world def.rs (ambient_c, altitude_hint, phys_props/PhysPropDef/PropKind, entrances/EntranceDef, CANON 11,
  FINALE_MISSION_ID, RANGE_LEVEL_ID), maps/mod.rs (climate, STUB_LEVEL_IDS, l11_lair, l12_range, kit_d), kit.rs
  Kit::new (+5 lines), missions.rs (story 11 + tests), maps/tests.rs (+3 tests), co_core robot.rs, co_game cli.rs,
  main.rs, flow.rs, codex_data.rs, state.rs (wave5 module), plugins/{mod,menu,progress,codex,props,launcher,heat,
  entrances,robot,range}.rs, mission.rs write_status (+3 lines).
- Menu screenshot: `CO_PROGRESS_DIR=<dir> CO_MENU_SHOT=$PWD/artifacts/qa-wave5/CORE/menu_states.png ./target/debug/combat_operation --width 960 --height 540`
- Missions 11/12 load: `./target/debug/combat_operation --scenario tour --mission 11 --duration 3 --width 960 --height 540`

## Next
- Round trip: `CO_FLOW_TEST=<dir> CO_PROGRESS_DIR=<dir>/prog ./target/debug/combat_operation --width 960 --height 540`, poll <dir>/flow_done.json
- cargo test --workspace (background), CONTRACT.md

## Step 2 — gate (done)
- `cargo test --workspace`: 434 passed, 0 failed (421 + 13 new), EXIT=0.
- Tour smoke: SUMMARY line present (`./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540`).
- Round trips proven for mission 1, mission 11 and the range: artifacts/qa-wave5/CORE/roundtrip/ (menu.png,
  debrief*.png, menu_after.png, flow_done*.json, progress.json, run.log).
- Menu shots: artifacts/qa-wave5/CORE/menu_{empty,states,corrupt_save}.png. Stub frames m11_stub_tour.png, m12_range_stub_tour.png.
- docs/wave5/CONTRACT.md written (types, writers/readers, stubs, foreign-file edits, QA hooks, open questions).
- Nothing committed (parent commits).
