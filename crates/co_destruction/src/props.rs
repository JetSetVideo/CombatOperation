//! Physical props (wave 5 PROPS, D3/D4) — pure simulation, no Bevy.
//!
//! * Explosive barrel: any real bullet hit (or a blast / fire) lights a SHORT fuse (shot 0.9 s, blast 0.12-0.4 s by
//!   distance = a rippling chain) and the barrel explodes (`PEvent::Explosion`).
//! * Wooden ammo crate: bullets splinter it (planks) and spill ammo boxes; a blast / fire sets it burning and the
//!   rounds inside cook off (`PEvent::CookOff` pops) before a small final blast.
//! * Fuel tank: a hit punctures it (leak at the hole, along the bullet's reverse), the leak lights into a directional
//!   fire JET (`PEvent::Ignite` with `jet_dir`) that ignites props in the jet; it burns down and explodes big.
//! * Window glass: first hit cracks it at the hit point, the next (or a blast / kick) shatters it into physics shards
//!   that settle and STAY; anything walking over settled shards crunches (`PEvent::Crunch`).
//! Props can be pushed (kicks, blasts), slide with friction, fall to the ground and are kept out of the level solids
//! by the caller's `blocked` test. Shards / planks / ammo boxes live in fixed-budget pools (oldest settled recycled).
use co_core::{Aabb, Quat, Vec2, Vec3};

/// Kinds simulated here (the client maps `co_world::PropKind` onto these).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PhysKind {
    Barrel,
    Crate,
    Tank,
    Glass,
}

/// Which source an explosion is credited to (client maps to `state::ExplosionSource`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlastKind {
    Barrel,
    Crate,
    Tank,
}

pub const MAX_SHARDS: usize = 192;
pub const MAX_PLANKS: usize = 48;
pub const MAX_AMMO: usize = 24;
pub const GRAVITY: f32 = 9.81;
pub const BARREL_RADIUS: f32 = 6.0;
pub const BARREL_ENERGY: f32 = 1.2e6;
pub const TANK_RADIUS: f32 = 9.0;
pub const TANK_ENERGY: f32 = 3.5e6;
pub const CRATE_RADIUS: f32 = 3.5;
pub const CRATE_ENERGY: f32 = 4.0e5;
/// Fuse after a bullet hit on a barrel (s).
pub const BARREL_SHOT_FUSE: f32 = 0.9;
/// Fuel tank burn time from the first jet to the explosion (s).
pub const TANK_BURN: f32 = 6.0;
/// Shortest burn left after more hits (s): the fire jet always shows this long.
pub const TANK_MIN_JET: f32 = 1.5;
/// Puncture -> jet ignition delay (s).
pub const TANK_LEAK_TO_JET: f32 = 0.5;
pub const CRATE_COOK_ROUNDS: u32 = 14;
pub const CRATE_COOK_TIME: f32 = 3.5;
/// Fire jet length (m) and the radius around its axis that ignites props.
pub const JET_LEN: f32 = 3.2;
pub const JET_RADIUS: f32 = 0.8;
pub const CRUNCH_COOLDOWN: f32 = 0.3;
/// Any real bullet (a 7.65 mm pocket pistol lands ~170 J) lights a barrel / punctures a tank; spall flakes do not.
pub const MIN_BULLET_J: f32 = 60.0;

#[derive(Clone, Debug, PartialEq)]
pub enum PEvent {
    Explosion { prop: usize, pos: Vec3, radius: f32, energy_j: f32, kind: BlastKind },
    /// Something caught fire (`jet_dir` = fuel-tank jet).
    Ignite { prop: usize, pos: Vec3, radius: f32, seconds: f32, jet_dir: Option<Vec3> },
    /// Tank punctured / barrel holed: liquid leaking from `pos` along `dir`.
    Leak { prop: usize, pos: Vec3, dir: Vec3 },
    Crack { prop: usize, pos: Vec3, normal: Vec3, size: Vec2 },
    Shatter { prop: usize, pos: Vec3, normal: Vec3, size: Vec2, shards: usize },
    /// Crate broke into planks.
    Splinter { prop: usize, pos: Vec3, planks: usize },
    AmmoSpill { prop: usize, pos: Vec3, count: usize },
    /// One round cooked off in a burning crate.
    CookOff { prop: usize, pos: Vec3, dir: Vec3 },
    /// Something walked over settled shards.
    Crunch { pos: Vec3 },
    /// An ammo box was picked up by the walker.
    AmmoPicked { pos: Vec3 },
    Pushed { prop: usize, impulse: f32 },
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub kind: PhysKind,
    /// Centre of the base (feet), metres.
    pub pos: Vec3,
    pub yaw: f32,
    /// Full size (x width, y height, z depth) in the prop's yaw frame.
    pub size: Vec3,
    pub vel: Vec3,
    pub mass: f32,
    pub hp: f32,
    pub max_hp: f32,
    /// Barrel: seconds to the explosion (None = no fuse lit).
    pub fuse: Option<f32>,
    /// Tank: puncture point + jet direction; `leak_t` seconds since the puncture.
    pub leak: Option<(Vec3, Vec3)>,
    pub leak_t: f32,
    /// Seconds burning (0 = not burning); `burn_left` seconds until the burn ends (tank/crate blast, crate burn-out).
    pub burning: f32,
    pub burn_left: f32,
    pub jet_on: bool,
    /// Crate broken into planks (collider gone).
    pub broken: bool,
    pub spilled: bool,
    pub cook_left: u32,
    pub cook_timer: f32,
    /// Exploded / shattered / burnt out: no collider, no more reactions.
    pub dead: bool,
    /// Glass crack points (world) — the client draws a decal per entry.
    pub cracks: Vec<Vec3>,
    /// Moved since the client last synced the collider.
    pub moved: bool,
    /// Resting on the ground: skipped by the physics until a hit / kick / blast / `wake_all`.
    pub asleep: bool,
    pub tag: String,
}

impl Prop {
    pub fn new(kind: PhysKind, pos: Vec3, yaw: f32, size: Vec3) -> Self {
        let (mass, hp) = match kind {
            PhysKind::Barrel => (60.0, 350.0),
            PhysKind::Crate => (35.0, 450.0),
            PhysKind::Tank => (600.0, 3000.0),
            PhysKind::Glass => (8.0, 1.0),
        };
        Self {
            kind,
            pos,
            yaw,
            size,
            vel: Vec3::ZERO,
            mass,
            hp,
            max_hp: hp,
            fuse: None,
            leak: None,
            leak_t: 0.0,
            burning: 0.0,
            burn_left: 0.0,
            jet_on: false,
            broken: false,
            spilled: false,
            cook_left: 0,
            cook_timer: 0.0,
            dead: false,
            cracks: Vec::new(),
            moved: false,
            asleep: false,
            tag: String::new(),
        }
    }

