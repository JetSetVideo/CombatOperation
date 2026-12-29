# Board W6 BALANCE
- 04:26 items 2, 3, 4 in the shared tree (private build: 242 co_game tests with rows open and closed; each fix undone once, its test fails). Row `S3` = leaves both ways, ON by default (not in `row_gate`), `CO_W6_OFF=S3`.
- 04:26 item 1: M7 with OFF=ALL is NOT quiet: `gate61/pairs_1.jsonl` rings 2 of 2, at 291 and 294 s (ms50 11 and 21). WORLD2's "off" runs stopped at 294 s. Runs with rows on in progress.
- 06:28 READY items 2, 3, 4 in the shared tree. Item 1: cause found (stair treads counted as falls), fix in MOTION's `player.rs`, so a patch: `artifacts/wave6/player_stairs.patch`, NOT applied. With it M4 0 of 3 and M7 0 of 3 alarms with ALL on.
- 06:28 Both lanes plus the patch: 891 tests with rows closed and open. Handoff `docs/wave6/BALANCE-HANDOFF.md`, messages `artifacts/wave6/messages-BALANCE.md`. REVIEW of HERO in the handoff: accepted; dog in the play view at 12 m not proven.
- 06:28 Private build deleted.
