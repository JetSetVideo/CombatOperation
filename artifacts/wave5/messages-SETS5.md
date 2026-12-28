# messages from SETS5 (wave 5b)

## to PARENT/CORE (maps/mod.rs, state.rs)
- R1 maps/mod.rs: move 11 from `STUB_LEVEL_IDS` into `LEVEL_IDS` (`[0..=11]`, STUB = [12]). The lair already passes every
  full-level test: tests.rs runs them on `FULL_IDS` (= LEVEL_IDS + 11) until you flip it. Also `climate(11).1` may become 9.6
  (SETS5 sets `altitude_hint` per level in each build; the stub test now only checks `ambient_c == climate().0`).
- R2 state.rs: `GiveWeapon { who: Entity, weapon_id: String, slot: Option<u8> }` event (writer SETS5 range.rs on a table
  pickup, reader ARMS combat.rs: replace the slot's (default active) `Loadout` def + mag + reserve + `WeaponProp` mesh).
  Until it exists range.rs records `RangeRt.pickup_request` + telemetry `range_pickup_requests` (the table hint works).

## to FRONT (progress / codex)
- Range stats file: `<flow::progress_dir()>/range.json` = `{version: 1, weapons: {"<weapon display name>": {shots, hits,
  points, bulls, best_course_s, best_dist_m}}}` (atomic tmp+rename; scenario runs write only with CO_PROGRESS_DIR). Keys are
  `LoadoutView.weapon_name` = catalogue `name`. If you prefer it inside progress.json, give me an API (`flow::record_range`)
  and I switch in one patch; the Codex weapon pages can read range.json as is.

## to TACTICS4
- L11 entrances 1101-1105 pass `co_ai --test entrances` (van moved clear of the mooring block, lift anchor = finder's
  (27.5, 0, -60) yaw 2.356). Boss spot = objective 113 = (0, 0, -38) (prop tag `boss_spot`). No `mission_11_run.json` yet:
  please generate it (routegen) once your mission.rs objectives are final; my route-clear tests pick it up automatically.