    /// World AABB of the (yaw-rotated) box.
    pub fn aabb(&self) -> Aabb {
        let (s, c) = self.yaw.sin_cos();
        let hx = 0.5 * (self.size.x * c.abs() + self.size.z * s.abs());
        let hz = 0.5 * (self.size.x * s.abs() + self.size.z * c.abs());
        let h = Vec3::new(hx, self.size.y * 0.5, hz);
        Aabb::from_center_half(self.pos + Vec3::Y * h.y, h)
    }

    pub fn center(&self) -> Vec3 {
        self.pos + Vec3::Y * self.size.y * 0.5
    }

    /// Pane normal (local +Z) for glass.
    pub fn normal(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos())
    }

    /// Has a collider (bullets/walkers meet it).
    pub fn solid(&self) -> bool {
        !self.dead && !self.broken
    }
}

/// A settled-or-flying fragment (glass shard / wooden plank / ammo box).
#[derive(Clone, Debug)]
pub struct Bit {
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub spin: Vec3,
    pub half: Vec3,
    pub settled: bool,
    pub alive: bool,
    pub age: f32,
}

impl Bit {
    fn new(pos: Vec3, vel: Vec3, rot: Quat, spin: Vec3, half: Vec3) -> Self {
        Self { pos, vel, rot, spin, half, settled: false, alive: true, age: 0.0 }
    }
}

/// Fixed-budget pool: a new bit reuses a dead slot, else the oldest SETTLED one, else the oldest.
#[derive(Clone, Debug, Default)]
pub struct BitPool {
    pub bits: Vec<Bit>,
    pub cap: usize,
    pub recycled: u32,
}

impl BitPool {
    pub fn new(cap: usize) -> Self {
        Self { bits: Vec::with_capacity(cap), cap, recycled: 0 }
    }
    fn push(&mut self, b: Bit) {
        if self.bits.len() < self.cap {
            self.bits.push(b);
            return;
        }
        let slot = self
            .bits
            .iter()
            .position(|x| !x.alive)
            .or_else(|| {
                self.recycled += 1;
                (0..self.bits.len()).filter(|&i| self.bits[i].settled).max_by(|&a, &b| self.bits[a].age.total_cmp(&self.bits[b].age))
            })
            .unwrap_or_else(|| (0..self.bits.len()).max_by(|&a, &b| self.bits[a].age.total_cmp(&self.bits[b].age)).unwrap_or(0));
        self.bits[slot] = b;
    }
    pub fn live(&self) -> usize {
        self.bits.iter().filter(|b| b.alive).count()
    }
    pub fn settled(&self) -> usize {
        self.bits.iter().filter(|b| b.alive && b.settled).count()
    }
}

/// Running totals (telemetry).
#[derive(Clone, Debug, Default)]
pub struct PropStats {
    pub hits: u32,
    pub explosions: u32,
    pub ignites: u32,
    pub leaks: u32,
    pub cracks: u32,
    pub shatters: u32,
    pub splinters: u32,
    pub ammo_spilled: u32,
    pub ammo_picked: u32,
    pub cookoffs: u32,
    pub crunches: u32,
    pub pushes: u32,
    pub chain_links: u32,
    /// Fuel-tank fire jets started.
    pub jets: u32,
}

#[derive(Clone, Debug)]
pub struct PropSim {
    pub props: Vec<Prop>,
    pub shards: BitPool,
    pub planks: BitPool,
    pub ammo: BitPool,
    pub events: Vec<PEvent>,
    pub stats: PropStats,
    crunch_cd: f32,
    rng: u64,
}

impl Default for PropSim {
    fn default() -> Self {
        Self::new()
    }
}

impl PropSim {
    pub fn new() -> Self {
        Self {
            props: Vec::new(),
            shards: BitPool::new(MAX_SHARDS),
            planks: BitPool::new(MAX_PLANKS),
            ammo: BitPool::new(MAX_AMMO),
            events: Vec::new(),
            stats: PropStats::default(),
            crunch_cd: 0.0,
            rng: 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn add(&mut self, kind: PhysKind, pos: Vec3, yaw: f32, size: Vec3) -> usize {
        self.props.push(Prop::new(kind, pos, yaw, size));
        self.props.len() - 1
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }
    fn rs(&mut self) -> f32 {
        self.rand() * 2.0 - 1.0
    }

    /// Prop whose collider (grown by `slack`) contains `p`.
    pub fn find(&self, p: Vec3, slack: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, pr) in self.props.iter().enumerate() {
            if !pr.solid() {
                continue;
            }
            let b = pr.aabb();
            let g = Aabb::new(b.min - Vec3::splat(slack), b.max + Vec3::splat(slack));
            if g.contains(p) {
                let d = (b.center() - p).length();
                if best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((i, d));
                }
            }
        }
        best.map(|(i, _)| i)
    }

    /// A projectile met prop `i` at `pos` travelling along `dir` with `energy_j`.
    pub fn hit(&mut self, i: usize, pos: Vec3, dir: Vec3, energy_j: f32) {
        let Some(p) = self.props.get(i) else { return };
        if !p.solid() || energy_j <= 1.0 {
            return;
        }
        self.stats.hits += 1;
        let dir = dir.normalize_or_zero();
        match p.kind {
            PhysKind::Barrel => {
                let p = &mut self.props[i];
                p.hp -= energy_j;
                if p.hp <= 0.0 || energy_j >= MIN_BULLET_J {
                    self.light_fuse(i, BARREL_SHOT_FUSE, Some((pos, -dir)));
                }
            }
            PhysKind::Crate => {
                let p = &mut self.props[i];
                p.hp -= energy_j;
                // A little shove from the round.
                p.vel += dir * (energy_j / 3000.0) / p.mass * 10.0;
                if p.hp <= 0.0 {
                    self.break_crate(i, dir, false);
                }
            }
            PhysKind::Tank => {
                let p = &mut self.props[i];
                p.hp -= energy_j;
                if p.leak.is_none() && energy_j >= MIN_BULLET_J {
                    // Puncture: the jet points back out of the hole (toward the shooter), kept horizontal-ish.
                    let c = p.center();
                    let mut out = (pos - c).normalize_or_zero();
                    out = (out - dir).normalize_or_zero();
                    out.y = out.y.clamp(-0.2, 0.5);
                    let out = out.normalize_or_zero();
                    p.leak = Some((pos, out));
                    p.leak_t = 0.0;
                    self.stats.leaks += 1;
                    self.events.push(PEvent::Leak { prop: i, pos, dir: out });
                } else if p.jet_on && energy_j >= MIN_BULLET_J && p.burn_left > TANK_MIN_JET {
                    // More holes: it burns down faster — but the jet always gets TANK_MIN_JET seconds (blast fragments
                    // pepper the tank by the dozen; without the floor the jet phase vanished).
                    p.burn_left = (p.burn_left - energy_j / p.max_hp * TANK_BURN).max(TANK_MIN_JET);
                }
            }
            PhysKind::Glass => {
                let p = &mut self.props[i];
                if p.cracks.is_empty() {
                    p.cracks.push(pos);
                    let size = Vec2::new(p.size.x, p.size.y);
                    let n = p.normal();
                    self.stats.cracks += 1;
                    self.events.push(PEvent::Crack { prop: i, pos, normal: n, size });
                } else {
                    self.shatter(i, pos, dir, 1.0);
                }
            }
        }
    }

