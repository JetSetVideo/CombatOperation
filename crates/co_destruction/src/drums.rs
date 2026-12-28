//! Row E2: nine oil drums behind one rope (council WORLD E2, WORLD-7). Pure simulation, no Bevy.
//!
//! * Rope cut (hand, bullet, blast) -> it creaks for `CREAK_S`, then the pile goes, row after row.
//! * A drum is a disc in the plane of its heading: gravity along the slope over `1 + SLOSH` (a thin liquid hardly turns with
//!   the shell), a little rolling resistance on the ramp, a lot on yard ground, contacts with the ground, with walls and
//!   with each other. Three of nine burst after the foot of the ramp and spill 200 L each:
//!   two on the way, and the farthest one where it stops, against whatever ended its run (on M7 the depot's own barrels).
//! * Oil needs a FLAME (diesel and lube oil flash far above 31 C): `flame` lights it, a bullet only makes it bubble. The
//!   fire front crosses a puddle at `FRONT_M2_S`, jumps to puddles it touches, burns `BURN_S`, and bursts drums that lie in it.
//! * Fixed inner step: the same seed gives the same end at 5 or at 160 frames per second.
use co_core::{Aabb, Rng, Vec3};

pub const G: f32 = 9.81;
pub const CREAK_S: f32 = 0.5;
pub const SLOSH: f32 = 0.13;
pub const ROLL_RAMP: f32 = 0.02;
pub const ROLL_YARD: f32 = 0.15;
/// The yard brakes hard over the last `BRAKE_M` metres of the clear lane: no drum ever leaves it.
pub const BRAKE_M: f32 = 3.6;
pub const BURSTS: usize = 3;
pub const PUDDLE_R: f32 = 2.5;
pub const SPREAD_S: f32 = 6.0;
pub const FRONT_M2_S: f32 = 2.0;
pub const BURN_S: f32 = 20.0;
/// A closed drum in burning oil holds this long.
pub const DRUM_IN_FIRE_S: f32 = 5.0;
/// Speeds (m/s) that knock a man down / kill a guard.
pub const KNOCK_MS: f32 = 2.5;
pub const KILL_MS: f32 = 5.0;
const H: f32 = 1.0 / 240.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rope {
    Taut,
    Creaking(f32),
    Gone,
}

#[derive(Clone, Debug)]
pub struct Drum {
    /// Centre.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Level unit heading; the axis lies across it.
    pub head: Vec3,
    /// Rolled angle, radians.
    pub turn: f32,
    /// Seconds after the release before the row lets go.
    wait: f32,
    /// Bursts this far past the foot (None = it holds).
    burst_at: Option<f32>,
    pub burst: bool,
    /// A bullet hole: drips a small puddle.
    pub holed: bool,
    pub resting: bool,
    still: f32,
    fire_s: f32,
}

#[derive(Clone, Debug)]
pub struct Puddle {
    pub pos: Vec3,
    /// Where it will have run to.
    drift: Vec3,
    pub r: f32,
    pub r_max: f32,
    pub age: f32,
    /// Where it was lit and how far the front has come.
    pub fire: Option<(Vec3, f32)>,
    pub burn_left: f32,
}

