//! `DestructionWorld`: build, cells, pieces (the AABB cover the game sees),
//! damage, fracture, support/collapse and the `Diff` the client applies.
//! Heat, fire, explosions, power and the per-frame `step` live in `sim.rs`.
use crate::debris::Debris;
use crate::merge;
use crate::power::PowerGraph;
use crate::thermal::series_conductance;
use co_core::{Aabb, MaterialId, Rng, Vec3};
use std::collections::{BTreeMap, VecDeque};

/// Game-tuned parameters (not engineering values).
#[derive(Clone, Debug)]
pub struct Config {
    /// Target cell edge (m).
    pub cell_size: f32,
    pub max_cells_per_solid: usize,
    /// Height of the base ground (cells touching it are supported).
    pub ground_y: f32,
    /// Bullet damage per joule of impact energy.
    pub impact_damage_per_j: f32,
    /// HP multiplier for thick wooden blocks (crates are hollow plank boxes).
    pub crate_hp_factor: f32,
    /// Blast intensity (J/m^2) -> damage on power nodes (cables, lamps, generators).
    pub power_blast_factor: f32,
    /// Bullet damage to explosives (barrels, canisters) per joule.
    pub explosive_damage_per_j: f32,
    /// Radius (m) a bullet impact spreads damage over.
    pub impact_radius: f32,
    /// Explosion: damage = intensity (J/m^2) * cell face area * scale.
    pub explosion_damage_scale: f32,
    /// Minimum distance in the 1/r^2 law (fireball core), m.
    pub explosion_r0: f32,
    /// Intensity (J/m^2) below which an explosion does nothing (sets its radius).
    pub explosion_min_intensity: f32,
    /// Flash-heating temperature jump (K) per J/m^2 of blast intensity.
    pub explosion_heat_k: f32,
    /// Transmission factor per occluding piece (destructible / indestructible).
    pub occlusion_soft: f32,
    pub occlusion_hard: f32,
    /// Lumped thermal mass multiplier (game time scale for fire).
    pub heat_capacity_scale: f32,
    /// Conductance multiplier (game time scale for conduction).
    pub conduction_scale: f32,
    pub ambient_temp: f32,
    /// Surface conductance to air, W/(m^2 K) (0 = closed system, used by tests).
    pub air_h: f32,
    /// Flame power per m^3 of burning cell, W.
    pub flame_power_per_m3: f32,
    pub flame_temp: f32,
    /// Seconds a burning cell takes to burn through.
    pub burn_seconds: f32,
    /// Thermal / power update interval (s); the solver is exact for any dt.
    pub thermal_interval: f32,
    pub max_debris: usize,
    pub max_debris_per_diff: usize,
    pub debris_per_cell: usize,
    pub debris_life: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            cell_size: 0.5,
            max_cells_per_solid: 512,
            ground_y: 0.0,
            impact_damage_per_j: 0.5,
            crate_hp_factor: 0.2,
            power_blast_factor: 0.012,
            explosive_damage_per_j: 0.12,
            impact_radius: 0.45,
            explosion_damage_scale: 0.5,
            explosion_r0: 0.6,
            explosion_min_intensity: 1500.0,
            explosion_heat_k: 0.02,
            occlusion_soft: 0.5,
            occlusion_hard: 0.12,
            heat_capacity_scale: 0.01,
            conduction_scale: 40.0,
            ambient_temp: 293.0,
            air_h: 2.0,
            flame_power_per_m3: 5.0e6,
            flame_temp: 1100.0,
            burn_seconds: 14.0,
            thermal_interval: 0.1,
            max_debris: 256,
            max_debris_per_diff: 64,
            debris_per_cell: 2,
            debris_life: 45.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExplosiveKind {
    Barrel,
    GasCanister,
}

impl ExplosiveKind {
    /// (hp, blast energy J, pressure gain per damage fraction, puncture fuse s)
    pub fn params(self) -> (f32, f32, f32, f32) {
        match self {
            ExplosiveKind::Barrel => (600.0, 1.6e6, 2.5, 0.9),
            ExplosiveKind::GasCanister => (250.0, 7.0e5, 3.0, 0.6),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Explosive {
    pub solid: u32,
    pub kind: ExplosiveKind,
    pub pos: Vec3,
    pub hp: f32,
    pub max_hp: f32,
    /// 0..1, explodes at 1 (damage and heat raise it).
    pub pressure: f32,
    pub fuse: Option<f32>,
    pub exploded: bool,
    pub energy: f32,
}

/// Something the client turns into `GameEvent`s, sounds, lights and FX.
#[derive(Clone, Debug, PartialEq)]
pub enum DEvent {
    /// `count` cells of `solid` broke this call (centroid `pos`).
    CellsDestroyed { solid: u32, pos: Vec3, material: MaterialId, count: u32 },
    /// Cells lost their support and fell.
    Collapse { solid: u32, pos: Vec3, cells: u32 },
    Ignited { pos: Vec3, material: MaterialId },
    BurntOut { pos: Vec3, material: MaterialId },
    Explosion { pos: Vec3, energy_j: f32, radius: f32 },
    /// Gas venting from a punctured explosive (fuse running).
    Punctured { pos: Vec3 },
    Short { node: u32, pos: Vec3 },
    Power { node: u32, on: bool },
}

/// Everything that changed in one call. New pieces are appended in
/// `new_boxes` order: piece id of `new_boxes[k]` = `first_new_piece + k`.
#[derive(Clone, Debug, Default)]
pub struct Diff {
    pub removed_solids: Vec<u32>,
    pub new_boxes: Vec<(u32, Aabb, MaterialId)>,
    pub first_new_piece: u32,
    pub debris: Vec<Debris>,
    pub events: Vec<DEvent>,
}

impl Diff {
    pub fn is_empty(&self) -> bool {
        self.removed_solids.is_empty() && self.new_boxes.is_empty() && self.debris.is_empty() && self.events.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct SolidInfo {
    pub aabb: Aabb,
    pub material: MaterialId,
    pub destructible: bool,
    /// Initially floating destructible solids are anchored (designer intent).
    pub anchored: bool,
    pub dims: [usize; 3],
    pub cell: Vec3,
    pub first_cell: usize,
    pub live_cells: usize,
    /// Live piece ids covering this solid.
    pub pieces: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub solid: u32,
    pub aabb: Aabb,
    pub hp: f32,
    pub max_hp: f32,
    /// Kelvin.
    pub temp: f32,
    /// Lumped heat capacity, J/K.
    pub cap: f32,
    /// Conductance to air, W/K.
    pub air_g: f32,
    pub alive: bool,
    pub burning: bool,
}

/// One AABB of the cover. Piece ids == `WorldSolids` indices when the client
/// mirrors the diffs in order.
#[derive(Clone, Debug)]
pub struct Piece {
    pub solid: u32,
    pub lo: [u16; 3],
    pub hi: [u16; 3],
    pub aabb: Aabb,
    pub material: MaterialId,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Link {
    pub a: u32,
    pub b: u32,
    pub g: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub cells_destroyed: u64,
    /// Cells burning after the last thermal tick.
    pub burning: u64,
    pub cells_collapsed: u64,
    pub explosions: u64,
    pub ignitions: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Kill {
    Broken(Vec3),
    Fell,
    Burnt,
    Blown,
}

pub struct DestructionWorld {
    pub cfg: Config,
    pub solids: Vec<SolidInfo>,
    pub cells: Vec<Cell>,
    pub pieces: Vec<Piece>,
    pub(crate) links: Vec<Link>,
    /// Contact adjacency (support + flame spread).
    pub(crate) adj: Vec<Vec<u32>>,
    pub power: PowerGraph,
    pub explosives: Vec<Explosive>,
    /// Debris pool; `alive == false` slots are free.
    pub debris: Vec<Debris>,
    pub stats: Stats,
    pub(crate) rng: Rng,
    pub(crate) pending_dead: Vec<u32>,
    pub(crate) thermal_acc: f32,
    pub(crate) power_dirty: bool,
    /// Every live cell at ambient and nothing burning: the thermal pass is skipped.
    pub(crate) thermal_idle: bool,
}

const TOUCH_EPS: f32 = 0.03;

/// (axis, contact area) when two boxes touch face-to-face or overlap.
pub fn touch(a: &Aabb, b: &Aabb, eps: f32) -> Option<(usize, f32)> {
    let ov = (a.max.min(b.max) - a.min.max(b.min)).to_array();
    let axis = (0..3).min_by(|&i, &j| ov[i].total_cmp(&ov[j]))?;
    if ov[axis] < -eps {
        return None;
    }
    let others: Vec<f32> = (0..3).filter(|&k| k != axis).map(|k| ov[k]).collect();
    if others.iter().all(|&o| o > 1e-3) {
        Some((axis, others[0] * others[1]))
    } else {
        None
    }
}

impl DestructionWorld {
    pub fn new(solids: &[(Aabb, MaterialId, bool)]) -> Self {
        Self::with_config(solids, Config::default())
    }

    pub fn with_config(input: &[(Aabb, MaterialId, bool)], cfg: Config) -> Self {
        let mut w = DestructionWorld {
            cfg,
            solids: Vec::with_capacity(input.len()),
            cells: Vec::new(),
            pieces: Vec::with_capacity(input.len()),
            links: Vec::new(),
            adj: Vec::new(),
            power: PowerGraph::new(),
            explosives: Vec::new(),
            debris: Vec::new(),
            stats: Stats::default(),
            rng: Rng::new(0xD357),
            pending_dead: Vec::new(),
            thermal_acc: 0.0,
            power_dirty: true,
            thermal_idle: true,
        };
        for (i, &(aabb, material, destructible)) in input.iter().enumerate() {
            w.add_solid_inner(i as u32, aabb, material, destructible);
        }
        w.build_links(0);
        w.anchor_floating();
        w
    }

    fn add_solid_inner(&mut self, id: u32, aabb: Aabb, material: MaterialId, destructible: bool) {
        let size = aabb.max - aabb.min;
        let mut dims = [1usize; 3];
        if destructible {
            for a in 0..3 {
                dims[a] = ((size[a] / self.cfg.cell_size).round() as usize).max(1);
            }
            while dims[0] * dims[1] * dims[2] > self.cfg.max_cells_per_solid.max(1) {
                let a = (0..3).max_by_key(|&k| dims[k]).unwrap();
                dims[a] = dims[a].div_ceil(2);
            }
        }
        let cell = Vec3::new(size.x / dims[0] as f32, size.y / dims[1] as f32, size.z / dims[2] as f32);
        let p = material.props();
        // Thick wooden blocks are crates (hollow boxes of planks): a fifth of the HP.
        let hollow = if material == MaterialId::Wood && size.min_element() >= 0.4 { self.cfg.crate_hp_factor } else { 1.0 };
        let first_cell = self.cells.len();
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let lo = aabb.min + cell * Vec3::new(x as f32, y as f32, z as f32);
                    let c = Aabb::new(lo, lo + cell);
                    let vol = (cell.x * cell.y * cell.z).max(1e-6);
                    let area = 2.0 * (cell.x * cell.y + cell.y * cell.z + cell.x * cell.z);
                    let hp = if destructible { (p.structural_strength * vol * hollow).max(1.0) } else { f32::INFINITY };
                    self.cells.push(Cell {
                        solid: id,
                        aabb: c,
                        hp,
                        max_hp: hp,
                        temp: self.cfg.ambient_temp,
                        cap: (p.density * vol * p.specific_heat * self.cfg.heat_capacity_scale).max(1.0),
                        air_g: self.cfg.air_h * area,
                        alive: true,
                        burning: false,
                    });
                    self.adj.push(Vec::new());
                }
            }
        }
        let n = dims[0] * dims[1] * dims[2];
        let pid = self.pieces.len() as u32;
        self.pieces.push(Piece {
            solid: id,
            lo: [0; 3],
            hi: [dims[0] as u16, dims[1] as u16, dims[2] as u16],
            aabb,
            material,
            alive: true,
        });
        self.solids.push(SolidInfo { aabb, material, destructible, anchored: false, dims, cell, first_cell, live_cells: n, pieces: vec![pid] });
    }

    /// Append a solid after construction (its piece id = previous `pieces.len()`;
    /// the client pushes the matching `WorldSolids` entry in the same order).
    pub fn add_solid(&mut self, aabb: Aabb, material: MaterialId, destructible: bool) -> u32 {
        let id = self.solids.len() as u32;
        self.add_solid_inner(id, aabb, material, destructible);
        self.build_links(id as usize);
        if destructible && !self.solid_cells(id as usize).any(|c| self.is_root(c)) {
            let sup = self.supported();
            if !self.solid_cells(id as usize).any(|c| sup[c]) {
                self.solids[id as usize].anchored = true;
            }
        }
        self.power_dirty = true;
        self.pieces.len() as u32 - 1
    }

    /// Remove a whole solid (cut cable, wrecked generator): every cell is blown.
    pub fn destroy_solid(&mut self, solid: u32) -> Diff {
        let mut out = self.begin();
        if (solid as usize) < self.solids.len() {
            for c in self.solid_cells(solid as usize) {
                self.kill_cell(c, Kill::Blown, &mut out);
            }
        }
        self.finalize(&mut out);
        out
    }

    /// Impact located by position (+ material filter): finds the piece itself.
    /// Still damages power nodes when no piece matches (thin cables, lamps).
    pub fn apply_impact_at(&mut self, pos: Vec3, material: Option<MaterialId>, energy: f32, dir: Vec3) -> Diff {
        let mut out = self.begin();
        match self.piece_at(pos, material) {
            Some(p) => self.impact_inner(p, pos, energy, dir, &mut out),
            None => self.damage_power_at(pos, energy.max(0.0) * self.cfg.impact_damage_per_j, 0.08),
        }
        self.finalize(&mut out);
        out
    }

    pub fn cell_index(&self, solid: u32, c: [usize; 3]) -> usize {
        let s = &self.solids[solid as usize];
        s.first_cell + c[0] + s.dims[0] * (c[1] + s.dims[1] * c[2])
    }

    fn push_link(&mut self, a: usize, b: usize, axis: usize, area: f32) {
        let (ca, cb) = (&self.cells[a], &self.cells[b]);
        let ka = self.solids[ca.solid as usize].material.props().thermal_conductivity;
        let kb = self.solids[cb.solid as usize].material.props().thermal_conductivity;
        let da = (ca.aabb.max[axis] - ca.aabb.min[axis]) * 0.5;
        let db = (cb.aabb.max[axis] - cb.aabb.min[axis]) * 0.5;
        let g = series_conductance(ka, da, kb, db, area) * self.cfg.conduction_scale;
        self.links.push(Link { a: a as u32, b: b as u32, g });
        self.adj[a].push(b as u32);
        self.adj[b].push(a as u32);
    }

    /// Intra-solid face links + inter-solid contact links for solids >= `from`.
    fn build_links(&mut self, from: usize) {
        for s in from..self.solids.len() {
            let d = self.solids[s].dims;
            for z in 0..d[2] {
                for y in 0..d[1] {
                    for x in 0..d[0] {
                        let i = self.cell_index(s as u32, [x, y, z]);
                        let cs = self.solids[s].cell;
                        if x + 1 < d[0] {
                            self.push_link(i, self.cell_index(s as u32, [x + 1, y, z]), 0, cs.y * cs.z);
                        }
                        if y + 1 < d[1] {
                            self.push_link(i, self.cell_index(s as u32, [x, y + 1, z]), 1, cs.x * cs.z);
                        }
                        if z + 1 < d[2] {
                            self.push_link(i, self.cell_index(s as u32, [x, y, z + 1]), 2, cs.x * cs.y);
                        }
                    }
                }
            }
        }
        for i in 0..self.solids.len() {
            for j in (i + 1).max(from)..self.solids.len() {
                let (a, b) = (self.solids[i].aabb, self.solids[j].aabb);
                if touch(&a, &b, TOUCH_EPS).is_none() {
                    continue;
                }
                let grow = |x: &Aabb| Aabb::new(x.min - Vec3::splat(TOUCH_EPS), x.max + Vec3::splat(TOUCH_EPS));
                let ca: Vec<usize> = self.solid_cells(i).filter(|&c| grow(&self.cells[c].aabb).intersects(&b)).collect();
                let cb: Vec<usize> = self.solid_cells(j).filter(|&c| grow(&self.cells[c].aabb).intersects(&a)).collect();
                for &x in &ca {
                    for &y in &cb {
                        if let Some((axis, area)) = touch(&self.cells[x].aabb, &self.cells[y].aabb, TOUCH_EPS) {
                            self.push_link(x, y, axis, area);
                        }
                    }
                }
            }
        }
    }

    pub fn solid_cells(&self, s: usize) -> std::ops::Range<usize> {
        let si = &self.solids[s];
        si.first_cell..si.first_cell + si.dims[0] * si.dims[1] * si.dims[2]
    }

    fn anchor_floating(&mut self) {
        let sup = self.supported();
        for s in 0..self.solids.len() {
            if self.solids[s].destructible && !self.solid_cells(s).any(|c| sup[c]) {
                self.solids[s].anchored = true;
            }
        }
    }

    pub(crate) fn is_root(&self, c: usize) -> bool {
        let cell = &self.cells[c];
        let s = &self.solids[cell.solid as usize];
        cell.alive && (!s.destructible || s.anchored || cell.aabb.min.y <= self.cfg.ground_y + 0.05)
    }

    /// Flood fill from supported roots through live contact links.
    pub fn supported(&self) -> Vec<bool> {
        let mut sup = vec![false; self.cells.len()];
        let mut q = VecDeque::new();
        for c in 0..self.cells.len() {
            if self.is_root(c) {
                sup[c] = true;
                q.push_back(c);
            }
        }
        while let Some(c) = q.pop_front() {
            for &n in &self.adj[c] {
                let n = n as usize;
                if !sup[n] && self.cells[n].alive {
                    sup[n] = true;
                    q.push_back(n);
                }
            }
        }
        sup
    }

    /// Live piece containing `pos` (5 cm tolerance), optionally of a material.
    pub fn piece_at(&self, pos: Vec3, material: Option<MaterialId>) -> Option<u32> {
        let mut best: Option<(u32, f32)> = None;
        for (i, p) in self.pieces.iter().enumerate() {
            if !p.alive || material.is_some_and(|m| m != p.material) {
                continue;
            }
            let d = (pos - pos.clamp(p.aabb.min, p.aabb.max)).length();
            if d <= 0.05 && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((i as u32, d));
            }
        }
        best.map(|b| b.0)
    }

    pub(crate) fn begin(&self) -> Diff {
        Diff { first_new_piece: self.pieces.len() as u32, ..Default::default() }
    }

    pub(crate) fn spawn_debris(&mut self, mut d: Debris, out: &mut Diff) {
        if out.debris.len() >= self.cfg.max_debris_per_diff {
            return;
        }
        let slot = match self.debris.iter().position(|x| !x.alive) {
            Some(s) => s,
            None if self.debris.len() < self.cfg.max_debris => {
                self.debris.push(d);
                self.debris.len() - 1
            }
            None => {
                // Recycle the oldest (prefer sleeping).
                let mut best = 0;
                for (i, x) in self.debris.iter().enumerate() {
                    let key = |y: &Debris| (y.sleeping as u8, y.age);
                    if key(x) > key(&self.debris[best]) {
                        best = i;
                    }
                }
                best
            }
        };
        d.id = slot as u32;
        self.debris[slot] = d;
        out.debris.push(d);
    }

    /// Throw `n` loose pieces about `size` m long from `pos`, mostly along `dir` (longer = harder, 1 = falls out): glass of a lamp, stones of a blast.
    pub fn scatter(&mut self, pos: Vec3, dir: Vec3, material: MaterialId, n: u32, size: f32) -> Diff {
        let mut out = self.begin();
        for _ in 0..n {
            let j = Vec3::new(self.rng.gauss(), self.rng.gauss(), self.rng.gauss());
            let half = (Vec3::new(self.rng.range(0.4, 1.0), self.rng.range(0.12, 0.35), self.rng.range(0.4, 1.0)) * size * 0.5).max(Vec3::splat(0.006));
            let mut d = Debris::new(pos + j * size, dir * self.rng.range(0.8, 2.5) + j * dir.length().max(1.0), half, material);
            d.spin = Vec3::new(self.rng.gauss(), self.rng.gauss(), self.rng.gauss()) * 8.0;
            self.spawn_debris(d, &mut out);
        }
        out
    }

    pub(crate) fn kill_cell(&mut self, c: usize, why: Kill, out: &mut Diff) {
        if !self.cells[c].alive {
            return;
        }
        let (aabb, solid) = (self.cells[c].aabb, self.cells[c].solid);
        let material = self.solids[solid as usize].material;
        self.cells[c].alive = false;
        self.cells[c].burning = false;
        self.cells[c].hp = 0.0;
        self.solids[solid as usize].live_cells -= 1;
        self.pending_dead.push(c as u32);
        self.stats.cells_destroyed += 1;
        let h = aabb.half();
        let centre = aabb.center();
        match why {
            Kill::Broken(_) | Kill::Blown => {
                let dir = if let Kill::Broken(d) = why { d } else { Vec3::Y };
                for _ in 0..self.cfg.debris_per_cell {
                    let jitter = Vec3::new(self.rng.gauss(), self.rng.gauss(), self.rng.gauss()) * 0.3;
                    let half = (h * self.rng.range(0.3, 0.55)).max(Vec3::splat(0.012));
                    let speed = self.rng.range(2.0, 5.0);
                    let vel = dir.normalize_or_zero() * speed + Vec3::Y * self.rng.range(0.5, 2.5) + jitter * 3.0;
                    let mut d = Debris::new(centre + jitter * h.length(), vel, half, material);
                    d.spin = Vec3::new(self.rng.gauss(), self.rng.gauss(), self.rng.gauss()) * 6.0;
                    self.spawn_debris(d, out);
                }
            }
            Kill::Fell => {
                self.stats.cells_collapsed += 1;
                let mut d = Debris::new(centre, Vec3::new(self.rng.gauss(), 0.0, self.rng.gauss()) * 0.4, h * 0.92, material);
                d.spin = Vec3::new(self.rng.gauss(), 0.0, self.rng.gauss()) * 1.5;
                self.spawn_debris(d, out);
            }
            Kill::Burnt => {
                let mut d = Debris::new(centre, Vec3::Y * 0.5, (h * 0.35).max(Vec3::splat(0.02)), material);
                d.charred = true;
                self.spawn_debris(d, out);
            }
        }
    }

    pub(crate) fn damage_cell(&mut self, c: usize, dmg: f32, dir: Vec3, out: &mut Diff) {
        let s = self.cells[c].solid as usize;
        if !self.cells[c].alive || !self.solids[s].destructible || dmg <= 0.0 {
            return;
        }
        self.cells[c].hp -= dmg;
        if self.cells[c].hp <= 0.0 {
            self.kill_cell(c, Kill::Broken(dir), out);
        }
    }

    /// Bullet/melee impact on piece `solid` (a `WorldSolids` index).
    pub fn apply_impact(&mut self, solid: u32, pos: Vec3, energy: f32, dir: Vec3) -> Diff {
        let mut out = self.begin();
        self.impact_inner(solid, pos, energy, dir, &mut out);
        self.finalize(&mut out);
        out
    }

    pub(crate) fn impact_inner(&mut self, piece: u32, pos: Vec3, energy: f32, dir: Vec3, out: &mut Diff) {
        let dmg = energy.max(0.0) * self.cfg.impact_damage_per_j;
        self.damage_power_at(pos, dmg, 0.08);
        let Some(p) = self.pieces.get(piece as usize) else { return };
        if !p.alive {
            return;
        }
        let s = p.solid as usize;
        self.damage_explosives_of(s as u32, energy.max(0.0) * self.cfg.explosive_damage_per_j, out);
        let (destructible, material) = (self.solids[s].destructible, self.solids[s].material);
        if !destructible {
            if matches!(material, MaterialId::Concrete | MaterialId::ReinforcedConcrete) && energy > 200.0 {
                for _ in 0..2 {
                    let v = -dir * self.rng.range(1.5, 3.5) + Vec3::new(self.rng.gauss(), self.rng.gauss().abs(), self.rng.gauss());
                    let d = Debris::new(pos - dir * 0.04, v, Vec3::splat(self.rng.range(0.015, 0.035)), material);
                    self.spawn_debris(d, out);
                }
            }
            return;
        }
        let r = self.cfg.impact_radius;
        let mut nearest: Option<(usize, f32)> = None;
        let mut hits: Vec<(usize, f32)> = Vec::new();
        for c in self.solid_cells(s) {
            let cell = &self.cells[c];
            if !cell.alive {
                continue;
            }
            let d = (pos - pos.clamp(cell.aabb.min, cell.aabb.max)).length();
            if nearest.is_none_or(|(_, nd)| d < nd) {
                nearest = Some((c, d));
            }
            if d < r {
                hits.push((c, 1.0 - d / r));
            }
        }
        let wsum: f32 = hits.iter().map(|h| h.1).sum();
        if let Some((n, _)) = nearest {
            self.damage_cell(n, dmg * 0.6, dir, out);
        }
        let share = if nearest.is_some() { 0.4 } else { 1.0 };
        if wsum > 0.0 {
            for (c, w) in hits {
                self.damage_cell(c, dmg * share * w / wsum, dir, out);
            }
        }
    }

    /// Re-cover dirty solids, then drop unsupported cells; repeat until stable.
    pub(crate) fn finalize(&mut self, out: &mut Diff) {
        let mut rounds = 0;
        while !self.pending_dead.is_empty() && rounds < 32 {
            rounds += 1;
            let dead = std::mem::take(&mut self.pending_dead);
            let mut by_solid: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
            for c in dead {
                by_solid.entry(self.cells[c as usize].solid).or_default().push(c as usize);
            }
            for (s, cells) in &by_solid {
                self.recover_solid(*s, cells, out);
                let n = cells.len() as f32;
                let pos = cells.iter().map(|&c| self.cells[c].aabb.center()).sum::<Vec3>() / n;
                let material = self.solids[*s as usize].material;
                if rounds == 1 {
                    out.events.push(DEvent::CellsDestroyed { solid: *s, pos, material, count: cells.len() as u32 });
                } else {
                    out.events.push(DEvent::Collapse { solid: *s, pos, cells: cells.len() as u32 });
                }
            }
            let sup = self.supported();
            for c in 0..self.cells.len() {
                if self.cells[c].alive && !sup[c] {
                    self.kill_cell(c, Kill::Fell, out);
                }
            }
        }
        for d in self.debris.iter_mut() {
            if d.sleeping && !out.removed_solids.is_empty() {
                d.wake();
            }
        }
        self.power_dirty |= !out.removed_solids.is_empty();
    }

    /// Replace only the pieces of solid `s` that contained a newly dead cell.
    fn recover_solid(&mut self, s: u32, dead: &[usize], out: &mut Diff) {
        let si = &self.solids[s as usize];
        let dims = si.dims;
        let first = si.first_cell;
        let coord = |c: usize| {
            let l = c - first;
            [l % dims[0], (l / dims[0]) % dims[1], l / (dims[0] * dims[1])]
        };
        let inside = |p: &Piece, k: [usize; 3]| (0..3).all(|a| k[a] >= p.lo[a] as usize && k[a] < p.hi[a] as usize);
        let mut hit_pieces = Vec::new();
        for &pid in &si.pieces {
            let p = &self.pieces[pid as usize];
            if dead.iter().any(|&c| inside(p, coord(c))) {
                hit_pieces.push(pid);
            }
        }
        if hit_pieces.is_empty() {
            return;
        }
        let n = dims[0] * dims[1] * dims[2];
        let mut mask = vec![false; n];
        for &pid in &hit_pieces {
            let p = self.pieces[pid as usize].clone();
            for z in p.lo[2] as usize..p.hi[2] as usize {
                for y in p.lo[1] as usize..p.hi[1] as usize {
                    for x in p.lo[0] as usize..p.hi[0] as usize {
                        let li = x + dims[0] * (y + dims[1] * z);
                        mask[li] = self.cells[first + li].alive;
                    }
                }
            }
            self.pieces[pid as usize].alive = false;
            out.removed_solids.push(pid);
        }
        let si = &mut self.solids[s as usize];
        si.pieces.retain(|p| !hit_pieces.contains(p));
        let (aabb, cell, material) = (si.aabb, si.cell, si.material);
        for (lo, hi) in merge::merge_best(dims, &mask) {
            let corner = |k: [usize; 3]| {
                let mut v = aabb.min + cell * Vec3::new(k[0] as f32, k[1] as f32, k[2] as f32);
                for a in 0..3 {
                    if k[a] == dims[a] {
                        v[a] = aabb.max[a];
                    }
                }
                v
            };
            let b = Aabb::new(corner(lo), corner(hi));
            let pid = self.pieces.len() as u32;
            self.pieces.push(Piece {
                solid: s,
                lo: [lo[0] as u16, lo[1] as u16, lo[2] as u16],
                hi: [hi[0] as u16, hi[1] as u16, hi[2] as u16],
                aabb: b,
                material,
                alive: true,
            });
            self.solids[s as usize].pieces.push(pid);
            out.new_boxes.push((s, b, material));
        }
    }

    /// Live cells mask of a solid (x fastest), for cover checks.
    pub fn live_mask(&self, s: u32) -> Vec<bool> {
        self.solid_cells(s as usize).map(|c| self.cells[c].alive).collect()
    }

    pub fn burning_cells(&self) -> usize {
        self.cells.iter().filter(|c| c.burning).count()
    }
    pub fn debris_live(&self) -> usize {
        self.debris.iter().filter(|d| d.alive).count()
    }
}