    fn light_fuse(&mut self, i: usize, secs: f32, leak: Option<(Vec3, Vec3)>) {
        let p = &mut self.props[i];
        if p.dead {
            return;
        }
        let was_lit = p.fuse.is_some();
        p.fuse = Some(p.fuse.map_or(secs, |f| f.min(secs)));
        if !was_lit {
            if let Some((pos, dir)) = leak {
                self.events.push(PEvent::Leak { prop: i, pos, dir });
            }
            let top = p.pos + Vec3::Y * p.size.y;
            p.burning = p.burning.max(0.001);
            self.stats.ignites += 1;
            self.events.push(PEvent::Ignite { prop: i, pos: top, radius: 0.5, seconds: secs, jet_dir: None });
        }
    }

    fn break_crate(&mut self, i: usize, dir: Vec3, burning: bool) {
        let p = &mut self.props[i];
        if p.dead {
            return;
        }
        let c = p.center();
        let base = p.pos;
        let size = p.size;
        let first = !p.broken;
        p.broken = true;
        if burning && p.burning <= 0.0 {
            p.burning = 0.001;
            p.burn_left = CRATE_COOK_TIME + 0.5;
            p.cook_left = CRATE_COOK_ROUNDS;
            p.cook_timer = 0.15;
            self.stats.ignites += 1;
            self.events.push(PEvent::Ignite { prop: i, pos: base + Vec3::Y * 0.3, radius: 0.9, seconds: CRATE_COOK_TIME + 0.5, jet_dir: None });
        }
        if first {
            let n = 6;
            for k in 0..n {
                let off = Vec3::new(self.rs() * size.x * 0.4, self.rand() * size.y, self.rs() * size.z * 0.4);
                let v = dir * (1.0 + 2.0 * self.rand()) + Vec3::new(self.rs() * 1.5, 1.5 + 2.0 * self.rand(), self.rs() * 1.5);
                let rot = Quat::from_rotation_y(self.rand() * 6.28);
                let spin = Vec3::new(self.rs() * 8.0, self.rs() * 6.0, self.rs() * 8.0);
                let half = Vec3::new(0.05 + 0.04 * (k % 2) as f32, 0.015, (size.x * 0.5).min(0.45));
                self.planks.push(Bit::new(base + off, v, rot, spin, half));
            }
            self.stats.splinters += 1;
            self.events.push(PEvent::Splinter { prop: i, pos: c, planks: n });
            let spill = 4;
            for _ in 0..spill {
                let v = Vec3::new(self.rs() * 1.6, 1.0 + self.rand(), self.rs() * 1.6);
                let rot = Quat::from_rotation_y(self.rand() * 6.28);
                let spin = Vec3::new(0.0, self.rs() * 4.0, 0.0);
                self.ammo.push(Bit::new(c, v, rot, spin, Vec3::new(0.11, 0.06, 0.07)));
            }
            self.props[i].spilled = true;
            self.stats.ammo_spilled += spill as u32;
            self.events.push(PEvent::AmmoSpill { prop: i, pos: c, count: spill });
        }
    }

    /// A flame reached this prop.
    pub fn ignite_prop(&mut self, i: usize) {
        let Some(p) = self.props.get(i) else { return };
        if p.dead {
            return;
        }
        match p.kind {
            PhysKind::Barrel => self.light_fuse(i, 1.0, None),
            PhysKind::Crate => self.break_crate(i, Vec3::Y, true),
            PhysKind::Tank => {
                let p = &mut self.props[i];
                if p.leak.is_none() {
                    let c = p.center();
                    let out = Vec3::new(p.yaw.cos(), 0.15, -p.yaw.sin()).normalize();
                    p.leak = Some((c + out * p.size.x * 0.5, out));
                    p.leak_t = TANK_LEAK_TO_JET;
                    self.stats.leaks += 1;
                }
            }
            PhysKind::Glass => {}
        }
    }

    fn shatter(&mut self, i: usize, pos: Vec3, dir: Vec3, force: f32) {
        let p = &mut self.props[i];
        if p.dead {
            return;
        }
        p.dead = true;
        let n = p.normal();
        let size = p.size;
        let yaw = p.yaw;
        let base = p.pos;
        let area = size.x * size.y;
        let count = (10.0 + area * 8.0).round() as usize;
        let count = count.min(32);
        // Push direction: the bullet's side of the pane.
        let side = if dir.dot(n) >= 0.0 { n } else { -n };
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        for _ in 0..count {
            let u = self.rs() * 0.5 * size.x;
            let v = self.rand() * size.y;
            let at = base + right * u + Vec3::Y * v;
            let away = (at - pos).normalize_or_zero();
            let speed = force * (0.6 + 2.2 * self.rand());
            let vel = side * speed + away * 0.8 + Vec3::new(self.rs() * 0.6, 0.4 * self.rand(), self.rs() * 0.6);
            let rot = Quat::from_euler(glam::EulerRot::YXZ, self.rand() * 6.28, self.rs() * 1.5, self.rs() * 1.5);
            let spin = Vec3::new(self.rs() * 12.0, self.rs() * 12.0, self.rs() * 12.0);
            let half = Vec3::new(0.03 + 0.07 * self.rand(), 0.004, 0.025 + 0.05 * self.rand());
            self.shards.push(Bit::new(at, vel, rot, spin, half));
        }
        self.stats.shatters += 1;
        self.events.push(PEvent::Shatter { prop: i, pos, normal: n, size: Vec2::new(size.x, size.y), shards: count });
    }

