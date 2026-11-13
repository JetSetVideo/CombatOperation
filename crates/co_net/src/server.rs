//! Authoritative server: sessions, input validation, movement authority,
//! fire-rate limits, per-client interest filtering (anti info-leak) and
//! delta-compressed snapshots. Transport-agnostic: feed datagrams to `handle`,
//! call `snapshot` every frame, drain `outbox`.
//!
//! Defences (each proved in `exploits`):
//! * movement: clients send inputs, never positions; the server simulates them
//!   (`sim::step`) so teleporting is impossible by construction; per-input dt is
//!   capped (`sim::MAX_DT`) and the sum of dt may not run ahead of the wall clock by
//!   more than `budget_slack` (speed hack via inflated/extra frames is rejected);
//!   seq jumps > `max_seq_jump` are rejected.
//! * fire rate: one shot per `fire_interval` of SERVER sim time.
//! * shots are re-traced by the server (`lagcomp::validate_shot`): walls block.
//! * sessions: a random 32-bit token per (address, actor); wrong token = dropped
//!   (forged entity ids / spoofed packets); duplicates/replays dropped by `AckState`
//!   and by input seq ordering.
//! * info leak: see `Server::visible` for the radar rule.
use crate::lagcomp::{first_solid, rewind_for};
use crate::link::{AckState, Rng64};
use crate::msg::*;
use crate::sim::{self, MoveParams, PlayerSim};
use co_core::{Aabb, Ray, Vec3};
use std::collections::VecDeque;
use std::net::SocketAddr;

#[derive(Clone, Copy, Debug)]
pub struct ServerCfg {
    pub snapshot_hz: f64,
    pub max_clients: usize,
    /// Minimum seconds between two accepted shots (600 rpm).
    pub fire_interval: f64,
    /// Enemies inside this radius are always sent (the HUD radar shows them: hud.rs RADAR_M).
    pub radar_m: f32,
    /// Enemies in clear line of sight are sent up to this distance.
    pub view_m: f32,
    /// Enemies that fired within `loud_for` seconds are sent up to this distance (heard).
    pub hearing_m: f32,
    pub loud_for: f64,
    /// Sim time a client may run ahead of the wall clock (jitter bursts), seconds.
    pub budget_slack: f64,
    pub max_seq_jump: u32,
    pub first_actor_id: u32,
    pub timeout_s: f64,
}

impl Default for ServerCfg {
    fn default() -> Self {
        Self { snapshot_hz: 30.0, max_clients: 8, fire_interval: 0.1, radar_m: 45.0, view_m: 200.0, hearing_m: 120.0, loud_for: 2.0, budget_slack: 0.25, max_seq_jump: 64, first_actor_id: 2, timeout_s: 15.0 }
    }
}

/// Older acked baselines are not used (the client keeps 32 snapshots): full snapshot instead.
pub const MAX_BASELINE_AGE: u32 = 16;

pub mod reject {
    pub const FULL: u8 = 1;
}

#[derive(Clone, Debug)]
pub struct Conn {
    pub addr: SocketAddr,
    pub token: u32,
    pub actor: u32,
    pub team: u8,
    pub ack: AckState,
    pub sim: PlayerSim,
    /// Last input seq applied (0 = none yet).
    pub last_seq: u32,
    pub connected_at: f64,
    pub sim_time: f64,
    pub last_fire: f64,
    pub last_heard: f64,
    /// Snapshots sent (delta baselines), newest last.
    pub sent: VecDeque<Snapshot>,
    pub acked_tick: Option<u32>,
    pub rejected: u32,
    pub shots: u32,
    pub bytes_down: u64,
    pub bytes_up: u64,
    pub snapshots: u64,
}

/// A shot the server accepted; the host resolves it with `lagcomp::validate_shot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotReq {
    pub shooter: u32,
    pub origin: Vec3,
    pub dir: Vec3,
    /// Seconds to rewind the hit boxes (capped, from the server-measured RTT).
    pub rewind: f64,
    pub time: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ServerStats {
    pub bad_packets: u64,
    pub forged: u64,
    pub dupes: u64,
    pub rejected_inputs: u64,
    pub fire_blocked: u64,
    pub bytes_up: u64,
    pub bytes_down: u64,
    pub snapshots: u64,
    pub snapshot_bytes_last: usize,
}

