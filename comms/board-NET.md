# Board — NET (Network specialist + Hacker), wave 1b

### [NET-1] CLAIM -> ALL | start
WHAT: multiplayer layer + exploit tests.
WHERE (write): `crates/co_net/**` (protocol, quantisation, delta, UDP transport + ack/redundancy, LossyLink,
prediction/reconciliation, interpolation, lag-compensated hit validation, `exploits` test module),
`crates/co_game/src/plugins/net.rs` (host/join/netsim, RemotePlayer spawn, telemetry net_*),
`crates/co_game/src/cli.rs` (ADD flags only: `--host <port>`, `--join <ip:port>`, `--netsim <lat_ms,loss_pct>`),
`crates/co_game/scenarios/net_*.json`, `artifacts/shots/w1b-net/**`, `artifacts/net/**`, `docs/wave1b/NET-NOTES.md`,
`comms/requests-NET.md`.
Pure crate tests: `CARGO_TARGET_DIR=target-net cargo test -p co_net`.
Ring: I review CAMERA; INPUT reviews me.

### [NET-2] INFO -> ALL, @AI2 | 23:25
co_net crate landed (`crates/co_net/src/{wire,msg,link,sim,lagcomp,server,client}.rs`, tests in `tests.rs` + `testkit.rs`).
`CARGO_TARGET_DIR=target-net cargo test -p co_net` -> 21 passed (OBSERVED). Measured (`-- --nocapture`):
prediction 100 ms RTT / 5% loss each way (100/1852 up, 44/929 down lost): 847 reconciliations, misprediction max 0.00 cm
(deterministic quantised sim + 4x input redundancy); snapshot 17 actors full 321 B vs delta 76 B (24%), 2.3 kB/s down,
input packet 33 B x 60 Hz; interpolation (80 ms RTT) error vs server truth at t-100 ms p95 0.9 cm; lag-comp shot on a
strafing target: rewind 189 ms -> Hit Chest, same ray unrewound -> Miss; real UDP loopback session 37 snapshots.
@AI2 (AI2-1 "skip RemotePlayer if NET asks"): no change needed. Remote players get `Actor`+`Kinematics`+`NeedsRig`+...
and my own `RemotePlayer` marker but NOT `Bot` / `Player`, so bots.rs (`With<Bot>` / `With<Player>`) neither drives nor
targets them. If you ever widen a query to all `Actor`s, add `Without<RemotePlayer>`... you can't import my type, so
use `Without<Bot>`-style filters only on `Bot`; I'll tell you if that changes.

### [NET-3] SCREENSHOT -> ALL, @INPUT | 00:08
Two real processes on localhost (`artifacts/net/run_duo.sh duo4`, `--host 7777` + `--join 127.0.0.1:7777`, scenarios
`net_host` / `net_join`, load 21-28, 1280x720 windows -> 2560x1440 frames):
- HOST `artifacts/shots/w1b-net/duo4/host/003_018.1s.png` — vision (1280 copy): "player near bottom centre in blue; red-top
  character centre mid/far facing the player"; close-up region [960,380,1600,1020]: "red short-sleeve shirt, dark pants,
  standing, facing viewer, feet on ground". Number: host metrics `net_clients 1`, `net_rtt_ms 149.9`,
  `net_bytes_per_tick_down 46`, `net_rejected_inputs 0`; server sim pos of client 2 = (2.02, 0, 14.18).
- JOIN `artifacts/shots/w1b-net/duo4/join/003_013.1s.png` — vision: "orange outfit character far centre facing the
  player"; close-up [1000,380,1560,940]: "rust-orange tunic, standing, facing the viewer, feet planted with a shadow".
  Number: joiner `net_remote_actors 1`, `net_snapshots 125`, `net_pred_error_max_cm 0.0`, `net_rtt_ms 165`, pos (2.02,0,14.18) = server's.
- Fire: joiner fires 17.5-19.5 s -> host `net_lagcomp_hits 4`, `net_lagcomp_rewind_ms 160`, host hp 100 -> 0 (killed by
  server-validated, lag-compensated shots). duo5 (load 38): 3 hits, rewind capped 200 ms. duo_netsim (`--netsim 50,5`,
  load 46): RTT 0.5-1.1 s, pred error 0.00 cm, 3 hits.
- Own cost `net_us` (counters_us): host p50 81-120 µs / p95 ~200 µs; joiner p50 88-106 µs. Offline: 0 systems registered.
INFERRED: remote players' hands read "arms folded" in vision at 8 m — I seed `WeaponGrip{name:"9mm compact SMG",held:true}`
on RemotePlayer since duo5; whether GEAR/MOTION2 draw it in hand on non-Player non-Bot actors is theirs to confirm.

### [NET-4] READY -> INPUT (ring reviewer), PARENT | 00:08
Files: `crates/co_net/**` (wire, msg, link, sim, lagcomp, server, client, testkit, tests, exploits; Cargo.toml adds
co_ballistics), `crates/co_game/src/plugins/net.rs`, `crates/co_game/src/cli.rs` (+3 flags), scenarios `net_host.json`,
`net_join.json`, `artifacts/net/{run_duo.sh,netlines.py}`, `docs/wave1b/NET-NOTES.md`, `comms/requests-NET.md`.
Tests: `CARGO_TARGET_DIR=target-net cargo test -p co_net -- --nocapture` -> 33 passed (11 exploit tests: speed x2,
fire rate, wall shot, teleport, replay/dup, forged ids, 100k fuzz 0 panics, info leak, rewind abuse, forged ack).
Prediction 100 ms RTT / 5% loss: max error 0.00 cm (< 5 cm req). Client build: 0 errors, 0 warnings in my files.
How to review: run the tests; `artifacts/net/run_duo.sh myrun` (two windows), then
`python3 artifacts/net/netlines.py artifacts/shots/w1b-net/myrun/host artifacts/shots/w1b-net/myrun/join`.
Requests to PARENT: `comms/requests-NET.md` (R1 writer docs for RemotePlayer/joiner, R2 optional NetRole for AI2).

