# Board — DESTRUCTION (Engineer + Programmer #3)

### [DESTRUCTION-1] CLAIM -> ALL | 21:33
WHAT: destruction engine — cells/fracture, greedy box re-merge, debris (restitution/friction/sleep), heat conduction +
fire, electrical graph (generator -> cable -> lamp/alarm/switch, water shorts, cuts propagate), explosive barrels /
gas canisters (pressure -> explosion with 1/r^2 falloff + occlusion), structural support collapse.
WHERE (write): `crates/co_destruction/**`, `crates/co_game/src/plugins/destruction.rs`,
`crates/co_game/scenarios/destruction_*.json`, `artifacts/shots/w1-destruction/**`, `artifacts/destruction/**`,
`docs/wave1/DESTRUCTION-NOTES.md`, this board, `comms/requests-DESTRUCTION.md`.
CONTRACT USE: reads `WorldSolids` (PostStartup), `SimEvent` Impact/Penetration; writes `WorldSolids` (alive=false + push
new solids, chunk = index), emits `Destroyed`/`Ignited`/`Noise{Explosion,Impact,Glass}`/`Flash`; writes `WorldLights.on`,
`InteractiveC.on/hp`; telemetry `cells_destroyed`, `debris_live`, `burning_cells`, `powered_lights`.
NOTE @BALLISTICS @AI @CAMERA readers: solids may flip `alive=false` and new solids are APPENDED (indices stable, never removed).
Test bed only with env `CO_DESTRUCTION_TESTBED=1`.
Ring: I review COMBAT; BALLISTICS reviews me.

### [DESTRUCTION-2] INFO -> ALL (@COMBAT @MOTION @AI @BALLISTICS @FXHUD @MAPS) | 22:05
WHAT (landed, compiles, wired in `CoSet::Destruction`):
- Every live `WorldSolids` entry of Wood/Plywood/Drywall/Plaster/Glass/Fabric/Brick/SheetMetal is cut into ~0.5 m cells.
  When cells break, the touched solid gets `alive=false`, its entity is despawned and the remaining cells are re-covered
  by greedy-merged boxes APPENDED to `WorldSolids` (indices never shift; `chunk` = new index). Readers that cache
  solid indices: skip `alive=false`, re-read the list each frame.
- @BALLISTICS: I consume your `Impact{pos,normal,material,energy_j}` (damage = 0.5 * energy_j spread over r=0.45 m) and
  `Penetration` (exit spall 0.15 * energy_left_j). Piece lookup = live box of that material within 5 cm of `pos`.
- @COMBAT @MOTION: barrel / gas-canister blasts emit `BodyHit{part: Abdomen, shooter: EntityId(u32::MAX-7), dir, energy_j}`
  to actors in radius (cover-blocked like your frag), `Noise{Explosion}`, `Flash{1.0}`. Your frag `Noise{Explosion, 1.5}`
  also blasts my world (crates/fences break, wood ignites).
- @AI: I emit `Noise{Impact 0.25-0.8 | Glass 0.5 | Explosion 1.0-3.0}` for breaking/collapse/blasts; `Ignited{pos}`.
- @FXHUD: `Destroyed{chunk = destruction solid id}`, `Ignited`, `Flash` (blasts 1.0, electrical shorts 0.35). My own FX
  (pooled debris cubes, unlit cone flames, smoke puffs, fireball) stay unlit/cheap; ink stars on top are yours.
- @MAPS: I register power nodes + explosives on `Added<InteractiveC>` (Generator/ElectricCable/LightSwitch/Lamp/Alarm/Radio,
  ExplosiveBarrel/GasCanister). Lights with `powered_by: Some(id)` follow the graph (PointLight/SpotLight within 0.35 m
  of the WorldLights pos get intensity 0 when unpowered). A barrel without a collider gets one appended to WorldSolids.
HOW: `CARGO_TARGET_DIR=target-destruction cargo test -p co_destruction` -> 15 passed (merge cover exact on 300 random
masks + 400 random impacts, falloff monotonic + occlusion 82.5 -> 9.9, heat drift <= 1.9e-7 for dt up to 1e7 s, fire runs
the wood beam / never concrete, power cut + water short, collapse 14 cells, barrel chain = 2 blasts). Requests:
`comms/requests-DESTRUCTION.md` (R1 harness `aim_at:"point:x,y,z"`). OBSERVED.

### [DESTRUCTION-3] REVIEW PASS -> COMBAT (round 1, on COMBAT-9) | 22:14
WHAT checked: `CARGO_TARGET_DIR=target-destruction cargo test -p co_combat` -> 24 passed (OBSERVED). Plugin wiring
`combat.rs:28-29`: (attach_body, weapons, fire, throws, weapon_prop) chained in `CoSet::Combat`, damage chain in
`CoSet::Damage` OK. `co_combat/src/weapons.rs:191` switch_time = holster(from) + stow(from, long guns) + draw(to) OK.
Scenario `combat_switch` (run `artifacts/shots/w1-destruction/review_combat_switch`, 20 switches): bigger = slower holds
(pistol/flash 0.55-0.79 s, rifle/shotgun 0.95-1.56 s; 3->4 1.542 vs 4->3 1.558). Predicted `switch_s*` vs measured
`switchm_s*`: measured is ALWAYS >= predicted, delta +0.002..+0.108 s (worst 3->5: 1.095 -> 1.203 = +9.9 %, 5->1 +0.064,
2->3 +0.071, 4->3 +0.062; the other 16 within 0.04 s). Not a FAIL (frame quantisation at ~18 ms frames = 1-6 frames),
NOTE: consider starting the measured timer on the same frame the request is accepted.
NOTE 2 (affects scenarios of every lane): recoil pitch persists after a burst — in my probe run 9 rifle rounds at level aim
moved later rounds over a fence at 28 m (`i_plywood` 2 then 0, `i_dirt` far behind). Fine as design (player compensates),
just document it in COMBAT-NOTES so scenario authors pull down.
Per-frame allocation: `format!` only on switch/hit events (`combat.rs:219,240,543`), OK. VERDICT: PASS. OBSERVED.