    /// A kick landed on prop `i` (push; glass shatters).
    pub fn kick(&mut self, i: usize, dir: Vec3, impulse: f32) {
        let Some(p) = self.props.get(i) else { return };
        if !p.solid() {
            return;
        }
        if p.kind == PhysKind::Glass {
            let c = p.center();
            self.shatter(i, c, dir, 0.8);
            return;
        }
        let p = &mut self.props[i];
        let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero();
        p.vel += d * impulse / p.mass + Vec3::Y * (impulse / p.mass * 0.15).min(1.0);
        self.stats.pushes += 1;
        self.events.push(PEvent::Pushed { prop: i, impulse });
    }

    /// Nearest pushable prop within `r` of `pos` (kicks with no explicit target).
    pub fn nearest(&self, pos: Vec3, r: f32) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, p) in self.props.iter().enumerate() {
            if !p.solid() {
                continue;
            }
            let b = p.aabb();
            let q = pos.clamp(b.min, b.max);
            let d = q.distance(pos);
            if d <= r && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        best.map(|(i, _)| i)
    }

    /// A blast (any source) at `pos`. `from` = the prop that exploded (skipped).
    pub fn blast(&mut self, pos: Vec3, radius: f32, energy_j: f32, from: Option<usize>) {
        let scale = (energy_j / BARREL_ENERGY).sqrt().max(0.2);
        for i in 0..self.props.len() {
            if Some(i) == from || !self.props[i].solid() && !(self.props[i].kind == PhysKind::Crate && !self.props[i].dead) {
                continue;
            }
            let p = &self.props[i];
            let b = p.aabb();
            let d = pos.clamp(b.min, b.max).distance(pos);
            let reach = match p.kind {
                PhysKind::Glass => radius * 1.5,
                _ => radius,
            };
            if d > reach {
                continue;
            }
            let k = (1.0 - d / reach).clamp(0.0, 1.0);
            let kind = p.kind;
            // Push away from the blast (heavier = less), small hop.
            let mut away = p.center() - pos;
            away.y = 0.0;
            let away = away.normalize_or_zero();
            let imp = 400.0 * scale * k;
            if kind != PhysKind::Glass && !p.broken {
                let p = &mut self.props[i];
                p.vel += away * imp / p.mass + Vec3::Y * (imp / p.mass * 0.4).min(3.0);
            }
            match kind {
                PhysKind::Barrel => {
                    // Rippling chain: closer barrels go first.
                    let f = 0.12 + 0.28 * (d / reach);
                    if self.props[i].fuse.is_none() {
                        self.stats.chain_links += 1;
                    }
                    self.light_fuse(i, f, None);
                }
                PhysKind::Crate => {
                    if k > 0.15 {
                        if !self.props[i].broken || self.props[i].burning <= 0.0 {
                            self.stats.chain_links += 1;
                        }
                        self.break_crate(i, away + Vec3::Y * 0.5, true);
                    }
                }
                PhysKind::Tank => {
                    let p = &mut self.props[i];
                    p.hp -= 6000.0 * scale * k;
                    if p.leak.is_none() {
                        // The blast holes the side that faces it: the jet vents back toward the blast.
                        let c = p.center();
                        let mut out = pos - c;
                        out.y = 0.0;
                        let out = (out.normalize_or_zero() + Vec3::Y * 0.15).normalize_or_zero();
                        let b = p.aabb();
                        let hole = (c + out * 3.0).clamp(b.min, b.max);
                        p.leak = Some((hole, out));
                        p.leak_t = TANK_LEAK_TO_JET;
                        self.stats.leaks += 1;
                        self.stats.chain_links += 1;
                        self.events.push(PEvent::Leak { prop: i, pos: hole, dir: out });
                    }
                    let p = &mut self.props[i];
                    if !p.jet_on {
                        let p = &mut self.props[i];
                        p.leak_t = p.leak_t.max(TANK_LEAK_TO_JET);
                    }
                    let p = &mut self.props[i];
                    if p.hp <= 0.0 {
                        p.burn_left = if p.burn_left > 0.0 { p.burn_left.min(2.5).max(TANK_MIN_JET.min(p.burn_left)) } else { 2.5 };
                        p.hp = 0.0;
                    }
                }
                PhysKind::Glass => {
                    let c = self.props[i].center();
                    let dir = (c - pos).normalize_or_zero();
                    self.shatter(i, c, dir, 1.0 + 2.0 * k);
                }
            }
        }
    }

    /// Fire at `pos` (an outside `Ignite`): props whose box is within `radius` catch.
    pub fn ignite_near(&mut self, pos: Vec3, radius: f32, from: Option<usize>) {
        for i in 0..self.props.len() {
            if Some(i) == from || self.props[i].dead {
                continue;
            }
            let b = self.props[i].aabb();
            if pos.clamp(b.min, b.max).distance(pos) <= radius {
                self.ignite_prop(i);
            }
        }
    }

    /// Something (agent / bot) is at `foot` moving at `speed` m/s: crunch settled shards, pick up ammo boxes
    /// (`pick` = this walker collects ammo).
    pub fn walk(&mut self, foot: Vec3, speed: f32, pick: bool) {
        if speed > 0.5 && self.crunch_cd <= 0.0 {
            let mut hit = false;
            for s in self.shards.bits.iter_mut() {
                if !s.alive || !s.settled {
                    continue;
                }
                let d = Vec2::new(s.pos.x - foot.x, s.pos.z - foot.z).length();
                if d < 0.45 && (s.pos.y - foot.y).abs() < 0.35 {
                    hit = true;
                    // Ground under a boot: shards skitter a little and stay down.
                    s.pos.x += (s.pos.x - foot.x).signum() * 0.02;
                }
            }
            if hit {
                self.crunch_cd = CRUNCH_COOLDOWN;
                self.stats.crunches += 1;
                self.events.push(PEvent::Crunch { pos: foot });
            }
        }
        if pick {
            for a in self.ammo.bits.iter_mut() {
                if a.alive && a.settled && a.pos.distance(foot + Vec3::Y * 0.1) < 0.7 {
                    a.alive = false;
                    self.stats.ammo_picked += 1;
                    self.events.push(PEvent::AmmoPicked { pos: a.pos });
                }
            }
        }
    }

    /// Advance timers and physics. `ground(p)` = floor height under p (at or below p.y);
    /// `blocked(aabb)` = the box overlaps a level solid (props are kept out of walls).
    pub fn step(&mut self, dt: f32, ground: &dyn Fn(Vec3) -> f32, blocked: &dyn Fn(&Aabb) -> bool) {
        let dt = dt.clamp(0.0, 0.25);
        self.crunch_cd = (self.crunch_cd - dt).max(0.0);
        // Sub-step so props / bits behave the same at 4 fps (swarm load) and at 160 fps.
        let n = (dt / 0.05).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            self.step_timers(h);
            self.step_props(h, ground, blocked);
            for pool in [&mut self.shards, &mut self.planks, &mut self.ammo] {
                step_bits(pool, h, ground);
            }
        }
    }

    fn step_timers(&mut self, dt: f32) {
        for i in 0..self.props.len() {
            if self.props[i].dead {
                continue;
            }
            if self.props[i].burning > 0.0 {
                self.props[i].burning += dt;
            }
            match self.props[i].kind {
                PhysKind::Barrel => {
                    if let Some(f) = self.props[i].fuse {
                        let f = f - dt;
                        if f <= 0.0 {
                            self.explode(i, BARREL_RADIUS, BARREL_ENERGY, BlastKind::Barrel);
                        } else {
                            self.props[i].fuse = Some(f);
                        }
                    }
                }
                PhysKind::Crate => {
                    let p = &mut self.props[i];
                    if p.burning > 0.0 {
                        p.burn_left -= dt;
                        p.cook_timer -= dt;
                        if p.cook_left > 0 && p.cook_timer <= 0.0 {
                            p.cook_left -= 1;
                            let c = p.pos + Vec3::Y * 0.25;
                            let gap = CRATE_COOK_TIME / CRATE_COOK_ROUNDS as f32;
                            let jitter = self.rand();
                            self.props[i].cook_timer = gap * (0.4 + 1.2 * jitter);
                            let d = Vec3::new(self.rs(), 0.3 + self.rand(), self.rs()).normalize_or_zero();
                            self.stats.cookoffs += 1;
                            self.events.push(PEvent::CookOff { prop: i, pos: c, dir: d });
                        }
                        let p = &self.props[i];
                        if p.cook_left == 0 && p.burn_left <= 0.0 {
                            self.explode(i, CRATE_RADIUS, CRATE_ENERGY, BlastKind::Crate);
                        }
                    }
                }
                PhysKind::Tank => {
                    let p = &mut self.props[i];
                    if let Some((hole, dir)) = p.leak {
                        p.leak_t += dt;
                        if !p.jet_on && p.leak_t >= TANK_LEAK_TO_JET {
                            p.jet_on = true;
                            p.burning = p.burning.max(0.001);
                            if p.burn_left <= 0.0 {
                                p.burn_left = TANK_BURN;
                            }
                            let secs = p.burn_left;
                            self.stats.ignites += 1;
                            self.stats.jets += 1;
                            self.events.push(PEvent::Ignite { prop: i, pos: hole, radius: JET_RADIUS, seconds: secs, jet_dir: Some(dir) });
                        }
                        let p = &mut self.props[i];
                        if p.jet_on {
                            p.burn_left -= dt;
                            if p.burn_left <= 0.0 {
                                self.explode(i, TANK_RADIUS, TANK_ENERGY, BlastKind::Tank);
                                continue;
                            }
                            // The jet licks props in front of it.
                            for j in 0..self.props.len() {
                                if j == i || self.props[j].dead {
                                    continue;
                                }
                                let c = self.props[j].center();
                                let t = (c - hole).dot(dir).clamp(0.0, JET_LEN);
                                let q = hole + dir * t;
                                let b = self.props[j].aabb();
                                if q.clamp(b.min, b.max).distance(q) < JET_RADIUS {
                                    let fresh = match self.props[j].kind {
                                        PhysKind::Barrel => self.props[j].fuse.is_none(),
                                        PhysKind::Crate => self.props[j].burning <= 0.0,
                                        PhysKind::Tank => self.props[j].leak.is_none(),
                                        PhysKind::Glass => false,
                                    };
                                    if fresh {
                                        self.stats.chain_links += 1;
                                        self.ignite_prop(j);
                                    }
                                }
                            }
                        }
                    }
                }
                PhysKind::Glass => {}
            }
        }
    }

    fn explode(&mut self, i: usize, radius: f32, energy_j: f32, kind: BlastKind) {
        let p = &mut self.props[i];
        if p.dead {
            return;
        }
        p.dead = true;
        p.fuse = None;
        p.jet_on = false;
        p.burning = 0.0;
        let pos = p.center();
        self.stats.explosions += 1;
        self.events.push(PEvent::Explosion { prop: i, pos, radius, energy_j, kind });
        // Chain reaction on the other props (the caller also feeds every OUTSIDE Explosion through `blast`).
        self.blast(pos, radius, energy_j, Some(i));
        // Explosions shatter nearby settled shards / kick planks around a bit.
        for pool in [&mut self.planks, &mut self.ammo] {
            for b in pool.bits.iter_mut().filter(|b| b.alive) {
                let d = b.pos.distance(pos);
                if d < radius * 0.6 {
                    let away = (b.pos - pos).normalize_or_zero();
                    b.vel += (away + Vec3::Y) * (1.0 - d / (radius * 0.6)) * 5.0;
                    b.settled = false;
                }
            }
        }
    }

    fn step_props(&mut self, dt: f32, ground: &dyn Fn(Vec3) -> f32, blocked: &dyn Fn(&Aabb) -> bool) {
        for i in 0..self.props.len() {
            let p = &self.props[i];
            if !p.solid() || p.kind == PhysKind::Glass {
                continue;
            }
            if p.asleep && p.vel.length_squared() < 1e-6 {
                continue;
            }
            let g = ground(p.pos + Vec3::Y * 0.3);
            let airborne = p.pos.y > g + 0.01;
            if p.vel.length_squared() < 1e-6 && !airborne {
                self.props[i].asleep = true;
                continue;
            }
            let p = &mut self.props[i];
            p.asleep = false;
            let old = p.pos;
            p.vel.y -= GRAVITY * dt;
            let mut np = p.pos + p.vel * dt;
            if np.y <= g {
                np.y = g;
                if p.vel.y < -1.5 {
                    p.vel.y = -p.vel.y * 0.2;
                } else {
                    p.vel.y = 0.0;
                }
            }
            // Ground friction on the horizontal velocity.
            if np.y <= g + 0.01 {
                let hv = Vec3::new(p.vel.x, 0.0, p.vel.z);
                let sp = hv.length();
                let dec = 0.45 * GRAVITY * dt;
                let k = if sp > dec { (sp - dec) / sp } else { 0.0 };
                p.vel.x *= k;
                p.vel.z *= k;
            }
            p.pos = np;
            if blocked(&p.aabb()) {
                // Slide back out of the wall, lose most of the push.
                p.pos = Vec3::new(old.x, np.y, old.z);
                p.vel.x *= -0.25;
                p.vel.z *= -0.25;
                if blocked(&p.aabb()) {
                    p.pos = old;
                }
            }
            if p.pos.distance_squared(old) > 1e-8 {
                p.moved = true;
            }
        }
        // Prop vs prop: push overlapping pairs apart (mass-weighted).
        let n = self.props.len();
        for a in 0..n {
            if !self.props[a].solid() || self.props[a].kind == PhysKind::Glass {
                continue;
            }
            for b in (a + 1)..n {
                if !self.props[b].solid() || self.props[b].kind == PhysKind::Glass {
                    continue;
                }
                let (ba, bb) = (self.props[a].aabb(), self.props[b].aabb());
                if !ba.intersects(&bb) {
                    continue;
                }
                let ox = (ba.max.x.min(bb.max.x) - ba.min.x.max(bb.min.x)).max(0.0);
                let oz = (ba.max.z.min(bb.max.z) - ba.min.z.max(bb.min.z)).max(0.0);
                if ox <= 1e-4 || oz <= 1e-4 {
                    continue;
                }
                let d = bb.center() - ba.center();
                let push = if ox < oz { Vec3::new(ox * d.x.signum(), 0.0, 0.0) } else { Vec3::new(0.0, 0.0, oz * d.z.signum()) };
                let (ma, mb) = (self.props[a].mass, self.props[b].mass);
                let wa = mb / (ma + mb);
                let wb = ma / (ma + mb);
                // Moving prop hands its momentum over (kicked barrel shoves a crate).
                let va = self.props[a].vel;
                let vb = self.props[b].vel;
                let vcm = (va * ma + vb * mb) / (ma + mb);
                let pa = &mut self.props[a];
                pa.pos -= push * wa;
                pa.vel = Vec3::new(vcm.x, pa.vel.y, vcm.z);
                pa.moved = true;
                let pb = &mut self.props[b];
                pb.pos += push * wb;
                pb.vel = Vec3::new(vcm.x, pb.vel.y, vcm.z);
                pb.moved = true;
            }
        }
    }

    /// The level changed under the props (destruction): let every prop re-check its floor.
    pub fn wake_all(&mut self) {
        for p in self.props.iter_mut() {
            p.asleep = false;
        }
    }

    pub fn drain(&mut self) -> Vec<PEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn burning(&self) -> usize {
        self.props.iter().filter(|p| !p.dead && p.burning > 0.0).count()
    }
}

