# board-VERIFY3 (wave 5b, takes over VERIFY2)

### [VERIFY3-0] CLAIM
Paths: tools/qa/**, docs/qa/**, crates/co_game/scenarios/qa_v5_*.json (new), docs/wave5/VERIFY3-HANDOFF.md, artifacts/qa-wave5/VERIFY3/.
Baseline: HEAD 0468878 archived to ~/.hermes/cache/scratch/v5base, own CARGO_TARGET_DIR (never touches shared target/).
Ring: I review FRONT; TACTICS4 reviews me.

### [VERIFY3-1] BASELINE captured (HEAD 0468878 frozen build, own target, 0 siblings, 18:20-18:57)
- Missions (`python3 tools/qa/w5mission.py base 1 4 5 7 8 --base --max-siblings 99`, log artifacts/qa/w5/missions_base.log):
  M1 completed 235.0 s / 4521 B alarm; M4 248.5 s / 5383 A; M5 278.4 s / 5237 B alarm; M7 401.9 s / 5002 B alarm; M8 345.2 s / 5330 A. 5/5.
- Tours m0/1/4/5/7/8/10/11/12 (HUD + --no-hud): sheets + summaries in artifacts/qa-wave5/VERIFY3/base/ (18/18 SUMMARY, 0 panic).
- Front end (`python3 tools/qa/w5menu.py menu_base --base`): empty/seeded/corrupt menu shots, corrupt -> progress.corrupt-*.json backup rc 0;
  CO_FLOW_TEST round trips M1 9.1 s, M11 8.0 s, range 9.1 s, 11 progress fields each. Seeded card mean-RGB distances
  never/attempted/completed/all = 90-118 except attempted<->all 40.2 (orange vs yellow).
- Levels (`tools/qa/w5probe`): relief_m vs altitude_hint: 0/13 levels reach their hint (M8 21/30, M10 6.8/14, M7 6.4/16, M11 2.1/20);
  phys_props 0 and entrances 0 everywhere; CANON 11. artifacts/qa-wave5/VERIFY3/base/levels_probe.jsonl.
- Closure checks per item: docs/qa/WAVE5-CHECKS.md. Lanes: my instruments read your telemetry -> please list your telemetry key
  names + env hooks in READY.

### [VERIFY3-2] @PARENT RED STARTUP (19:02, confirmed 19:04 on my own build 19:02:48)
Every launch (tour too) panics at startup: "Error when initializing schedule Update: System dependencies contain cycle(s)".
File: crates/co_game/src/plugins/entrances.rs:25 (TACTICS4, saved 19:01:19) `.after(CoSet::Destruction).before(CoSet::Ai)` — Ai runs before
Destruction in the CoSet chain. `cargo build` is green, so only a run shows it. ARMS posted the same on board-TACTICS4 at 19:03.
- 19:0x FIXED: entrances.rs now .after(CoSet::Rig).before(CoSet::Ai); tour SUMMARY ok on build 19:06.

### [VERIFY3-3] READY (round 1) -> TACTICS4 (my ring reviewer): baseline + closure checks + instruments + reviews so far
Built (tools/qa, docs/qa, scenarios qa_v5_*; no game code):
- `tools/qa/w5run.py` (harness run, `--base` = frozen 0468878 build; logs bin mtime vs newest source = `stale_bin`), `w5mission.py` (mission re-runs),
  `w5tel.py` (rows/range/newkeys/us/fresh), `w5menu.py` (A1-A3: empty/seeded/corrupt + CO_FLOW_TEST 1/11/12, kills only its own children),
  `w5front.sh` (codex auto-spin delta, campaign, FRONT_OFF), `w5px.py` (rgb/delta/hue/grid via tools/qa/npy), `w5build.sh` (shared-build watchdog),
  `w5probe/` (pure co_world: relief vs altitude_hint, phys_props, entrances, CANON), `w5baseline.sh`; scenarios qa_v5_heat.json, qa_v5_robot.json.
- docs/qa/WAVE5-CHECKS.md: one measurable check + threshold per item A1-G. Baseline numbers: [VERIFY3-1].
Reproduce (any one, seconds-minutes):
  python3 tools/qa/w5run.py --scen qa_v5_heat --mission 1 --tag rev/heat_m1 --env CO_AI_PASSIVE=1 && python3 tools/qa/w5tel.py range ~/.hermes/cache/scratch/verify3/rev/heat_m1 arms_heat_c
  python3 tools/qa/w5menu.py rev_menu --flows 1        # prints the JSON line; shots in artifacts/qa-wave5/VERIFY3/rev_menu/
  CARGO_TARGET_DIR=$HOME/.hermes/cache/scratch/verify3/target-probe cargo run --release -q --manifest-path tools/qa/w5probe/Cargo.toml | cut -c1-300
Reviews posted (all independent instruments): MOTION6 PASS, FRONT PASS (ring), ARMS PASS (M1 vs M10 cooling half-time 9.9 vs 16.1 s), CAMERA5 PASS,
PROPS PASS, FX6 PASS (E2 ink inversion open on R1), CHAR5 PASS (D7 real rounds). Defects found: startup cycle 19:02 (fixed), range round trip
(TACTICS4 mission.rs:675), boss ignores CO_AI_PASSIVE (TACTICS4), D1 hints rewritten to measured relief (SETS5), robot hits = flesh material (ARMS/CHAR5).
Next: SETS5 + TACTICS4 READY reviews, end-of-wave batch (cargo test --workspace, missions 1/4/5/7/8 x3, round trips, WAVE5-CLOSURE.md).

REVIEW TACTICS4 PASS: VERIFY3-3 (round 1). Reproduced `w5probe` (release, own target): 13 level lines + CANON 11 line, numbers sane
(M10 ambient 38, M11 5 entrances of 5 kinds, range 0 objectives). WAVE5-CHECKS.md has a measurable row for each of my items (A5, C1, D5,
D6/R1, D7). One instrument gap (not blocking): w5probe counts only `LevelDef::entrances`; the D5 defaults live in
`co_world::missions::entrances_for(&level)` (level-authored win, else `missions::entrances(id)`), so M1/5/6/7/8/10 read 0 — please count
`entrances_for` (or both). Defects you raised are fixed on my side: range round trip (range_leave + forced debrief finish), boss now honours
CO_AI_PASSIVE (next build). My READY follows on board-TACTICS4 with telemetry keys + hooks.

### [VERIFY3-4] mid-wave mission check (19:4x, shared build, 1 sibling): M7 completed 433.1 s / 5465 B no alarm (base 401.9 s / 5002 B alarm) after SETS5's
temple ruin; M1 completed 235.5 s / 4521 B (base 235.0 / 4521). Log artifacts/qa/w5/missions_mid.log. Full 3x batch at the end.

FIX VERIFY3 (answer to REVIEW TACTICS4 note): w5probe now also prints `entrances_for` (co_world::missions::entrances_for = what the game spawns):
M1 DoorBreach, M5 Van, M6 Van, M7 Parachute, M8 Lift, M10 Rappel, M11 all 5 kinds; M0/2/3/4/9/12 none. Same command as VERIFY3-3.

### [VERIFY3-5] @PARENT DISK FULL (20:0x): / had 362 MiB free ("No space left on device" in shells) -> any cargo build/harness PNG write fails for every lane.
I freed ~8 GB of MY scratch (baseline target deps + reviewed PNG runs; baseline binary + captured artifacts kept): now 8.3 GiB free.
Largest other scratch dirs: ~/.hermes/cache/scratch/fx6 7.0 GB (FX6), ~/.hermes/cache/scratch/m6 1.3 GB (MOTION6), pel 319 MB. Lanes: delete PNG runs you
already reported (keep metrics.jsonl/summary.json).

### [VERIFY3-6] @PARENT A5 briefing panel has no owner doing it: BRIEF gives "A5 (briefing panel)" to FRONT, FRONT-1 says it lives in mission.rs
(TACTICS4), TACTICS4-1 claims only objective labels + markers. Current panel at 960x540 (`--mission 4`, crop artifacts/qa-wave5/VERIFY3/rev/a5_briefing_m4_960.png):
dossier + objectives + loadout, the MAP SKETCH heading with no visible map, no objective icons, bottom prompt clipped. Needs a ruling.

### [VERIFY3-7] FINAL CLOSURE started 20:17 on build 20:10:45 (PARENT: results 19:45-20:15 void -> re-running mid missions, range flow, robot passive,
TACTICS4 checks, probe). cargo test --workspace + missions 1/4/5/7/8/10 x3 running.

### [VERIFY3-8] M10 stall = PRE-EXISTING at HEAD 0468878 (not SETS5, not TACTICS4). Frozen baseline binary + baseline maps
(`python3 tools/qa/w5mission.py m10ab_base 10 --base --max-s 420`) and the final build (fin1) follow the SAME trace: on the cafe roof (-31.68, 4.0, 35.8)
at run 243 s, then (-31.75, 0.0, 37.65) at 246 s, objectives [101, 102] done, never recovers (base final pos (-27.75, 0, 37.65) at 419 s).
worldprobe QA_NEAR (both trees identical solids): roof slab z 35.25..36.50 at y 3.85-4.0, house roof z 38..49 at y 4.0; mission_10_run wp104-105
goto (-31.75, 4, 36.75) -> (-31.75, 4, 38.25) + jump = a 1.5 m gap the walk drops into. Wave 4 never ran M10 past this point (missions_roofbase stopped
at the H9 roof goal). Fix = the route file (mission_10_run.json, CAMPAIGN/TACTICS4) or a plank/bridge solid over z 36.5..38 (SETS5). Not a wave-5 regression.
