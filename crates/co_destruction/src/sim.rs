//! Per-frame simulation: debris, fuses, heat + fire, explosions, power.
use crate::debris::Debris;
use crate::power::{PowerKind, PowerNode};
use crate::thermal::{ambient_exchange, pair_exchange};
use crate::world::{DEvent, Diff, DestructionWorld, Explosive, ExplosiveKind, Kill};
use co_core::{Aabb, MaterialId, Ray, Vec3};

/// Blast intensity (J/m^2) at distance `r` from an explosion of `energy` J:
/// spherical 1/r^2 spreading, clamped inside the fireball core `r0`.
/// Monotonically non-increasing in r.
pub fn explosion_intensity(energy: f32, r: f32, r0: f32) -> f32 {
    let r = r.max(r0).max(1e-3);
    energy / (4.0 * std::f32::consts::PI * r * r)
}

/// Radius at which the intensity falls to `min_intensity`.
pub fn explosion_radius(energy: f32, min_intensity: f32) -> f32 {
    (energy / (4.0 * std::f32::consts::PI * min_intensity.max(1e-3))).sqrt()
}

impl DestructionWorld {
    /// Register an explosive bound to solid `solid` (barrel / gas canister).
    pub fn add_explosive(&mut self, solid: u32, kind: ExplosiveKind) -> usize {
        let (hp, energy, _, _) = kind.params();
        let pos = self.solids[solid as usize].aabb.center();
        self.explosives.push(Explosive { solid, kind, pos, hp, max_hp: hp, pressure: 0.0, fuse: None, exploded: false, energy });
        self.explosives.len() - 1
    }

    pub fn add_power_node(&mut self, node: PowerNode) {
        self.power.add(node);
        self.power_dirty = true;
    }

    /// Set a cell (nearest live cell of the piece at `pos`) on fire.
    pub fn ignite_at(&mut self, pos: Vec3) -> Diff {
        let mut out = self.begin();
        if let Some(p) = self.piece_at(pos, None) {
            let s = self.pieces[p as usize].solid as usize;
            if let Some(c) = self.solid_cells(s).filter(|&c| self.cells[c].alive).min_by(|&a, &b| {
                let da = (self.cells[a].aabb.center() - pos).length_squared();
                let db = (self.cells[b].aabb.center() - pos).length_squared();
                da.total_cmp(&db)
            }) {
                let ign = self.solids[s].material.props().ignition_temp;
                if ign.is_finite() {
                    self.cells[c].temp = self.cells[c].temp.max(ign + 50.0);
                }
                self.thermal_idle = false;
                self.check_ignition(c, &mut out);
            }
        }
        out
    }

    /// Wake the thermal pass (call after adding heat from outside the solver).
    pub fn heat_touched(&mut self) {
        self.thermal_idle = false;
    }

    pub(crate) fn check_ignition(&mut self, c: usize, out: &mut Diff) {
        let cell = &self.cells[c];
        let m = self.solids[cell.solid as usize].material;
        if cell.alive && !cell.burning && cell.temp >= m.props().ignition_temp {
            self.cells[c].burning = true;
            self.stats.ignitions += 1;
            out.events.push(DEvent::Ignited { pos: self.cells[c].aabb.center(), material: m });
        }
    }

    pub(crate) fn damage_power_at(&mut self, pos: Vec3, dmg: f32, tol: f32) {
        let ids: Vec<u32> = self
            .power
            .nodes
            .iter()
            .filter(|n| n.alive && (pos - pos.clamp(n.aabb.min, n.aabb.max)).length() <= tol)
            .map(|n| n.id)
            .collect();
        for id in ids {
            if self.power.damage(id, dmg) {
                self.power_dirty = true;
            }
        }
    }

    pub(crate) fn damage_explosives_of(&mut self, solid: u32, dmg: f32, out: &mut Diff) {
        for e in self.explosives.iter_mut().filter(|e| e.solid == solid && !e.exploded) {
            let (_, _, gain, puncture_fuse) = e.kind.params();
            e.hp -= dmg;
            e.pressure += gain * dmg / e.max_hp;
            if e.hp <= 0.0 {
                e.fuse = Some(0.0);
            } else if e.pressure >= 1.0 && e.fuse.is_none() {
                e.fuse = Some(puncture_fuse);
                out.events.push(DEvent::Punctured { pos: e.pos });
            }
        }
    }