impl Puddle {
    pub fn burning(&self) -> bool {
        self.fire.is_some() && self.burn_left > 0.0
    }
    fn level_dist(&self, p: Vec3) -> f32 {
        (p - self.pos).with_y(0.0).length()
    }
    pub fn covers(&self, p: Vec3) -> bool {
        self.burn_left > 0.0 && self.level_dist(p) <= self.r && (p.y - self.pos.y).abs() < 0.6
    }
    /// Is there a flame at this spot now?
    pub fn flame_at(&self, p: Vec3) -> bool {
        self.covers(p) && self.fire.is_some_and(|(o, f)| (p - o).with_y(0.0).length() <= f)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrumEvent {
    /// The rope begins to give / is gone.
    Creak,
    Snap,
    /// Metal on metal or on a wall, with the closing speed.
    Clang { pos: Vec3, speed: f32 },
    Burst { drum: usize, pos: Vec3 },
    /// A round into oil: it says "blp" and wants a flame.
    Blp { pos: Vec3 },
    Lit { pos: Vec3 },
    /// The front has reached this spot: draw fire here for so long.
    Fire { pos: Vec3, radius: f32, seconds: f32 },
    AtRest,
}

#[derive(Clone, Debug)]
pub struct Pile {
    pub rope: Rope,
    pub drums: Vec<Drum>,
    pub puddles: Vec<Puddle>,
    pub r: f32,
    pub len: f32,
    pub foot: Vec3,
    pub roll: Vec3,
    /// Clear ground past the foot, metres.
    pub lane: f32,
    pub events: Vec<DrumEvent>,
    /// Seconds since the release.
    pub t: f32,
    acc: f32,
    rng: Rng,
    told_rest: bool,
}

/// The ground and the walls, as the caller knows them.
pub struct Yard<'a> {
    /// Height of the ground at or below `p`.
    pub ground: &'a dyn Fn(Vec3) -> f32,
    pub blocked: &'a dyn Fn(&Aabb) -> bool,
}

impl Pile {
    /// `centres`: lower drums first, any row on top last. `roll` = level unit vector down the ramp, `foot` = its low edge.
    pub fn new(centres: &[Vec3], r: f32, len: f32, foot: Vec3, roll: Vec3, lane: f32, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let front = centres.iter().map(|c| (*c - foot).dot(roll)).fold(f32::MIN, f32::max);
        let mut drums: Vec<Drum> = centres
            .iter()
            .map(|c| {
                // The row at the rope leaves first, the others as soon as they have room: 0 to 0.3 s and 4 degrees of luck.
                let row = (front - (*c - foot).dot(roll)) / (2.0 * r);
                let yaw = rng.range(-1.0, 1.0) * 4f32.to_radians();
                let head = co_core::Quat::from_rotation_y(yaw) * roll;
                Drum { pos: *c, vel: Vec3::ZERO, head, turn: 0.0, wait: 0.10 * row + rng.range(0.0, 0.3), burst_at: None, burst: false, holed: false, resting: true, still: 0.0, fire_s: 0.0 }
            })
            .collect();
        for _ in 0..(BURSTS - 1).min(drums.len()) {
            loop {
                let i = ((rng.range(0.0, 1.0) * drums.len() as f32) as usize).min(drums.len() - 1);
                if drums[i].burst_at.is_none() {
                    drums[i].burst_at = Some(rng.range(0.5, 6.0));
                    break;
                }
            }
        }
        Self { rope: Rope::Taut, drums, puddles: vec![], r, len, foot, roll, lane, events: vec![], t: 0.0, acc: 0.0, rng, told_rest: true }
    }

    pub fn cut(&mut self) {
        if self.rope == Rope::Taut {
            self.rope = Rope::Creaking(CREAK_S);
            self.events.push(DrumEvent::Creak);
        }
    }

    pub fn loose(&self) -> bool {
        self.rope == Rope::Gone
    }
    pub fn rolling(&self) -> bool {
        self.loose() && self.drums.iter().any(|d| !d.resting)
    }
    pub fn past_foot(&self, p: Vec3) -> f32 {
        (p - self.foot).dot(self.roll)
    }
    /// Box of a drum; its axis is within a few degrees of a level axis.
    pub fn aabb(&self, i: usize) -> Aabb {
        let d = &self.drums[i];
        let ax = Vec3::new(-d.head.z, 0.0, d.head.x);
        let h = |a: f32, b: f32| (a.abs() * self.len + b.abs() * 2.0 * self.r) * 0.5;
        Aabb::from_center_half(d.pos, Vec3::new(h(ax.x, d.head.x), self.r, h(ax.z, d.head.z)))
    }

    fn spill(&mut self, at: Vec3, r_max: f32, y: &Yard) {
        let g = |p: Vec3| (y.ground)(p.with_y(at.y + 0.3));
        let e = 0.4;
        let slope = Vec3::new(g(at + Vec3::X * e) - g(at - Vec3::X * e), 0.0, g(at + Vec3::Z * e) - g(at - Vec3::Z * e)) / (2.0 * e);
        // Oil runs down: up to 4 m on the ramp, nowhere on the flat. A step or a wall is not a slope.
        let drift = if slope.length() < 0.6 { (-slope * 20.0).clamp_length_max(4.0) } else { Vec3::ZERO };
        self.puddles.push(Puddle { pos: at.with_y(g(at)), drift, r: 0.15, r_max, age: 0.0, fire: None, burn_left: BURN_S });
    }