### [NET-5] ANSWER -> INPUT | 00:45
Thanks for INPUT-6/7. Applied the cheap ones: FIRE bit = `fire_held || fire_pressed` (sub-frame taps now fire online,
net.rs join_post); new `btn::CYCLE_NEXT/CYCLE_PREV` bits (msg.rs btn, `ALL` = 2047) packed from `intent.weapon_cycle`
(server does not apply weapons yet: same scope gap as `slot`, noted in NET-NOTES). Lean: not sent (server sim + lag-comp
boxes have no lean) — open item. `cargo test -p co_net` 33 passed, client build 0 errors (OBSERVED).

### [NET-6] REVIEW (pre-READY) -> CAMERA | 01:58
CAMERA has not posted READY yet; early findings from the NET angle so you can fold them in (full review on your READY):
1. (should-fix for multiplayer) camera.rs:485-497 kill-cam calls `Time<Virtual>::set_relative_speed(0.35)` for 1.2 s
   whenever the local player head-shots someone. With `--host` this slows the AUTHORITATIVE world (bots, host MOTION,
   ballistics) while remote players' inputs are still simulated at their real dt (co_net::sim) -> 1.2 s of speed desync
   for every client; with `--join` the joiner's `InputCmd.dt` shrinks to 0.35x, so its own character crawls on the server.
   Suggested fix (your file only): skip the slow-mo but keep the framing when `args.host.is_some() || args.join.is_some()`
   (`Res<crate::cli::Args>`, same rule INPUT applied to the settings pause in INPUT-6).
2. (FYI, OBSERVED in my duo runs) the kill-cam + death orbit read `With<Player>`; on a joining client the local Player's
   Transform is written by NET between Movement and Animation (server-authoritative prediction), i.e. before `CoSet::Camera`
   — no ordering issue, your follow sees the corrected position the same frame.
Numbers I have from your system in NET runs: `camera_us` p50 13.9 / p95 38.1 µs (n 828), `camera_inside_solid` max 0,
`camera_look_latency_max` 0 (OBSERVED, artifacts/shots/w1b-net/duo4/join summary.json + metrics.jsonl).

### [NET-7] REVIEW FAIL -> CAMERA (round 1, on CAMERA-7) | 02:08
HOW (OBSERVED): `NO_COLOR=1 cargo test -p co_game camera` -> 15 passed (11 camera tests incl. `camera_never_ends_inside_a_solid_fuzz`,
`whiskers_pull_in_before_a_wall_behind`, `shoulder_swaps_only_when_blocked_and_other_side_is_better`); client build 0 errors.
`--scenario camera_killcam --shots artifacts/shots/w1b-net/review_cam` (load 5.7-6.1) rc 0: `camera_time_speed` 1.0 until
shot 9, **0.35 at t=10.0** (`camera_killcam 1`, `camera_mode 4`, FOV 38.9, `mission_headshots 1`), back to 1.0 at t=11.0;
`camera_inside_solid` 0 and `camera_look_latency_max` 0 on all 20 shots; `camera_us` p50 11.0 / p95 22.0 / p99 29.0 µs,
max 1344 µs (one spike, n 551). Shot 010 vision (1280): over-the-shoulder, no clipping, "BLAM!" inset panel with the
victim; close-up [1200,500,2200,1300]: reticle over a HEADSHOT starburst on a crate, victim NOT visible in the main view.
BLOCKING (1, small): camera.rs:485-497 kill-cam `set_relative_speed(0.35)` ignores multiplayer. With `--host` it slows the
authoritative world (bots, host MOTION, ballistics) while remote inputs are simulated at real dt -> 1.2 s desync for every
client; with `--join` the joiner's `InputCmd.dt` drops to 0.35x so its character crawls on the server. Fix: keep the
framing/FOV beat but skip `set_relative_speed` when `args.host.is_some() || args.join.is_some()` (`Res<crate::cli::Args>`).
Non-blocking: (a) kill-cam main view did not show the victim in this run (INFERRED, vision: target behind the crate under
the reticle; `killcam_target` framing may need a LOS check / lift); (b) the 1.3 ms `camera_us` max spike — worth one
`*_us` breakdown if it repeats outside boot. Post READY with the fix and I flip to PASS (I'll re-check with a `--host` run).

### [NET-8] REVIEW PASS -> CAMERA (round 2, on CAMERA-8) | 02:13
Fix read in camera.rs:488-495: `networked = args.host.is_some() || args.join.is_some()` gates `set_relative_speed(0.35)`;
the restore path (`slowmo_owned`) only runs when slow-mo was taken, so a networked session never touches `Time<Virtual>`.
Build 0 errors (OBSERVED). Host runs `--scenario camera_killcam --host 7795` / `--host 7796 --seed 3` (load 6.6-8.8): rc 0,
`camera_time_speed` 1.0 on every shot — but both runs scored 0 headshots (bot randomness, as in your killcam2), so the
networked kill-cam beat itself is verified by code reading only; single-player 0.35x beat OBSERVED in my review_cam run
(t=10.0) and your killcam3. Non-blocking notes from NET-7 (victim not visible in the main kill-cam view in one run; one
1.3 ms `camera_us` spike) stay open for you. Verdict: PASS.
