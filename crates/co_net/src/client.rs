//! Client: handshake, input sending with redundancy, client-side prediction +
//! server reconciliation (replay of unacked inputs), and entity interpolation of
//! remote actors `INTERP_DELAY` (100 ms) in the past.
use crate::lagcomp::INTERP_DELAY;
use crate::link::AckState;
use crate::msg::*;
use crate::sim::{self, MoveParams, PlayerSim};
use co_core::{Aabb, Vec3};
use std::collections::VecDeque;

/// Interpolated view of a remote actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoteView {
    pub id: u32,
    pub team: u8,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub stance: u8,
    pub gait: u8,
    pub hp: f32,
    pub alive: bool,
    pub grounded: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ClientStats {
    pub bytes_up: u64,
    pub bytes_down: u64,
    pub decode_errors: u64,
    pub snapshots: u64,
    pub reconciliations: u64,
    /// Misprediction found at the last reconciliation (m), before correction.
    pub pred_error: f32,
    pub pred_error_max: f32,
    pub pred_error_sum: f64,
    pub last_packet_bytes_up: usize,
    pub last_snapshot_bytes: usize,
}

pub struct Client {
    pub nonce: u32,
    pub token: u32,
    pub actor: Option<u32>,
    pub ack: AckState,
    pub params: MoveParams,
    seq: u32,
    /// Unacked inputs with the predicted state after each.
    pub pending: VecDeque<(InputCmd, PlayerSim)>,
    pub pred: PlayerSim,
    /// Visual smoothing of corrections: drawn position = pred.pos + smooth.
    pub smooth: Vec3,
    /// Received snapshots (baselines + interpolation), sorted by tick.
    pub snaps: VecDeque<(Snapshot, f64)>,
    pub latest_tick: Option<u32>,
    clock_offset: Option<f64>,
    pub last_event: u32,
    pub new_events: Vec<NetEvent>,
    hello_at: f64,
    pub outbox: Vec<Vec<u8>>,
    pub stats: ClientStats,
    pub rejected: bool,
    /// Last time a valid server packet arrived (local clock).
    pub last_rx: f64,
    pub reconnects: u32,
}

impl Client {
    pub fn new(nonce: u32) -> Self {
        Self {
            nonce,
            token: 0,
            actor: None,
            ack: AckState::default(),
            params: MoveParams::default(),
            seq: 0,
            pending: VecDeque::new(),
            pred: PlayerSim::default(),
            smooth: Vec3::ZERO,
            snaps: VecDeque::new(),
            latest_tick: None,
            clock_offset: None,
            last_event: 0,
            new_events: Vec::new(),
            hello_at: f64::NEG_INFINITY,
            outbox: Vec::new(),
            stats: ClientStats::default(),
            rejected: false,
            last_rx: 0.0,
            reconnects: 0,
        }
    }

    pub fn connected(&self) -> bool {
        self.actor.is_some()
    }

    fn push(&mut self, b: Vec<u8>) {
        self.stats.bytes_up += b.len() as u64;
        self.stats.last_packet_bytes_up = b.len();
        self.outbox.push(b);
    }

    /// Server silent this long (s): drop the session and handshake again (the
    /// server may have timed us out during a long stall).
    pub const RECONNECT_AFTER: f64 = 4.0;

    /// Sends Hello every 0.25 s until welcomed; re-handshakes after a long silence.
    pub fn update(&mut self, now: f64) {
        if self.actor.is_some() && now - self.last_rx > Self::RECONNECT_AFTER {
            self.actor = None;
            self.token = 0;
            self.latest_tick = None;
            self.snaps.clear();
            self.pending.clear();
            self.clock_offset = None;
            self.ack = AckState::default();
            self.reconnects += 1;
        }
        if self.actor.is_none() && now - self.hello_at >= 0.25 {
            self.hello_at = now;
            let (seq, ack, ack_bits) = self.ack.stamp(now);
            let b = encode_client(&Header { kind: 0, token: 0, seq, ack, ack_bits }, &ClientMsg::Hello { nonce: self.nonce });
            self.push(b);
        }
    }

    pub fn handle(&mut self, data: &[u8], now: f64, solids: &[Aabb]) {
        self.stats.bytes_down += data.len() as u64;
        let snaps = &self.snaps;
        let decoded = decode_server(data, |t| snaps.iter().find(|s| s.0.tick == t).map(|s| &s.0));
        let (h, m) = match decoded {
            Ok(x) => x,
            Err(_) => {
                self.stats.decode_errors += 1;
                return;
            }
        };
        match m {
            ServerMsg::Welcome { token, actor, nonce } => {
                if nonce == self.nonce && self.actor.is_none() {
                    self.last_rx = now;
                    self.token = token;
                    self.actor = Some(actor);
                    self.ack = AckState::default();
                    let _ = self.ack.receive(h.seq, h.ack, h.ack_bits, now);
                }
            }
            ServerMsg::Reject { .. } => self.rejected = true,
            ServerMsg::Snapshot(s) => {
                if h.token != self.token || self.actor.is_none() {
                    return;
                }
                if !self.ack.receive(h.seq, h.ack, h.ack_bits, now) {
                    return;
                }
                self.last_rx = now;
                self.stats.snapshots += 1;
                self.stats.last_snapshot_bytes = data.len();
                self.on_snapshot(s, now, solids);
            }
        }
    }

