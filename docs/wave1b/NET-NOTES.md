# NET (Network specialist + Hacker) — wave 1b notes

## What exists (file:line anchors are module heads)
| Piece | Where | What |
|---|---|---|
| Byte codec | `crates/co_net/src/wire.rs` | `Writer`/`Reader`, LEB128 varints (zigzag signed). Every read is bounds-checked and returns `DecodeError`; counts are capped before allocating. |
| Protocol | `crates/co_net/src/msg.rs` | `Header` (magic, version, kind, session token, seq/ack/ack_bits — 16 B), `ClientMsg::{Hello, Input, Bye}`, `ServerMsg::{Welcome, Snapshot, Reject}`, `InputCmd` (PlayerIntent subset: dt, move axis, absolute yaw/pitch, 9 buttons, weapon slot, view time), `ActorState` (pos, vel, yaw, pitch, stance, gait, hp, alive, grounded, team), `ProjState`, `NetEvent::{Shot, Hit, Killed}`. |
| Quantisation | `msg.rs` `mod q` | pos 1 cm (i32), vel 1 cm/s (i16), yaw 2π/65536, pitch 1e-4 rad, hp 0.5, move axis 1/127, dt 0.25 ms, shot dir 1/32767. NaN/inf -> 0. |
| Delta compression | `msg.rs` `write_snapshot/read_snapshot` | Against the last snapshot the client ACKED: unchanged actors cost 0 B, changed ones a 7-bit field mask + varint diffs, removed ids listed, projectiles + events always full. Baseline older than 16 ticks -> full snapshot. |
| Transport | `crates/co_net/src/link.rs` | `AckState` (u16 seq wrap, 32-bit ack field, duplicate/replay window, smoothed RTT), `UdpLink` (std::net, non-blocking, optional netsim pipes), `LossyLink`/`Pipe` (seeded latency/jitter/loss/dup/reorder on a virtual clock), `Rng64` (xorshift64*). Redundancy: each input packet carries the last 4 unacked inputs; snapshots never need resending (deltas from the last ack). |
| Shared movement | `crates/co_net/src/sim.rs` | `step(state, cmd, params, solids)` mirrors MOTION's controller (co_motion speeds for the default body, accel lerp, gravity, jump, cylinder-vs-AABB push-out, step-up snap) and quantises after every step -> client replay is bit-exact with the server. |
| Lag compensation | `crates/co_net/src/lagcomp.rs` | `validate_shot(history, tick, origin, dir, solids, shooter)` on `co_ballistics::HitboxHistory::trace_at`; walls (current solids) block. `rewind_for(rtt, claimed)`: the client's reported view time if within ±100 ms of the measured estimate (rtt + 100 ms interp), else the estimate; always capped at **200 ms**. `TickClock` maps seconds -> history tick at a variable frame rate. |
| Server | `crates/co_net/src/server.rs` | Sessions (random 32-bit token per address), input validation, authoritative sim per client, fire-rate limit, per-client interest filter, snapshot encode at 30 Hz, events carried until acked, 15 s timeout, re-handshake resets the ack window + baseline. |
| Client | `crates/co_net/src/client.rs` | Handshake, input with redundancy, prediction, reconciliation (drop acked inputs, reset to the server state, replay the rest), visual error smoothing (12/s decay), 100 ms entity interpolation (+≤100 ms extrapolation), server-clock estimate, re-handshake after 4 s of silence. |
| Exploit tests | `crates/co_net/src/exploits.rs` | 11 attacks, see below. |
| Game plugin | `crates/co_game/src/plugins/net.rs` | `--host`, `--join`, `--netsim`; `RemotePlayer { net_id }` marker; telemetry. Offline (no flag) it registers NO system: zero cost. |
| CLI | `crates/co_game/src/cli.rs` | `--host PORT`, `--join IP:PORT`, `--netsim LAT_MS,LOSS_PCT` (one-way latency added on each direction of this process' link + loss %). |

### In-game data flow
- Host (`--host 7777`): `NetSet::Pre` (after `CoSet::Script`, before `Movement`) reads datagrams -> `Server::handle` -> remote
  inputs simulated -> `RemotePlayer` Transform/Kinematics/AimState written from the server sim (body yaw eased toward motion).
  Remote shots: `validate_shot` against `HitboxHistoryRes` rewound by `ShotReq.rewind`; on a Hit the real `ShotFired` is
  aimed at where that hit part is NOW (if no wall in between), so BALLISTICS applies damage/armour/penetration exactly once.
  `NetSet::Send` (after `Damage`): host player (net id 1) + bots + remote players -> `Server::snapshot` -> UDP.
- Joiner (`--join 127.0.0.1:7777`): `NetSet::Post` (after `Movement`, before `Animation`): snapshots in; the input sent is
  the `PlayerIntent` subset with yaw/pitch from the character's EYE to what the reticle is over (camera ray vs solids +
  remote hit boxes; the server shoots from the eye, so the over-the-shoulder camera direction would miss by the shoulder
  offset); the local `Player` Transform/velocity/stance are overwritten by the prediction (server authority); remote
  players spawn as `RemotePlayer` actors with `Actor.id = 1000 + net_id` and are interpolated 100 ms back.