fn step_bits(pool: &mut BitPool, dt: f32, ground: &dyn Fn(Vec3) -> f32) {
    for b in pool.bits.iter_mut() {
        if !b.alive {
            continue;
        }
        b.age += dt;
        if b.settled {
            continue;
        }
        b.vel.y -= GRAVITY * dt;
        let mut np = b.pos + b.vel * dt;
        let g = ground(Vec3::new(np.x, b.pos.y.max(np.y), np.z)) + b.half.y;
        b.rot = (Quat::from_scaled_axis(b.spin * dt) * b.rot).normalize();
        if np.y <= g {
            np.y = g;
            if b.vel.y < -1.0 {
                b.vel.y = -b.vel.y * 0.22;
                b.vel.x *= 0.55;
                b.vel.z *= 0.55;
                b.spin *= 0.5;
            } else {
                b.vel.y = 0.0;
                b.vel.x *= (1.0 - 8.0 * dt).max(0.0);
                b.vel.z *= (1.0 - 8.0 * dt).max(0.0);
                b.spin *= (1.0 - 10.0 * dt).max(0.0);
            }
            if b.vel.length() < 0.15 || b.age > 6.0 {
                // Lie flat on the floor, keep the heading: settled bits never move again (they STAY).
                let (yaw, _, _) = b.rot.to_euler(glam::EulerRot::YXZ);
                b.rot = Quat::from_rotation_y(yaw);
                b.vel = Vec3::ZERO;
                b.spin = Vec3::ZERO;
                b.settled = true;
            }
        }
        b.pos = np;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(_: Vec3) -> f32 {
        0.0
    }
    fn open(_: &Aabb) -> bool {
        false
    }

    fn run(sim: &mut PropSim, secs: f32) -> Vec<PEvent> {
        let mut out = Vec::new();
        let mut t = 0.0;
        while t < secs {
            sim.step(1.0 / 30.0, &flat, &open);
            out.extend(sim.drain());
            t += 1.0 / 30.0;
        }
        out
    }

    fn count(ev: &[PEvent], f: impl Fn(&PEvent) -> bool) -> usize {
        ev.iter().filter(|e| f(e)).count()
    }

    #[test]
    fn shot_barrel_explodes_after_a_short_fuse() {
        let mut s = PropSim::new();
        let b = s.add(PhysKind::Barrel, Vec3::ZERO, 0.0, Vec3::new(0.6, 0.9, 0.6));
        s.hit(b, Vec3::new(0.0, 0.5, 0.3), Vec3::NEG_Z, 500.0);
        let ev = s.drain();
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Ignite { .. })), 1);
        let ev = run(&mut s, 0.5);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Explosion { .. })), 0, "fuse is not instant");
        let ev = run(&mut s, 0.6);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Explosion { kind: BlastKind::Barrel, .. })), 1);
        assert!(s.props[b].dead);
    }

    #[test]
    fn pistol_rounds_light_barrels_puncture_tanks_and_break_crates_in_three() {
        let mut s = PropSim::new();
        let b = s.add(PhysKind::Barrel, Vec3::ZERO, 0.0, Vec3::new(0.6, 0.9, 0.6));
        let t = s.add(PhysKind::Tank, Vec3::new(5.0, 0.0, 0.0), 0.0, Vec3::new(1.2, 1.2, 2.6));
        let c = s.add(PhysKind::Crate, Vec3::new(-5.0, 0.0, 0.0), 0.0, Vec3::new(0.9, 0.5, 0.6));
        s.hit(b, Vec3::new(0.0, 0.5, 0.3), Vec3::NEG_Z, 170.0);
        s.hit(t, Vec3::new(5.0, 0.6, 1.3), Vec3::NEG_Z, 170.0);
        assert!(s.props[b].fuse.is_some() && s.props[t].leak.is_some());
        s.hit(c, Vec3::new(-5.0, 0.25, 0.3), Vec3::NEG_Z, 170.0);
        s.hit(c, Vec3::new(-5.0, 0.25, 0.3), Vec3::NEG_Z, 170.0);
        assert!(!s.props[c].broken);
        s.hit(c, Vec3::new(-5.0, 0.25, 0.3), Vec3::NEG_Z, 170.0);
        assert!(s.props[c].broken);
        // Spall flakes (a few J) do nothing.
        let b2 = s.add(PhysKind::Barrel, Vec3::new(0.0, 0.0, 9.0), 0.0, Vec3::new(0.6, 0.9, 0.6));
        s.hit(b2, Vec3::new(0.0, 0.5, 9.3), Vec3::NEG_Z, 5.0);
        assert!(s.props[b2].fuse.is_none());
    }

    #[test]
    fn barrel_next_to_crate_and_tank_chains() {
        let mut s = PropSim::new();
        let b = s.add(PhysKind::Barrel, Vec3::ZERO, 0.0, Vec3::new(0.6, 0.9, 0.6));
        let c = s.add(PhysKind::Crate, Vec3::new(1.3, 0.0, 0.0), 0.0, Vec3::new(0.9, 0.5, 0.6));
        let t = s.add(PhysKind::Tank, Vec3::new(-3.0, 0.0, 0.5), 0.0, Vec3::new(1.2, 1.2, 2.6));
        let b2 = s.add(PhysKind::Barrel, Vec3::new(4.5, 0.0, 0.0), 0.0, Vec3::new(0.6, 0.9, 0.6));
        s.hit(b, Vec3::new(0.0, 0.5, 0.3), Vec3::NEG_Z, 2000.0);
        let ev = run(&mut s, 12.0);
        let ex = |k: BlastKind| count(&ev, |e| matches!(e, PEvent::Explosion { kind, .. } if *kind == k));
        assert_eq!(ex(BlastKind::Barrel), 2, "both barrels go up");
        assert_eq!(ex(BlastKind::Crate), 1, "crate cooks off then blows");
        assert_eq!(ex(BlastKind::Tank), 1, "tank burns down then blows");
        assert!(count(&ev, |e| matches!(e, PEvent::CookOff { .. })) >= 10);
        assert!(count(&ev, |e| matches!(e, PEvent::Ignite { jet_dir: Some(_), .. })) == 1, "tank jet");
        assert!(s.props[c].dead && s.props[t].dead && s.props[b2].dead);
        assert!(s.stats.chain_links >= 3);
    }

    #[test]
    fn shot_crate_splinters_and_spills_without_fire() {
        let mut s = PropSim::new();
        let c = s.add(PhysKind::Crate, Vec3::ZERO, 0.0, Vec3::new(0.9, 0.5, 0.6));
        for _ in 0..3 {
            s.hit(c, Vec3::new(0.0, 0.25, 0.3), Vec3::NEG_Z, 900.0);
        }
        let ev = s.drain();
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Splinter { .. })), 1);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::AmmoSpill { count: 4, .. })), 1);
        assert!(s.props[c].broken && s.props[c].burning == 0.0);
        let ev = run(&mut s, 5.0);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::CookOff { .. })), 0);
        assert_eq!(s.ammo.settled(), 4);
        assert!(s.planks.settled() >= 6);
        // Walk over the spill: pick up every box.
        let spots: Vec<Vec3> = s.ammo.bits.iter().map(|a| a.pos).collect();
        for p in spots {
            s.walk(Vec3::new(p.x, 0.0, p.z), 1.4, true);
        }
        assert_eq!(s.stats.ammo_picked, 4);
    }

    #[test]
    fn tank_leaks_jets_then_explodes() {
        let mut s = PropSim::new();
        let t = s.add(PhysKind::Tank, Vec3::ZERO, 0.0, Vec3::new(1.2, 1.2, 2.6));
        s.hit(t, Vec3::new(0.0, 0.6, 1.3), Vec3::NEG_Z, 1500.0);
        let ev = s.drain();
        let dir = ev.iter().find_map(|e| if let PEvent::Leak { dir, .. } = e { Some(*dir) } else { None }).expect("leak");
        assert!(dir.z > 0.5, "jet points back out of the hole toward the shooter: {dir}");
        let ev = run(&mut s, 1.0);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Ignite { jet_dir: Some(_), .. })), 1);
        let ev = run(&mut s, TANK_BURN + 0.2);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Explosion { kind: BlastKind::Tank, .. })), 1);
    }

    #[test]
    fn blast_lit_tank_vents_toward_the_blast() {
        let mut s = PropSim::new();
        let t = s.add(PhysKind::Tank, Vec3::ZERO, std::f32::consts::FRAC_PI_2, Vec3::new(1.2, 1.2, 2.6));
        s.blast(Vec3::new(3.0, 0.5, 0.0), BARREL_RADIUS, BARREL_ENERGY, None);
        let (_, dir) = s.props[t].leak.expect("holed");
        assert!(dir.x > 0.9, "jet points at the blast: {dir}");
        let ev = run(&mut s, 0.2);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Ignite { jet_dir: Some(_), .. })), 1);
    }

    #[test]
    fn fragment_peppering_never_skips_the_jet_phase() {
        let mut s = PropSim::new();
        let t = s.add(PhysKind::Tank, Vec3::ZERO, 0.0, Vec3::new(1.2, 1.2, 2.6));
        s.blast(Vec3::new(2.5, 0.5, 0.0), BARREL_RADIUS, BARREL_ENERGY, None);
        let _ = run(&mut s, 0.1);
        assert!(s.props[t].jet_on);
        // 40 fragment hits of 400 J right after the jet lit.
        for _ in 0..40 {
            s.hit(t, Vec3::new(0.6, 0.6, 0.0), Vec3::NEG_X, 400.0);
        }
        let ev = run(&mut s, 1.3);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Explosion { .. })), 0, "jet still burning 1.3 s later");
        let ev = run(&mut s, 0.4);
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Explosion { kind: BlastKind::Tank, .. })), 1);
        assert_eq!(s.stats.jets, 1);
    }

    #[test]
    fn tank_jet_ignites_a_barrel_in_its_path() {
        let mut s = PropSim::new();
        let t = s.add(PhysKind::Tank, Vec3::ZERO, 0.0, Vec3::new(1.2, 1.2, 2.6));
        let b = s.add(PhysKind::Barrel, Vec3::new(0.0, 0.0, 3.2), 0.0, Vec3::new(0.6, 0.9, 0.6));
        s.hit(t, Vec3::new(0.0, 0.6, 1.3), Vec3::NEG_Z, 1500.0);
        let _ = run(&mut s, 2.0);
        assert!(s.props[b].dead, "barrel in the jet exploded");
        assert!(s.stats.chain_links >= 1);
    }

    #[test]
    fn glass_cracks_then_shatters_and_shards_stay_and_crunch() {
        let mut s = PropSim::new();
        let g = s.add(PhysKind::Glass, Vec3::new(0.0, 0.0, 0.0), 0.0, Vec3::new(1.2, 1.4, 0.02));
        s.hit(g, Vec3::new(0.2, 1.0, 0.0), Vec3::NEG_Z, 500.0);
        let ev = s.drain();
        assert_eq!(count(&ev, |e| matches!(e, PEvent::Crack { .. })), 1);
        assert!(!s.props[g].dead && s.props[g].cracks.len() == 1);
        s.hit(g, Vec3::new(-0.2, 0.8, 0.0), Vec3::NEG_Z, 500.0);
        let ev = s.drain();
        let n = ev.iter().find_map(|e| if let PEvent::Shatter { shards, .. } = e { Some(*shards) } else { None }).expect("shatter");
        assert!(n >= 20);
        assert!(s.props[g].dead);
        let _ = run(&mut s, 4.0);
        assert_eq!(s.shards.settled(), n, "every shard settles");
        assert!(s.shards.bits.iter().all(|b| b.pos.y < 0.02), "on the floor");
        // Mostly on the bullet's side of the pane (-Z).
        let behind = s.shards.bits.iter().filter(|b| b.pos.z < 0.0).count();
        assert!(behind * 10 >= n * 7, "{behind}/{n} on the far side");
        let snap: Vec<Vec3> = s.shards.bits.iter().map(|b| b.pos).collect();
        let _ = run(&mut s, 30.0);
        let still: Vec<Vec3> = s.shards.bits.iter().map(|b| b.pos).collect();
        assert_eq!(snap, still, "shards STAY");
        // Walk over them: crunches, rate-limited.
        let c = s.shards.bits[0].pos;
        for k in 0..30 {
            s.walk(Vec3::new(c.x, 0.0, c.z + k as f32 * 0.01), 1.4, false);
            s.step(1.0 / 30.0, &flat, &open);
        }
        let ev = s.drain();
        let cr = count(&ev, |e| matches!(e, PEvent::Crunch { .. }));
        assert!((2..=5).contains(&cr), "crunches rate-limited: {cr}");
        // Standing still never crunches.
        let before = s.stats.crunches;
        for _ in 0..30 {
            s.walk(Vec3::new(c.x, 0.0, c.z), 0.0, false);
            s.step(1.0 / 30.0, &flat, &open);
        }
        assert_eq!(s.stats.crunches, before);
    }

    #[test]
    fn blast_shatters_glass_and_shard_budget_holds() {
        let mut s = PropSim::new();
        for k in 0..12 {
            s.add(PhysKind::Glass, Vec3::new(k as f32 * 1.3, 0.0, 2.0), 0.0, Vec3::new(1.2, 1.4, 0.02));
        }
        s.blast(Vec3::new(7.0, 0.5, 0.0), 9.0, TANK_ENERGY, None);
        assert_eq!(s.stats.shatters, 12);
        let _ = run(&mut s, 5.0);
        assert!(s.shards.bits.len() <= MAX_SHARDS);
        assert!(s.shards.recycled > 0, "over budget -> recycled oldest settled");
    }

    #[test]
    fn kick_pushes_barrel_which_shoves_crate_and_walls_stop_it() {
        let mut s = PropSim::new();
        let b = s.add(PhysKind::Barrel, Vec3::ZERO, 0.0, Vec3::new(0.6, 0.9, 0.6));
        let c = s.add(PhysKind::Crate, Vec3::new(0.0, 0.0, -0.9), 0.0, Vec3::new(0.9, 0.5, 0.6));
        s.kick(b, Vec3::NEG_Z, 300.0);
        let _ = run(&mut s, 3.0);
        assert!(s.props[c].pos.z < -1.0, "crate shoved: {}", s.props[c].pos);
        assert!(s.props[b].pos.z < -0.1, "barrel moved: {}", s.props[b].pos);
        assert!(s.props[b].vel.length() < 0.01, "friction stops it");
        // Wall at z = -0.5: a kicked barrel stops before it.
        let mut s = PropSim::new();
        let b = s.add(PhysKind::Barrel, Vec3::ZERO, 0.0, Vec3::new(0.6, 0.9, 0.6));
        s.kick(b, Vec3::NEG_Z, 600.0);
        let wall = Aabb::new(Vec3::new(-5.0, 0.0, -1.5), Vec3::new(5.0, 3.0, -0.5));
        let blocked = |a: &Aabb| a.intersects(&wall);
        for _ in 0..90 {
            s.step(1.0 / 30.0, &flat, &blocked);
        }
        assert!(s.props[b].aabb().min.z >= -0.5 - 1e-3, "kept out of the wall: {}", s.props[b].pos);
    }

    #[test]
    fn same_result_at_4_fps_and_60_fps() {
        let mk = || {
            let mut s = PropSim::new();
            let b = s.add(PhysKind::Barrel, Vec3::ZERO, 0.0, Vec3::new(0.6, 0.9, 0.6));
            s.add(PhysKind::Crate, Vec3::new(1.3, 0.0, 0.0), 0.0, Vec3::new(0.9, 0.5, 0.6));
            s.hit(b, Vec3::new(0.0, 0.5, 0.3), Vec3::NEG_Z, 2000.0);
            s
        };
        let (mut a, mut b) = (mk(), mk());
        for _ in 0..40 {
            a.step(0.25, &flat, &open);
        }
        for _ in 0..600 {
            b.step(1.0 / 60.0, &flat, &open);
        }
        assert_eq!(a.stats.explosions, b.stats.explosions);
        assert_eq!(a.stats.explosions, 2);
    }
}