    fn on_snapshot(&mut self, s: Snapshot, now: f64, solids: &[Aabb]) {
        let sample = s.server_ms as f64 / 1000.0 - now;
        self.clock_offset = Some(match self.clock_offset {
            None => sample,
            // fast toward later arrivals' minimum delay, slow otherwise
            Some(o) => o + (sample - o) * if sample > o { 0.2 } else { 0.05 },
        });
        for (id, e) in &s.events {
            if *id > self.last_event {
                self.new_events.push(*e);
            }
        }
        if let Some(m) = s.events.iter().map(|e| e.0).max() {
            self.last_event = self.last_event.max(m);
        }
        let newest = self.latest_tick.is_none_or(|t| s.tick.wrapping_sub(t) < 0x8000_0000 && s.tick != t);
        if newest {
            self.latest_tick = Some(s.tick);
            self.reconcile(&s, solids);
        }
        if !self.snaps.iter().any(|x| x.0.tick == s.tick) {
            let pos = self.snaps.iter().position(|x| x.0.tick.wrapping_sub(s.tick) < 0x8000_0000).unwrap_or(self.snaps.len());
            self.snaps.insert(pos, (s, now));
            while self.snaps.len() > 32 {
                self.snaps.pop_front();
            }
        }
    }

    fn reconcile(&mut self, s: &Snapshot, solids: &[Aabb]) {
        let Some(me) = self.actor.and_then(|id| s.actor(id)) else { return };
        let auth = Vec3::from(me.pos_m());
        // what we had predicted for the same input
        let predicted_then = self.pending.iter().find(|(c, _)| c.seq == s.last_input).map(|(_, st)| st.pos);
        let last_cmd = self.pending.iter().find(|(c, _)| c.seq == s.last_input).map(|(c, _)| *c);
        while self.pending.front().is_some_and(|(c, _)| c.seq <= s.last_input) {
            self.pending.pop_front();
        }
        let before = self.pred.pos;
        let mut st = self.pred;
        st.pos = auth;
        st.vel = Vec3::from(me.vel_ms());
        st.stance = me.stance;
        st.gait = me.gait;
        st.grounded = me.grounded;
        if let Some(c) = last_cmd {
            st.yaw = q::unyaw(c.yaw);
            st.pitch = q::unpitch(c.pitch);
            st.prev_buttons = c.buttons;
        } else if s.last_input == 0 {
            st.yaw = q::unyaw(me.yaw);
            st.pitch = q::unpitch(me.pitch);
        }
        for (c, after) in self.pending.iter_mut() {
            sim::step(&mut st, c, &self.params, solids);
            *after = st;
        }
        self.pred = st;
        if let Some(p) = predicted_then {
            let e = p.distance(auth);
            self.stats.pred_error = e;
            self.stats.pred_error_max = self.stats.pred_error_max.max(e);
            self.stats.pred_error_sum += e as f64;
            self.stats.reconciliations += 1;
        }
        // keep the drawn position continuous; the offset decays in `render_pos`
        let jump = before - self.pred.pos;
        if jump.length() < 2.0 {
            self.smooth += jump;
        } else {
            self.smooth = Vec3::ZERO; // too far: snap
        }
    }

    /// Records + predicts one local input, sends the last `REDUNDANCY` unacked inputs.
    pub fn input(&mut self, mut cmd: InputCmd, now: f64, solids: &[Aabb]) -> Option<InputCmd> {
        self.actor?;
        // predict only from a server state: wait for the first snapshot
        self.latest_tick?;
        self.seq += 1;
        cmd.seq = self.seq;
        cmd.view_ms = self.render_time(now).map_or(0, |t| (t * 1000.0).max(1.0) as u32);
        sim::step(&mut self.pred, &cmd, &self.params, solids);
        self.pending.push_back((cmd, self.pred));
        while self.pending.len() > 256 {
            self.pending.pop_front();
        }
        let cmds: Vec<InputCmd> = self.pending.iter().rev().take(REDUNDANCY).map(|p| p.0).collect();
        let (seq, ack, ack_bits) = self.ack.stamp(now);
        let b = encode_client(&Header { kind: 0, token: self.token, seq, ack, ack_bits }, &ClientMsg::Input { ack_tick: self.latest_tick.unwrap_or(0), cmds });
        self.push(b);
        Some(cmd)
    }