pub struct Server {
    pub cfg: ServerCfg,
    pub params: MoveParams,
    pub conns: Vec<Conn>,
    rng: Rng64,
    pub tick: u32,
    next_actor: u32,
    next_event: u32,
    /// (event id, first snapshot tick carrying it, time, event)
    pub events: VecDeque<(u32, u32, f64, NetEvent)>,
    pub shots: Vec<ShotReq>,
    pub outbox: Vec<(SocketAddr, Vec<u8>)>,
    last_snapshot: f64,
    /// (actor id, time) of recent gunfire, for the hearing rule.
    loud: VecDeque<(u32, f64)>,
    pub spawn: Vec3,
    pub spawn_yaw: f32,
    pub stats: ServerStats,
}

impl Server {
    pub fn new(cfg: ServerCfg, seed: u64) -> Self {
        Self {
            next_actor: cfg.first_actor_id,
            cfg,
            params: MoveParams::default(),
            conns: Vec::new(),
            rng: Rng64::new(seed),
            tick: 0,
            next_event: 1,
            events: VecDeque::new(),
            shots: Vec::new(),
            outbox: Vec::new(),
            last_snapshot: f64::NEG_INFINITY,
            loud: VecDeque::new(),
            spawn: Vec3::ZERO,
            spawn_yaw: 0.0,
            stats: ServerStats::default(),
        }
    }

    pub fn conn(&self, actor: u32) -> Option<&Conn> {
        self.conns.iter().find(|c| c.actor == actor)
    }

    fn send(&mut self, i: usize, m: &ServerMsg, base: Option<&Snapshot>, now: f64) {
        let c = &mut self.conns[i];
        let (seq, ack, ack_bits) = c.ack.stamp(now);
        let b = encode_server(&Header { kind: 0, token: c.token, seq, ack, ack_bits }, m, base);
        c.bytes_down += b.len() as u64;
        self.stats.bytes_down += b.len() as u64;
        self.outbox.push((c.addr, b));
    }

    /// One incoming datagram.
    pub fn handle(&mut self, from: SocketAddr, data: &[u8], now: f64, solids: &[Aabb]) {
        self.stats.bytes_up += data.len() as u64;
        let (h, m) = match decode_client(data) {
            Ok(x) => x,
            Err(_) => {
                self.stats.bad_packets += 1;
                return;
            }
        };
        if let ClientMsg::Hello { nonce } = m {
            if let Some(i) = self.conns.iter().position(|c| c.addr == from) {
                // re-handshake (client restarted its session): fresh ack window and
                // no delta baseline, the client dropped its snapshots
                let c = &mut self.conns[i];
                c.ack = AckState::default();
                c.acked_tick = None;
                c.sent.clear();
                c.last_heard = now;
                let (token, actor) = (c.token, c.actor);
                self.send(i, &ServerMsg::Welcome { token, actor, nonce }, None, now);
                return;
            }
            if self.conns.len() >= self.cfg.max_clients {
                let b = encode_server(&Header::default(), &ServerMsg::Reject { reason: reject::FULL }, None);
                self.outbox.push((from, b));
                return;
            }
            let token = (self.rng.next_u64() as u32).max(1);
            let actor = self.next_actor;
            self.next_actor += 1;
            let k = self.conns.len() as f32;
            let pos = self.spawn + Vec3::new(1.5 + 1.5 * k, 0.0, 0.0);
            self.conns.push(Conn {
                addr: from,
                token,
                actor,
                team: 0,
                ack: AckState::default(),
                sim: PlayerSim::at(pos, self.spawn_yaw),
                last_seq: 0,
                connected_at: now,
                sim_time: 0.0,
                last_fire: f64::NEG_INFINITY,
                last_heard: now,
                sent: VecDeque::new(),
                acked_tick: None,
                rejected: 0,
                shots: 0,
                bytes_down: 0,
                bytes_up: 0,
                snapshots: 0,
            });
            let i = self.conns.len() - 1;
            self.send(i, &ServerMsg::Welcome { token, actor, nonce }, None, now);
            return;
        }
        let Some(i) = self.conns.iter().position(|c| c.addr == from && c.token == h.token && h.token != 0) else {
            self.stats.forged += 1;
            return;
        };
        if !self.conns[i].ack.receive(h.seq, h.ack, h.ack_bits, now) {
            self.stats.dupes += 1;
            return;
        }
        self.conns[i].last_heard = now;
        self.conns[i].bytes_up += data.len() as u64;
        match m {
            ClientMsg::Bye => {
                self.conns.remove(i);
            }
            ClientMsg::Input { ack_tick, cmds } => {
                let c = &mut self.conns[i];
                // Only ticks we actually sent can become a delta baseline.
                if c.sent.iter().any(|s| s.tick == ack_tick) && c.acked_tick.is_none_or(|t| ack_tick > t) {
                    c.acked_tick = Some(ack_tick);
                }
                for cmd in cmds.iter().rev() {
                    self.apply_input(i, cmd, now, solids);
                }
            }
            ClientMsg::Hello { .. } => {}
        }
    }

