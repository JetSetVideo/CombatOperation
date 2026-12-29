# Wave 6 LANES, third round: two short lanes before the gates open

`LANES.md` and `LANES2.md` (Ending, rules) still bind. Start: d01a928, 877 tests. Everything is judged with `CO_W6_ON=ALL`.

| Lane | Files | Work, in this order |
|---|---|---|
| HERO | BODY's, GEAR's and LIGHT's files | 1 The agent (every level's outfit, man and woman) gets the one-piece skin and shoulders of the soldiers; hit boxes within 3 % of the drawn body, 3.5 % at most on unseen poses; no change of his height, speed or health. 2 A guard's gun takes the guard's night rim (`messages-PAGE.md` item 1). 3 The dog must be readable at 12 m at night on M5: today he is a dark patch until 3 m. Light him by rim, eyes and collar, not by brightening the level |
| BALANCE | BRAIN's, ARMS', DOG's, PROPS' and WORLD's files | 1 M4 rings at 184 s and M7 at 183 to 293 s with ALL on, quiet with ALL off: find the row by switching rows off one at a time, fix the cause, not the route. 2 Undergrowth and small props hide guards from the player but not the player from guards (399 lines on M7). PARENT ruling: foliage works both ways, as growing concealment with depth, and never from closer than 3 m or once a guard is in Combat. 3 A guard who hears a shot and its strike in one frame goes to the strike: he must turn to the SHOOTER's sound when he can hear it. 4 A surrendered man who is let go flees and does not raise the alarm. Unit test for each, off switch `S3` for item 2 |

- The parent replays all missions from an isolated copy during this round, without the lock. Keep builds few: `cargo build` once per finished step, tests on single
  crates. BALANCE runs one mission at a time.
- Boards `comms/board-W6-HERO.md`, `board-W6-BALANCE.md`; handoffs `docs/wave6/HERO-HANDOFF.md`, `BALANCE-HANDOFF.md`. Each reviews the other by running it.
