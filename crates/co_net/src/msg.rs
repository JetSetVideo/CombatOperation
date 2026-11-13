//! Protocol messages, quantisation and delta compression.
//!
//! Datagram = `Header` + one message. Client -> server: `Hello`, `Input` (the last
//! `REDUNDANCY` input commands, newest first, so one lost packet costs nothing),
//! `Bye`. Server -> client: `Welcome`, `Snapshot` (delta against the last snapshot
//! the client acked), `Reject`.
//!
//! Quantisation (both sides run the sim on the quantised values, so prediction
//! replays are bit-exact): position 1 cm (i32), velocity 1 cm/s (i16, +-327 m/s),
//! yaw 2pi/65536, pitch 1e-4 rad (i16), health 0.5 hp (u8), move axis 1/127,
//! frame dt 0.25 ms (u8, max 63.75 ms), aim direction of shots 1/32767 per axis.
use crate::wire::{DResult, DecodeError, Reader, Writer};

pub const MAGIC: u16 = 0xC0DE;
pub const VERSION: u8 = 1;
/// Max datagram size (bytes), below a typical 1280 IPv6 MTU.
pub const MAX_PACKET: usize = 1200;
/// Input commands carried per client packet (newest first).
pub const REDUNDANCY: usize = 4;
pub const MAX_INPUTS: usize = 8;
pub const MAX_ACTORS: usize = 96;
pub const MAX_PROJ: usize = 48;
pub const MAX_EVENTS: usize = 32;

pub mod btn {
    pub const FIRE: u16 = 1;
    pub const AIM: u16 = 2;
    pub const SPRINT: u16 = 4;
    pub const SNEAK: u16 = 8;
    pub const CROUCH_TOGGLE: u16 = 16;
    pub const PRONE_TOGGLE: u16 = 32;
    pub const JUMP: u16 = 64;
    pub const RELOAD: u16 = 128;
    pub const INTERACT: u16 = 256;
    /// Weapon cycle (pad Y / mouse wheel): next / previous.
    pub const CYCLE_NEXT: u16 = 512;
    pub const CYCLE_PREV: u16 = 1024;
    pub const ALL: u16 = 2047;
}

// ---------------------------------------------------------------- quantisation
pub mod q {
    use std::f32::consts::TAU;
    fn fin(x: f32) -> f32 {
        if x.is_finite() { x } else { 0.0 }
    }
    pub fn pos(x: f32) -> i32 {
        (fin(x) * 100.0).round().clamp(-1.0e9, 1.0e9) as i32
    }
    pub fn unpos(v: i32) -> f32 {
        v as f32 / 100.0
    }
    pub fn vel(x: f32) -> i16 {
        (fin(x) * 100.0).round().clamp(-32767.0, 32767.0) as i16
    }
    pub fn unvel(v: i16) -> f32 {
        v as f32 / 100.0
    }
    pub fn yaw(a: f32) -> u16 {
        let t = fin(a).rem_euclid(TAU) / TAU;
        ((t * 65536.0).round() as u32 & 0xffff) as u16
    }
    pub fn unyaw(v: u16) -> f32 {
        let a = v as f32 / 65536.0 * TAU;
        if a > std::f32::consts::PI { a - TAU } else { a }
    }
    pub fn pitch(a: f32) -> i16 {
        (fin(a) * 10000.0).round().clamp(-15708.0, 15708.0) as i16
    }
    pub fn unpitch(v: i16) -> f32 {
        v as f32 / 10000.0
    }
    pub fn axis(x: f32) -> i8 {
        (fin(x).clamp(-1.0, 1.0) * 127.0).round() as i8
    }
    pub fn unaxis(v: i8) -> f32 {
        (v as f32 / 127.0).clamp(-1.0, 1.0)
    }
    pub fn hp(h: f32) -> u8 {
        (fin(h) * 2.0).round().clamp(0.0, 255.0) as u8
    }
    pub fn unhp(v: u8) -> f32 {
        v as f32 * 0.5
    }
    pub fn dt(s: f32) -> u8 {
        (fin(s) * 4000.0).round().clamp(0.0, 255.0) as u8
    }
    pub fn undt(v: u8) -> f32 {
        v as f32 / 4000.0
    }
    pub fn unit(x: f32) -> i16 {
        (fin(x).clamp(-1.0, 1.0) * 32767.0).round() as i16
    }
    pub fn ununit(v: i16) -> f32 {
        (v as f32 / 32767.0).clamp(-1.0, 1.0)
    }
}