- Remote actors: `Actor`, `Kinematics`, `AimState`, `Health`, `Stress`, `LoadoutView`, `StealthSignature`, `ProportionsC`,
  `NeedsRig` (loud outfits: host orange, client 2 red, 3 magenta, 4 cyan), `WeaponGrip` seeded with "9mm compact SMG".
  No `Bot`, no `Player`: bots.rs neither drives nor targets them (AI2 confirmed, board AI2-4).

## Info-leak rule (anti wall-hack), `Server::visible`
A client receives an actor only if it is (a) itself or a teammate, (b) an enemy within **45 m** (the HUD radar range,
`hud.rs RADAR_M`: the player legitimately sees these), (c) an enemy within **200 m** with a clear eye->head or eye->chest
line through the solids, or (d) an enemy within **120 m** that fired in the last **2 s** (heard). Everything else is
never encoded. Projectiles: within 150 m of the viewer.

## Numbers (all OBSERVED, `CARGO_TARGET_DIR=target-net cargo test -p co_net -- --nocapture`, 33 tests green)
- Prediction, 100 ms RTT + 20% jitter, 5% loss each way (100/1852 up, 44/929 down lost), 30 s scripted sprint/strafe/
  jump/crouch input with a wall and a step box: 847 reconciliations, misprediction mean/p99/max **0.00 cm**, final 0.00 cm,
  0 inputs rejected. Measured RTT 146 ms (= link RTT + jitter + the peers' send intervals).
- Delta: 17 actors (5 moving) at 30 Hz -> full 321 B vs delta **76 B (24%)** per snapshot = 2.3 kB/s down; input packet
  33 B at 60 Hz = 2.0 kB/s up.
- Interpolation (80 ms RTT, 2% loss): error vs server truth at t-100 ms mean 0.3 cm, p95 0.9 cm.
- Lag comp (60 ms link RTT, server-measured 100 ms): rewind 189 ms -> `Hit Chest` on a strafing target; same ray without
  rewind -> `Miss`.
- Real UDP loopback session (std sockets): 37 snapshots in 1.5 s, prediction error 0.
- Stall recovery: client frozen 20 s (> 15 s server timeout) re-handshakes (actor 2 -> 3), 0 decode errors.
- Exploits (each test attacks with a raw-protocol client):
  | Attack | Result |
  |---|---|
  | speed hack, 63.75 ms frames at 60 Hz | 180/180 inputs rejected (dt > 50 ms), moved 0 m |
  | speed hack, 4 legal inputs per frame (11.8x real time) | 654 rejected, sim time <= wall time + 0.25 s, moved 21.6 m <= 22.1 m limit |
  | fire-rate hack, FIRE on 480 frames in 2 s | 20 shots accepted (cap 21), 460 blocked; fire-toggle macro also capped |
  | shooting through a wall (wall-hack aimbot) | server re-trace -> `Wall{7.5 m}`; control without wall -> `Hit Chest`; origin = server eye |
  | teleport: appended position payload / seq +1e6 / max legal input | packet rejected (Trailing), seq jump rejected, 1 s legal = 6.3 m |
  | replay x100 + re-packed old input + 30% duplicating link | 100 dupes dropped, 0 extra shots, sim unchanged; honest client still exact |
  | forged token from own address + 10 000 random tokens from the victim's address + token 0 | 10 002 dropped, victim unmoved |
  | fuzz: 100 000 seeded hostile datagrams (random, bit flips, truncation, count forgery, oversize) into both decoders AND `Server::handle` / `Client::handle` | **0 panics**, 88 328 rejected as bad packets, conns capped at 5 <= 8 |
  | info leak (wall 20 m away; enemies at 100 m hidden, 100 m open, 36 m hidden, 92 m hidden-but-firing, 300 m open) | wire carries only [own, 101 (LOS), 102 (radar)], +103 while firing, 103 dropped 2.5 s after |
  | rewind abuse: claim a 2 s old view / 900 ms faked RTT | claim ignored (150 ms estimate), rewind capped at 200 ms |
  | forged ack of a never-sent tick | baseline unchanged |

## Two real processes (evidence)
`artifacts/net/run_duo.sh <run> [LAT_MS,LOSS_PCT]` starts `--host 7777` (scenario `net_host`), waits 6 s, starts
`--join 127.0.0.1:7777` (scenario `net_join`), both 1280x720 windows (frames 2560x1440). Per-shot net counters:
`python3 artifacts/net/netlines.py <shots>/host <shots>/join`.
- `artifacts/shots/w1b-net/duo4/` (load 21-28): host frame `host/003_018.1s.png` shows the red remote player (net id 2) at
  (2,0,14) facing the host; joiner frame `join/003_013.1s.png` shows the orange host (net id 1) at (0,0,22). Close-ups:
  region [960,380,1600,1020] / [1000,380,1560,940]. Joiner fires at 17.5-19.5 s: host `net_lagcomp_hits 4`,
  `lagcomp_rewind_ms 160`, host hp 100 -> 0. Joiner `net_pred_error_max_cm 0.0`, 0 decode errors, 0 rejected.
- `duo5/` (load 29-38): same; 3 lag-comp hits (rewind capped 200 ms, RTT ~260 ms from 4 fps frames), host killed.
- `duo_netsim/` (joiner `--netsim 50,5`, load 29-46): RTT 0.5-1.1 s (netsim + ~300 ms frames), prediction error 0.00 cm,
  2-3 lag-comp hits, host killed.
- Own cost `net_us` (PERF `counters_us`): host p50 81-120 µs, p95 190-210 µs; joiner p50 88-106 µs, p95 170-285 µs.
  Offline (no flag): no NET system is registered -> 0 µs, tour p50 unaffected by construction.
- RTT in-game is dominated by the frame time (packets are pumped once per frame): with the machine at load 20-46 and
  frames at 120-370 ms the measured RTT is 130-320 ms on localhost; at 15-21 ms frames (duo4 end) it fell to 18-33 ms.

- Tour (offline, no NET flag): p50 63.7 ms / p95 131.5 ms at load 5.8-8.4 with 2 other game instances and GPU 88-96 %
  (`valid_perf: false`); `net_us` absent from `counters_us` = no NET system ran.

## Review
- INPUT (ring reviewer): INPUT-6 FAIL -> INPUT-7 PASS on NET-4. Applied after review: FIRE bit = `fire_held || fire_pressed`
  (sub-frame taps), `btn::CYCLE_NEXT/CYCLE_PREV` from `intent.weapon_cycle` (NET-5). Lean not sent (open).
- I reviewed CAMERA: NET-7 FAIL (kill-cam slowed `Time<Virtual>` in networked sessions) -> CAMERA-8 fix -> NET-8 PASS.

## Known gaps
- Bots are simulated locally in each process (the joiner runs its own AI bots); the snapshot carries them (and the
  interest filter applies) but the joiner does not drive its bots from it. Needs PARENT: a shared `NetRole` resource so
  AI2 skips bots on a joining client, then NET writes their Transform/Kinematics from the snapshot.
- The joiner's Health is local (COMBAT) — the server's hp for the joiner is in the snapshot but not applied (Health writer
  is COMBAT). The host-side truth is correct.
- Remote shots use `Caliber::Para9`; weapons are not server-side yet (`slot` and the cycle bits are carried but not applied);
  fire interval is the 600 rpm default. Lean is not sent (server hit boxes of a peeking remote player do not lean).
- Shots echoed to clients as `NetEvent::Shot` are counted (`net_events_rx`) but not drawn as tracers on the joiner yet.
- Penetration on the NET-validated path: walls block the lag-comp re-trace; penetration damage still comes from BALLISTICS'
  real projectile (aimed at the rewound part's current position), so a wood-penetrating shot can still land.
- Re-handshake from a spoofed source address can reset a victim's ack window (DoS only, no takeover: the Welcome goes to
  the real address).

## Requests to PARENT (also in `comms/requests-NET.md`)
1. State doc: name NET as the writer of `Transform`/`Kinematics`/`AimState`/`Health` for `RemotePlayer` entities, and of
   the local `Player`'s `Transform.translation`/`Kinematics.{velocity,grounded,stance}` in `--join` mode (server authority).
2. Optional: `state::NetRole` resource (`Offline | Host | Client`) so AI2 can skip bot AI on a joining client.