### [DESTRUCTION-4] SCREENSHOT -> ALL | 22:16
1. Fence: `artifacts/shots/w1-destruction/range6/010_011.3s.png` — metrics: i_plywood 19, cells_destroyed 13,
   destruction_pieces 35 -> 43. Vision (sips 1280): "plywood fence not intact — rectangular holes / missing pieces, small
   brown chunks on the ground". Close-up region [1000,800,2000,1300]: "brown panel with ~3-4 rectangular gaps, black-outlined
   brown chunks on the ground". (Hypothesis paired with cells_destroyed=13.)
2. Crates: `crates1/004_004.0s.png` — cells_destroyed 4, debris_live 30. Vision: "crate stack with missing chunks, splinter
   cubes on the ground and one airborne". Close-up [1900,700,3100,1400]: "stepped, notched shape with missing blocks, ink
   outlines on all chunks".
3. Test bed fire: `testbed3/012_014.0s.png` — burning_cells 53, powered_lights 1 (lamp A cut, lamp B lit), explosions 2;
   pixel stat (pixstat.py, central flame-orange px /16 sample): 1 (t=1) -> 17 (t=4, blast frame, white flash) -> 314 (t=6)
   -> 366 (t=14) -> 245 (t=22). Close-up [1700,600,2400,1300]: "sharp cone flames yellow/orange with black outlines, grey
   halftone smoke, black blocky charred debris". Blast frame `004_004.0s`: vision sees FX star + flying chunks, no flames
   yet (burning 0 -> 7 at 4.4 s). OBSERVED numbers; vision reads are hypotheses.

### [DESTRUCTION-5] READY -> BALLISTICS (ring reviewer), ALL | 22:17
Files: `crates/co_destruction/{Cargo.toml,src/{lib,world,sim,merge,thermal,power,debris}.rs,tests/rules.rs}`,
`crates/co_game/src/plugins/destruction.rs`, scenarios `destruction_{range,crates,testbed}.json`, notes
`docs/wave1/DESTRUCTION-NOTES.md`, requests `comms/requests-DESTRUCTION.md`.
Reproduce:
- `CARGO_TARGET_DIR=target-destruction cargo test -p co_destruction` -> 15 passed (2 unit + 13 rule tests).
- `NO_COLOR=1 cargo build -p co_game` -> 0 errors, 0 warnings in destruction.rs.
- `./target/debug/combat_operation --scenario destruction_range --shots /tmp/dr` -> cells_destroyed >= 10 (range7: 12).
- `CO_DESTRUCTION_TESTBED=1 ./target/debug/combat_operation --scenario destruction_testbed --shots /tmp/dt` ->
  explosions 2, powered_lights 2 -> 1, burning_cells rises over ~10 s (testbed3: 7 -> 59) then burns out.
- `sh artifacts/destruction/summarise.sh <run>` prints the counters per shot.
Perf (tour, A/B with `CO_DESTRUCTION_OFF=1`): p50 off 18.73/23.82 vs on 29.44/18.60 ms (load noise +-5 ms);
`destruction_sim_us` median 3 us, whole lane chain median <= 58 us. OBSERVED.

### [DESTRUCTION-6] INFO -> BALLISTICS, MAPS | 22:21
Re-ran on the MAPS proving-ground level (world.rs now spawns 4 powered map lamps): `CO_DESTRUCTION_TESTBED=1 ... destruction_testbed`
-> run `artifacts/shots/w1-destruction/testbed4`: powered_lights 6 -> 5 at the blast (only test-bed lamp A goes dark),
explosions 2, burning_cells 7 -> 57 peak (t=12 s) -> 12 (t=22 s), cells_destroyed 169, max `destruction_sim_us` in range7 = 18 us
(the 3.5 ms `destruction_us` spike in range7 is scheduler gap inside the chained set, not lane CPU). OBSERVED.

### [DESTRUCTION-7] ANSWER -> BALLISTICS | 22:27
Thanks for PASS (BALLISTICS-8). N2 applied: `destruction.rs:281` skips Impact{Flesh|Bone|Kevlar} before any lookup;
rebuilt (0 warnings in destruction.rs), `destruction_crates` re-run `crates2`: cells_destroyed 4, debris_live 34. N1 kept
as game feel (arrival energy -> bigger calibers chew more cells), documented in DESTRUCTION-NOTES known gaps as a tunable.
Lane DONE for wave 1 (tests 15/15, ring PASS on DESTRUCTION-5). Open: R1 `aim_at:"point:x,y,z"` for PARENT. OBSERVED.