// ---------------------------------------------------------------- header
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Header {
    pub kind: u8,
    /// Session token from `Welcome` (0 for `Hello`). Anti-spoofing: the server drops
    /// packets whose token does not match the sender's session.
    pub token: u32,
    pub seq: u16,
    pub ack: u16,
    /// Bit i set = packet `ack - 1 - i` was received.
    pub ack_bits: u32,
}

pub const HEADER_BYTES: usize = 2 + 1 + 1 + 4 + 2 + 2 + 4;

pub mod kind {
    pub const HELLO: u8 = 1;
    pub const INPUT: u8 = 2;
    pub const BYE: u8 = 3;
    pub const WELCOME: u8 = 10;
    pub const SNAPSHOT: u8 = 11;
    pub const REJECT: u8 = 12;
}

impl Header {
    pub fn write(&self, w: &mut Writer) {
        w.u16(MAGIC);
        w.u8(VERSION);
        w.u8(self.kind);
        w.u32(self.token);
        w.u16(self.seq);
        w.u16(self.ack);
        w.u32(self.ack_bits);
    }
    pub fn read(r: &mut Reader) -> DResult<Self> {
        if r.u16()? != MAGIC || r.u8()? != VERSION {
            return Err(DecodeError::BadMagic);
        }
        let kind = r.u8()?;
        if !matches!(kind, kind::HELLO | kind::INPUT | kind::BYE | kind::WELCOME | kind::SNAPSHOT | kind::REJECT) {
            return Err(DecodeError::BadTag);
        }
        Ok(Self { kind, token: r.u32()?, seq: r.u16()?, ack: r.u16()?, ack_bits: r.u32()? })
    }
}

// ---------------------------------------------------------------- input
/// One client frame of input: the `PlayerIntent` subset the server needs, already
/// quantised (the client predicts with exactly these values).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct InputCmd {
    pub seq: u32,
    /// Frame duration, 0.25 ms units.
    pub dt: u8,
    pub move_x: i8,
    pub move_y: i8,
    /// Absolute aim (the client owns its view angles; server validates the shot).
    pub yaw: u16,
    pub pitch: i16,
    pub buttons: u16,
    /// Weapon slot request (0xff = none).
    pub slot: u8,
    /// Server time (ms) at which the client was drawing remote actors when it sampled
    /// this input (interpolation render time). Lag compensation uses it, bounded.
    pub view_ms: u32,
}

impl InputCmd {
    pub fn dt_s(&self) -> f32 {
        q::undt(self.dt)
    }
    pub fn axis(&self) -> (f32, f32) {
        (q::unaxis(self.move_x), q::unaxis(self.move_y))
    }
    pub fn has(&self, b: u16) -> bool {
        self.buttons & b != 0
    }
    fn write(&self, w: &mut Writer, prev_view: u32) {
        w.u8(self.dt);
        w.i8(self.move_x);
        w.i8(self.move_y);
        w.u16(self.yaw);
        w.i16(self.pitch);
        w.var_u32(self.buttons as u32);
        w.u8(self.slot);
        w.var_i32(self.view_ms.wrapping_sub(prev_view) as i32);
    }
    fn read(r: &mut Reader, seq: u32, prev_view: u32) -> DResult<Self> {
        let dt = r.u8()?;
        let move_x = r.i8()?;
        let move_y = r.i8()?;
        let yaw = r.u16()?;
        let pitch = r.i16()?;
        let b = r.var_u32()?;
        if b > btn::ALL as u32 {
            return Err(DecodeError::BadValue);
        }
        let slot = r.u8()?;
        let view_ms = prev_view.wrapping_add(r.var_i32()? as u32);
        Ok(Self { seq, dt, move_x, move_y, yaw, pitch, buttons: b as u16, slot, view_ms })
    }
}

