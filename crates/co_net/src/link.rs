//! Transport: datagram links + the sequence/ack layer.
//!
//! * `Link` — anything that moves datagrams: `UdpLink` (std::net, non-blocking) or
//!   `LossyLink` (deterministic in-memory pipe with latency, jitter, loss,
//!   duplication and reordering from a seeded RNG, driven by a virtual clock).
//! * `AckState` — per-connection packet sequence numbers (u16, wrapping), the
//!   32-packet ack bitfield, duplicate/replay rejection and an RTT estimator.
//!   Redundancy lives one level up: client packets carry the last `REDUNDANCY`
//!   inputs, server snapshots are deltas against the last ACKED snapshot, so no
//!   packet is ever resent.
use std::collections::VecDeque;
use std::net::{SocketAddr, UdpSocket};

/// `a` is newer than `b` with u16 wrap-around.
pub fn seq_newer(a: u16, b: u16) -> bool {
    a != b && a.wrapping_sub(b) < 0x8000
}

#[derive(Clone, Debug)]
pub struct AckState {
    /// Next sequence number to send.
    pub next_seq: u16,
    /// Newest remote sequence received.
    pub remote_seq: u16,
    /// Bit i = remote_seq - 1 - i received.
    pub recv_bits: u32,
    has_remote: bool,
    /// (seq, send time s) of our packets awaiting ack (for RTT).
    in_flight: VecDeque<(u16, f64)>,
    /// Smoothed round-trip time (s).
    pub rtt: f64,
    pub rtt_samples: u32,
    pub acked: u64,
    pub dropped_dupes: u64,
}

impl Default for AckState {
    fn default() -> Self {
        Self { next_seq: 0, remote_seq: 0, recv_bits: 0, has_remote: false, in_flight: VecDeque::new(), rtt: 0.1, rtt_samples: 0, acked: 0, dropped_dupes: 0 }
    }
}

impl AckState {
    /// Sequence + ack fields for the next outgoing packet.
    pub fn stamp(&mut self, now: f64) -> (u16, u16, u32) {
        let s = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);
        self.in_flight.push_back((s, now));
        while self.in_flight.len() > 256 {
            self.in_flight.pop_front();
        }
        (s, self.remote_seq, self.recv_bits)
    }

    /// Registers an incoming packet. Returns false for a duplicate or a packet older
    /// than the 32-packet window (replay): the caller must drop it.
    pub fn receive(&mut self, seq: u16, ack: u16, ack_bits: u32, now: f64) -> bool {
        if !self.has_remote {
            self.has_remote = true;
            self.remote_seq = seq;
            self.recv_bits = 0;
        } else if seq_newer(seq, self.remote_seq) {
            let shift = seq.wrapping_sub(self.remote_seq) as u32;
            self.recv_bits = if shift >= 32 { 0 } else { (self.recv_bits << shift) | (1 << (shift - 1)) };
            if shift > 32 {
                self.recv_bits = 0;
            } else if shift == 32 {
                self.recv_bits = 1 << 31;
            }
            self.remote_seq = seq;
        } else {
            let back = self.remote_seq.wrapping_sub(seq) as u32;
            if back == 0 || back > 32 || self.recv_bits & (1 << (back - 1)) != 0 {
                self.dropped_dupes += 1;
                return false;
            }
            self.recv_bits |= 1 << (back - 1);
        }
        self.process_acks(ack, ack_bits, now);
        true
    }

    fn process_acks(&mut self, ack: u16, bits: u32, now: f64) {
        let acked = |s: u16| -> bool {
            if s == ack {
                return true;
            }
            let back = ack.wrapping_sub(s) as u32;
            (1..=32).contains(&back) && bits & (1 << (back - 1)) != 0
        };
        let mut i = 0;
        while i < self.in_flight.len() {
            let (s, t) = self.in_flight[i];
            if acked(s) {
                let sample = (now - t).max(0.0);
                self.rtt = if self.rtt_samples == 0 { sample } else { self.rtt + (sample - self.rtt) * 0.1 };
                self.rtt_samples += 1;
                self.acked += 1;
                self.in_flight.remove(i);
            } else if seq_newer(ack, s) && ack.wrapping_sub(s) > 32 {
                self.in_flight.remove(i); // lost for good
            } else {
                i += 1;
            }
        }
    }
}

/// A datagram pipe endpoint.
pub trait Link {
    fn send(&mut self, to: Option<SocketAddr>, data: &[u8]);
    /// Next received datagram (non-blocking).
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)>;
}

// ---------------------------------------------------------------- deterministic lossy pipe
/// xorshift64* — tiny seeded RNG (no dependency).
#[derive(Clone, Debug)]
pub struct Rng64(u64);

