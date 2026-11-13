//! Deterministic loopback harness: one `Server`, N `Client`s, each over its own
//! seeded `LossyLink`, a virtual clock, bots as plain `ActorState`s, and the
//! server's `HitboxHistory` filled from `lagcomp::simple_hitboxes` every step.
//! Used by `tests` and `exploits`.
use crate::client::Client;
use crate::lagcomp::{simple_hitboxes, validate_shot, ShotVerdict, TickClock};
use crate::link::{LinkCfg, LossyLink};
use crate::msg::*;
use crate::server::{Server, ServerCfg, ShotReq};
use co_ballistics::HitboxHistory;
use co_core::{Aabb, EntityId, Vec3};
use std::net::SocketAddr;

pub struct Peer {
    pub client: Client,
    pub link: LossyLink,
    pub addr: SocketAddr,
}

pub struct Harness {
    pub server: Server,
    pub peers: Vec<Peer>,
    pub now: f64,
    pub solids: Vec<Aabb>,
    pub bots: Vec<ActorState>,
    pub history: HitboxHistory,
    pub clock: TickClock,
    pub hist_tick: u32,
    pub verdicts: Vec<(ShotReq, ShotVerdict)>,
    /// (time, actor, pos) authoritative trajectory of every client actor.
    pub truth: Vec<(f64, u32, Vec3)>,
    pub snapshot_sizes: Vec<usize>,
}

pub fn addr(i: usize) -> SocketAddr {
    format!("10.0.0.{}:{}", i + 2, 40000 + i).parse().unwrap()
}

impl Harness {
    pub fn new(n: usize, cfg: LinkCfg, seed: u64) -> Self {
        let peers = (0..n).map(|i| Peer { client: Client::new(1000 + i as u32), link: LossyLink::new(cfg, seed + i as u64 * 7919), addr: addr(i) }).collect();
        Self {
            server: Server::new(ServerCfg::default(), seed),
            peers,
            now: 0.0,
            solids: Vec::new(),
            bots: Vec::new(),
            history: HitboxHistory::new(64),
            clock: TickClock::default(),
            hist_tick: 0,
            verdicts: Vec::new(),
            truth: Vec::new(),
            snapshot_sizes: Vec::new(),
        }
    }

    /// Advance the virtual clock by `dt`; `input(peer, t)` gives each connected
    /// client's command for this frame (None = no input this frame).
    pub fn step(&mut self, dt: f64, mut input: impl FnMut(usize, f64, &Client) -> Option<InputCmd>) {
        self.now += dt;
        let now = self.now;
        // clients: handshake + input
        for (i, p) in self.peers.iter_mut().enumerate() {
            p.client.update(now);
            if p.client.connected() {
                if let Some(c) = input(i, now, &p.client) {
                    p.client.input(c, now, &self.solids);
                }
            }
            for b in p.client.outbox.drain(..) {
                p.link.up.push(now, &b);
            }
        }
        // server: receive
        for p in &mut self.peers {
            for d in p.link.up.pop_due(now) {
                self.server.handle(p.addr, &d, now, &self.solids);
            }
        }
        // hit-box history (server side, after movement)
        let tick = self.hist_tick;
        self.hist_tick += 1;
        let frame = self.history.begin(tick);
        for c in &self.server.conns {
            frame.push_actor(EntityId(c.actor), &simple_hitboxes(c.sim.pos), None, None);
            self.truth.push((now, c.actor, c.sim.pos));
        }
        for b in &self.bots {
            if b.alive {
                frame.push_actor(EntityId(b.id), &simple_hitboxes(Vec3::from(b.pos_m())), None, None);
            }
        }
        self.clock.record(tick, now);
        // resolve shots with lag compensation
        for s in std::mem::take(&mut self.server.shots) {
            let t = self.clock.tick_at(s.time - s.rewind).unwrap_or(tick);
            let v = validate_shot(&self.history, t, s.origin, s.dir, &self.solids, EntityId(s.shooter));
            self.verdicts.push((s, v));
        }
        // snapshots
        if self.server.snapshot(now, &self.bots, &[], &self.solids) {
            self.snapshot_sizes.push(self.server.stats.snapshot_bytes_last);
        }
        for (to, b) in self.server.outbox.drain(..) {
            if let Some(p) = self.peers.iter_mut().find(|p| p.addr == to) {
                p.link.down.push(now, &b);
            }
        }
        for p in &mut self.peers {
            for d in p.link.down.pop_due(now) {
                p.client.handle(&d, now, &self.solids);
            }
        }
    }

    pub fn run(&mut self, secs: f64, dt: f64, mut input: impl FnMut(usize, f64, &Client) -> Option<InputCmd>) {
        let n = (secs / dt).round() as usize;
        for _ in 0..n {
            self.step(dt, &mut input);
        }
    }

    /// Server truth for `actor` at time `t` (linear between recorded steps).
    pub fn truth_at(&self, actor: u32, t: f64) -> Option<Vec3> {
        let mut prev: Option<(f64, Vec3)> = None;
        for &(tt, a, p) in &self.truth {
            if a != actor {
                continue;
            }
            if tt >= t {
                return Some(match prev {
                    Some((t0, p0)) if tt > t0 => p0.lerp(p, ((t - t0) / (tt - t0)) as f32),
                    _ => p,
                });
            }
            prev = Some((tt, p));
        }
        prev.map(|p| p.1)
    }
}

/// A plausible scripted player: sprints, strafes, turns, jumps, crouches.
pub fn scripted(t: f64, dt: f64) -> InputCmd {
    let phase = (t % 8.0) as f32;
    let (mx, my, mut b) = match phase {
        p if p < 2.0 => (0.0, 1.0, btn::SPRINT),
        p if p < 3.5 => (1.0, 0.3, 0),
        p if p < 5.0 => (-0.7, -0.7, btn::AIM),
        p if p < 6.0 => (0.0, 0.0, 0),
        _ => (0.2, 1.0, 0),
    };
    if (t % 3.0) < dt {
        b |= btn::JUMP;
    }
    if (6.5..6.5 + dt).contains(&(t % 8.0)) || (7.5..7.5 + dt).contains(&(t % 8.0)) {
        b |= btn::CROUCH_TOGGLE;
    }
    let yaw = (t * 0.6).sin() as f32 * 1.5;
    InputCmd { seq: 0, dt: q::dt(dt as f32), move_x: q::axis(mx), move_y: q::axis(my), yaw: q::yaw(yaw), pitch: q::pitch(0.05), buttons: b, slot: 0xff, view_ms: 0 }
}

/// Bot `id` (enemy team) standing at `pos`.
pub fn bot(id: u32, pos: Vec3) -> ActorState {
    ActorState { id, team: 1, pos: [q::pos(pos.x), q::pos(pos.y), q::pos(pos.z)], vel: [0; 3], yaw: 0, pitch: 0, stance: 0, gait: 0, hp: 200, alive: true, grounded: true }
}
