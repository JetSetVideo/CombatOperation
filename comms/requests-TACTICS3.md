# requests-TACTICS3 (wave 4) -> PARENT

## R1 — BUG-013 fix: `crates/co_game/scenarios/mission_1_run.json` door 1034 leg (PARENT/CAMPAIGN file, not bots)
Diagnosis (OBSERVED, `~/.hermes/cache/scratch/verify/m_a/m1/trace.jsonl` + worldprobe `QA_NEAR=14.5,6.0,-52.5,1.6`):
- The door gap between wall (x 10.0..14.35) and wall (x 15.65..20.0) at z -52.15 is 1.3 m, centre x 15.0. The player is a
  0.35 m cylinder that collides with `WorldSolids` only (player.rs `collide`; bots are never player obstacles), so its centre
  must be in x 14.70..15.30 to pass. wp94 (14.75, 6, -52.75) and wp95 (14.75, 6, -51.25) sit 0.05 m inside that band.
- Harness goto arrival is <= 0.5 m (harness.rs:477). In the stalled run the agent was "reached" at (14.32, 6.0, -52.79)
  (0.43 m off wp94, it came in from the west after the alarm fall), then steered from x 14.32 straight at wp95 into the wall
  END corner (14.35, -52.3) and slid west along the wall face (z pinned at -52.65 = face -52.30 - r 0.35) for 150 s.
  Completed runs m_b/m_c passed at x 14.60-14.73 (squeezing past the corner). No bot within 3 m; not an AI cause.
Replacement (exact): replace the two keys
  `{"t": 18.3,"goto": [14.75,6.0,-52.75],"label": "wp94->end sneak", ...}` and `{"t": 18.45,"goto": [14.75,6.0,-51.25],"label": "wp95->end sneak", ...}`
with three keys (same wait/wait_max/sneak fields; t values strictly between 18.15 and 18.6):
  `{"t": 18.3,"goto": [15.0,6.0,-53.3],"label": "wp94->end sneak","wait": true,"wait_max": 12.5,"sneak": true}`
  `{"t": 18.38,"goto": [15.0,6.0,-52.15],"label": "wp94b door 1034 centre->end sneak","wait": true,"wait_max": 8.0,"sneak": true}`
  `{"t": 18.45,"goto": [15.0,6.0,-51.25],"label": "wp95->end sneak","wait": true,"wait_max": 14.0,"sneak": true}`
Worst-case geometry with the 0.5 m arrival: from any point within 0.5 m of (15.0,-53.3) the line to the door centre passes
the corner at >= 0.53 m (> r 0.35); from within 0.5 m of the door centre to wp95 >= 0.37 m.
(Alternative, harness-wide: a per-key `"arrive": 0.2` tolerance for door legs.) bots.rs reads this file for `ROUTE_CLEAR`:
the moved points are inside the doorway where no post can be (in_doorway rule), so no AI change is needed.
