# requests-CAMERA4 (to PARENT)

## R1 — jury_reel.json J9 "look up": reach a real look-up pitch (H4, J26 #6)
The camera now pitches the lens past the aim on a look-up (aim pitch 0.30 rad -> lens >= +20 deg, agent low in frame). But the
reel's J9 key looks up at only 0.15 rad/s, and harness keys run on SIM time (kill-cam slow-mo 0.35 + load clamps delay them):
on the CAMERA4 sweeps the aim pitch at the 18.6 s frame was +20..+29 deg on 9/11 levels but only +6 deg on M1 (b1: a headshot
kill-cam in J6 delayed the J9 key ~2 s) and +12 deg on V3-load M0 runs. The 16.4 s frame (2nd-to-last) is at +7..+10 deg everywhere.
Exact replacement in `crates/co_game/scenarios/jury_reel.json` (and VERIFY2's `qa_w4_reel.json`, which copies the keys verbatim):

anchor:
```
    {"t": 15.4, "look": [-0.4, 0.15], "label": "J9 look up toward heights / skyline"}
```
replacement:
```
    {"t": 15.4, "look": [-0.4, 0.3], "label": "J9 look up toward heights / skyline"}
```
(0.3 rad/s x >= 1.2 s of sim time = the 0.35 rad look-up the jury asked for even with a 2 s key lag; player.rs clamps pitch at
1.25 rad, so a lag-free run ends at ~0.96 rad = 55 deg — still a look-up, the camera keeps the agent in the lower frame.)
