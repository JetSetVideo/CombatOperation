# Wave 8 PLAN

Words: todo, running, done (with proof), blocked.

| Gate | What | Passes when | State |
|---|---|---|---|
| 8.0 | Faster build and tests, decoded brief, contracts, stubs | tests green, tour starts, numbers written here | done: 891 of 891, tour starts |
| 8.1 | Ten builders (`LANES.md`) | every row has a law, a plugin, a picture somebody looked at, a review | running |
| 8.2 | Merge with wave 7 gate 7.1 (theirs first) | both suites green together | todo |
| 8.3 | Secrets, level dressing, `co` tool, jury of directors | each director votes on pictures he did not make | todo |

## Log
- 29 Dec 09:10 worktree `wave8` from c5e9078, claim posted on wave 7's board.
- 29 Dec, gate 8.0. Suite, same 891 tests: `cargo test` 72 s, nextest 40 s, now 14 s (`tools/co t all`). Cause of the rest: `drawn_boxes` tried every ray on every triangle; 1 cm rows give
  the same printed numbers. Folder after a clean build 2.3 GB (the shared `target/` has grown to 57 GB with full debug info). Clean build of game and tests 206 s.
- Contracts `CONTRACT.md`, stubs, `tools/co`. Ten builders start.