impl Rng64 {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, n: u32) -> u32 {
        (self.next_u64() % n.max(1) as u64) as u32
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LinkCfg {
    /// One-way base latency, seconds.
    pub latency: f64,
    /// Uniform extra delay 0..jitter seconds (reorders packets).
    pub jitter: f64,
    pub loss: f32,
    pub dup: f32,
}

impl LinkCfg {
    pub fn perfect() -> Self {
        Self { latency: 0.0, jitter: 0.0, loss: 0.0, dup: 0.0 }
    }
    /// The test profile: `rtt_ms` round trip, `loss_pct` loss each way, 20% jitter.
    pub fn rtt(rtt_ms: f64, loss_pct: f32) -> Self {
        Self { latency: rtt_ms / 2000.0, jitter: rtt_ms / 2000.0 * 0.2, loss: loss_pct / 100.0, dup: 0.01 }
    }
}

/// One direction of an in-memory link. `now` is a virtual clock the test advances.
#[derive(Debug)]
pub struct Pipe {
    pub cfg: LinkCfg,
    rng: Rng64,
    queue: Vec<(f64, u64, Vec<u8>)>,
    order: u64,
    pub sent: u64,
    pub lost: u64,
    pub duplicated: u64,
    pub bytes: u64,
}

impl Pipe {
    pub fn new(cfg: LinkCfg, seed: u64) -> Self {
        Self { cfg, rng: Rng64::new(seed), queue: Vec::new(), order: 0, sent: 0, lost: 0, duplicated: 0, bytes: 0 }
    }
    pub fn push(&mut self, now: f64, data: &[u8]) {
        self.sent += 1;
        self.bytes += data.len() as u64;
        if self.rng.f32() < self.cfg.loss {
            self.lost += 1;
            return;
        }
        let copies = if self.rng.f32() < self.cfg.dup { 2 } else { 1 };
        self.duplicated += copies - 1;
        for _ in 0..copies {
            let t = now + self.cfg.latency + self.cfg.jitter * self.rng.f32() as f64;
            self.order += 1;
            self.queue.push((t, self.order, data.to_vec()));
        }
    }
    /// Pops every datagram due by `now`, in arrival-time order.
    pub fn pop_due(&mut self, now: f64) -> Vec<Vec<u8>> {
        let mut due: Vec<(f64, u64, Vec<u8>)> = Vec::new();
        let mut i = 0;
        while i < self.queue.len() {
            if self.queue[i].0 <= now {
                due.push(self.queue.swap_remove(i));
            } else {
                i += 1;
            }
        }
        due.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
        due.into_iter().map(|d| d.2).collect()
    }
}

/// Bidirectional deterministic lossy link between a client and the server.
#[derive(Debug)]
pub struct LossyLink {
    pub up: Pipe,
    pub down: Pipe,
}

impl LossyLink {
    pub fn new(cfg: LinkCfg, seed: u64) -> Self {
        Self { up: Pipe::new(cfg, seed), down: Pipe::new(cfg, seed ^ 0xA5A5_5A5A) }
    }
}

// ---------------------------------------------------------------- UDP
/// Non-blocking UDP socket. Server: bound to a port, replies to many peers.
/// Client: bound to an ephemeral port, sends to `peer`. Optional `netsim` wraps
/// both directions in a `Pipe` driven by the wall clock (for `--netsim`).
pub struct UdpLink {
    pub sock: UdpSocket,
    pub peer: Option<SocketAddr>,
    sim: Option<(Pipe, Pipe, std::time::Instant)>,
    out_q: VecDeque<(SocketAddr, Vec<u8>)>,
    in_q: VecDeque<(SocketAddr, Vec<u8>)>,
    pub bytes_sent: u64,
    pub bytes_recv: u64,
}

impl UdpLink {
    pub fn bind(port: u16) -> std::io::Result<Self> {
        let sock = UdpSocket::bind(("0.0.0.0", port))?;
        sock.set_nonblocking(true)?;
        Ok(Self { sock, peer: None, sim: None, out_q: VecDeque::new(), in_q: VecDeque::new(), bytes_sent: 0, bytes_recv: 0 })
    }
    pub fn connect(peer: SocketAddr) -> std::io::Result<Self> {
        let mut l = Self::bind(0)?;
        l.peer = Some(peer);
        Ok(l)
    }
    /// Simulated latency/loss on both directions (`--netsim`).
    pub fn with_netsim(mut self, cfg: LinkCfg, seed: u64) -> Self {
        self.sim = Some((Pipe::new(cfg, seed), Pipe::new(cfg, seed ^ 0x5151), std::time::Instant::now()));
        self
    }
    fn raw_send(&mut self, to: SocketAddr, data: &[u8]) {
        self.bytes_sent += data.len() as u64;
        let _ = self.sock.send_to(data, to);
    }
    /// Moves due simulated datagrams; call once per frame (send/recv also do it).
    pub fn pump(&mut self) {
        let mut buf = [0u8; 2048];
        loop {
            match self.sock.recv_from(&mut buf) {
                Ok((n, from)) => {
                    self.bytes_recv += n as u64;
                    if n > crate::msg::MAX_PACKET {
                        continue; // oversized: dropped before decode
                    }
                    match &mut self.sim {
                        Some((_, down, t0)) => {
                            let now = t0.elapsed().as_secs_f64();
                            // tag the sender in front of the payload for the delayed queue
                            let mut tagged = from.to_string().into_bytes();
                            tagged.push(0);
                            tagged.extend_from_slice(&buf[..n]);
                            down.push(now, &tagged);
                        }
                        None => self.in_q.push_back((from, buf[..n].to_vec())),
                    }
                }
                Err(_) => break,
            }
        }
        if let Some((up, down, t0)) = &mut self.sim {
            let now = t0.elapsed().as_secs_f64();
            for d in up.pop_due(now) {
                if let Some(z) = d.iter().position(|&b| b == 0) {
                    if let Ok(addr) = std::str::from_utf8(&d[..z]).unwrap_or("").parse::<SocketAddr>() {
                        self.out_q.push_back((addr, d[z + 1..].to_vec()));
                    }
                }
            }
            for d in down.pop_due(now) {
                if let Some(z) = d.iter().position(|&b| b == 0) {
                    if let Ok(addr) = std::str::from_utf8(&d[..z]).unwrap_or("").parse::<SocketAddr>() {
                        self.in_q.push_back((addr, d[z + 1..].to_vec()));
                    }
                }
            }
        }
        while let Some((to, d)) = self.out_q.pop_front() {
            self.raw_send(to, &d);
        }
    }
}

impl Link for UdpLink {
    fn send(&mut self, to: Option<SocketAddr>, data: &[u8]) {
        let Some(to) = to.or(self.peer) else { return };
        match &mut self.sim {
            Some((up, _, t0)) => {
                let now = t0.elapsed().as_secs_f64();
                let mut tagged = to.to_string().into_bytes();
                tagged.push(0);
                tagged.extend_from_slice(data);
                up.push(now, &tagged);
            }
            None => self.raw_send(to, data),
        }
        self.pump();
    }
    fn recv(&mut self) -> Option<(SocketAddr, Vec<u8>)> {
        if self.in_q.is_empty() {
            self.pump();
        }
        self.in_q.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ack_bits_and_rtt() {
        let mut a = AckState::default();
        let mut b = AckState::default();
        let mut t = 0.0;
        for i in 0..40u32 {
            let (s, ack, bits) = a.stamp(t);
            t += 0.05; // 50 ms one way
            if i % 5 != 3 {
                assert!(b.receive(s, ack, bits, t));
            }
            let (s2, ack2, bits2) = b.stamp(t);
            t += 0.05;
            assert!(a.receive(s2, ack2, bits2, t));
        }
        assert!((a.rtt - 0.1).abs() < 0.01, "rtt {}", a.rtt);
        // duplicate + too-old packets are rejected
        let last = b.remote_seq;
        assert!(!b.receive(last, 0, 0, t));
        assert!(!b.receive(last.wrapping_sub(40), 0, 0, t));
        assert_eq!(b.dropped_dupes, 2);
    }

    #[test]
    fn seq_wraps() {
        assert!(seq_newer(2, 65530));
        assert!(!seq_newer(65530, 2));
        let mut b = AckState::default();
        assert!(b.receive(65534, 0, 0, 0.0));
        assert!(b.receive(1, 0, 0, 0.0));
        assert!(b.receive(65535, 0, 0, 0.0), "late but inside the window");
        assert!(!b.receive(65535, 0, 0, 0.0));
    }

    #[test]
    fn lossy_pipe_is_seeded_and_lossy() {
        let run = |seed| {
            let mut p = Pipe::new(LinkCfg { latency: 0.05, jitter: 0.03, loss: 0.1, dup: 0.05 }, seed);
            let mut got = Vec::new();
            for i in 0..1000u32 {
                p.push(i as f64 * 0.01, &i.to_le_bytes());
                for d in p.pop_due(i as f64 * 0.01) {
                    got.push(u32::from_le_bytes([d[0], d[1], d[2], d[3]]));
                }
            }
            (got, p.lost, p.duplicated)
        };
        let (a, lost, dup) = run(7);
        assert_eq!(a, run(7).0, "deterministic");
        assert!((70..130).contains(&lost), "lost {lost}");
        assert!(dup > 20);
        assert!(a.windows(2).any(|w| w[1] < w[0]), "jitter reorders");
    }

    #[test]
    fn udp_loopback() {
        let mut srv = UdpLink::bind(0).unwrap();
        let port = srv.sock.local_addr().unwrap().port();
        let mut cli = UdpLink::connect(format!("127.0.0.1:{port}").parse().unwrap()).unwrap();
        cli.send(None, b"ping");
        let mut got = None;
        for _ in 0..200 {
            if let Some(m) = srv.recv() {
                got = Some(m);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let (from, data) = got.expect("udp datagram");
        assert_eq!(data, b"ping");
        srv.send(Some(from), b"pong");
        let mut back = None;
        for _ in 0..200 {
            if let Some(m) = cli.recv() {
                back = Some(m);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(back.unwrap().1, b"pong");
    }
}
