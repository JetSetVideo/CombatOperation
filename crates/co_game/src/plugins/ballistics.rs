//! BALLISTICS lane (client side). Every projectile is tracked: spawned from
//! `ShotFired`, stepped each frame with gravity + drag, tested against world
//! solids (penetration by energy vs material resistance x thickness, ricochet at
//! grazing angles) and actor hit boxes. Emits Impact / Penetration / Ricochet /
//! BodyHit / NearMiss. Wave 1 swaps the maths for `co_ballistics`.
use crate::state::*;
use bevy::prelude::*;
use co_core::{geom, Caliber, EntityId, GameEvent, MaterialId, Ray, Rng};

pub struct BallisticsPlugin;

impl Plugin for BallisticsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Projectiles>().insert_resource(BalRng(Rng::new(7))).add_systems(Update, (spawn_from_shots, step_projectiles, draw_tracers).chain().in_set(CoSet::Ballistics));
    }
}

#[derive(Resource)]
struct BalRng(Rng);

#[derive(Clone, Debug)]
pub struct Projectile {
    pub id: u32,
    pub shooter: EntityId,
    pub caliber: Caliber,
    pub pos: Vec3,
    pub vel: Vec3,
    pub mass: f32,
    pub area_mm2: f32,
    pub age: f32,
    pub alive: bool,
    pub trail: Vec<Vec3>,
    pub hits: u32,
    pub near_missed: Vec<EntityId>,
}

impl Projectile {
    pub fn energy(&self) -> f32 {
        0.5 * self.mass * self.vel.length_squared()
    }
    fn set_energy(&mut self, e: f32) {
        let v = (2.0 * e.max(0.0) / self.mass).sqrt();
        self.vel = self.vel.normalize_or_zero() * v;
    }
}

#[derive(Resource, Default)]
pub struct Projectiles {
    pub list: Vec<Projectile>,
    pub next_id: u32,
    pub total_fired: u64,
}

fn spawn_from_shots(mut ev: EventReader<SimEvent>, mut pj: ResMut<Projectiles>, mut rng: ResMut<BalRng>) {
    for e in ev.read() {
        if let GameEvent::ShotFired { shooter, origin, dir, caliber, .. } = e.0 {
            let p = caliber.props();
            for k in 0..p.pellets {
                let mut d = dir;
                if p.pellets > 1 {
                    d = (dir + Vec3::new(rng.0.gauss(), rng.0.gauss(), rng.0.gauss()) * 0.025).normalize();
                }
                let id = pj.next_id;
                pj.next_id += 1;
                pj.total_fired += 1;
                let _ = k;
                pj.list.push(Projectile { id, shooter, caliber, pos: origin, vel: d * p.muzzle_velocity, mass: p.mass, area_mm2: p.frontal_area_mm2(), age: 0.0, alive: true, trail: vec![origin], hits: 0, near_missed: vec![] });
            }
        }
    }
}

/// Damage a projectile delivers for a given energy dump into a body part.
pub fn wound_damage(energy_j: f32) -> f32 {
    12.0 + energy_j.max(0.0).sqrt() * 0.9
}

enum Hit {
    World(usize, co_core::RayHit),
    Body(Entity, EntityId, co_core::BodyPart, co_core::RayHit),
}