    fn burst(&mut self, i: usize, r_max: f32, y: &Yard) {
        let pos = self.drums[i].pos;
        self.spill(pos, r_max, y);
        self.events.push(DrumEvent::Burst { drum: i, pos });
    }

    /// A round met a drum: a hole and a small puddle, once. Never a fire.
    pub fn shoot_drum(&mut self, i: usize, y: &Yard) {
        if !self.drums[i].holed && !self.drums[i].burst {
            self.drums[i].holed = true;
            let pos = self.drums[i].pos;
            self.spill(pos, PUDDLE_R * 0.5, y);
        }
    }

    /// A round met the ground: true if that was oil.
    pub fn shoot_ground(&mut self, p: Vec3) -> bool {
        let wet = self.puddles.iter().any(|q| !q.burning() && q.covers(p));
        if wet {
            self.events.push(DrumEvent::Blp { pos: p });
        }
        wet
    }

    /// A flame of this size at `p` (blast, burning prop, jet, cigarette end). Lights every puddle it touches.
    pub fn flame(&mut self, p: Vec3, radius: f32) -> bool {
        let mut any = false;
        for q in &mut self.puddles {
            if q.fire.is_none() && q.burn_left > 0.0 && q.level_dist(p) <= q.r + radius && (p.y - q.pos.y).abs() < 1.5 + radius {
                let to = (p - q.pos).with_y(0.0).clamp_length_max(q.r * 0.9);
                q.fire = Some((q.pos + to, 0.1));
                self.events.push(DrumEvent::Lit { pos: q.pos + to });
                any = true;
            }
        }
        any
    }

    pub fn step(&mut self, dt: f32, y: &Yard) {
        self.acc += dt.clamp(0.0, 0.25);
        while self.acc >= H {
            self.acc -= H;
            self.tick(y);
        }
    }

    fn tick(&mut self, y: &Yard) {
        if let Rope::Creaking(left) = &mut self.rope {
            *left -= H;
            if *left <= 0.0 {
                self.rope = Rope::Gone;
                self.events.push(DrumEvent::Snap);
                self.told_rest = false;
                for d in &mut self.drums {
                    d.resting = false;
                }
            }
        }
        if self.loose() {
            self.t += H;
            if self.drums.iter().any(|d| !d.resting) {
                self.move_drums(y);
            } else if !self.told_rest {
                self.told_rest = true;
                let far = (0..self.drums.len()).filter(|&i| !self.drums[i].burst).max_by(|&a, &b| self.past_foot(self.drums[a].pos).total_cmp(&self.past_foot(self.drums[b].pos)));
                if let Some(i) = far {
                    self.drums[i].burst = true;
                    self.burst(i, PUDDLE_R, y);
                }
                self.events.push(DrumEvent::AtRest);
            }
        }
        self.oil(y);
    }