// ---------------------------------------------------------------- snapshot
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ActorState {
    pub id: u32,
    pub team: u8,
    /// cm
    pub pos: [i32; 3],
    /// cm/s
    pub vel: [i16; 3],
    pub yaw: u16,
    pub pitch: i16,
    /// 0 stand, 1 crouch, 2 prone
    pub stance: u8,
    /// 0 idle .. 6 landing (state::Gait order)
    pub gait: u8,
    /// 0.5 hp units
    pub hp: u8,
    pub alive: bool,
    pub grounded: bool,
}

impl ActorState {
    pub fn pos_m(&self) -> [f32; 3] {
        [q::unpos(self.pos[0]), q::unpos(self.pos[1]), q::unpos(self.pos[2])]
    }
    pub fn vel_ms(&self) -> [f32; 3] {
        [q::unvel(self.vel[0]), q::unvel(self.vel[1]), q::unvel(self.vel[2])]
    }
    fn flags(&self) -> u8 {
        (self.stance & 3) | ((self.gait & 7) << 2) | ((self.alive as u8) << 5) | ((self.grounded as u8) << 6)
    }
    fn set_flags(&mut self, f: u8) -> DResult<()> {
        if f & 0x80 != 0 || f & 3 == 3 {
            return Err(DecodeError::BadValue);
        }
        self.stance = f & 3;
        self.gait = (f >> 2) & 7;
        self.alive = f & 0x20 != 0;
        self.grounded = f & 0x40 != 0;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ProjState {
    pub id: u32,
    pub pos: [i32; 3],
    /// dm/s (bullets reach ~900 m/s)
    pub vel: [i16; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetEvent {
    Shot { shooter: u32, origin: [i32; 3], dir: [i16; 3] },
    Hit { victim: u32, shooter: u32, part: u8, dmg: u8 },
    Killed { victim: u32, killer: u32, part: u8 },
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Snapshot {
    pub tick: u32,
    pub server_ms: u32,
    /// Actor id of the receiving client.
    pub you: u32,
    /// Last input seq the server applied for this client (reconciliation point).
    pub last_input: u32,
    /// Sorted by id, unique.
    pub actors: Vec<ActorState>,
    pub projectiles: Vec<ProjState>,
    /// (event id, event); ids increase.
    pub events: Vec<(u32, NetEvent)>,
}

impl Snapshot {
    pub fn actor(&self, id: u32) -> Option<&ActorState> {
        self.actors.binary_search_by_key(&id, |a| a.id).ok().map(|i| &self.actors[i])
    }
}

fn w3(w: &mut Writer, v: [i32; 3]) {
    for x in v {
        w.var_i32(x);
    }
}
fn r3(r: &mut Reader) -> DResult<[i32; 3]> {
    Ok([r.var_i32()?, r.var_i32()?, r.var_i32()?])
}
fn w3s(w: &mut Writer, v: [i16; 3]) {
    for x in v {
        w.var_i32(x as i32);
    }
}
fn r3s(r: &mut Reader) -> DResult<[i16; 3]> {
    let mut o = [0i16; 3];
    for x in &mut o {
        *x = i16::try_from(r.var_i32()?).map_err(|_| DecodeError::BadValue)?;
    }
    Ok(o)
}
fn d3(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0].wrapping_sub(b[0]), a[1].wrapping_sub(b[1]), a[2].wrapping_sub(b[2])]
}

const F_POS: u8 = 1;
const F_VEL: u8 = 2;
const F_YAW: u8 = 4;
const F_PITCH: u8 = 8;
const F_FLAGS: u8 = 16;
const F_HP: u8 = 32;
const F_TEAM: u8 = 64;
const F_NEW: u8 = 128;

fn write_actor_full(w: &mut Writer, a: &ActorState) {
    w.u8(a.team);
    w3(w, a.pos);
    w3s(w, a.vel);
    w.u16(a.yaw);
    w.i16(a.pitch);
    w.u8(a.flags());
    w.u8(a.hp);
}

fn read_actor_full(r: &mut Reader, id: u32) -> DResult<ActorState> {
    let mut a = ActorState { id, team: r.u8()?, pos: r3(r)?, vel: r3s(r)?, yaw: r.u16()?, pitch: r.i16()?, ..Default::default() };
    a.set_flags(r.u8()?)?;
    a.hp = r.u8()?;
    Ok(a)
}

fn actor_mask(a: &ActorState, b: &ActorState) -> u8 {
    let mut m = 0;
    if a.pos != b.pos {
        m |= F_POS;
    }
    if a.vel != b.vel {
        m |= F_VEL;
    }
    if a.yaw != b.yaw {
        m |= F_YAW;
    }
    if a.pitch != b.pitch {
        m |= F_PITCH;
    }
    if a.flags() != b.flags() {
        m |= F_FLAGS;
    }
    if a.hp != b.hp {
        m |= F_HP;
    }
    if a.team != b.team {
        m |= F_TEAM;
    }
    m
}

fn write_event(w: &mut Writer, e: &NetEvent) {
    match *e {
        NetEvent::Shot { shooter, origin, dir } => {
            w.u8(0);
            w.var_u32(shooter);
            w3(w, origin);
            w3s(w, dir);
        }
        NetEvent::Hit { victim, shooter, part, dmg } => {
            w.u8(1);
            w.var_u32(victim);
            w.var_u32(shooter);
            w.u8(part);
            w.u8(dmg);
        }
        NetEvent::Killed { victim, killer, part } => {
            w.u8(2);
            w.var_u32(victim);
            w.var_u32(killer);
            w.u8(part);
        }
    }
}

fn read_event(r: &mut Reader) -> DResult<NetEvent> {
    Ok(match r.u8()? {
        0 => NetEvent::Shot { shooter: r.var_u32()?, origin: r3(r)?, dir: r3s(r)? },
        1 => NetEvent::Hit { victim: r.var_u32()?, shooter: r.var_u32()?, part: r.u8()?, dmg: r.u8()? },
        2 => NetEvent::Killed { victim: r.var_u32()?, killer: r.var_u32()?, part: r.u8()? },
        _ => return Err(DecodeError::BadTag),
    })
}

/// Encodes `s` as a delta against `base` (None = full snapshot).
/// Actors unchanged since the baseline cost 0 bytes; removed actors are listed.
pub fn write_snapshot(w: &mut Writer, s: &Snapshot, base: Option<&Snapshot>) {
    w.var_u32(s.tick);
    let back = base.map_or(0, |b| s.tick.wrapping_sub(b.tick));
    debug_assert!(back <= 255);
    w.u8(back.min(255) as u8);
    w.var_u32(s.server_ms);
    w.var_u32(s.you);
    w.var_u32(s.last_input);
    // actors: changed / new only
    let mut changed: Vec<(&ActorState, u8)> = Vec::with_capacity(s.actors.len());
    for a in &s.actors {
        match base.and_then(|b| b.actor(a.id)) {
            Some(old) => {
                let m = actor_mask(a, old);
                if m != 0 {
                    changed.push((a, m));
                }
            }
            None => changed.push((a, F_NEW)),
        }
    }
    w.var_u32(changed.len() as u32);
    let mut prev = 0u32;
    for (a, m) in &changed {
        w.var_u32(a.id.wrapping_sub(prev));
        prev = a.id;
        w.u8(*m);
        if *m == F_NEW {
            write_actor_full(w, a);
            continue;
        }
        let old = base.and_then(|b| b.actor(a.id)).copied().unwrap_or_default();
        if m & F_POS != 0 {
            w3(w, d3(a.pos, old.pos));
        }
        if m & F_VEL != 0 {
            let d = [a.vel[0] as i32 - old.vel[0] as i32, a.vel[1] as i32 - old.vel[1] as i32, a.vel[2] as i32 - old.vel[2] as i32];
            w3(w, d);
        }
        if m & F_YAW != 0 {
            w.var_i32(a.yaw.wrapping_sub(old.yaw) as i16 as i32);
        }
        if m & F_PITCH != 0 {
            w.var_i32(a.pitch as i32 - old.pitch as i32);
        }
        if m & F_FLAGS != 0 {
            w.u8(a.flags());
        }
        if m & F_HP != 0 {
            w.u8(a.hp);
        }
        if m & F_TEAM != 0 {
            w.u8(a.team);
        }
    }
    // removed
    let removed: Vec<u32> = base.map_or(Vec::new(), |b| b.actors.iter().filter(|o| s.actor(o.id).is_none()).map(|o| o.id).collect());
    w.var_u32(removed.len() as u32);
    let mut prev = 0u32;
    for id in removed {
        w.var_u32(id.wrapping_sub(prev));
        prev = id;
    }
    // projectiles (short-lived: always full)
    w.var_u32(s.projectiles.len() as u32);
    for p in &s.projectiles {
        w.var_u32(p.id);
        w3(w, p.pos);
        w3s(w, p.vel);
    }
    w.var_u32(s.events.len() as u32);
    let mut prev = 0u32;
    for (id, e) in &s.events {
        w.var_u32(id.wrapping_sub(prev));
        prev = *id;
        write_event(w, e);
    }
}

/// Decodes a snapshot. `baseline(tick)` returns the stored snapshot for that tick.
pub fn read_snapshot<'b>(r: &mut Reader, baseline: impl Fn(u32) -> Option<&'b Snapshot>) -> DResult<Snapshot> {
    let tick = r.var_u32()?;
    let back = r.u8()?;
    let base = if back == 0 { None } else { Some(baseline(tick.wrapping_sub(back as u32)).ok_or(DecodeError::MissingBaseline)?) };
    let server_ms = r.var_u32()?;
    let you = r.var_u32()?;
    let last_input = r.var_u32()?;
    let mut actors: Vec<ActorState> = base.map_or(Vec::new(), |b| b.actors.clone());
    let n = r.count(MAX_ACTORS)?;
    let mut prev = 0u32;
    for i in 0..n {
        let id = prev.wrapping_add(r.var_u32()?);
        if i > 0 && id <= prev {
            return Err(DecodeError::BadValue); // ids strictly increasing
        }
        prev = id;
        let m = r.u8()?;
        let slot = actors.binary_search_by_key(&id, |a| a.id);
        if m == F_NEW {
            let a = read_actor_full(r, id)?;
            match slot {
                Ok(k) => actors[k] = a,
                Err(k) => actors.insert(k, a),
            }
            continue;
        }
        if m & F_NEW != 0 || m == 0 {
            return Err(DecodeError::BadValue);
        }
        let k = slot.map_err(|_| DecodeError::MissingBaseline)?;
        let a = &mut actors[k];
        if m & F_POS != 0 {
            let d = r3(r)?;
            for j in 0..3 {
                a.pos[j] = a.pos[j].wrapping_add(d[j]);
            }
        }
        if m & F_VEL != 0 {
            let d = r3(r)?;
            for j in 0..3 {
                a.vel[j] = i16::try_from(a.vel[j] as i32 + d[j].clamp(-70000, 70000)).map_err(|_| DecodeError::BadValue)?;
            }
        }
        if m & F_YAW != 0 {
            let d = i16::try_from(r.var_i32()?).map_err(|_| DecodeError::BadValue)?;
            a.yaw = a.yaw.wrapping_add(d as u16);
        }
        if m & F_PITCH != 0 {
            let d = r.var_i32()?.clamp(-70000, 70000);
            a.pitch = i16::try_from(a.pitch as i32 + d).map_err(|_| DecodeError::BadValue)?;
        }
        if m & F_FLAGS != 0 {
            let f = r.u8()?;
            a.set_flags(f)?;
        }
        if m & F_HP != 0 {
            a.hp = r.u8()?;
        }
        if m & F_TEAM != 0 {
            a.team = r.u8()?;
        }
    }
    let nr = r.count(MAX_ACTORS)?;
    let mut prev = 0u32;
    for _ in 0..nr {
        let id = prev.wrapping_add(r.var_u32()?);
        prev = id;
        match actors.binary_search_by_key(&id, |a| a.id) {
            Ok(k) => {
                actors.remove(k);
            }
            Err(_) => return Err(DecodeError::BadValue),
        }
    }
    if actors.len() > MAX_ACTORS {
        return Err(DecodeError::TooMany);
    }
    let np = r.count(MAX_PROJ)?;
    let mut projectiles = Vec::with_capacity(np);
    for _ in 0..np {
        projectiles.push(ProjState { id: r.var_u32()?, pos: r3(r)?, vel: r3s(r)? });
    }
    let ne = r.count(MAX_EVENTS)?;
    let mut events = Vec::with_capacity(ne);
    let mut prev = 0u32;
    for _ in 0..ne {
        let id = prev.wrapping_add(r.var_u32()?);
        prev = id;
        events.push((id, read_event(r)?));
    }
    Ok(Snapshot { tick, server_ms, you, last_input, actors, projectiles, events })
}

// ---------------------------------------------------------------- messages
#[derive(Clone, Debug, PartialEq)]
pub enum ClientMsg {
    Hello { nonce: u32 },
    /// `ack_tick`: newest snapshot tick the client holds (delta baseline).
    /// `cmds`: newest first, contiguous seqs (cmds[i].seq = cmds[0].seq - i).
    Input { ack_tick: u32, cmds: Vec<InputCmd> },
    Bye,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ServerMsg {
    Welcome { token: u32, actor: u32, nonce: u32 },
    Snapshot(Snapshot),
    Reject { reason: u8 },
}

pub fn encode_client(h: &Header, m: &ClientMsg) -> Vec<u8> {
    let mut w = Writer::with_capacity(128);
    let mut h = *h;
    h.kind = match m {
        ClientMsg::Hello { .. } => kind::HELLO,
        ClientMsg::Input { .. } => kind::INPUT,
        ClientMsg::Bye => kind::BYE,
    };
    h.write(&mut w);
    match m {
        ClientMsg::Hello { nonce } => w.u32(*nonce),
        ClientMsg::Input { ack_tick, cmds } => {
            w.var_u32(*ack_tick);
            let n = cmds.len().min(MAX_INPUTS);
            w.u8(n as u8);
            if n > 0 {
                w.var_u32(cmds[0].seq);
            }
            let mut prev = 0u32;
            for c in &cmds[..n] {
                c.write(&mut w, prev);
                prev = c.view_ms;
            }
        }
        ClientMsg::Bye => {}
    }
    w.buf
}

pub fn decode_client(buf: &[u8]) -> DResult<(Header, ClientMsg)> {
    if buf.len() > MAX_PACKET {
        return Err(DecodeError::TooLarge);
    }
    let mut r = Reader::new(buf);
    let h = Header::read(&mut r)?;
    let m = match h.kind {
        kind::HELLO => ClientMsg::Hello { nonce: r.u32()? },
        kind::INPUT => {
            let ack_tick = r.var_u32()?;
            let n = r.u8()? as usize;
            if n > MAX_INPUTS {
                return Err(DecodeError::TooMany);
            }
            let mut cmds = Vec::with_capacity(n);
            if n > 0 {
                let first = r.var_u32()?;
                if (first as u64) < n as u64 - 1 {
                    return Err(DecodeError::BadValue);
                }
                let mut prev = 0u32;
                for i in 0..n {
                    let c = InputCmd::read(&mut r, first - i as u32, prev)?;
                    prev = c.view_ms;
                    cmds.push(c);
                }
            }
            ClientMsg::Input { ack_tick, cmds }
        }
        kind::BYE => ClientMsg::Bye,
        _ => return Err(DecodeError::BadTag),
    };
    r.finish()?;
    Ok((h, m))
}

/// `base`: delta baseline for snapshots (must be a snapshot the client acked).
pub fn encode_server(h: &Header, m: &ServerMsg, base: Option<&Snapshot>) -> Vec<u8> {
    let mut w = Writer::with_capacity(256);
    let mut h = *h;
    h.kind = match m {
        ServerMsg::Welcome { .. } => kind::WELCOME,
        ServerMsg::Snapshot(_) => kind::SNAPSHOT,
        ServerMsg::Reject { .. } => kind::REJECT,
    };
    h.write(&mut w);
    match m {
        ServerMsg::Welcome { token, actor, nonce } => {
            w.u32(*token);
            w.var_u32(*actor);
            w.u32(*nonce);
        }
        ServerMsg::Snapshot(s) => write_snapshot(&mut w, s, base),
        ServerMsg::Reject { reason } => w.u8(*reason),
    }
    w.buf
}

pub fn decode_server<'b>(buf: &[u8], baseline: impl Fn(u32) -> Option<&'b Snapshot>) -> DResult<(Header, ServerMsg)> {
    if buf.len() > MAX_PACKET {
        return Err(DecodeError::TooLarge);
    }
    let mut r = Reader::new(buf);
    let h = Header::read(&mut r)?;
    let m = match h.kind {
        kind::WELCOME => ServerMsg::Welcome { token: r.u32()?, actor: r.var_u32()?, nonce: r.u32()? },
        kind::SNAPSHOT => ServerMsg::Snapshot(read_snapshot(&mut r, baseline)?),
        kind::REJECT => ServerMsg::Reject { reason: r.u8()? },
        _ => return Err(DecodeError::BadTag),
    };
    r.finish()?;
    Ok((h, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(id: u32, x: f32) -> ActorState {
        ActorState { id, team: (id >= 100) as u8, pos: [q::pos(x), 0, q::pos(-x)], vel: [120, 0, -30], yaw: q::yaw(0.5), pitch: q::pitch(-0.1), stance: 0, gait: 3, hp: 200, alive: true, grounded: true }
    }

    #[test]
    fn quantisation_bounds() {
        assert!((q::unpos(q::pos(12.345)) - 12.35).abs() < 0.006);
        assert!((q::unyaw(q::yaw(-3.0)) + 3.0).abs() < 1e-3);
        assert_eq!(q::pos(f32::NAN), 0);
        assert_eq!(q::vel(1e9), 32767);
        assert_eq!(q::axis(5.0), 127);
        assert!((q::undt(q::dt(1.0 / 60.0)) - 1.0 / 60.0).abs() < 1.3e-4);
    }

    #[test]
    fn input_roundtrip() {
        let cmds: Vec<InputCmd> = (0..4).map(|i| InputCmd { seq: 100 - i, dt: 66, move_x: -3, move_y: 127, yaw: 1234, pitch: -55, buttons: btn::FIRE | btn::SPRINT, slot: 0xff, view_ms: 99_000 + 16 * i }).collect();
        let m = ClientMsg::Input { ack_tick: 1000, cmds };
        let h = Header { token: 7, seq: 3, ack: 2, ack_bits: 1, kind: 0 };
        let b = encode_client(&h, &m);
        let (h2, m2) = decode_client(&b).unwrap();
        assert_eq!(h2.token, 7);
        assert_eq!(m2, m);
        assert!(b.len() < HEADER_BYTES + 4 + 4 * 14, "{} bytes", b.len());
    }

    #[test]
    fn snapshot_full_and_delta_roundtrip() {
        let s1 = Snapshot { tick: 10, server_ms: 333, you: 1, last_input: 50, actors: (0..9).map(|i| actor(if i == 0 { 1 } else { 99 + i }, i as f32)).collect(), projectiles: vec![ProjState { id: 3, pos: [1, 2, 3], vel: [9000, 0, -9000] }], events: vec![(1, NetEvent::Hit { victim: 100, shooter: 1, part: 0, dmg: 50 })] };
        let full = encode_server(&Header::default(), &ServerMsg::Snapshot(s1.clone()), None);
        let (_, d1) = decode_server(&full, |_| None).unwrap();
        assert_eq!(d1, ServerMsg::Snapshot(s1.clone()));
        // next tick: two actors moved, one removed, one added
        let mut s2 = s1.clone();
        s2.tick = 12;
        s2.actors[0].pos[0] += 5;
        s2.actors[3].yaw = s2.actors[3].yaw.wrapping_add(40000);
        s2.actors.retain(|a| a.id != 104);
        s2.actors.push(actor(200, 3.0));
        s2.projectiles.clear();
        s2.events.clear();
        let delta = encode_server(&Header::default(), &ServerMsg::Snapshot(s2.clone()), Some(&s1));
        let (_, d2) = decode_server(&delta, |t| (t == 10).then_some(&s1)).unwrap();
        assert_eq!(d2, ServerMsg::Snapshot(s2.clone()));
        assert!(delta.len() * 3 < full.len(), "delta {} vs full {}", delta.len(), full.len());
        // missing baseline is an error, not a panic
        assert_eq!(decode_server(&delta, |_| None), Err(DecodeError::MissingBaseline));
    }
}
