# Wave 8 PLAN

Words: todo, running, done (with proof), blocked.

| Gate | What | Passes when | State |
|---|---|---|---|
| 8.0 | Faster build and tests, decoded brief, contracts, stubs | tests green, tour starts, numbers written here | done: 891 of 891, tour starts |
| 8.1 | Ten builders (`LANES.md`) | every row has a law, a plugin, a picture somebody looked at, a review | done: 1133 of 1133 |
| 8.2 | Repairs of the reviews, twelve secrets, eleven whole missions | `GATE82.md`; all missions end | running |
| 8.4 | Into the main branch by fast-forward, then wave 7 builds 7.1 on top (order changed, it had not started) | suite green there, start-up run | todo |
| 8.3 | Jury of directors: blind pairs, wave 8 against wave 6 | each director votes on pictures he did not make | todo |

## Log
- 29 Dec 09:10 worktree `wave8` from c5e9078, claim posted on wave 7's board.
- 29 Dec, gate 8.0. Suite, same 891 tests: `cargo test` 72 s, nextest 40 s, now 14 s (`tools/co t all`). Cause of the rest: `drawn_boxes` tried every ray on every triangle; 1 cm rows give
  the same printed numbers. Folder after a clean build 2.3 GB (the shared `target/` has grown to 57 GB with full debug info). Clean build of game and tests 206 s.
- Contracts `CONTRACT.md`, stubs, `tools/co`. Ten builders start.
- 29 Dec 16:15, PARENT looked at the merged build. Light moon was 27 px across and nobody would see it: now 46 px, limb twice as thick, hangs at 200 deg. Before / after of M1 M5 M7 M9 M10 seen.
