//! End-to-end tests over the deterministic lossy link (and one over real UDP).
//! Run with `--nocapture` to see the measured numbers.
use crate::client::Client;
use crate::lagcomp::ShotVerdict;
use crate::link::{Link, LinkCfg, UdpLink};
use crate::msg::*;
use crate::server::{Server, ServerCfg};
use crate::testkit::*;
use co_core::{Aabb, EntityId, Vec3};

const DT: f64 = 1.0 / 60.0;

fn pct(v: &mut [f32], p: f32) -> f32 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() - 1) as f32 * p).round() as usize]
}

#[test]
fn prediction_error_under_5cm_at_100ms_rtt_5pct_loss() {
    let mut h = Harness::new(1, LinkCfg::rtt(100.0, 5.0), 42);
    h.solids.push(Aabb::new(Vec3::new(-30.0, 0.0, -60.0), Vec3::new(30.0, 3.0, -59.0)));
    h.solids.push(Aabb::new(Vec3::new(4.0, 0.0, -10.0), Vec3::new(6.0, 0.4, -6.0))); // step-up box
    let mut errs: Vec<f32> = Vec::new();
    let mut last_rec = 0;
    for _ in 0..(30.0 / DT) as usize {
        h.step(DT, |_, t, _| Some(scripted(t, DT)));
        let c = &h.peers[0].client;
        if c.stats.reconciliations != last_rec {
            last_rec = c.stats.reconciliations;
            errs.push(c.stats.pred_error);
        }
    }
    // settle: idle inputs for 1 s, then prediction == authority
    h.run(1.0, DT, |_, _, _| Some(InputCmd { dt: q::dt(DT as f32), slot: 0xff, ..Default::default() }));
    let c = &h.peers[0].client;
    let srv = h.server.conns[0].sim.pos;
    let final_err = c.pred.pos.distance(srv);
    let n = errs.len();
    let mean = errs.iter().sum::<f32>() / n as f32;
    let max = errs.iter().cloned().fold(0.0, f32::max);
    let p99 = pct(&mut errs, 0.99);
    let link = &h.peers[0].link;
    println!(
        "[net] prediction 100ms RTT 5% loss: {n} reconciliations, error mean {:.2} cm p99 {:.2} cm max {:.2} cm, final {:.2} cm; up lost {}/{} down lost {}/{}; rtt measured {:.0} ms; server rejected {}",
        mean * 100.0,
        p99 * 100.0,
        max * 100.0,
        final_err * 100.0,
        link.up.lost,
        link.up.sent,
        link.down.lost,
        link.down.sent,
        c.ack.rtt * 1000.0,
        h.server.stats.rejected_inputs
    );
    assert!(n > 500, "snapshots reached the client: {n}");
    assert!(link.up.lost > 50 && link.down.lost > 20, "loss actually happened");
    assert!(p99 < 0.05, "p99 {p99}");
    assert!(max < 0.05, "max {max}");
    assert!(final_err < 0.05, "final {final_err}");
    // measured RTT = link RTT + jitter + the peer's send interval (ack delay)
    assert!(c.ack.rtt > 0.09 && c.ack.rtt < 0.17, "rtt {}", c.ack.rtt);
    assert_eq!(h.server.stats.rejected_inputs, 0, "honest client never rejected");
}

#[test]
fn delta_compression_bytes_per_tick() {
    let mut h = Harness::new(1, LinkCfg::perfect(), 3);
    for i in 0..16 {
        h.bots.push(bot(100 + i, Vec3::new(i as f32 * 2.0 - 16.0, 0.0, -20.0)));
    }
    let mut full_sizes = Vec::new();
    let mut t = 0.0;
    for _ in 0..(10.0 / DT) as usize {
        t += DT;
        // 4 bots walk, the rest stand (typical patrol scene)
        for (i, b) in h.bots.iter_mut().enumerate().take(4) {
            b.pos[0] = q::pos(i as f32 * 2.0 - 16.0 + (t as f32 * 0.8).sin() * 3.0);
            b.vel[0] = q::vel((t as f32 * 0.8).cos() * 2.4);
            b.yaw = q::yaw(t as f32 * 0.3);
        }
        let before = h.snapshot_sizes.len();
        h.step(DT, |_, tt, _| Some(scripted(tt, DT)));
        if h.snapshot_sizes.len() > before {
            if let Some(s) = h.server.conns[0].sent.back() {
                full_sizes.push(encode_server(&Header::default(), &ServerMsg::Snapshot(s.clone()), None).len());
            }
        }
    }
    let skip = 10; // first snapshots are full until the first ack
    let delta: f32 = h.snapshot_sizes[skip..].iter().sum::<usize>() as f32 / (h.snapshot_sizes.len() - skip) as f32;
    let full: f32 = full_sizes[skip..].iter().sum::<usize>() as f32 / (full_sizes.len() - skip) as f32;
    let up = h.peers[0].client.stats.last_packet_bytes_up;
    println!("[net] 17 actors (5 moving), 30 Hz: snapshot full {full:.0} B, delta {delta:.0} B ({:.0}%), down {:.1} kB/s; input packet {up} B x 60 Hz = {:.1} kB/s up", 100.0 * delta / full, delta * 30.0 / 1000.0, up as f32 * 60.0 / 1000.0);
    assert!(delta < 0.5 * full, "delta {delta} full {full}");
    assert!(full < MAX_PACKET as f32);
}