    /// Transmission of a blast from `from` to `to` through live pieces
    /// (pieces of `skip_solid` and pieces containing `from` do not occlude).
    pub fn occlusion(&self, from: Vec3, to: Vec3, skip_solid: Option<u32>, candidates: &[u32]) -> f32 {
        let d = to - from;
        let len = d.length();
        if len < 1e-4 {
            return 1.0;
        }
        let ray = Ray::new(from, d / len);
        let mut t = 1.0;
        for &pid in candidates {
            let p = &self.pieces[pid as usize];
            if !p.alive || Some(p.solid) == skip_solid || p.aabb.contains(from) {
                continue;
            }
            if let Some(h) = p.aabb.ray(&ray, len) {
                if h.t_enter > 0.0 && h.t_enter < len - 1e-3 {
                    t *= if self.solids[p.solid as usize].destructible { self.cfg.occlusion_soft } else { self.cfg.occlusion_hard };
                }
            }
        }
        t
    }

    /// Blast at `center` with `energy` joules: 1/r^2 damage + heat on cells
    /// (occluded by solids in between), chain reactions, debris impulses.
    pub fn apply_explosion(&mut self, center: Vec3, energy: f32) -> Diff {
        let mut out = self.begin();
        self.explosion_inner(center, energy, &mut out);
        self.run_fuses(0.0, &mut out);
        self.finalize(&mut out);
        out
    }

    /// The same for a blast somebody else set off and has already announced: walls, lamps and barrels answer it, but it is not
    /// reported a second time. What it sets off in here is.
    pub fn apply_foreign_explosion(&mut self, center: Vec3, energy: f32) -> Diff {
        let mut out = self.apply_explosion(center, energy);
        if let Some(i) = out.events.iter().position(|e| matches!(e, DEvent::Explosion { pos, .. } if *pos == center)) {
            out.events.remove(i);
        }
        out
    }

    pub(crate) fn explosion_inner(&mut self, c: Vec3, energy: f32, out: &mut Diff) {
        self.stats.explosions += 1;
        self.thermal_idle = false;
        let radius = explosion_radius(energy, self.cfg.explosion_min_intensity);
        out.events.push(DEvent::Explosion { pos: c, energy_j: energy, radius });
        let reach = Aabb::from_center_half(c, Vec3::splat(radius));
        let candidates: Vec<u32> =
            (0..self.pieces.len() as u32).filter(|&p| self.pieces[p as usize].alive && self.pieces[p as usize].aabb.intersects(&reach)).collect();
        let r0 = self.cfg.explosion_r0;
        // Cells of candidate solids only.
        let mut solids: Vec<u32> = candidates.iter().map(|&p| self.pieces[p as usize].solid).collect();
        solids.sort_unstable();
        solids.dedup();
        let mut ignite = Vec::new();
        for s in solids {
            for ci in self.solid_cells(s as usize) {
                let cell = self.cells[ci].clone();
                if !cell.alive {
                    continue;
                }
                let near = c.clamp(cell.aabb.min, cell.aabb.max);
                let r = (near - c).length();
                if r > radius {
                    continue;
                }
                let occ = self.occlusion(c, cell.aabb.center(), Some(s), &candidates);
                let i = explosion_intensity(energy, r, r0) * occ;
                let sz = cell.aabb.max - cell.aabb.min;
                let face = (sz.x * sz.y + sz.y * sz.z + sz.x * sz.z) / 3.0;
                let received = i * face;
                // Flash heating of the exposed surface: a temperature jump per J/m^2.
                self.cells[ci].temp += i * self.cfg.explosion_heat_k;
                ignite.push(ci);
                let dir = (cell.aabb.center() - c).normalize_or_zero();
                self.damage_cell(ci, received * self.cfg.explosion_damage_scale, dir, out);
            }
        }
        for ci in ignite {
            self.check_ignition(ci, out);
        }
        // Chain reaction on other explosives.
        let mut chain = Vec::new();
        for (k, e) in self.explosives.iter().enumerate() {
            if !e.exploded {
                let r = (e.pos - c).length();
                if r <= radius {
                    let occ = self.occlusion(c, e.pos, Some(e.solid), &candidates);
                    chain.push((k, explosion_intensity(energy, r, r0) * occ * 0.5));
                }
            }
        }
        for (k, dmg) in chain {
            let s = self.explosives[k].solid;
            self.damage_explosives_of(s, dmg, out);
            // Sympathetic detonation a beat later (reads as a chain, not one blast).
            if let Some(f) = self.explosives[k].fuse.as_mut() {
                *f = f.max(0.15);
            }
        }
        // Power nodes caught in the blast.
        let k = self.cfg.power_blast_factor;
        let ids: Vec<(u32, f32)> = self
            .power
            .nodes
            .iter()
            .filter(|n| n.alive)
            .map(|n| {
                let near = c.clamp(n.aabb.min, n.aabb.max);
                let occ = self.occlusion(c, near, None, &candidates);
                (n.id, explosion_intensity(energy, (near - c).length(), r0) * occ * k)
            })
            .filter(|&(_, d)| d > 1.0)
            .collect();
        for (id, d) in ids {
            if self.power.damage(id, d) {
                self.power_dirty = true;
            }
        }
        // Push debris (live) outward: impulse ~ intensity * area * 0.02 s.
        for d in self.debris.iter_mut().filter(|d| d.alive) {
            let off = d.pos - c;
            let r = off.length();
            if r <= radius {
                let area = 4.0 * d.half.x.max(d.half.z) * d.half.y;
                let j = explosion_intensity(energy, r, r0) * area * 0.02;
                d.impulse((off / r.max(1e-3) + Vec3::Y * 0.6).normalize() * j);
            }
        }
    }

