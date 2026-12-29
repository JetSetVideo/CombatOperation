# Wave 8 LANES: first unit, ten builders. Binding

Read in order: this file, `PROMPT.md`, your rows in `DECODE.md`, `CONTRACT.md`, then the shipped code you extend.
Wave 7's laws and specs are only in the other tree, READ ONLY: `/Users/macmax/Desktop/CombatOperation/docs/wave7/` and `.../lab/co_law/src/`. `DECISIONS.md` there wins over its specs.
Load the skill `combat-operation-dev` (skill_view). It is long: use the parts about your subject.

## Where you work
**Tree: `/Users/macmax/.hermes/cache/scratch/w8/tree`, branch `wave8`.** Its own `target/`. NOTHING in `~/Desktop/CombatOperation`: another session builds
wave 7 there. No `git commit`, `stash`, `checkout`, `add`. No other target folder: the disk has about 35 GB.
Wave 7 will change `hud.rs`, `combat.rs`, `mission.rs`, `senses.rs`, `footstep.rs`, `missions.rs`, `palette.rs`, `health.rs`, `fx/ground.rs` and add a system to `bots.rs`.
Touch none of them unless your row says so; otherwise ask on your board with the exact patch.

## Lanes and files
| Lane | Signs as | Rows | Owns (write) |
|---|---|---|---|
| LIGHT | Lighting director | L1 L2 L3 | `co_ai/src/{light,exposure,beam,table}.rs`, `co_game/src/plugins/beams.rs`, `co_world/src/maps/beams8.rs` |
| SWITCH | Set mechanic | S1 S2 | `plugins/switches.rs`, `plugins/doors.rs`, `co_world/src/maps/switches8.rs`, `co_destruction/src/{power,hinge}.rs`, `plugins/destruction.rs` (power and door parts only) |
| FRAME | Set creator | F1 F2 F3 | `co_world/src/maps/{kit_f,kit}.rs`, calls inside `l00..l12*.rs`, `plugins/world.rs` |
| RAIN | Weather and water | R1 R2 R3 | `co_core/src/{enclosure,water}.rs`, `plugins/water.rs`, `plugins/fx/world5.rs` |
| MIND | AI specialist | N1 N2 | `co_ai/src/{hunt,mind,behaviour}.rs`, `plugins/bots/hunt.rs`, small call sites in `plugins/bots.rs` |
| GUNS | Weapon modeller | G1 F3 | `co_body/src/gear.rs`, `co_body/src/guns8.rs`, `plugins/gear.rs` |
| GAIT | Animator, actor direction | A1 A2 | `co_motion/src/{interact,locomotion,action}.rs`, `plugins/animation.rs`, `plugins/player.rs` |
| CAM | Camera operator | C1 C2 | `plugins/camera.rs`, `co_ai/src/view.rs`, `co_core/src/sweep.rs` |
| PAINT | Painter, comic artist | P1 P2 P3 | `assets/shaders/render/*`, `plugins/render.rs`, `plugins/render/*`, `plugins/fx/comic.rs`, `co_core/src/brush.rs` |
| GAUGE | UI designer | U1 U2 | `plugins/gauges.rs`, `co_core/src/gauge.rs`, `docs/wave8/spec/FOR-DISC7.md` |

Owned by PARENT: every `lib.rs`, `mod.rs`, `Cargo.toml`, `state.rs`, `state/*`, `main.rs`, `harness.rs`. Stubs are registered: you never need to add a `mod` line for the files above.

## How
1. CLAIM on `comms/board-W8-<LANE>.md` within ten steps, with the public names others will call. Append only.
2. **Pure law first**, in the pure crate, with tests: range over all bounds, the property a player would notice, and one line you broke on purpose
   to see the test fail. Then the plugin. Then a scenario. Then LOOK.
3. Use `tools/co` (help: `tools/co`): `t <crate> <part of a test name>` tests, `t all` 14 s, `smoke` build + start-up run, `look <scenario> <dir>` pictures; the last two
   take and give back the window lock by themselves. Set `NO_COLOR=1 CARGO_TERM_COLOR=never`. Check the COUNT, not only "ok".
4. After each patch of a system: `cargo build -p co_game`, then `./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540`
   and look for the SUMMARY line. A query conflict compiles and panics at start-up. Stub first: whoever breaks the build repairs it at once.
5. **Game windows: one lane at a time.** `tools/co` does it; by hand the lock is `mkdir ~/.hermes/cache/scratch/w8/gpu.lock`, remove it with `rmdir` right after, also when the run fails. Hold it at most 3 minutes.
   Older than 6 minutes with no `combat_operation` process: you may remove it. The other session has windows too: frame times are never evidence in this unit, use `*_us` counters.
6. Screenshots: small (`--width 960 --height 540`), into `artifacts/wave8/<lane>/`, under 15 MB per lane. Look at a full-size crop, not only the whole frame.
7. Ring review: LIGHT -> SWITCH -> FRAME -> RAIN -> MIND -> GUNS -> GAIT -> CAM -> PAINT -> GAUGE -> LIGHT. You RUN the next lane's code and try to break it;
   write PASS or FAIL with input and output at the end of its board. If it is not READY after 15 minutes, review what exists.
8. After every step one line on your board: done, next, exact command. If you are cut off, the next agent starts there.
9. `docs/wave8/spec/<LANE>.md`, at most 120 lines: what the player sees; parameter table with bounds; files and seams; proof (command, number, picture); what is NOT proven;
   what you would cut. Mark read / ran / guess.
10. Every row obeys `w8_off("<row>")`: off = wave 6 exactly.

Host: macOS, zsh, 16 GB. No `timeout`. `$VAR` is not split into words. One cargo job at a time per lane. Never `grep` a harness log without `cut -c1-300`.
Report to the parent: at most 20 lines. What runs, what you saw, what is unproven, what you need.
