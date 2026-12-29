//! Wave 8, lane MIND. N1: what a guard believes after losing the agent, and where he looks next.
//!
//! * [`Lkp`]: last known position with a source, a direction and an age; [`Lkp::certainty`] fades.
//! * [`Areas`]: the walkable level in 2 m areas, built from `NavGrid`. A wall inside a block splits it into two areas.
//! * [`HuntMap`]: one man's suspicion. It sums to 1, moves one area per `size / speed` through links only (never through a
//!   wall), and is wiped where he really looks.
//! * [`HuntMap::next_look`], [`exit_near`], [`flank_way`], [`cast`]: next place, door to hold, way round, who does what.
//!
//! Nothing here takes the agent's position: callers pass evidence (`Mind`) and nothing else.
use crate::mind::{Cause, Mind};
use crate::nav::{NavGrid, LAYERS};
use co_core::Vec3;
use std::collections::VecDeque;

/// All numbers of the search. `k_` = coefficient, ships at 1.0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HuntLaw {
    /// Certainty at age 0, 0..1: he saw him / a searchlight held him / heard / was told / something is odd.
    pub sight0: f32,
    pub beam0: f32,
    pub sound0: f32,
    pub word0: f32,
    pub odd0: f32,
    /// Seconds to fall to 1/e. Sight 4..40, everything else 2..20.
    pub tau_sight_s: f32,
    pub tau_other_s: f32,
    /// How fast the agent may have gone, m/s, 1..7.
    pub run_v: f32,
    /// Share of an area that moves on per step, 0.2..0.95.
    pub move01: f32,
    /// Pull of the last seen direction, 0..3, and seconds it lasts, 0.5..10.
    pub k_drift: f32,
    pub drift_s: f32,
    /// The map ends this far from the last known position, m, 10..60.
    pub reach_m: f32,
    /// One look takes away this share at arm's length, 0.3..0.99.
    pub clears01: f32,
    /// How far a searching man checks a place, m, 5..25, and half his field, degrees, 20..80.
    pub look_m: f32,
    pub look_half_deg: f32,
    /// Walking speed in the sweep formula, m/s, 1..4, and the seconds that halve a place's worth, 1..20.
    pub walk_v: f32,
    pub walk_half_s: f32,
    /// Two men never choose places nearer than this, m, 2..10.
    pub apart_m: f32,
    /// Smallest angle between the man who holds and the man who goes round, degrees, 45..120.
    pub flank_deg: f32,
    /// How near men must be to talk, m, 5..30.
    pub voice_m: f32,
    /// Seconds without sight before an alerted man leaves his cover to search, 1..15.
    pub after_s: f32,
    /// Seconds of doubt after a search, 0..180, and seconds between two looks over the shoulder, 2..20.
    pub doubt_s: f32,
    pub doubt_every_s: f32,
    /// Seconds a friend may be away from his post, 10..120.
    pub missing_s: f32,
    /// A shot he did not hear: how far off he thinks the shooter is, m, 5..30; how wrong he takes the direction, degrees, 3..30
    /// (so the error grows with the distance); how sure he is, 0.05..0.5.
    pub guess_m: f32,
    pub guess_deg: f32,
    pub guess0: f32,
}

impl Default for HuntLaw {
    fn default() -> Self {
        HuntLaw {
            sight0: 1.0,
            beam0: 0.9,
            sound0: 0.6,
            word0: 0.5,
            odd0: 0.3,
            tau_sight_s: 12.0,
            tau_other_s: 6.0,
            run_v: 4.6,
            move01: 0.75,
            k_drift: 1.0,
            drift_s: 3.0,
            reach_m: 28.0,
            clears01: 0.85,
            look_m: 13.0,
            look_half_deg: 50.0,
            walk_v: 2.0,
            walk_half_s: 4.0,
            apart_m: 4.0,
            flank_deg: 60.0,
            voice_m: 18.0,
            after_s: 4.0,
            doubt_s: 60.0,
            doubt_every_s: 6.0,
            missing_s: 40.0,
            guess_m: 14.0,
            guess_deg: 12.0,
            guess0: 0.35,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    Sight,
    Beam,
    Sound,
    Word,
    #[default]
    Odd,
}

impl Source {
    pub fn of(c: Cause) -> Source {
        match c {
            Cause::Sight => Source::Sight,
            Cause::Beam => Source::Beam,
            Cause::Hearing | Cause::Hit | Cause::Sting => Source::Sound,
            Cause::Ally | Cause::Alarm | Cause::Shadow => Source::Word,
            Cause::Corpse | Cause::Dark | Cause::Door | Cause::Siren | Cause::Missing | Cause::None => Source::Odd,
        }
    }
}

/// Last known position of one guard. Never the true one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lkp {
    pub pos: Vec3,
    /// Horizontal unit vector the agent was last SEEN moving along, zero = unknown.
    pub dir: Vec3,
    pub speed: f32,
    pub source: Source,
    pub age: f32,
    /// He only guessed: never surer than this.
    pub cap: Option<f32>,
}

impl Lkp {
    pub fn of(m: &Mind) -> Option<Lkp> {
        let pos = m.last_known?;
        // A direction counts only while it belongs to this place.
        let v = if m.seen_at.is_some_and(|p| p.distance(pos) < 6.0) { m.seen_v.with_y(0.0) } else { Vec3::ZERO };
        let speed = v.length();
        Some(Lkp { pos, dir: if speed > 0.3 { v / speed } else { Vec3::ZERO }, speed, source: Source::of(m.known_by), age: m.last_known_age, cap: m.known_cap })
    }

