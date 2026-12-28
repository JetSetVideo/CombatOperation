//! Projectile state: one tracked round (or spall fragment).
use co_core::{Caliber, EntityId, MaterialId, Rng, Vec3};
use serde::{Deserialize, Serialize};

/// How the projectile behaves when it deforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Construction {
    /// Full metal jacket: keeps its shape, flattens a little on hard targets.
    Fmj,
    /// Expanding (soft/hollow point): mushrooms in soft media, delivers more, penetrates less.
    Expanding,
    /// Lead shot pellet.
    Shot,
    /// Crossbow bolt: rigid shaft, no deformation.
    Bolt,
}

impl Construction {
    /// Game rule: which construction each caliber uses.
    pub fn of(c: Caliber) -> Self {
        use Caliber::*;
        match c {
            Lr22 | Acp45 | Magnum357 => Construction::Expanding,
            Gauge12 => Construction::Shot,
            Bolt => Construction::Bolt,
            _ => Construction::Fmj,
        }
    }
    /// Diameter multiplier at full deformation (deform = 1).
    pub fn max_expansion(self) -> f32 {
        match self {
            Construction::Fmj => 1.2,
            Construction::Expanding => 1.7,
            Construction::Shot => 1.35,
            Construction::Bolt => 1.0,
        }
    }
}