    pub(crate) fn run_fuses(&mut self, dt: f32, out: &mut Diff) {
        for _ in 0..8 {
            let mut boom = None;
            for (k, e) in self.explosives.iter_mut().enumerate() {
                if e.exploded {
                    continue;
                }
                if let Some(f) = e.fuse.as_mut() {
                    *f -= dt;
                    if *f <= 0.0 && boom.is_none() {
                        boom = Some(k);
                    }
                }
            }
            let Some(k) = boom else { break };
            let (solid, pos, energy) = {
                let e = &mut self.explosives[k];
                e.exploded = true;
                (e.solid, e.pos, e.energy)
            };
            for c in self.solid_cells(solid as usize) {
                self.kill_cell(c, Kill::Blown, out);
            }
            self.explosion_inner(pos, energy, out);
        }
    }

    /// Heat + fire over `dt` seconds (exact pair solver: any dt is stable).
    pub fn thermal_substep(&mut self, dt: f32, out: &mut Diff) {
        let amb = self.cfg.ambient_temp;
        // 1) Flames: burning cells hold flame temperature, lick neighbours, lose HP.
        let mut burnt = Vec::new();
        for c in 0..self.cells.len() {
            if !self.cells[c].burning {
                continue;
            }
            let (vol, cap) = {
                let s = self.cells[c].aabb.max - self.cells[c].aabb.min;
                (s.x * s.y * s.z, self.cells[c].cap)
            };
            let mut q = self.cfg.flame_power_per_m3 * vol * dt;
            let need = (cap * (self.cfg.flame_temp - self.cells[c].temp)).max(0.0);
            let self_q = q.min(need) * 0.5;
            self.cells[c].temp += self_q / cap;
            q -= self_q;
            let n: Vec<u32> = self.adj[c].iter().copied().filter(|&n| self.cells[n as usize].alive).collect();
            if !n.is_empty() {
                let each = q / n.len() as f32;
                for nb in n {
                    let nc = &mut self.cells[nb as usize];
                    nc.temp += each / nc.cap;
                }
            }
            let rate = self.cells[c].max_hp / self.cfg.burn_seconds.max(0.1);
            self.cells[c].hp -= rate * dt;
            if self.cells[c].hp <= 0.0 {
                burnt.push(c);
            }
        }
        for c in burnt {
            let pos = self.cells[c].aabb.center();
            let m = self.solids[self.cells[c].solid as usize].material;
            out.events.push(DEvent::BurntOut { pos, material: m });
            self.kill_cell(c, Kill::Burnt, out);
        }
        self.stats.burning = self.cells.iter().filter(|c| c.burning).count() as u64;
        // 2) Conduction between live cells.
        self.conduct(dt);
        // 3) Air cooling (not while burning) + ignition + water quench.
        for c in 0..self.cells.len() {
            let cell = &self.cells[c];
            if !cell.alive || (cell.temp - amb).abs() < 0.05 {
                continue;
            }
            if !cell.burning {
                let t = ambient_exchange(cell.temp, cell.cap, cell.air_g, amb, dt);
                self.cells[c].temp = t;
                self.check_ignition(c, out);
            } else if self.adj[c].iter().any(|&n| self.solids[self.cells[n as usize].solid as usize].material == MaterialId::Water) {
                self.cells[c].burning = false;
                self.cells[c].temp = amb + 20.0;
            }
        }
        // 4) Explosives cook off when hot.
        for k in 0..self.explosives.len() {
            let e = &self.explosives[k];
            if e.exploded {
                continue;
            }
            let t = self.solid_cells(e.solid as usize).map(|c| self.cells[c].temp).fold(amb, f32::max);
            if t > 373.0 {
                let e = &mut self.explosives[k];
                e.pressure += (t - 373.0) / 600.0 * dt;
                if e.pressure >= 1.0 && e.fuse.is_none() {
                    e.fuse = Some(0.5);
                    out.events.push(DEvent::Punctured { pos: e.pos });
                }
            }
        }
    }