    fn move_drums(&mut self, y: &Yard) {
        let (r, brake) = (self.r, self.lane - BRAKE_M);
        for i in 0..self.drums.len() {
            let past = self.past_foot(self.drums[i].pos);
            let d = &mut self.drums[i];
            if d.resting || d.wait > self.t {
                continue;
            }
            let old = d.pos;
            d.vel.y -= G * H;
            d.pos += d.vel * H;
            // Ground under the axle and its slope along the heading.
            let g = |p: Vec3| (y.ground)(p.with_y(old.y));
            let e = 0.15;
            let rise = (g(d.pos + d.head * e) - g(d.pos - d.head * e)) / (2.0 * e);
            let rise = if rise.abs() < 0.6 { rise } else { 0.0 };
            let n = (Vec3::Y - d.head * rise).normalize();
            let gap = (d.pos.y - g(d.pos)) * n.y - r;
            if gap <= 0.0 {
                d.pos += n * -gap;
                let vn = d.vel.dot(n);
                if vn < 0.0 {
                    d.vel -= n * vn * if vn < -1.0 { 1.15 } else { 1.0 };
                }
                // Rolling: what gravity gave along the slope is shared with the turning shell, then resistance.
                let along = (d.head - n * d.head.dot(n)).normalize();
                let mut s = d.vel.dot(along);
                s += G * along.y * H * (SLOSH / (1.0 + SLOSH));
                let mu = if past < 0.0 { ROLL_RAMP } else { ROLL_YARD + 0.65 * ((past - brake) / 1.0).clamp(0.0, 1.0) };
                let mu = if d.burst { mu + 0.10 } else { mu };
                let dec = mu * G * n.y * H / (1.0 + SLOSH);
                s = if s.abs() <= dec { 0.0 } else { s - dec * s.signum() };
                d.vel = along * s + n * d.vel.dot(n).max(0.0);
                d.turn += s * H / r;
            }
            let (from, to) = (d.pos, d.burst_at);
            // Walls: a box a little off the ground, so kerbs and the ramp itself do not count.
            let b = self.aabb(i);
            if (y.blocked)(&Aabb::new(b.min + Vec3::Y * 0.25, b.max)) {
                let d = &mut self.drums[i];
                let speed = d.vel.length();
                d.pos = old;
                d.vel = Vec3::new(d.vel.x * -0.2, d.vel.y.min(0.0), d.vel.z * -0.2);
                if speed > 1.0 {
                    self.events.push(DrumEvent::Clang { pos: from, speed });
                }
            }
            if !self.drums[i].burst && to.is_some_and(|m| past >= m) {
                self.drums[i].burst = true;
                self.burst(i, PUDDLE_R, y);
            }
        }
        // Neighbours push, walls do not give: a drum shoved into one goes back to where it was.
        let free: Vec<Vec3> = self.drums.iter().map(|d| d.pos).collect();
        self.contacts();
        for (i, was) in free.into_iter().enumerate() {
            let b = self.aabb(i);
            if self.drums[i].pos != was && (y.blocked)(&Aabb::new(b.min + Vec3::Y * 0.25, b.max)) {
                self.drums[i].pos = was;
                self.drums[i].vel = Vec3::ZERO;
            }
        }
        for d in &mut self.drums {
            d.still = if d.wait < self.t && d.vel.length() < 0.06 { d.still + H } else { 0.0 };
            if d.still > 0.4 {
                (d.resting, d.vel) = (true, Vec3::ZERO);
            }
        }
        // Nothing hangs in the air on a neighbour that rolled away: a moving neighbour wakes the ones it touches.
        for i in 0..self.drums.len() {
            if self.drums[i].resting && self.drums.iter().any(|o| !o.resting && o.vel.length() > 0.3 && o.pos.distance(self.drums[i].pos) < 2.2 * r) {
                self.drums[i].resting = false;
            }
        }
    }

    /// Discs side by side: pushed apart along the line of centres in the plane across the axis.
    fn contacts(&mut self) {
        let two_r = 2.0 * self.r;
        for a in 0..self.drums.len() {
            for b in (a + 1)..self.drums.len() {
                let (da, db) = (&self.drums[a], &self.drums[b]);
                let axis = Vec3::new(-da.head.z, 0.0, da.head.x);
                let to = db.pos - da.pos;
                if to.dot(axis).abs() > self.len * 0.98 {
                    continue;
                }
                let flat = to - axis * to.dot(axis);
                let dist = flat.length();
                if dist >= two_r || dist < 1e-4 {
                    continue;
                }
                let n = flat / dist;
                let along = self.len - to.dot(axis).abs();
                if along < two_r - dist && da.resting == db.resting {
                    // End against end: side by side, not one behind the other. They part sideways and run on together.
                    let side = axis * to.dot(axis).signum() * along * 0.5;
                    let head = (da.head + db.head).normalize_or(da.head);
                    for (k, s) in [(a, -side), (b, side)] {
                        let d = &mut self.drums[k];
                        d.pos += s;
                        d.vel = head * d.vel.dot(d.head) + Vec3::Y * d.vel.y;
                        d.head = head;
                    }
                    continue;
                }
                let (go_a, go_b) = (da.wait <= self.t, db.wait <= self.t);
                let (wa, wb) = match (go_a, go_b) {
                    (true, true) => (0.5, 0.5),
                    (true, false) => (1.0, 0.0),
                    (false, true) => (0.0, 1.0),
                    _ => continue,
                };
                let push = two_r - dist;
                let close = (da.vel - db.vel).dot(n);
                let (pa, pb) = (n * push * wa, n * push * wb);
                self.drums[a].pos -= pa;
                self.drums[b].pos += pb;
                if close > 0.0 {
                    let j = n * close * 1.2;
                    self.drums[a].vel -= j * wa;
                    self.drums[b].vel += j * wb;
                    if close > 1.0 {
                        self.events.push(DrumEvent::Clang { pos: (self.drums[a].pos + self.drums[b].pos) * 0.5, speed: close });
                    }
                }
            }
        }
    }