    /// One rendered frame of input lasting `dt` seconds. The server rejects any single command longer than
    /// `sim::MAX_DT` (anti speed-hack), so a slow frame is sent as several commands. Edges (toggles, jump, reload,
    /// interact, weapon change) go in the first one only; held buttons go in all. Frames over `MAX_FRAME` are cut.
    pub fn input_frame(&mut self, cmd: InputCmd, dt: f32, now: f64, solids: &[Aabb]) -> Option<InputCmd> {
        const MAX_FRAME: f32 = 0.25;
        const HELD: u16 = btn::FIRE | btn::AIM | btn::SPRINT | btn::SNEAK;
        let dt = dt.clamp(1e-4, MAX_FRAME);
        let n = (dt / sim::MAX_DT - 1e-3).ceil().max(1.0) as u32;
        let mut last = None;
        for k in 0..n {
            let mut c = InputCmd { dt: q::dt(dt / n as f32), ..cmd };
            if k > 0 {
                c.buttons &= HELD;
                c.slot = 0xff;
            }
            last = self.input(c, now, solids);
            last?;
        }
        last
    }

    /// Drawn local position: prediction + decaying correction offset.
    pub fn render_pos(&mut self, dt: f32) -> Vec3 {
        self.smooth *= (-dt * 12.0).exp();
        if self.smooth.length() < 0.002 {
            self.smooth = Vec3::ZERO;
        }
        self.pred.pos + self.smooth
    }

    pub fn server_now(&self, now: f64) -> Option<f64> {
        self.clock_offset.map(|o| now + o)
    }

    /// Server time remote actors are drawn at.
    pub fn render_time(&self, now: f64) -> Option<f64> {
        self.server_now(now).map(|t| t - INTERP_DELAY)
    }

    pub fn view_tick(&self, now: f64) -> Option<u32> {
        let rt = self.render_time(now)?;
        self.snaps.iter().rev().find(|s| s.0.server_ms as f64 / 1000.0 <= rt).map(|s| s.0.tick)
    }

    /// Ids of every actor in the newest snapshot except our own.
    pub fn remote_ids(&self) -> Vec<u32> {
        self.snaps.back().map_or(Vec::new(), |s| s.0.actors.iter().map(|a| a.id).filter(|&id| Some(id) != self.actor).collect())
    }

    fn view_of(a: &ActorState) -> RemoteView {
        RemoteView {
            id: a.id,
            team: a.team,
            pos: Vec3::from(a.pos_m()),
            vel: Vec3::from(a.vel_ms()),
            yaw: q::unyaw(a.yaw),
            pitch: q::unpitch(a.pitch),
            stance: a.stance,
            gait: a.gait,
            hp: q::unhp(a.hp),
            alive: a.alive,
            grounded: a.grounded,
        }
    }

    /// Remote actor at `render_time(now)`: lerp between the two snapshots around it,
    /// extrapolate up to 100 ms past the newest one.
    pub fn interpolate(&self, id: u32, now: f64) -> Option<RemoteView> {
        let rt = self.render_time(now)?;
        let mut prev: Option<(f64, &ActorState)> = None;
        for (s, _) in &self.snaps {
            let Some(a) = s.actor(id) else { continue };
            let t = s.server_ms as f64 / 1000.0;
            if t >= rt {
                return Some(match prev {
                    None => Self::view_of(a),
                    Some((t0, a0)) => {
                        let k = if t > t0 { ((rt - t0) / (t - t0)).clamp(0.0, 1.0) as f32 } else { 1.0 };
                        let v0 = Self::view_of(a0);
                        let v1 = Self::view_of(a);
                        let mut dy = v1.yaw - v0.yaw;
                        if dy > std::f32::consts::PI {
                            dy -= std::f32::consts::TAU;
                        } else if dy < -std::f32::consts::PI {
                            dy += std::f32::consts::TAU;
                        }
                        RemoteView { pos: v0.pos.lerp(v1.pos, k), vel: v0.vel.lerp(v1.vel, k), yaw: v0.yaw + dy * k, pitch: v0.pitch + (v1.pitch - v0.pitch) * k, ..if k < 0.5 { v0 } else { v1 } }
                    }
                });
            }
            prev = Some((t, a));
        }
        let (t0, a0) = prev?;
        let mut v = Self::view_of(a0);
        let ex = ((rt - t0) as f32).clamp(0.0, 0.1);
        v.pos += Vec3::new(v.vel.x, 0.0, v.vel.z) * ex;
        Some(v)
    }

    pub fn bye(&mut self, now: f64) {
        if self.actor.is_some() {
            let (seq, ack, ack_bits) = self.ack.stamp(now);
            let b = encode_client(&Header { kind: 0, token: self.token, seq, ack, ack_bits }, &ClientMsg::Bye);
            self.push(b);
        }
    }
}