#[allow(clippy::too_many_arguments)]
fn step_projectiles(
    time: Res<Time>,
    mut pj: ResMut<Projectiles>,
    solids: Res<WorldSolids>,
    actors: Query<(Entity, &Actor, &HitboxSet, &Health)>,
    mut out: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    let dt = time.delta_secs().min(0.05);
    let mut evs = Vec::new();
    for p in pj.list.iter_mut().filter(|p| p.alive) {
        let props = p.caliber.props();
        let mut remaining = dt;
        let mut guard = 0;
        while remaining > 0.0 && p.alive && guard < 8 {
            guard += 1;
            let step_dt = remaining;
            let v = p.vel;
            let speed = v.length();
            if speed < 1.0 {
                p.alive = false;
                break;
            }
            let seg = v * step_dt;
            let seg_len = seg.length();
            let ray = Ray::new(p.pos, seg);
            // Earliest hit among world solids and actor hit boxes.
            let mut best: Option<(f32, Hit)> = None;
            if let Some((i, h)) = solids.raycast(&ray, seg_len) {
                best = Some((h.t_enter.max(0.0), Hit::World(i, h)));
            }
            for (e, actor, hb, hp) in &actors {
                if actor.id == p.shooter || !hp.alive {
                    continue;
                }
                for (part, cap) in &hb.parts {
                    if let Some(h) = cap.ray(&ray, seg_len) {
                        let t = h.t_enter.max(0.0);
                        // Prefer the vital inner part when it lies on the same path.
                        let better = match &best {
                            None => true,
                            Some((bt, Hit::Body(be, _, bp, _))) if *be == e => (*part == co_core::BodyPart::Heart && matches!(bp, co_core::BodyPart::Chest | co_core::BodyPart::UpperBack)) || t < *bt - 0.02,
                            Some((bt, _)) => t < *bt,
                        };
                        if better && t <= seg_len {
                            best = Some((t, Hit::Body(e, actor.id, *part, h)));
                        }
                    }
                }
                // Near miss: closest approach of this segment to the head.
                if !p.near_missed.contains(&actor.id) {
                    if let Some((_, c)) = hb.parts.iter().find(|(bp, _)| *bp == co_core::BodyPart::Head) {
                        let hc = (c.a + c.b) * 0.5;
                        let tt = ((hc - p.pos).dot(ray.dir)).clamp(0.0, seg_len);
                        let d = ray.at(tt).distance(hc);
                        if d < 2.0 && d > 0.15 {
                            p.near_missed.push(actor.id);
                            evs.push(GameEvent::NearMiss { victim: actor.id, shooter: p.shooter, distance: d, pos: ray.at(tt) });
                        }
                    }
                }
            }
            match best {
                None => {
                    p.pos += seg;
                    let drag = -props.drag_k * speed * v;
                    p.vel += (co_core::GRAVITY + drag) * step_dt;
                    remaining = 0.0;
                }
                Some((t, hit)) => {
                    let frac = (t / seg_len).clamp(0.0, 1.0);
                    remaining -= step_dt * frac;
                    let entry = ray.at(t);
                    p.trail.push(entry);
                    p.hits += 1;
                    let e_in = p.energy();
                    match hit {
                        Hit::World(i, h) => {
                            let s = &solids.solids[i];
                            let m = s.material.props();
                            let inc = geom::incidence_angle(ray.dir, h.normal_enter).to_degrees();
                            // Thickness along the path through the whole solid.
                            let full = s.aabb.ray(&Ray::new(entry - ray.dir * 0.001, ray.dir), 1e4).map(|hh| hh.thickness()).unwrap_or(0.0);
                            let cost = full * m.penetration_resistance * p.area_mm2;
                            evs.push(GameEvent::Impact { projectile: p.id, pos: entry, normal: h.normal_enter, material: s.material, energy_j: e_in });
                            if inc > m.ricochet_angle_deg && m.penetration_resistance > 100.0 {
                                let nd = geom::reflect(ray.dir, h.normal_enter);
                                p.pos = entry + nd * 0.01;
                                p.vel = nd * speed;
                                p.set_energy(e_in * 0.45);
                                evs.push(GameEvent::Ricochet { projectile: p.id, pos: entry, new_dir: nd });
                            } else if cost < e_in && s.material != MaterialId::Water {
                                let exit = entry + ray.dir * (full + 0.002);
                                p.pos = exit;
                                p.set_energy(e_in - cost);
                                // Exit deflection grows with incidence (yaw on exit).
                                let dev = (inc / 90.0) * 0.05;
                                p.vel = (p.vel.normalize() + h.normal_exit * -dev).normalize() * p.vel.length();
                                p.trail.push(exit);
                                evs.push(GameEvent::Penetration { projectile: p.id, entry, exit, material: s.material, energy_left_j: p.energy() });
                            } else {
                                p.alive = false;
                            }
                        }
                        Hit::Body(_e, victim, part, h) => {
                            let flesh = co_core::MaterialId::Flesh.props();
                            let cost = h.thickness().max(0.05) * flesh.penetration_resistance * p.area_mm2 * 3.0;
                            let delivered = cost.min(e_in);
                            let dmg = wound_damage(delivered) * part.damage_multiplier();
                            evs.push(GameEvent::BodyHit { victim, shooter: p.shooter, part, pos: entry, dir: ray.dir, damage: dmg, energy_j: delivered });
                            if e_in > cost * 1.2 {
                                p.pos = ray.at(h.t_exit) + ray.dir * 0.01;
                                p.set_energy(e_in - cost);
                                // Over-penetrated: stop testing this victim this step.
                                remaining = 0.0;
                                p.pos += p.vel * 0.0;
                            } else {
                                p.alive = false;
                            }
                        }
                    }
                }
            }
        }
        p.age += dt;
        if p.age > 4.0 || p.energy() < 3.0 || p.pos.y < -5.0 {
            p.alive = false;
        }
        if p.trail.last().map_or(true, |l| l.distance(p.pos) > 0.5) {
            p.trail.push(p.pos);
        }
    }
    for e in evs {
        out.write(SimEvent(e));
    }
    tel.set("projectiles_live", pj.list.iter().filter(|p| p.alive).count() as f64);
    tel.set("projectiles_fired", pj.total_fired as f64);
    // Keep dead projectiles a moment for tracers, then drop them.
    pj.list.retain(|p| p.alive || p.age < 0.25);
    for p in pj.list.iter_mut().filter(|p| !p.alive) {
        p.age += dt;
    }
}

fn draw_tracers(pj: Res<Projectiles>, mut gizmos: Gizmos) {
    for p in &pj.list {
        let n = p.trail.len();
        let start = n.saturating_sub(6);
        let pts: Vec<Vec3> = p.trail[start..].iter().copied().chain(std::iter::once(p.pos)).collect();
        for w in pts.windows(2) {
            gizmos.line(w[0], w[1], Color::srgba(1.0, 0.85, 0.3, if p.alive { 0.9 } else { 0.4 }));
        }
    }
}