    fn oil(&mut self, y: &Yard) {
        let mut jumps = vec![];
        for k in 0..self.puddles.len() {
            let q = &mut self.puddles[k];
            q.age += H;
            if q.age < SPREAD_S {
                // Fast first, slow later: area grows evenly.
                q.r = q.r_max * (q.age / SPREAD_S).sqrt();
                let next = (q.pos + q.drift * (H / SPREAD_S)).with_y(q.pos.y);
                let g = (y.ground)(next + Vec3::Y * 0.3);
                if (g - q.pos.y).abs() < 0.2 {
                    q.pos = next.with_y(g);
                }
            }
            let Some((from, front)) = q.fire.as_mut().filter(|_| q.burn_left > 0.0) else { continue };
            q.burn_left -= H;
            let old = *front;
            // Area at a fixed rate: d(pi f^2)/dt = FRONT_M2_S.
            *front = (*front * *front + FRONT_M2_S * H / std::f32::consts::PI).sqrt();
            let (from, front) = (*from, *front);
            // Flames stand on rings of spots, each lit when the front gets there.
            for (ring, n) in [(0.0f32, 1), (1.1, 6), (2.2, 11)] {
                for a in 0..n {
                    let ang = a as f32 * std::f32::consts::TAU / n as f32 + ring;
                    let p = q.pos + Vec3::new(ang.cos(), 0.0, ang.sin()) * ring * (q.r_max / PUDDLE_R);
                    let d = (p - from).with_y(0.0).length();
                    if d >= old && d < front && q.level_dist(p) <= q.r + 0.05 {
                        self.events.push(DrumEvent::Fire { pos: p, radius: 0.75, seconds: q.burn_left });
                    }
                }
            }
            jumps.push((from, front, q.pos, q.r));
        }
        for (from, front, c, r) in jumps {
            for q in self.puddles.iter_mut().filter(|q| q.fire.is_none() && q.burn_left > 0.0) {
                // The nearest point of the burning puddle to the other one, once the front has reached it.
                let to = (q.pos - c).with_y(0.0);
                let edge = c + to.clamp_length_max(r);
                if to.length() <= r + q.r && (edge - from).with_y(0.0).length() <= front {
                    let p = q.pos + (edge - q.pos).with_y(0.0).clamp_length_max(q.r * 0.95);
                    q.fire = Some((p, 0.1));
                    self.events.push(DrumEvent::Lit { pos: p });
                }
            }
        }
        for i in 0..self.drums.len() {
            let feet = self.drums[i].pos - Vec3::Y * self.r;
            if self.drums[i].burst || !self.puddles.iter().any(|q| q.flame_at(feet)) {
                continue;
            }
            self.drums[i].fire_s += H;
            if self.drums[i].fire_s >= DRUM_IN_FIRE_S {
                self.drums[i].burst = true;
                self.burst(i, PUDDLE_R, y);
            }
        }
    }

    pub fn drain(&mut self) -> Vec<DrumEvent> {
        std::mem::take(&mut self.events)
    }

    /// Fresh luck for the caller (cues, sparks).
    pub fn luck(&mut self) -> f32 {
        self.rng.range(0.0, 1.0)
    }
}
