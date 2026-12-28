# MOTION6 handoff (wave 5b) — B2 pickup/swap, B3 reloads, C1 kick

## Step 1 (done): pure core
- NEW crates/co_motion/src/action.rs: ReloadClass (7 classes, classify(id,name,len,mag,manual)), ReloadPlan/ReloadRun
  (mag classes: key list over COMBAT's reload_s; shell classes: pre + n strokes + post, interruptible), Driver
  (reload/swap/kick/pickup clocks, advance()/rewind()/sample()), Cue list, kick constants (contact 0.24 s, cooldown 0.9 s).
- locomotion.rs: MotionState.{action, action_cues, action_out, mag_part, l_prev}; step() advances st.action, applies
  squat/lean/look/ads cap/gun tilt/pull/support-hand targets/swap arc/kick leg; cue points character-local.
- co_motion tests 50/50 still green after the patch.
## Next
- tests/motion6.rs (reload gaps per class, timings, kick reach, pickup reach, swap carry spot)
- client: player.rs Controller.driver + triggers + kick_hits (KickHit); animation.rs copies driver, telemetry motion6.*
## Commands
CARGO_TARGET_DIR=target-motion6 cargo test -p co_motion
cargo build -p co_game

## Step 2 (done 18:50): tests + client wiring
- tests/motion6.rs 6/6 (reload per class 11 weapons x stand/crouch: work-point miss <= 3.1 cm, IK reach 0-0.7 cm,
  clip 0 cm, ends on COMBAT reload_s; shotgun interrupt after 2 shells exits in 0.68 s; kick contact 0.25 s foot
  0.69 m ahead at 0.64 m; pickup floor item miss 0.2-1.5 cm; swap hand at holster 8 cm / back 19-20 cm at hand-over).
- player.rs: Controller.{driver,cues,reload_ammo,per_round_seen,kick_yaw}; systems drive_actions + kick_hits (KickHit).
  Kick key [G] interim; QA env CO_MOTION6_TEST_KICK / _PICKUP / _RELOAD=<t0>[,period]; CO_MOTION6_INTERRUPT=1.
- animation.rs: copies driver (rewind + substeps), motion6.* telemetry incl. mag_drop_{x,y,z,t}.
- locomotion holster_targets: long-gun away palm lower/back (closer to GEAR's back-carry grip); motion2 test still green.
- tour SUMMARY ok after wiring.

## Step 3 (done 19:05): game evidence + READY posted ([MOTION6-2] on comms/board-MOTION6.md)
- scenarios: crates/co_game/scenarios/motion6_{reloads,kick,pickup}.json; summary tool artifacts/qa-wave5/MOTION6/m6sum.py
- screens in artifacts/qa-wave5/MOTION6/ (reload pistol/rifle/smg, kick side/front, pickup grab/check, swap draw)
- requests: artifacts/wave5/messages-MOTION6.md (kick binding + harness key, optional ReloadCue event); notes on CHAR5/FX6/ARMS boards
- fixes after the game run: pickup refused during a swap; KICK_IMPULSE 60 -> 90 (TACTICS4 stagger threshold)
## Next
- poll boards (sleep 150): review CHAR5 READY (ring), answer ARMS review
- commands: see READY block
## Step 4 (19:12): M6 revolver/pump game evidence (motion6_reloads2.json), [MOTION6-3] posted. Alerted TACTICS4 about an
entrances.rs schedule cycle (fixed by them). Next: poll for ARMS review / CHAR5 READY.
## Step 5 (19:25): VERIFY3 PASS r1 + their finding fixed: launcher work points via Tgt::Along (model fore-end geometry);
test uses GunFamily::Launcher for gl40. [MOTION6-4] posted.
## Step 6 (19:35): ARMS ring review PASS on my board. Reviewed CHAR5 [CHAR5-2]: FAIL (first mag drop missed = off-by-one on
motion6.mag_drops; pistol mag not hidden). Re-review when CHAR5 posts FIX (command in my review).
## Step 7 (19:58): CHAR5 re-review PASS (64/64 frames mag drops + hidden in sync). Tried an in-game bot kick (M0 bot0): player
blocked at z -5.6 and the passive bot patrolled away -> 9 whiffs, no actor hit; bot-kick in game stays OPEN (TACTICS4 has
CO_TACTICS4_TEST_KICK for the reaction side). Lane state: READY r1 PASS by ARMS (ring) + VERIFY3; finding fixed ([MOTION6-4]).
## Open items
- PARENT: kick binding / PlayerIntent.kick_pressed / harness "kick" key (artifacts/wave5/messages-MOTION6.md); interim key G + env hook.
- ARMS: per-round pump/bolt loading + fire interrupt (animation ready; today the interrupt never fires in game).
- CHAR5: hinge/cylinder/bolt from motion6.open01 / rack01 (not done by them).
- In-game actor KickHit unproven (code path = hit-capsule sphere test in player.rs kick_hits).
