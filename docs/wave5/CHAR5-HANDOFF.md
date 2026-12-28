# CHAR5 HANDOFF (wave 5b)
Read: docs/wave5/{BRIEF,CONTRACT,PROMPT}.md, skill combat-operation-dev, docs/wave4/CHAR4-NOTES.md, comms/board-CHAR5.md.

## Step log
- 1 CLAIM posted (comms/board-CHAR5.md CHAR5-1).
- 2 F1 done: jobs.json (28 jobs), tools/art/nanobanana.py; probe run rc=2 HTTP 402 logged in assets/concept/jobs.jsonl. Re-run: python3 tools/art/nanobanana.py (probe) / --all (owner, after credits).
- 3 co_body::gear: GunFamily::Launcher (ids gl40|m79|...), launcher model (fat 55 mm barrel, wood, ladder sight, hinge),
  GunSpec::glow_parts / dropped_mag, barrel_glow(heat01) ramp. gear.rs: family_of wildcard -> Launcher; attach_gear skips RobotState.
- 4 co_body::robot (pure, 6 tests): pose (stomp/crawl/slump), 82 pieces in 12 bones x 6 materials, hit capsules, apply_hit (plates
  absorb, PLATE_LEAK 0.15, limbs sever, pelvis=both legs, torso/core=dead), loss_anchor, muzzles, Debris.
- 5 plugins/robot.rs: spawn (level 11 boss_spot tag / CO_CHAR5_ROBOT_AT / QA CO_CHAR5_ROBOT=1), damage (ignores BodyHits credited to
  GOLIATH_ID = its own blasts), rig, debris, telemetry robot_*, QA CO_CHAR5_ROBOT_TEST=<s>[,_KILL=1].
  Evidence run robot3/robot4: artifacts/qa-wave5/CHAR5/robot3 (all 9 losses logged, crawl top 1.26 vs 3.03 m, len 2.8-3.3 vs 1.05).
- 6 gear.rs barrel_glow + mag_drops (+ MOTION6 telemetry path motion6.mag_drops/mag_drop_xyz/mag_in, magazine hidden while out).
  QA: CO_CHAR5_HEAT=<v>|ramp, CO_CHAR5_MAG_TEST=<s>, CO_CHAR5_MAG_DELAY.
Commands:
  D=artifacts/qa-wave5/CHAR5/robotN; mkdir -p $D; CO_CHAR5_ROBOT_AT=0,30 CO_AI_PASSIVE=1 CO_CHAR5_ROBOT_TEST=1.6 CO_CHAR5_ROBOT_TEST_KILL=1 \
    ./target/debug/combat_operation --scenario char5_robot --shots $D --width 960 --height 540 --no-hud > $D/run.log 2>&1
  python3 artifacts/wave5/char5_robot_summ.py $D/metrics.jsonl
BLOCKER at 19:10: startup cycle in TACTICS4's entrances.rs (reported on board-TACTICS4) -> no runs until fixed.
- 7 READY CHAR5-2 + DEP-READY CHAR5-3 posted (19:30). Next: messages to TACTICS4/FX6/ARMS/MOTION6, review CAMERA5, F2 passes.
- 8 arena run artifacts/qa-wave5/CHAR5/arena1 (boss_spot, walking stomp, frames 001/002). gear1 = glow/mags/launcher evidence.
- 9 MOTION6 FAIL answered (CHAR5-4): pistol mag part + revolver speed-loader, motion6 path keyed on mag_in. 63/63 frames match.
- 10 Reviewed CAMERA5: PASS posted on board-CAMERA5. Told TACTICS4: boss ignores CO_AI_PASSIVE/god.
- 11 MOTION6 re-review PASS (round 2). Final: build green, tour SUMMARY ok (20:0x), co_body 48/48, co_motion green.
## Open items (next CHAR lane)
- F2 human outfits / enemy roles NOT remodelled this wave (no concept sheets: OpenRouter 402). Jury V3 asks still open: J24 "M0 enemy
  silhouettes dummy-like", "faceless enemies M4/M8/M9" (night cel mass = RENDER), AK play-scale fingers "mitten-like".
- Launcher break-open hinge / revolver cylinder / bolt from motion6.open01/rack01 (needs moving gun sub-parts) — not done.
- Robot: TACTICS4 drives it; boss ignores CO_AI_PASSIVE/god (their file). ARMS: fewer fragments for small Robot blasts (asked).
- FRONT codex depends on co_body::robot::{robot_pose, robot_pieces, bone_frame, piece_transform, RobotMat}: don't rename without pinging.