    pub fn certainty(&self, k: &HuntLaw) -> f32 {
        let (c0, tau) = match self.source {
            Source::Sight => (k.sight0, k.tau_sight_s),
            Source::Beam => (k.beam0, k.tau_sight_s),
            Source::Sound => (k.sound0, k.tau_other_s),
            Source::Word => (k.word0, k.tau_other_s),
            Source::Odd => (k.odd0, k.tau_other_s),
        };
        let c0 = self.cap.map_or(c0, |c| c0.min(c));
        (c0 * (-self.age.max(0.0) / tau.max(0.1)).exp()).clamp(0.0, 1.0)
    }
}

/// A share of the guessed distance, up and down.
const GUESS_SPREAD: f32 = 0.35;

/// Somebody shot at him: where from? The place of the shot if he heard it. If not, some way back along the round, wrong in
/// distance and direction, and he knows that he guesses. Returns (place, certainty). Takes no position of the agent.
pub fn guess_shooter(victim: Vec3, shot_dir: Vec3, heard_shot_at: Option<Vec3>, seed: u32, k: &HuntLaw) -> (Vec3, f32) {
    if let Some(p) = heard_shot_at {
        return (p, k.sound0);
    }
    let back = -shot_dir.with_y(0.0).normalize_or_zero();
    // Two numbers -1..1 from the seed.
    let u = |salt: u32| {
        let mut h = (seed ^ salt).wrapping_mul(0x9E37_79B1);
        h = (h ^ (h >> 15)).wrapping_mul(0x85EB_CA77);
        (h ^ (h >> 13)) as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let a = (k.guess_deg * u(0x51)).to_radians();
    let way = Vec3::new(back.x * a.cos() + back.z * a.sin(), 0.0, back.z * a.cos() - back.x * a.sin());
    (victim + way * k.guess_m * (1.0 + GUESS_SPREAD * u(0xA7)), k.guess0)
}

// ------------------------------------------------------------------ the level in areas

/// Nav columns per side of a block (0.5 m each).
const BLOCK: usize = 4;
/// Separate pieces of floor a block may hold.
pub const SLOTS: usize = 4;
const NONE: u8 = u8::MAX;
const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

#[derive(Clone, Copy, Debug, Default)]
pub struct Area {
    pub pos: Vec3,
    /// Nav nodes in it, 0 = no such area.
    pub n: u8,
    /// Per direction (+x -x +z -z) the slots of the next block that can be walked to.
    links: [u8; 4],
}

impl Area {
    pub fn ways(&self) -> u32 {
        self.links.iter().map(|l| u32::from(*l != 0)).sum()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Areas {
    bw: usize,
    bh: usize,
    a: Vec<Area>,
    label: Vec<u8>,
    /// Side of a block, m.
    pub size: f32,
    /// Which areas hang together, and how many areas each such ground has.
    ground: Vec<u32>,
    grounds: Vec<u32>,
    /// Blocks to look at again (`rebuild`), done a few at a time (`work`); `marked` = is in the list.
    dirty: Vec<u32>,
    marked: Vec<bool>,
    /// A block changed since the last count of the grounds began.
    recount: bool,
    count: Count,
}

/// The next `ground` / `grounds`, counted a few areas at a time. Until it is done the old ones stand.
#[derive(Clone, Debug, Default)]
struct Count {
    running: bool,
    ground: Vec<u32>,
    grounds: Vec<u32>,
    next: usize,
    todo: Vec<u32>,
}

/// Areas looked at per step of the count: about 4 us.
const COUNT_STEP: usize = 256;

/// A ground of fewer areas than this is a table top or a ledge, no place to be.
const ISLAND: u32 = 8;

fn node(g: &NavGrid, cx: usize, cz: usize, l: usize) -> usize {
    (cz * g.w + cx) * LAYERS + l
}

/// The floor one column further, if a man can walk there.
fn next(g: &NavGrid, n: usize, d: (i32, i32)) -> Option<usize> {
    let (cx, cz) = ((n / LAYERS % g.w) as i32 + d.0, (n / LAYERS / g.w) as i32 + d.1);
    if cx < 0 || cz < 0 || cx >= g.w as i32 || cz >= g.h as i32 {
        return None;
    }
    let p = g.node_pos(n);
    let m = g.node_near(cx as usize, cz as usize, p.y, g.p.step * 2.5)?;
    let q = g.node_pos(m);
    // Two clear columns at one height have no room for a wall between them.
    ((p.y - q.y).abs() < 0.01 || g.ground_continuous(p, q)).then_some(m)
}

fn ways_of(a: &[Area], bw: usize, i: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
    let b = i / SLOTS;
    a[i].links.iter().enumerate().flat_map(move |(k, l)| {
        let to = match k {
            0 => b + 1,
            1 => b.wrapping_sub(1),
            2 => b + bw,
            _ => b.wrapping_sub(bw),
        };
        (0..SLOTS).filter(move |s| l & (1 << s) != 0).map(move |s| (k, to * SLOTS + s))
    })
}

impl Areas {
    pub fn build(g: &NavGrid) -> Areas {
        let (bw, bh) = (g.w.div_ceil(BLOCK), g.h.div_ceil(BLOCK));
        let mut s = Areas { bw, bh, a: vec![Area::default(); bw * bh * SLOTS], label: vec![NONE; g.w * g.h * LAYERS], size: BLOCK as f32 * g.p.cell, marked: vec![false; bw * bh], ..Default::default() };
        for bz in 0..bh {
            for bx in 0..bw {
                s.pieces(g, bx, bz);
            }
        }
        for bz in 0..bh {
            for bx in 0..bw {
                s.join(g, bx, bz);
            }
        }
        s.connect();
        s
    }

    fn connect(&mut self) {
        self.recount = true;
        while self.connect_some(usize::MAX) {}
    }

    /// Goes on counting, about `n` areas. True while there is more.
    fn connect_some(&mut self, n: usize) -> bool {
        let c = &mut self.count;
        if !c.running {
            if !self.recount {
                return false;
            }
            self.recount = false;
            (c.running, c.next) = (true, 0);
            c.ground.clear();
            c.ground.resize(self.a.len(), u32::MAX);
            c.grounds.clear();
            c.todo.clear();
        }
        for _ in 0..n {
            if let Some(j) = c.todo.pop() {
                let id = c.grounds.len() as u32 - 1;
                c.grounds[id as usize] += 1;
                for (_, k) in ways_of(&self.a, self.bw, j as usize) {
                    if c.ground[k] == u32::MAX {
                        c.ground[k] = id;
                        c.todo.push(k as u32);
                    }
                }
            } else if c.next < self.a.len() {
                let i = c.next;
                c.next += 1;
                if self.a[i].n > 0 && c.ground[i] == u32::MAX {
                    c.ground[i] = c.grounds.len() as u32;
                    c.grounds.push(0);
                    c.todo.push(i as u32);
                }
            } else {
                std::mem::swap(&mut self.ground, &mut c.ground);
                std::mem::swap(&mut self.grounds, &mut c.grounds);
                c.running = false;
                return self.recount;
            }
        }
        true
    }

    /// The area for something at `p` (feet, a button on a wall, a hole in a door): where it is, or the nearest real ground
    /// beside or under it. `with` = it must hang together with this area.
    pub fn place(&self, g: &NavGrid, p: Vec3, with: Option<usize>) -> Option<usize> {
        // An area that is new since the last count belongs to no ground yet: nobody is sent there.
        let fits = |i: usize| self.a[i].n > 0 && self.grounds.get(self.ground[i] as usize).is_some_and(|n| with.map_or(*n >= ISLAND, |w| self.ground[i] == self.ground[w]));
        if let Some(i) = self.at(g, p).filter(|i| fits(*i)) {
            return Some(i);
        }
        let (bx, bz) = (((p.x - g.min_x) / self.size).floor() as i32, ((p.z - g.min_z) / self.size).floor() as i32);
        let mut best: Option<(f32, usize)> = None;
        for z in (bz - 3).max(0)..=(bz + 3).min(self.bh as i32 - 1) {
            for x in (bx - 3).max(0)..=(bx + 3).min(self.bw as i32 - 1) {
                for i in (0..SLOTS).map(|s| (z as usize * self.bw + x as usize) * SLOTS + s).filter(|i| fits(*i)) {
                    let d = p - self.a[i].pos;
                    // Up to 2 m above a floor belongs to that floor.
                    let v = d.with_y(0.0).length() + 3.0 * (d.y - d.y.clamp(-0.5, 2.0)).abs();
                    if best.is_none_or(|b| v < b.0) {
                        best = Some((v, i));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Something was built or broken between `lo` and `hi`: `work` will look at it.
    pub fn rebuild(&mut self, g: &NavGrid, lo: Vec3, hi: Vec3) {
        let c = |v: f32, o: f32, n: usize| (((v - o) / self.size).floor().max(0.0) as usize).min(n - 1);
        let pad = 1.0;
        let (x0, x1) = (c(lo.x - pad, g.min_x, self.bw), c(hi.x + pad, g.min_x, self.bw));
        let (z0, z1) = (c(lo.z - pad, g.min_z, self.bh), c(hi.z + pad, g.min_z, self.bh));
        for bz in z0..=z1 {
            for bx in x0..=x1 {
                let b = (bz * self.bw + bx) as u32;
                if !std::mem::replace(&mut self.marked[b as usize], true) {
                    self.dirty.push(b);
                }
            }
        }
    }

    /// One step of what `rebuild` left: a block, or `COUNT_STEP` areas of the count. True while there is more.
    pub fn work(&mut self, g: &NavGrid) -> bool {
        let Some(b) = self.dirty.pop() else { return self.connect_some(COUNT_STEP) };
        self.marked[b as usize] = false;
        self.recount = true;
        let (bx, bz) = (b as usize % self.bw, b as usize / self.bw);
        self.pieces(g, bx, bz);
        self.join(g, bx, bz);
        for d in DIRS {
            let (x, z) = (bx as i32 + d.0, bz as i32 + d.1);
            if x >= 0 && z >= 0 && x < self.bw as i32 && z < self.bh as i32 {
                self.join(g, x as usize, z as usize);
            }
        }
        true
    }

    fn block_nodes(&self, g: &NavGrid, bx: usize, bz: usize) -> ([u32; BLOCK * BLOCK * LAYERS], usize) {
        let mut v = [0u32; BLOCK * BLOCK * LAYERS];
        let mut n = 0;
        for cz in bz * BLOCK..((bz + 1) * BLOCK).min(g.h) {
            for cx in bx * BLOCK..((bx + 1) * BLOCK).min(g.w) {
                for l in 0..LAYERS {
                    let i = node(g, cx, cz, l);
                    if g.node_pos(i).y.is_nan() {
                        break;
                    }
                    v[n] = i as u32;
                    n += 1;
                }
            }
        }
        (v, n)
    }

    /// The separate floors of one block.
    fn pieces(&mut self, g: &NavGrid, bx: usize, bz: usize) {
        for cz in bz * BLOCK..((bz + 1) * BLOCK).min(g.h) {
            for cx in bx * BLOCK..((bx + 1) * BLOCK).min(g.w) {
                self.label[node(g, cx, cz, 0)..node(g, cx, cz, 0) + LAYERS].fill(NONE);
            }
        }
        let base = (bz * self.bw + bx) * SLOTS;
        self.a[base..base + SLOTS].fill(Area::default());
        let (v, n) = self.block_nodes(g, bx, bz);
        let v = &v[..n];
        let mut group = [NONE; BLOCK * BLOCK * LAYERS];
        let mut size = [0u8; BLOCK * BLOCK * LAYERS];
        let mut groups = 0usize;
        let mut stack = Vec::with_capacity(16);
        for s in 0..n {
            if group[s] != NONE {
                continue;
            }
            group[s] = groups as u8;
            stack.push(s);
            while let Some(i) = stack.pop() {
                size[groups] += 1;
                for d in DIRS {
                    let Some(m) = next(g, v[i] as usize, d) else { continue };
                    if let Some(j) = v.iter().position(|x| *x as usize == m) {
                        if group[j] == NONE {
                            group[j] = groups as u8;
                            stack.push(j);
                        }
                    }
                }
            }
            groups += 1;
        }
        // The biggest pieces get the slots.
        let mut order: Vec<usize> = (0..groups).collect();
        order.sort_by_key(|k| std::cmp::Reverse(size[*k]));
        let mid = Vec3::new(g.min_x + (bx as f32 + 0.5) * self.size, 0.0, g.min_z + (bz as f32 + 0.5) * self.size);
        for (slot, k) in order.into_iter().take(SLOTS).enumerate() {
            let mut best = (f32::MAX, Vec3::ZERO);
            for i in (0..n).filter(|i| group[*i] as usize == k) {
                self.label[v[i] as usize] = slot as u8;
                let p = g.node_pos(v[i] as usize);
                let d = p.with_y(0.0).distance_squared(mid);
                if d < best.0 {
                    best = (d, p);
                }
            }
            self.a[base + slot] = Area { pos: best.1, n: size[k], links: [0; 4] };
        }
    }

    /// Links of one block to its four neighbours.
    fn join(&mut self, g: &NavGrid, bx: usize, bz: usize) {
        let base = (bz * self.bw + bx) * SLOTS;
        for s in 0..SLOTS {
            self.a[base + s].links = [0; 4];
        }
        let (v, n) = self.block_nodes(g, bx, bz);
        for &i in &v[..n] {
            let s = self.label[i as usize];
            if s == NONE {
                continue;
            }
            let (cx, cz) = (i as usize / LAYERS % g.w, i as usize / LAYERS / g.w);
            for (k, d) in DIRS.into_iter().enumerate() {
                let (nx, nz) = (cx as i32 + d.0, cz as i32 + d.1);
                if nx < 0 || nz < 0 || (nx as usize / BLOCK, nz as usize / BLOCK) == (bx, bz) {
                    continue;
                }
                if let Some(t) = next(g, i as usize, d).map(|m| self.label[m]).filter(|t| *t != NONE) {
                    self.a[base + s as usize].links[k] |= 1 << t;
                }
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.a.is_empty()
    }

    pub fn len(&self) -> usize {
        self.a.len()
    }

    pub fn get(&self, i: usize) -> &Area {
        &self.a[i]
    }

    /// The area a man at `p` stands in.
    pub fn at(&self, g: &NavGrid, p: Vec3) -> Option<usize> {
        let n = g.snap(p, 2.5)?;
        let s = self.label[n];
        let (cx, cz) = (n / LAYERS % g.w, n / LAYERS / g.w);
        (s != NONE).then(|| (cz / BLOCK * self.bw + cx / BLOCK) * SLOTS + s as usize)
    }

    /// (direction, area) of every way out of area `i`.
    pub fn ways(&self, i: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        ways_of(&self.a, self.bw, i)
    }

    /// Steps on foot from `from` to everything within `max` steps; `keep` says which areas may be entered.
    fn flood(&self, w: &mut Walk, from: usize, max: u16, keep: impl Fn(usize) -> bool) {
        w.start(self.a.len());
        w.set(from, 0);
        w.todo.push_back(from as u32);
        while let Some(i) = w.todo.pop_front() {
            let h = w.hops(i as usize).unwrap_or(0);
            if h >= max {
                continue;
            }
            for (_, j) in self.ways(i as usize) {
                if w.hops(j).is_none() && keep(j) {
                    w.set(j, h + 1);
                    w.todo.push_back(j as u32);
                }
            }
        }
    }
}

/// Buffers of a flood, used again and again.
#[derive(Clone, Debug, Default)]
pub struct Walk {
    gen: u32,
    at: Vec<(u32, u16)>,
    todo: VecDeque<u32>,
    /// Areas reached, in order of distance.
    pub found: Vec<u32>,
}

impl Walk {
    fn start(&mut self, n: usize) {
        if self.at.len() != n {
            self.at = vec![(0, 0); n];
            self.gen = 0;
        }
        self.gen += 1;
        self.todo.clear();
        self.found.clear();
    }
    fn set(&mut self, i: usize, h: u16) {
        self.at[i] = (self.gen, h);
        self.found.push(i as u32);
    }
    pub fn hops(&self, i: usize) -> Option<u16> {
        self.at.get(i).filter(|a| a.0 == self.gen).map(|a| a.1)
    }
}

// ------------------------------------------------------------------ one man's suspicion

#[derive(Clone, Debug, Default)]
pub struct HuntMap {
    p: Vec<f32>,
    q: Vec<f32>,
    pub active: Vec<u32>,
    q_active: Vec<u32>,
    from: Lkp,
    due: f32,
    t: f32,
    cursor: usize,
    pub seeded: bool,
}

impl HuntMap {
    pub fn clear(&mut self) {
        for i in self.active.drain(..) {
            self.p[i as usize] = 0.0;
        }
        self.seeded = false;
    }

    /// All suspicion on the last known position; what happened since then is caught up (at most 6 s of running).
    pub fn seed(&mut self, ar: &Areas, g: &NavGrid, l: &Lkp, k: &HuntLaw, me: Vec3) -> bool {
        if self.p.len() != ar.len() {
            (self.p, self.q) = (vec![0.0; ar.len()], vec![0.0; ar.len()]);
            self.active.clear();
        }
        self.clear();
        // On ground he can walk to.
        let Some(i) = ar.place(g, me, None).and_then(|m| ar.place(g, l.pos, Some(m))) else { return false };
        self.p[i] = 1.0;
        self.active.push(i as u32);
        (self.from, self.due, self.t, self.cursor, self.seeded) = (*l, 0.0, 0.0, 0, true);
        self.spread(ar, k, l.age.min(6.0));
        true
    }

    /// Start later by `s` seconds, so that many maps do not all move in one frame.
    pub fn stagger(&mut self, s: f32) {
        self.due -= s;
    }

    pub fn origin(&self) -> &Lkp {
        &self.from
    }

    pub fn p(&self, i: usize) -> f32 {
        self.p.get(i).copied().unwrap_or(0.0)
    }

    pub fn sum(&self) -> f32 {
        self.active.iter().map(|i| self.p[*i as usize]).sum()
    }

    /// Let `dt` seconds pass: one area further per `size / run_v`.
    pub fn spread(&mut self, ar: &Areas, k: &HuntLaw, dt: f32) {
        if !self.seeded {
            return;
        }
        self.due += dt;
        let step = ar.size / k.run_v.max(0.1);
        while self.due >= step {
            self.due -= step;
            self.t += step;
            self.step(ar, k);
        }
    }

    fn step(&mut self, ar: &Areas, k: &HuntLaw) {
        // He ran on the way he was seen to go; the pull fades.
        let pull = k.k_drift * 1.5 * (self.from.speed / 2.6).min(1.0) * (-self.t / k.drift_s.max(0.1)).exp();
        let w = DIRS.map(|d| (pull * self.from.dir.dot(Vec3::new(d.0 as f32, 0.0, d.1 as f32))).exp());
        let mut lost = 0.0;
        for i in std::mem::take(&mut self.active) {
            let i = i as usize;
            let m = std::mem::take(&mut self.p[i]);
            if ar.get(i).n == 0 {
                // The floor is gone.
                lost += m;
                continue;
            }
            // Only near the rim can the next area lie outside.
            let rim = ar.get(i).pos.distance(self.from.pos) > k.reach_m - 2.0 * ar.size;
            let inside = |j: usize| !rim || ar.get(j).pos.distance(self.from.pos) < k.reach_m;
            let total: f32 = ar.ways(i).filter(|x| inside(x.1)).map(|x| w[x.0]).sum();
            let go = if total > 0.0 { m * k.move01 } else { 0.0 };
            let mut put = |j: usize, v: f32| {
                if self.q[j] == 0.0 {
                    self.q_active.push(j as u32);
                }
                self.q[j] += v.max(f32::MIN_POSITIVE);
            };
            put(i, m - go);
            if go > 0.0 {
                for (d, j) in ar.ways(i).filter(|x| inside(x.1)) {
                    put(j, go * w[d] / total);
                }
            }
        }
        std::mem::swap(&mut self.p, &mut self.q);
        std::mem::swap(&mut self.active, &mut self.q_active);
        if lost > 0.0 {
            self.normalise();
        }
    }

    /// Back to a sum of 1. When every place has been looked at, all are equally likely again.
    pub fn normalise(&mut self) {
        let s = self.sum();
        if s > 1e-6 {
            self.active.iter().for_each(|i| self.p[*i as usize] /= s);
        } else if !self.active.is_empty() {
            let v = 1.0 / self.active.len() as f32;
            self.active.iter().for_each(|i| self.p[*i as usize] = v);
        }
    }

    /// He looks: at most `rays` areas inside his field are tested with `open` (eye -> a crouched man's chest there) and wiped.
    /// `light` 0..1 = how well he sees here. Returns the rays used.
    pub fn look(&mut self, ar: &Areas, k: &HuntLaw, eye: Vec3, fwd: Vec3, light: f32, rays: usize, mut open: impl FnMut(Vec3) -> bool) -> usize {
        let n = self.active.len();
        if n == 0 {
            return 0;
        }
        let range = k.look_m * (0.4 + 0.6 * light.clamp(0.0, 1.0));
        let cos = k.look_half_deg.to_radians().cos();
        let mut used = 0;
        for _ in 0..n {
            self.cursor = (self.cursor + 1) % n;
            let i = self.active[self.cursor] as usize;
            let at = ar.get(i).pos + Vec3::Y * 0.9;
            let to = at - eye;
            let d = to.length();
            let flat = to.with_y(0.0);
            // At his feet he needs no field of view.
            if d > range || (flat.length() > 1.5 && flat.normalize_or_zero().dot(fwd) < cos) {
                continue;
            }
            used += 1;
            if open(at) {
                self.p[i] *= 1.0 - k.clears01.clamp(0.0, 1.0) * (1.0 - 0.6 * d / range);
            }
            if used >= rays {
                break;
            }
        }
        if used > 0 {
            self.normalise();
        }
        used
    }

    /// He stood there himself (or could not get there): nothing left to look for in area `i`.
    pub fn visited(&mut self, i: usize) {
        if let Some(p) = self.p.get_mut(i) {
            *p *= 0.05;
            self.normalise();
        }
    }

    /// Two men compare notes: what either has looked at counts for both.
    pub fn compare(&mut self, other: &HuntMap) {
        if self.p.len() == other.p.len() && other.seeded {
            for i in &self.active {
                let i = *i as usize;
                if other.p[i] > 0.0 {
                    self.p[i] = self.p[i].min(other.p[i]);
                }
            }
            self.normalise();
        }
    }

    /// The best place to look at next: probability x view gain / (1 + walking seconds / 4), never within `apart_m` of `taken`.
    pub fn next_look(&self, ar: &Areas, g: &NavGrid, w: &mut Walk, k: &HuntLaw, me: Vec3, taken: &[Vec3]) -> Option<(usize, Vec3)> {
        let from = ar.place(g, me, None)?;
        // Not further than needed: it ends when every place under suspicion has been reached.
        let left = std::cell::Cell::new(self.active.len());
        ar.flood(w, from, (36.0 / ar.size) as u16, |i| {
            let more = left.get() > 0;
            left.set(left.get() - usize::from(more && self.p[i] > 0.0));
            more
        });
        let mut best: Option<(f32, usize)> = None;
        for &i in &self.active {
            let i = i as usize;
            let Some(h) = w.hops(i).filter(|_| self.p[i] > 1e-7) else { continue };
            let pos = ar.get(i).pos;
            if taken.iter().any(|t| t.distance(pos) < k.apart_m) {
                continue;
            }
            let walk_s = h as f32 * ar.size / k.walk_v.max(0.1);
            let v = self.p[i] * self.view_gain(ar, i) / (1.0 + walk_s / k.walk_half_s.max(0.1));
            if best.is_none_or(|b| v > b.0) {
                best = Some((v, i));
            }
        }
        best.map(|b| (b.1, ar.get(b.1).pos))
    }

    /// 1 = he sees only the place itself; up to 5 where the places around it are as likely and open to it.
    fn view_gain(&self, ar: &Areas, i: usize) -> f32 {
        let me = self.p[i].max(1e-9);
        1.0 + ar.ways(i).map(|(_, j)| (self.p[j] / me).min(1.0)).sum::<f32>().min(4.0)
    }
}

/// Is `i` a way through (door, corridor, stair)? Without the 2 m round it the places beyond do not meet within 10 steps.
fn narrow(ar: &Areas, w: &mut Walk, i: usize) -> bool {
    let c = ar.get(i).pos;
    let inside = |j: usize| ar.get(j).pos.distance(c) < 2.4;
    let mut rim = vec![];
    for (_, j) in ar.ways(i).chain(std::iter::once((0, i))) {
        for (_, k) in ar.ways(j).filter(|x| inside(j) && !inside(x.1)) {
            if !rim.contains(&k) {
                rim.push(k);
            }
        }
    }
    let Some(&first) = rim.first() else { return false };
    ar.flood(w, first, 10, |j| !inside(j));
    rim.iter().any(|j| w.hops(*j).is_none())
}

/// A way through 4 to 18 m on foot from the last known position, best on the way he went; else open ground on that way.
pub fn exit_near(ar: &Areas, g: &NavGrid, w: &mut Walk, small: &mut Walk, k: &HuntLaw, l: &Lkp, taken: &[Vec3]) -> Option<Vec3> {
    let from = ar.place(g, l.pos, None)?;
    ar.flood(w, from, (18.0 / ar.size) as u16, |_| true);
    let mut c: Vec<(f32, usize)> = vec![];
    for &i in &w.found {
        let (a, h) = (ar.get(i as usize), w.hops(i as usize).unwrap_or(0) as f32 * ar.size);
        if h >= 4.0 && !taken.iter().any(|t| t.distance(a.pos) < k.apart_m) {
            let ahead = 1.5 + l.dir.dot((a.pos - l.pos).with_y(0.0).normalize_or_zero());
            c.push((ahead / (1.0 + (h - 8.0).abs() / 6.0), i as usize));
        }
    }
    c.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Only beside a wall can a place be narrow.
    let beside = |i: usize| ar.get(i).n < 16 || ar.get(i).ways() < 4;
    let best = c.iter().filter(|x| beside(x.1)).take(32).find(|x| narrow(ar, small, x.1)).or(c.first())?;
    Some(ar.get(best.1).pos)
}

/// Angle at `at` between two men, degrees.
pub fn aside_deg(at: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (a, b) = ((a - at).with_y(0.0).normalize_or_zero(), (b - at).with_y(0.0).normalize_or_zero());
    a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
}

/// The way round: a place 5 to 11 m from the last SEEN place, at least `flank_deg` aside from the man who holds, which
/// `me` can walk to without crossing that place and from which he can walk to it. None = there is no way round.
pub fn flank_way(ar: &Areas, g: &NavGrid, w: &mut Walk, back: &mut Walk, k: &HuntLaw, me: Vec3, seen: Vec3, holder: Vec3) -> Option<Vec3> {
    let from = ar.place(g, me, None)?;
    let to = ar.place(g, seen, Some(from))?;
    let near = 4.0;
    ar.flood(back, to, (16.0 / ar.size) as u16, |_| true);
    ar.flood(w, from, (70.0 / ar.size) as u16, |i| ar.get(i).pos.distance(seen) >= near);
    w.found.iter().map(|i| *i as usize).filter(|i| back.hops(*i).is_some()).map(|i| ar.get(i).pos).find(|p| (5.0..11.0).contains(&p.distance(seen)) && aside_deg(seen, *p, holder) >= k.flank_deg)
}

// ------------------------------------------------------------------ who does what

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// Not in a search.
    #[default]
    None,
    /// Chooses where to look.
    Lead,
    /// Two steps behind a lead, eyes the other way.
    Follow(u32),
    /// Holds a way out.
    Anchor,
    /// Goes round to the last seen place.
    Flank,
}

#[derive(Clone, Copy, Debug)]
pub struct Man {
    pub id: u32,
    pub pos: Vec3,
    pub recruit: bool,
    /// Sniper, gunner: keeps his post.
    pub fixed: bool,
    pub sure: f32,
    /// At Alerted and he knows a last SEEN place.
    pub hunts: bool,
    pub old: Part,
}

/// Parts for one group of men who can talk to each other. `flank` = nobody else goes round now. The first man returned leads.
pub fn cast(men: &[Man], flank: bool) -> Vec<(u32, Part)> {
    let mut left: Vec<&Man> = men.iter().collect();
    let mut out = vec![];
    left.retain(|m| {
        if m.fixed {
            out.push((m.id, Part::Anchor));
        }
        !m.fixed
    });
    // He who led goes on leading; else the surest, and a recruit only when there is nobody else.
    let lead = |v: &Vec<&Man>| v.iter().enumerate().max_by(|a, b| (a.1.old == Part::Lead, !a.1.recruit).cmp(&(b.1.old == Part::Lead, !b.1.recruit)).then(a.1.sure.total_cmp(&b.1.sure)).then(b.1.id.cmp(&a.1.id))).map(|x| x.0);
    let Some(i) = lead(&left) else { return out };
    let first = left.remove(i);
    out.insert(0, (first.id, Part::Lead));
    if flank && first.hunts {
        let i = left.iter().position(|m| m.old == Part::Flank && !m.recruit).or_else(|| left.iter().position(|m| m.hunts && !m.recruit));
        if let Some(i) = i {
            out.push((left.remove(i).id, Part::Flank));
        }
    }
    let mut boss = Some(first);
    let mut anchors = 0;
    while !left.is_empty() {
        if let Some(b) = boss.take() {
            // The one who followed goes on, else recruits first, then the nearest.
            let i = left.iter().enumerate().min_by(|x, y| (x.1.old != Part::Follow(b.id), !x.1.recruit).cmp(&(y.1.old != Part::Follow(b.id), !y.1.recruit)).then(x.1.pos.distance(b.pos).total_cmp(&y.1.pos.distance(b.pos)))).map(|x| x.0);
            out.push((left.remove(i.unwrap()).id, Part::Follow(b.id)));
        } else if anchors < 2 {
            anchors += 1;
            let i = left.iter().position(|m| m.old == Part::Anchor).unwrap_or(0);
            out.push((left.remove(i).id, Part::Anchor));
            if anchors == 1 {
                continue;
            }
        }
        if let (Some(i), None) = (lead(&left), boss) {
            if anchors > 0 {
                let m = left.remove(i);
                out.push((m.id, Part::Lead));
                boss = Some(m);
            }
        }
    }
    out
}

/// Doubt: extra turn of the head (radians) for a man on his rounds, `t` seconds on his own clock. Left and right in turn.
pub fn doubt_turn(t: f32, k: &HuntLaw) -> f32 {
    let e = k.doubt_every_s.max(2.0);
    let side = if (t / e).floor() as i64 % 2 == 0 { 1.0 } else { -1.0 };
    if t.rem_euclid(e) < 1.1 {
        side * 1.9
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nav::NavParams;
    use co_core::Aabb;

    fn b(x0: f32, z0: f32, x1: f32, z1: f32) -> Aabb {
        Aabb::new(Vec3::new(x0, 0.0, z0), Vec3::new(x1, 3.0, z1))
    }
    fn yard(solids: &[Aabb]) -> (NavGrid, Areas) {
        let g = NavGrid::build(Vec3::new(-30.0, -1.0, -30.0), Vec3::new(30.0, 8.0, 30.0), solids, NavParams::default());
        let a = Areas::build(&g);
        (g, a)
    }
    /// A wall along x = 0 with one door at z = 10.
    fn door_yard() -> (NavGrid, Areas) {
        yard(&[b(-0.15, -30.0, 0.15, 9.0), b(-0.15, 11.0, 0.15, 30.0)])
    }
    fn seen(pos: Vec3, dir: Vec3, speed: f32) -> Lkp {
        Lkp { pos, dir, speed, source: Source::Sight, age: 0.0, cap: None }
    }
    fn laws() -> [HuntLaw; 3] {
        let d = HuntLaw::default();
        [
            HuntLaw { sight0: 0.0, beam0: 0.0, sound0: 0.0, word0: 0.0, odd0: 0.0, tau_sight_s: 4.0, tau_other_s: 2.0, run_v: 1.0, move01: 0.2, k_drift: 0.0, drift_s: 0.5, reach_m: 10.0, clears01: 0.3, look_m: 5.0, look_half_deg: 20.0, walk_v: 1.0, walk_half_s: 1.0, apart_m: 2.0, flank_deg: 45.0, voice_m: 5.0, after_s: 1.0, doubt_s: 0.0, doubt_every_s: 2.0, missing_s: 10.0, guess_m: 5.0, guess_deg: 3.0, guess0: 0.05 },
            d,
            HuntLaw { sight0: 1.0, beam0: 1.0, sound0: 1.0, word0: 1.0, odd0: 1.0, tau_sight_s: 40.0, tau_other_s: 20.0, run_v: 7.0, move01: 0.95, k_drift: 3.0, drift_s: 10.0, reach_m: 60.0, clears01: 0.99, look_m: 25.0, look_half_deg: 80.0, walk_v: 4.0, walk_half_s: 20.0, apart_m: 10.0, flank_deg: 120.0, voice_m: 30.0, after_s: 15.0, doubt_s: 180.0, doubt_every_s: 20.0, missing_s: 120.0, guess_m: 30.0, guess_deg: 30.0, guess0: 0.5 },
        ]
    }

    #[test]
    fn certainty_fades_by_source_and_age() {
        let k = HuntLaw::default();
        let c = |source, age| Lkp { source, age, ..seen(Vec3::ZERO, Vec3::X, 3.0) }.certainty(&k);
        assert_eq!([c(Source::Sight, 0.0), c(Source::Sound, 0.0), c(Source::Word, 0.0), c(Source::Odd, 0.0)], [1.0, 0.6, 0.5, 0.3]);
        assert!((c(Source::Sight, 12.0) - (-1f32).exp()).abs() < 1e-5 && (c(Source::Sound, 6.0) - 0.6 * (-1f32).exp()).abs() < 1e-5);
        for k in laws() {
            for age in [-1.0, 0.0, 3.0, 1e6] {
                let v = Lkp { age, ..seen(Vec3::ZERO, Vec3::X, 3.0) }.certainty(&k);
                assert!(v.is_finite() && (0.0..=1.0).contains(&v));
            }
        }
    }

    /// Sum 1, finite, never faster than he runs, never through the wall: over all bounds, with and without looking.
    #[test]
    fn suspicion_keeps_its_sum_its_speed_and_its_walls() {
        let (g, ar) = door_yard();
        let at = Vec3::new(5.0, 0.0, -5.0);
        for k in laws() {
            for look in [false, true] {
                let mut m = HuntMap::default();
                assert!(m.seed(&ar, &g, &seen(at, Vec3::NEG_X, 6.0), &k, at));
                let mut t = 0.0;
                while t < 12.0 {
                    m.spread(&ar, &k, 0.05);
                    t += 0.05;
                    if look {
                        m.look(&ar, &k, Vec3::new(9.0, 1.6, 0.0), Vec3::NEG_X, 1.0, 3, |_| true);
                    }
                    assert!((m.sum() - 1.0).abs() < 1e-3, "sum {} at {t}", m.sum());
                    for &i in &m.active {
                        let p = ar.get(i as usize).pos;
                        let v = m.p(i as usize);
                        assert!(v.is_finite() && v >= 0.0);
                        assert!(p.distance(at) <= k.run_v * t + 2.0 * ar.size, "{p} after {t} s");
                        // To the other side only through the door, 15 m north.
                        if p.x < -0.5 {
                            assert!(k.run_v * t + 2.0 * ar.size >= 14.0, "through the wall at {t}: {p}");
                        }
                    }
                }
            }
        }
        // And through the door he does go.
        let (k, mut m) = (HuntLaw::default(), HuntMap::default());
        m.seed(&ar, &g, &seen(Vec3::new(3.0, 0.0, 8.0), Vec3::ZERO, 0.0), &k, Vec3::new(3.0, 0.0, 8.0));
        m.spread(&ar, &k, 8.0);
        assert!(m.active.iter().any(|i| ar.get(*i as usize).pos.x < -2.0));
    }

    #[test]
    fn the_last_seen_direction_pulls() {
        let (g, ar) = yard(&[]);
        let (k, mut m) = (HuntLaw::default(), HuntMap::default());
        m.seed(&ar, &g, &seen(Vec3::ZERO, Vec3::X, 4.0), &k, Vec3::ZERO);
        m.spread(&ar, &k, 4.0);
        let east: f32 = m.active.iter().filter(|i| ar.get(**i as usize).pos.x > 1.0).map(|i| m.p(*i as usize)).sum();
        println!("4 s after he ran east: {:.0} % east of the place", east * 100.0);
        assert!(east > 0.7);
    }

    #[test]
    fn what_he_sees_is_wiped_and_what_a_wall_hides_is_not() {
        let (g, ar) = yard(&[]);
        let (k, mut m) = (HuntLaw::default(), HuntMap::default());
        m.seed(&ar, &g, &seen(Vec3::ZERO, Vec3::ZERO, 0.0), &k, Vec3::ZERO);
        m.spread(&ar, &k, 5.0);
        let side = |m: &HuntMap, s: f32| m.active.iter().filter(|i| ar.get(**i as usize).pos.x * s > 0.0).map(|i| m.p(*i as usize)).sum::<f32>();
        // He stands west and looks east; everything east of x = 0 is behind a screen.
        for _ in 0..80 {
            m.look(&ar, &k, Vec3::new(-7.0, 1.6, 0.0), Vec3::X, 1.0, 4, |p| p.x < 0.0);
        }
        println!("west {:.3} east {:.3}", side(&m, -1.0), side(&m, 1.0));
        assert!(side(&m, 1.0) > 0.8 && (m.sum() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn two_men_never_choose_near_each_other() {
        let (g, ar) = door_yard();
        for k in laws() {
            let (mut m, mut w) = (HuntMap::default(), Walk::default());
            m.seed(&ar, &g, &seen(Vec3::new(4.0, 0.0, 6.0), Vec3::ZERO, 0.0), &k, Vec3::new(4.0, 0.0, 6.0));
            m.spread(&ar, &k, 9.0);
            let mut taken: Vec<Vec3> = vec![];
            while let Some((_, p)) = m.next_look(&ar, &g, &mut w, &k, Vec3::new(8.0, 0.0, 0.0), &taken).filter(|_| taken.len() < 8) {
                assert!(taken.iter().all(|t| t.distance(p) >= k.apart_m), "{p} {taken:?}");
                taken.push(p);
            }
            assert!(taken.len() >= 2, "{}", taken.len());
        }
    }

    #[test]
    fn the_nearer_of_two_equal_places_comes_first() {
        let (g, ar) = yard(&[]);
        let (k, mut m, mut w) = (HuntLaw::default(), HuntMap::default(), Walk::default());
        m.seed(&ar, &g, &seen(Vec3::ZERO, Vec3::ZERO, 0.0), &k, Vec3::ZERO);
        m.spread(&ar, &k, 5.0);
        let (e, west) = (m.next_look(&ar, &g, &mut w, &k, Vec3::X * 12.0, &[Vec3::ZERO]).unwrap().1, m.next_look(&ar, &g, &mut w, &k, Vec3::X * -12.0, &[Vec3::ZERO]).unwrap().1);
        assert!(e.x > west.x, "{e} {west}");
    }

    #[test]
    fn the_way_round_is_aside_and_exists() {
        // A long hut between two lanes: from the south he can go round either end.
        let (g, ar) = yard(&[b(-4.0, -6.0, 4.0, -3.0)]);
        let (mut w, mut back) = (Walk::default(), Walk::default());
        let place = Vec3::new(0.0, 0.0, -9.0);
        for k in laws() {
            let holder = Vec3::new(0.0, 0.0, 4.0);
            let v = flank_way(&ar, &g, &mut w, &mut back, &k, Vec3::new(2.0, 0.0, 5.0), place, holder).expect("a way");
            assert!(aside_deg(place, v, holder) >= k.flank_deg, "{v}");
        }
        // A cul-de-sac: one door, no way round.
        let (g, ar) = yard(&[b(-6.0, -12.0, 6.0, -11.7), b(-6.0, -12.0, -5.7, 6.0), b(5.7, -12.0, 6.0, 6.0), b(-6.0, 5.7, -1.0, 6.0), b(1.0, 5.7, 6.0, 6.0), b(-6.0, -4.0, -1.0, -3.7), b(1.0, -4.0, 6.0, -3.7)]);
        let v = flank_way(&ar, &g, &mut w, &mut back, &HuntLaw::default(), Vec3::new(0.0, 0.0, 15.0), Vec3::new(0.0, 0.0, -2.0), Vec3::new(0.0, 0.0, 12.0));
        println!("room with one door: {v:?}");
        assert!(v.is_none_or(|v| aside_deg(Vec3::new(0.0, 0.0, -2.0), v, Vec3::new(0.0, 0.0, 12.0)) >= 60.0));
    }

    #[test]
    fn the_anchor_takes_the_door() {
        let (g, ar) = door_yard();
        let p = exit_near(&ar, &g, &mut Walk::default(), &mut Walk::default(), &HuntLaw::default(), &seen(Vec3::new(4.0, 0.0, 2.0), Vec3::ZERO, 0.0), &[]).unwrap();
        println!("anchor stands at {p}");
        assert!(p.distance(Vec3::new(0.0, 0.0, 10.0)) < 3.0);
    }

    #[test]
    fn parts_one_lead_one_flanker_and_no_recruit_goes_round() {
        let man = |id: u32, recruit| Man { id, pos: Vec3::X * id as f32, recruit, fixed: false, sure: 0.5, hunts: true, old: Part::None };
        for n in 1..14u32 {
            for mask in 0..64u32 {
                let men: Vec<Man> = (0..n).map(|i| man(i, mask & (1 << (i % 6)) != 0)).collect();
                let c = cast(&men, true);
                assert_eq!(c.len(), n as usize);
                assert_eq!(c[0].1, Part::Lead);
                let fl: Vec<_> = c.iter().filter(|x| x.1 == Part::Flank).collect();
                assert!(fl.len() <= 1 && fl.iter().all(|f| !men[f.0 as usize].recruit), "{c:?}");
                assert!(cast(&men, false).iter().all(|x| x.1 != Part::Flank));
                for (_, p) in &c {
                    if let Part::Follow(b) = p {
                        assert!(c.iter().any(|x| x.0 == *b && x.1 == Part::Lead));
                    }
                }
            }
        }
        let three = cast(&[man(0, false), man(1, false), man(2, true)], false);
        assert_eq!(three, vec![(0, Part::Lead), (2, Part::Follow(0)), (1, Part::Anchor)]);
        // Nobody changes his part because the list is cast again.
        let men: Vec<Man> = (0..7).map(|i| man(i, false)).collect();
        let a = cast(&men, true);
        let again: Vec<Man> = men.iter().map(|m| Man { old: a.iter().find(|x| x.0 == m.id).unwrap().1, ..*m }).collect();
        assert_eq!(cast(&again, true).iter().filter(|x| !a.contains(x)).count(), 0, "{a:?}");
    }

    #[test]
    fn a_wall_that_falls_opens_the_map() {
        let wall = b(-0.15, -30.0, 0.15, 30.0);
        let (mut g, mut ar) = yard(&[wall]);
        let count = |ar: &Areas, g: &NavGrid| {
            let mut w = Walk::default();
            ar.flood(&mut w, ar.at(g, Vec3::X * 5.0).unwrap(), 60, |_| true);
            w.found.iter().filter(|i| ar.get(**i as usize).pos.x < -1.0).count()
        };
        assert_eq!(count(&ar, &g), 0);
        let rest = [b(-0.15, -30.0, 0.15, -1.0), b(-0.15, 1.0, 0.15, 30.0)];
        g.rebuild_region(&rest, wall);
        ar.rebuild(&g, wall.min, wall.max);
        while ar.work(&g) {}
        assert!(count(&ar, &g) > 100);
    }

    /// Gate 8.2: the map is asked while the repair after a change is still under way. (It used to end the program: a floor that
    /// is new belongs to no ground until they are counted again.)
    #[test]
    fn the_map_can_be_asked_while_it_is_being_repaired() {
        let (mut g, mut ar) = yard(&[]);
        // A gallery is put up in the yard: second floors that did not exist before.
        let deck = Aabb::new(Vec3::new(-13.0, 3.0, -13.0), Vec3::new(13.0, 3.2, 13.0));
        g.rebuild_region(&[deck], deck);
        ar.rebuild(&g, deck.min, deck.max);
        let (mut w, mut steps, mut more) = (Walk::default(), 0, true);
        while more {
            more = ar.work(&g);
            steps += 1;
            for p in [Vec3::Y * 3.2, Vec3::new(8.0, 3.2, 8.0), Vec3::new(20.0, 0.0, 0.0)] {
                let i = ar.place(&g, p, None);
                exit_near(&ar, &g, &mut w, &mut Walk::default(), &HuntLaw::default(), &seen(p, Vec3::ZERO, 0.0), &[]);
                assert!(more || i.is_some_and(|i| ar.get(i).pos.distance(p) < 3.0), "{p}");
            }
        }
        // The end is what a fresh map says.
        let fresh = Areas::build(&g);
        assert!(steps > 100 && ar.a.iter().zip(&fresh.a).all(|(x, y)| (x.pos, x.n, x.links) == (y.pos, y.n, y.links)));
        assert_eq!((&ar.ground, &ar.grounds), (&fresh.ground, &fresh.grounds), "after {steps} steps");
    }

    #[test]
    fn nobody_is_suspected_on_a_ledge_without_a_stair() {
        let ledge = Aabb::new(Vec3::new(0.0, 0.0, -10.0), Vec3::new(10.0, 1.2, 10.0));
        let step = |h: f32| Aabb::new(Vec3::new(-2.0 + h, 0.0, -1.0), Vec3::new(0.0, h, 1.0));
        for (solids, want) in [(vec![ledge], false), (vec![ledge, step(0.4), step(0.8)], true)] {
            let (g, ar) = yard(&solids);
            let (k, mut m) = (HuntLaw::default(), HuntMap::default());
            m.seed(&ar, &g, &seen(Vec3::new(-6.0, 0.0, 0.0), Vec3::ZERO, 0.0), &k, Vec3::new(-6.0, 0.0, 0.0));
            m.spread(&ar, &k, 10.0);
            assert_eq!(m.active.iter().any(|i| ar.get(*i as usize).pos.y > 1.0), want, "{solids:?}");
        }
    }

    /// Seen in the game: the alarm button of M0 hangs on the wall of the hut, and the search began on the roof.
    #[test]
    fn a_place_on_a_wall_belongs_to_the_floor_before_it() {
        for id in [0, 1, 3, 5, 8] {
            let l = co_world::maps::level(id).unwrap();
            let s: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
            let g = NavGrid::build_on(l.bounds.min, l.bounds.max, &s, l.terrain(), NavParams::default());
            let ar = Areas::build(&g);
            for b in &l.interactives {
                let me = l.player_spawn;
                let (mut m, mut w) = (HuntMap::default(), Walk::default());
                let k = HuntLaw::default();
                assert!(m.seed(&ar, &g, &seen(b.center, Vec3::ZERO, 0.0), &k, me) || matches!(b.kind, co_world::InteractiveKind::Water | co_world::InteractiveKind::Zipline) || ar.place(&g, b.center, ar.place(&g, me, None)).is_none(), "M{id} {:?} at {}", b.kind, b.center);
                if !m.seeded {
                    continue;
                }
                m.spread(&ar, &k, 3.0);
                let from = ar.get(ar.place(&g, me, None).and_then(|i| ar.place(&g, b.center, Some(i))).unwrap()).pos;
                assert!(m.next_look(&ar, &g, &mut w, &k, from, &[]).is_some(), "M{id}: nobody could search at {:?} {}", b.kind, b.center);
            }
        }
    }

    #[test]
    fn a_guess_is_a_guess() {
        let v = Vec3::new(3.0, 2.0, -7.0);
        for k in laws() {
            let (mut near, mut far, mut wide) = (f32::MAX, 0f32, 0f32);
            for seed in 0..2000 {
                let a = seed as f32 * 0.37;
                let dir = Vec3::new(a.sin(), (seed % 5) as f32 * 0.2 - 0.4, a.cos());
                let (p, sure) = guess_shooter(v, dir, None, seed, &k);
                let to = p - v;
                assert!(p.is_finite() && to.y == 0.0 && sure == k.guess0 && sure <= 0.5);
                (near, far) = (near.min(to.length()), far.max(to.length()));
                let deg = to.angle_between(-dir.with_y(0.0)).to_degrees();
                wide = wide.max(deg);
                assert!(deg <= k.guess_deg + 0.1, "{deg}");
                assert_eq!(guess_shooter(v, dir, None, seed, &k).0, p, "same shot, same guess");
            }
            println!("GUESS {} m: {near:.1}..{far:.1} m, up to {wide:.1} deg off, that is {:.1} m", k.guess_m, far * wide.to_radians().sin());
            assert!(near >= k.guess_m * (1.0 - GUESS_SPREAD) - 1e-3 && far <= k.guess_m * (1.0 + GUESS_SPREAD) + 1e-3 && far > near * 1.5 && wide > 0.8 * k.guess_deg);
        }
        let k = HuntLaw::default();
        assert!(k.guess0 < 0.5 * k.sight0 && k.guess0 < k.sound0);
        assert_eq!(guess_shooter(v, Vec3::X, Some(Vec3::Z), 1, &k), (Vec3::Z, k.sound0));
        assert_eq!(guess_shooter(v, Vec3::NEG_Y, None, 1, &k).0, v, "from straight above: here");
        let l = Lkp { cap: Some(k.guess0), source: Source::Sound, ..seen(v, Vec3::ZERO, 0.0) };
        assert_eq!(l.certainty(&k), k.guess0);
    }

    #[test]
    fn doubt_looks_over_both_shoulders() {
        let k = HuntLaw::default();
        let v: Vec<f32> = (0..600).map(|i| doubt_turn(i as f32 * 0.1, &k)).collect();
        let share = v.iter().filter(|x| **x != 0.0).count() as f32 / 600.0;
        assert!(v.iter().any(|x| *x > 1.0) && v.iter().any(|x| *x < -1.0) && (0.1..0.3).contains(&share));
    }

    /// `cargo test -p co_ai what_it_costs -- --nocapture --ignored`
    #[test]
    #[ignore]
    fn what_it_costs() {
        for id in [1, 3, 5, 8, 9] {
            let l = co_world::maps::level(id).unwrap();
            let s: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
            let t = std::time::Instant::now();
            let g = NavGrid::build_on(l.bounds.min, l.bounds.max, &s, l.terrain(), NavParams::default());
            let nav = t.elapsed();
            let t = std::time::Instant::now();
            let ar = Areas::build(&g);
            let build = t.elapsed();
            let mut ar = ar;
            let t = std::time::Instant::now();
            ar.connect();
            println!("M{id}: nav {nav:?}, areas {build:?} for {} slots, connect {:?}", ar.len(), t.elapsed());
        }
    }
}