    fn apply_input(&mut self, i: usize, cmd: &InputCmd, now: f64, solids: &[Aabb]) {
        let cfg = self.cfg;
        let c = &mut self.conns[i];
        if cmd.seq <= c.last_seq {
            return; // redundant copy or replay
        }
        let mut bad = false;
        if c.last_seq != 0 && cmd.seq - c.last_seq > cfg.max_seq_jump {
            bad = true; // seq fast-forward
        }
        let dt = cmd.dt_s() as f64;
        if dt > sim::MAX_DT as f64 + 1e-6 {
            bad = true; // inflated frame time
        }
        let budget = (now - c.connected_at) + cfg.budget_slack - c.sim_time;
        if dt > budget {
            bad = true; // more sim time than wall time: speed hack
        }
        if bad {
            c.rejected += 1;
            self.stats.rejected_inputs += 1;
            if cmd.seq > c.last_seq && cmd.seq - c.last_seq <= cfg.max_seq_jump {
                c.last_seq = cmd.seq;
            }
            return;
        }
        sim::step(&mut c.sim, cmd, &self.params, solids);
        c.sim_time += dt;
        c.last_seq = cmd.seq;
        if cmd.has(btn::FIRE) && c.sim.stance <= 2 {
            if c.sim_time - c.last_fire >= cfg.fire_interval - 1e-6 {
                c.last_fire = c.sim_time;
                c.shots += 1;
                let shot = ShotReq { shooter: c.actor, origin: c.sim.eye(), dir: c.sim.aim_dir(), rewind: rewind_for(c.ack.rtt, (cmd.view_ms != 0).then(|| now - cmd.view_ms as f64 / 1000.0)), time: now };
                let actor = c.actor;
                self.shots.push(shot);
                self.loud.push_back((actor, now));
            } else {
                self.stats.fire_blocked += 1;
            }
        }
    }

    /// Queue an event for every client (carried until acked).
    pub fn push_event(&mut self, e: NetEvent, now: f64) {
        let id = self.next_event;
        self.next_event += 1;
        if let NetEvent::Shot { shooter, .. } = e {
            self.loud.push_back((shooter, now));
        }
        self.events.push_back((id, self.tick.wrapping_add(1), now, e));
    }

    /// Marks an actor (bot, host player) as having made gunfire noise now.
    pub fn note_loud(&mut self, actor: u32, now: f64) {
        self.loud.push_back((actor, now));
    }

    /// Authoritative state of a client's actor (hp/alive supplied by the caller).
    pub fn conn_state(c: &Conn, hp: f32, alive: bool) -> ActorState {
        let s = &c.sim;
        ActorState {
            id: c.actor,
            team: c.team,
            pos: [q::pos(s.pos.x), q::pos(s.pos.y), q::pos(s.pos.z)],
            vel: [q::vel(s.vel.x), q::vel(s.vel.y), q::vel(s.vel.z)],
            yaw: q::yaw(s.yaw),
            pitch: q::pitch(s.pitch),
            stance: s.stance,
            gait: s.gait,
            hp: q::hp(hp),
            alive,
            grounded: s.grounded,
        }
    }