#[test]
fn remote_interpolation_tracks_truth_100ms_behind() {
    let mut h = Harness::new(2, LinkCfg::rtt(80.0, 2.0), 9);
    let mut errs = Vec::new();
    for k in 0..(12.0 / DT) as usize {
        h.step(DT, |i, t, _| {
            Some(if i == 1 { scripted(t, DT) } else { InputCmd { dt: q::dt(DT as f32), slot: 0xff, ..Default::default() } })
        });
        if k > 240 {
            let viewer = &h.peers[0].client;
            let Some(id) = h.peers[1].client.actor else { continue };
            if let (Some(v), Some(st)) = (viewer.interpolate(id, h.now), viewer.server_now(h.now)) {
                if let Some(truth) = h.truth_at(id, st - crate::lagcomp::INTERP_DELAY) {
                    errs.push(v.pos.distance(truth));
                }
            }
        }
    }
    let mean = errs.iter().sum::<f32>() / errs.len() as f32;
    let p95 = pct(&mut errs, 0.95);
    println!("[net] interpolation (80 ms RTT, 2% loss): {} samples, error vs server truth at t-100ms mean {:.1} cm p95 {:.1} cm", errs.len(), mean * 100.0, p95 * 100.0);
    assert!(errs.len() > 300);
    assert!(p95 < 0.30, "p95 {p95}");
}

#[test]
fn lag_compensated_shot_hits_what_the_shooter_saw() {
    // peer 0 shoots, peer 1 strafes left/right 10 m in front of it
    let mut h = Harness::new(2, LinkCfg::rtt(60.0, 0.0), 5);
    let mut fired = false;
    let mut aim_yaw = 0.0f32;
    let mut aim_pitch = 0.0f32;
    for k in 0..(6.0 / DT) as usize {
        if k > 60 {
            // aim at peer 1 as interpolated on peer 0's screen
            let c0 = &h.peers[0].client;
            if let (Some(id), Some(_)) = (h.peers[1].client.actor, c0.actor) {
                if let Some(v) = c0.interpolate(id, h.now) {
                    let eye = c0.pred.eye();
                    let d = (v.pos + Vec3::Y * 1.32) - eye;
                    aim_yaw = (-d.x).atan2(-d.z);
                    aim_pitch = (d.y / d.length()).asin();
                }
            }
        }
        let fire_now = k == (4.5 / DT) as usize;
        fired |= fire_now;
        h.step(DT, |i, t, _| {
            let base = InputCmd { dt: q::dt(DT as f32), slot: 0xff, ..Default::default() };
            Some(if i == 0 {
                InputCmd { yaw: q::yaw(aim_yaw), pitch: q::pitch(aim_pitch), buttons: if fire_now { btn::FIRE } else { 0 }, ..base }
            } else {
                // face the shooter, strafe at run speed, reversing every 1.5 s
                let dir = if (t / 1.5) as i32 % 2 == 0 { 1.0 } else { -1.0 };
                InputCmd { move_x: q::axis(dir), yaw: q::yaw(0.0), ..base }
            })
        });
        if k == 30 {
            // put peer 1 ten metres in front of peer 0 (server-side setup)
            let p0 = h.server.conns[0].sim.pos;
            h.server.conns[1].sim.pos = p0 + Vec3::new(0.0, 0.0, -10.0);
        }
    }
    assert!(fired);
    let (shot, verdict) = h.verdicts.iter().find(|v| v.0.shooter == h.peers[0].client.actor.unwrap()).copied().expect("shot reached the server");
    println!("[net] lag comp (60 ms link RTT, server-measured {:.0} ms): rewind {:.0} ms, verdict {:?}", h.server.conns[0].ack.rtt * 1000.0, shot.rewind * 1000.0, verdict);
    assert!(matches!(verdict, ShotVerdict::Hit { victim, .. } if victim == EntityId(h.peers[1].client.actor.unwrap())), "{verdict:?}");
    assert!(shot.rewind > 0.1 && shot.rewind <= crate::lagcomp::MAX_REWIND);
    // the same ray against the CURRENT boxes misses (target moved on)
    let now_tick = h.hist_tick - 1;
    let v_now = crate::lagcomp::validate_shot(&h.history, now_tick, shot.origin, shot.dir, &[], EntityId(shot.shooter));
    println!("[net] same ray without rewind: {v_now:?}");
    assert!(!matches!(v_now, ShotVerdict::Hit { .. }), "without lag compensation the shot misses");
}