/// B5 (ARMS, wave 5b) drag pass: per-calibre quadratic drag factor k (1/m), fitted so the retained speed at 100 m,
/// `v100 = v0 * exp(-k * 100)`, lands near published figures for each round (`co_core`'s seed k made pistol rounds
/// lose 20-25 % by 100 m and rifles slightly too much):
///
/// | calibre | v0 | target v100 | k |
/// |---|---|---|---|
/// | .22 LR | 330 | ~290 | 0.0013 |
/// | .32 ACP | 300 | ~265 | 0.0012 |
/// | 9 mm | 370 | ~330 | 0.00115 |
/// | .45 ACP | 260 | ~240 | 0.0008 |
/// | .357 | 440 | ~380 | 0.00145 |
/// | 5.56 | 940 | ~870 | 0.00078 |
/// | 7.62x39 | 715 | ~640 | 0.0011 |
/// | 7.62 NATO | 840 | ~780 | 0.00074 |
/// | .338 | 900 | ~860 | 0.00046 |
/// | .50 BMG | 890 | ~855 | 0.0004 |
/// | 12 ga pellet | 400 | ~300 @ 50 m | 0.0058 |
/// | bolt | 110 | ~100 | 0.0010 |
pub fn drag_k(c: Caliber) -> f32 {
    use Caliber::*;
    match c {
        Lr22 => 0.0013,
        Acp32 => 0.0012,
        Para9 => 0.00115,
        Acp45 => 0.0008,
        Magnum357 => 0.00145,
        Nato556 => 0.00078,
        Soviet762x39 => 0.0011,
        Nato762 => 0.00074,
        Lapua338 => 0.00046,
        Bmg50 => 0.0004,
        Gauge12 => 0.0058,
        Bolt => 0.0010,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ProjectileKind {
    Bullet,
    /// Secondary spall fragment broken off a material (glass shard, metal flake).
    Fragment(MaterialId),
}

/// Small inline set of actor ids (no heap): actors already hit / already whizzed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IdSet {
    ids: [EntityId; 6],
    n: u8,
}

impl IdSet {
    pub fn contains(&self, id: EntityId) -> bool {
        self.ids[..self.n as usize].contains(&id)
    }
    /// Inserts; when full, the oldest entry is overwritten.
    pub fn insert(&mut self, id: EntityId) {
        if self.contains(id) {
            return;
        }
        if (self.n as usize) < self.ids.len() {
            self.ids[self.n as usize] = id;
            self.n += 1;
        } else {
            self.ids.rotate_left(1);
            let last = self.ids.len() - 1;
            self.ids[last] = id;
        }
    }
    pub fn len(&self) -> usize {
        self.n as usize
    }
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Projectile {
    pub id: u32,
    pub shooter: EntityId,
    pub caliber: Caliber,
    pub kind: ProjectileKind,
    pub pos: Vec3,
    pub vel: Vec3,
    /// kg
    pub mass: f32,
    /// Undeformed diameter, mm.
    pub diameter_mm: f32,
    /// Drag factor k (1/m) of the undeformed projectile.
    pub drag_k: f32,
    pub construction: Construction,
    /// 0 = pristine .. 1 = fully deformed.
    pub deform: f32,
    /// Seconds since spawn.
    pub age: f32,
    /// Lifetime cap (s).
    pub max_age: f32,
    pub alive: bool,
    /// Per-projectile deterministic stream (ricochet rolls, exit scatter).
    pub rng: Rng,
    /// Metres flown.
    pub travelled: f32,
    /// Surfaces + bodies met so far.
    pub interactions: u16,
    /// Actors already pierced (never hit twice by the same round).
    pub hit_actors: IdSet,
    /// Actors already given a NearMiss.
    pub whizzed: IdSet,
}

impl Projectile {
    /// A fresh round at the muzzle. `seed` is mixed with `id` so each projectile
    /// owns a deterministic random stream.
    pub fn new(id: u32, shooter: EntityId, caliber: Caliber, origin: Vec3, dir: Vec3, seed: u64) -> Self {
        let p = caliber.props();
        Self {
            id,
            shooter,
            caliber,
            kind: ProjectileKind::Bullet,
            pos: origin,
            vel: dir.normalize_or_zero() * p.muzzle_velocity,
            mass: p.mass,
            diameter_mm: p.diameter_mm,
            drag_k: drag_k(caliber),
            construction: Construction::of(caliber),
            deform: 0.0,
            age: 0.0,
            max_age: 4.0,
            alive: true,
            rng: Rng::new(seed ^ (id as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)),
            travelled: 0.0,
            interactions: 0,
            hit_actors: IdSet::default(),
            whizzed: IdSet::default(),
        }
    }

    /// Spall fragment (low mass, high drag, short life).
    pub fn fragment(parent: &Projectile, material: MaterialId, pos: Vec3, vel: Vec3, mass: f32, seed: u64) -> Self {
        Self {
            id: 0,
            shooter: parent.shooter,
            caliber: parent.caliber,
            kind: ProjectileKind::Fragment(material),
            pos,
            vel,
            mass,
            diameter_mm: 3.0,
            drag_k: 0.02,
            construction: Construction::Bolt,
            deform: 0.0,
            age: 0.0,
            max_age: 0.8,
            alive: true,
            rng: Rng::new(seed),
            travelled: 0.0,
            interactions: 0,
            hit_actors: parent.hit_actors,
            whizzed: parent.whizzed,
        }
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
    pub fn energy(&self) -> f32 {
        0.5 * self.mass * self.vel.length_squared()
    }
    pub fn dir(&self) -> Vec3 {
        self.vel.normalize_or_zero()
    }
    /// Sets kinetic energy keeping the direction (never raises energy: clamps at current).
    pub fn set_energy(&mut self, e: f32) {
        let e = e.clamp(0.0, self.energy());
        let v = (2.0 * e / self.mass).sqrt();
        self.vel = self.dir() * v;
    }
    pub fn set_dir(&mut self, d: Vec3) {
        let s = self.speed();
        self.vel = d.normalize_or_zero() * s;
    }
    /// Undeformed frontal area, mm^2.
    pub fn base_area_mm2(&self) -> f32 {
        std::f32::consts::PI * (self.diameter_mm * 0.5).powi(2)
    }
    /// Area growth from deformation: (current diameter / original)^2.
    pub fn deformation_factor(&self) -> f32 {
        (1.0 + self.deform.clamp(0.0, 1.0) * (self.construction.max_expansion() - 1.0)).powi(2)
    }
    /// Effective drag factor (a deformed projectile slows faster).
    pub fn drag_eff(&self) -> f32 {
        self.drag_k * self.deformation_factor()
    }
    pub fn supersonic(&self) -> bool {
        self.speed() > crate::SPEED_OF_SOUND
    }
}