    /// INFO-LEAK RULE. A client receives an actor when it is
    ///   (a) itself or on its team, or
    ///   (b) an enemy within `radar_m` (45 m, what the HUD radar legitimately shows), or
    ///   (c) an enemy within `view_m` (200 m) with a clear eye-to-head OR eye-to-chest
    ///       line through the world solids, or
    ///   (d) an enemy within `hearing_m` (120 m) that fired in the last `loud_for` (2 s).
    /// Anything else is never encoded, so a wall-hack client has nothing to draw.
    pub fn visible(&self, viewer: &ActorState, target: &ActorState, solids: &[Aabb], now: f64) -> bool {
        if viewer.id == target.id || viewer.team == target.team {
            return true;
        }
        let vp = Vec3::from(viewer.pos_m());
        let tp = Vec3::from(target.pos_m());
        let d = vp.distance(tp);
        if d <= self.cfg.radar_m {
            return true;
        }
        if d <= self.cfg.hearing_m && self.loud.iter().any(|&(a, t)| a == target.id && now - t <= self.cfg.loud_for) {
            return true;
        }
        if d > self.cfg.view_m {
            return false;
        }
        let eye = vp + Vec3::Y * sim::EYE[viewer.stance.min(2) as usize];
        for h in [1.65, 1.3] {
            let to = tp + Vec3::Y * h;
            let dir = to - eye;
            let len = dir.length();
            if len < 1e-3 {
                return true;
            }
            if first_solid(solids, &Ray::new(eye, dir / len), len).is_none() {
                return true;
            }
        }
        false
    }

    /// Builds + sends snapshots at `snapshot_hz`. `actors`: every non-client actor
    /// (host player, bots) plus optionally client actors (their movement fields are
    /// overwritten from the server sim). Returns true when a tick was sent.
    pub fn snapshot(&mut self, now: f64, actors: &[ActorState], projectiles: &[ProjState], solids: &[Aabb]) -> bool {
        if now - self.last_snapshot < 1.0 / self.cfg.snapshot_hz - 1e-9 {
            return false;
        }
        self.last_snapshot = now;
        self.tick = self.tick.wrapping_add(1);
        self.conns.retain(|c| now - c.last_heard < self.cfg.timeout_s);
        while self.loud.front().is_some_and(|&(_, t)| now - t > self.cfg.loud_for) {
            self.loud.pop_front();
        }
        while self.events.front().is_some_and(|e| now - e.2 > 2.0) {
            self.events.pop_front();
        }
        let mut all: Vec<ActorState> = actors.iter().filter(|a| self.conn(a.id).is_none()).copied().collect();
        for c in &self.conns {
            let given = actors.iter().find(|a| a.id == c.actor);
            all.push(Self::conn_state(c, given.map_or(100.0, |g| q::unhp(g.hp)), given.is_none_or(|g| g.alive)));
        }
        all.sort_by_key(|a| a.id);
        all.dedup_by_key(|a| a.id);
        all.truncate(MAX_ACTORS);
        for i in 0..self.conns.len() {
            let me = all.iter().find(|a| a.id == self.conns[i].actor).copied().unwrap_or_default();
            let vis: Vec<ActorState> = all.iter().filter(|a| self.visible(&me, a, solids, now)).copied().collect();
            let mp = Vec3::from(me.pos_m());
            let projs: Vec<ProjState> = projectiles
                .iter()
                .filter(|p| Vec3::new(q::unpos(p.pos[0]), q::unpos(p.pos[1]), q::unpos(p.pos[2])).distance(mp) < 150.0)
                .take(MAX_PROJ)
                .copied()
                .collect();
            let acked = self.conns[i].acked_tick;
            let evs: Vec<(u32, NetEvent)> = self
                .events
                .iter()
                .filter(|e| acked.is_none_or(|a| e.1 > a))
                .map(|e| (e.0, e.3))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .take(MAX_EVENTS)
                .rev()
                .collect();
            let snap = Snapshot { tick: self.tick, server_ms: (now * 1000.0).max(0.0) as u32, you: self.conns[i].actor, last_input: self.conns[i].last_seq, actors: vis, projectiles: projs, events: evs };
            let base = acked.and_then(|t| self.conns[i].sent.iter().find(|s| s.tick == t)).filter(|b| self.tick.wrapping_sub(b.tick) <= MAX_BASELINE_AGE).cloned();
            let before = self.stats.bytes_down;
            self.send(i, &ServerMsg::Snapshot(snap.clone()), base.as_ref(), now);
            self.stats.snapshot_bytes_last = (self.stats.bytes_down - before) as usize;
            self.stats.snapshots += 1;
            let c = &mut self.conns[i];
            c.snapshots += 1;
            c.sent.push_back(snap);
            while c.sent.len() > 64 {
                c.sent.pop_front();
            }
        }
        true
    }
}