#[test]
fn real_udp_loopback_session() {
    let mut srv_link = UdpLink::bind(0).unwrap();
    let port = srv_link.sock.local_addr().unwrap().port();
    let mut cli_link = UdpLink::connect(format!("127.0.0.1:{port}").parse().unwrap()).unwrap();
    let mut server = Server::new(ServerCfg::default(), 1);
    let mut client = Client::new(77);
    let t0 = std::time::Instant::now();
    let bots = vec![bot(100, Vec3::new(0.0, 0.0, -10.0))];
    let mut last = 0.0;
    // At least 1.5 s; a loaded machine gets up to 10 s for the snapshots asserted below (it used to deliver 17-26 in 1.5 s).
    while t0.elapsed().as_secs_f64() < 1.5 || client.stats.snapshots <= 20 && t0.elapsed().as_secs_f64() < 10.0 {
        let now = t0.elapsed().as_secs_f64();
        let dt = now - last;
        last = now;
        client.update(now);
        if client.connected() {
            client.input_frame(scripted(now, dt), dt as f32, now, &[]);
        }
        for b in client.outbox.drain(..) {
            cli_link.send(None, &b);
        }
        while let Some((from, d)) = srv_link.recv() {
            server.handle(from, &d, now, &[]);
        }
        server.snapshot(now, &bots, &[], &[]);
        for (to, b) in server.outbox.drain(..) {
            srv_link.send(Some(to), &b);
        }
        while let Some((_, d)) = cli_link.recv() {
            client.handle(&d, now, &[]);
        }
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    println!("[net] UDP loopback: {} snapshots, rtt {:.1} ms, pred err max {:.2} cm", client.stats.snapshots, client.ack.rtt * 1000.0, client.stats.pred_error_max * 100.0);
    assert!(client.connected());
    assert!(client.stats.snapshots > 20);
    assert!(client.snaps.back().unwrap().0.actor(100).is_some());
    assert!(client.stats.pred_error_max < 0.05);
}

/// Frames longer than the server's per-command cap (< 20 fps) are split: nothing rejected, nothing mispredicted, and
/// the player covers the same ground as at 60 fps.
#[test]
fn slow_frames_are_split_and_never_rejected() {
    let run = |frame: f64| {
        let mut server = Server::new(ServerCfg::default(), 1);
        let mut client = Client::new(5);
        let from: std::net::SocketAddr = "127.0.0.1:4000".parse().unwrap();
        let (mut now, mut x0) = (0.0, None);
        while now < 4.0 {
            now += frame;
            client.update(now);
            if client.connected() {
                let cmd = InputCmd { move_x: q::axis(0.0), move_y: q::axis(1.0), buttons: 0, ..scripted(0.5, frame) };
                if client.input_frame(cmd, frame as f32, now, &[]).is_some() && x0.is_none() {
                    x0 = Some((now, client.pred.pos));
                }
            }
            for b in client.outbox.drain(..) {
                server.handle(from, &b, now, &[]);
            }
            server.snapshot(now, &[], &[], &[]);
            for (_, b) in server.outbox.drain(..) {
                client.handle(&b, now, &[]);
            }
        }
        let (t, p) = x0.unwrap();
        (server.stats.rejected_inputs, client.stats.pred_error_max, client.pred.pos.distance(p) as f64 / (now - t))
    };
    let (_, _, v60) = run(1.0 / 60.0);
    for frame in [0.064, 0.1, 0.2] {
        let (rejected, err, v) = run(frame);
        println!("[net] {:.0} ms frames: rejected {rejected}, pred err max {:.2} cm, speed {v:.2} vs {v60:.2} m/s", frame * 1e3, err * 100.0);
        assert_eq!(rejected, 0);
        assert!(err < 0.05, "{err}");
        assert!((v / v60 - 1.0).abs() < 0.05, "{v} vs {v60}");
    }
}

#[test]
fn client_recovers_after_a_long_stall() {
    // the client process freezes 20 s (> server timeout 15 s): it must re-handshake
    let mut h = Harness::new(1, LinkCfg::rtt(40.0, 0.0), 6);
    h.run(2.0, DT, |_, t, _| Some(scripted(t, DT)));
    let first = h.peers[0].client.actor;
    // stall: the client sends nothing and receives nothing
    let stalled = std::mem::replace(&mut h.peers[0].client, Client::new(1));
    h.run(20.0, DT, |_, _, _| None);
    h.peers[0].client = stalled;
    h.run(6.0, DT, |_, t, _| Some(scripted(t, DT)));
    let c = &h.peers[0].client;
    println!("[net] stall recovery: reconnects {}, actor {:?} -> {:?}, snapshots {}, decode errors {}", c.reconnects, first, c.actor, c.stats.snapshots, c.stats.decode_errors);
    assert!(c.connected() && c.reconnects >= 1);
    assert!(c.snaps.back().is_some_and(|s| h.server.tick - s.0.tick < 5));
}