    /// Pairwise exact conduction sweep (energy-conserving, unconditionally stable).
    pub fn conduct(&mut self, dt: f32) {
        for l in &self.links {
            let (a, b) = (l.a as usize, l.b as usize);
            let (ca, cb) = (&self.cells[a], &self.cells[b]);
            if !ca.alive || !cb.alive || (ca.temp - cb.temp).abs() < 1e-4 {
                continue;
            }
            let q = pair_exchange(ca.temp, ca.cap, cb.temp, cb.cap, l.g, dt);
            self.cells[a].temp -= q / self.cells[a].cap;
            self.cells[b].temp += q / self.cells[b].cap;
        }
    }

    /// Total thermal energy sum(C*T) in joules (f64), for conservation checks.
    pub fn thermal_energy(&self) -> f64 {
        self.cells.iter().filter(|c| c.alive).map(|c| c.cap as f64 * c.temp as f64).sum()
    }

    fn update_power(&mut self, out: &mut Diff) {
        // Wetness: node touching live water.
        let water: Vec<Aabb> = self.pieces.iter().filter(|p| p.alive && p.material == MaterialId::Water).map(|p| p.aabb).collect();
        for n in self.power.nodes.iter_mut() {
            let wet = water.iter().any(|w| w.intersects(&n.aabb));
            if wet && !n.wet {
                n.wet = true;
            }
        }
        let ch = self.power.recompute();
        for id in ch.shorted {
            let pos = self.power.get(id).map(|n| n.aabb.center()).unwrap_or_default();
            out.events.push(DEvent::Short { node: id, pos });
            self.thermal_idle = false;
            // Sparks heat what is right next to the short (fabric/wood can catch).
            for c in 0..self.cells.len() {
                if self.cells[c].alive && (self.cells[c].aabb.center() - pos).length() < 0.8 {
                    self.cells[c].temp += 400.0;
                    self.check_ignition(c, out);
                }
            }
        }
        for (node, on) in ch.toggled {
            out.events.push(DEvent::Power { node, on });
        }
    }

    pub fn set_switch(&mut self, id: u32, closed: bool) {
        self.power.set_switch(id, closed);
        self.power_dirty = true;
    }
    pub fn cut_power_node(&mut self, id: u32) {
        self.power.cut(id);
        self.power_dirty = true;
    }

    /// Advance everything by `dt`; returns what changed.
    pub fn step(&mut self, dt: f32) -> Diff {
        let mut out = self.begin();
        // Debris against ground + live pieces near it.
        if self.debris.iter().any(|d| d.alive && !d.sleeping) {
            let boxes: Vec<Aabb> = self.pieces.iter().filter(|p| p.alive).map(|p| p.aabb).collect();
            let gy = self.cfg.ground_y;
            let life = self.cfg.debris_life;
            for d in self.debris.iter_mut().filter(|d| d.alive) {
                if d.sleeping {
                    d.age += dt;
                } else {
                    let r = d.radius() + 0.05;
                    let near: Vec<Aabb> = boxes
                        .iter()
                        .filter(|b| d.pos.x + r >= b.min.x && d.pos.x - r <= b.max.x && d.pos.y + r >= b.min.y && d.pos.y - r <= b.max.y && d.pos.z + r >= b.min.z && d.pos.z - r <= b.max.z)
                        .copied()
                        .collect();
                    d.step(dt, gy, &near);
                }
                if d.age > life {
                    d.alive = false;
                }
            }
        } else {
            let life = self.cfg.debris_life;
            for d in self.debris.iter_mut().filter(|d| d.alive) {
                d.age += dt;
                if d.age > life {
                    d.alive = false;
                }
            }
        }
        self.run_fuses(dt, &mut out);
        self.thermal_acc += dt;
        if self.thermal_acc >= self.cfg.thermal_interval {
            let tdt = self.thermal_acc.min(1.0);
            self.thermal_acc = 0.0;
            if !self.thermal_idle {
                self.thermal_substep(tdt, &mut out);
                let amb = self.cfg.ambient_temp;
                self.thermal_idle = !self.cells.iter().any(|c| c.alive && (c.burning || (c.temp - amb).abs() > 0.05));
            }
        }
        if self.power_dirty {
            self.power_dirty = false;
            self.update_power(&mut out);
        }
        self.finalize(&mut out);
        out
    }

    /// Live debris slots (for the client's pooled entities).
    pub fn debris_iter(&self) -> impl Iterator<Item = &Debris> {
        self.debris.iter().filter(|d| d.alive)
    }

    pub fn lamp_kind_powered(&self) -> usize {
        self.power.powered_count(PowerKind::Lamp)
    }
}
