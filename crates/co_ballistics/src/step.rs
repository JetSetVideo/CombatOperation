//! The integrator: advances one projectile by `dt` through a `BallisticWorld`.
use crate::body::traverse_body;
use crate::projectile::{Projectile, ProjectileKind};
use crate::solid::{penetrate, Outcome};
use crate::world::{BallisticWorld, BodyCandidate, NearCandidate, SolidRef};
use crate::{MAX_INTERACTIONS_PER_SUBSTEP, MAX_SUB_DT, MIN_ENERGY_J, NEAR_MISS_RADIUS};
use co_core::{BodyPart, EntityId, MaterialId, Ray, Rng, Vec3, GRAVITY};

#[derive(Clone, Debug, PartialEq)]
pub enum BallisticEvent {
    /// Met a surface (solid or body). `energy_j` = energy on arrival.
    Impact { pos: Vec3, normal: Vec3, material: MaterialId, energy_j: f32, solid: Option<SolidRef> },
    /// Went through a solid.
    Penetration { entry: Vec3, exit: Vec3, material: MaterialId, energy_in_j: f32, energy_left_j: f32, solid: Option<SolidRef> },
    Ricochet { pos: Vec3, new_dir: Vec3, material: MaterialId, energy_left_j: f32, solid: Option<SolidRef> },
    /// Embedded in a solid.
    Stopped { pos: Vec3, material: MaterialId, solid: Option<SolidRef> },
    BodyHit {
        victim: EntityId,
        part: BodyPart,
        pos: Vec3,
        dir: Vec3,
        damage: f32,
        /// Energy delivered to tissue (J).
        energy_j: f32,
        armour_j: f32,
        armour_stopped: bool,
        /// Exit point on over-penetration.
        exit: Option<Vec3>,
    },
    NearMiss { victim: EntityId, distance: f32, pos: Vec3, supersonic: bool },
    /// Supersonic crack heard where the round passed an actor.
    Crack { pos: Vec3, loudness: f32 },
    /// Secondary projectile (spall). The caller assigns its id and tracks it.
    Spall { fragment: Projectile },
    /// Ran out of energy / lifetime in flight.
    Expired { pos: Vec3 },
}

/// Convenience wrapper (allocates the event list).
pub fn step<W: BallisticWorld>(p: &mut Projectile, dt: f32, world: &W, rng: &mut Rng) -> Vec<BallisticEvent> {
    let mut out = Vec::new();
    step_into(p, dt, world, rng, &mut out);
    out
}

fn gauss3(r: &mut Rng) -> Vec3 {
    Vec3::new(r.gauss(), r.gauss(), r.gauss())
}

/// Spall: glass and sheet metal (and steel plate) throw low-energy fragments on the
/// exit side. Total fragment energy <= half the energy the solid absorbed.
fn spall(p: &Projectile, m: MaterialId, exit: Vec3, dir: Vec3, absorbed_j: f32, rng: &mut Rng, out: &mut Vec<BallisticEvent>) {
    if matches!(p.kind, ProjectileKind::Fragment(_)) {
        return;
    }
    let (count, mass) = match m {
        MaterialId::Glass => (4, 0.0006),
        MaterialId::SheetMetal => (3, 0.0010),
        MaterialId::Steel => (2, 0.0015),
        _ => return,
    };
    let budget = 0.5 * absorbed_j;
    if budget < MIN_ENERGY_J * 2.0 * count as f32 {
        return;
    }
    let base = (p.speed() * 0.4).max(40.0);
    let mut frags: [(Vec3, f32); 4] = [(Vec3::ZERO, 0.0); 4];
    let mut total = 0.0;
    for f in frags.iter_mut().take(count) {
        let d = (dir + gauss3(rng) * 0.3).normalize_or_zero();
        let v = base * rng.range(0.6, 1.0);
        *f = (d, v);
        total += 0.5 * mass * v * v;
    }
    let scale = if total > budget { (budget / total).sqrt() } else { 1.0 };
    for &(d, v) in frags.iter().take(count) {
        let pos = exit + d * 0.005;
        let seed = rng.next_u64();
        out.push(BallisticEvent::Spall { fragment: Projectile::fragment(p, m, pos, d * v * scale, mass, seed) });
    }
}

fn near_misses<W: BallisticWorld>(p: &mut Projectile, a: Vec3, b: Vec3, world: &W, buf: &mut Vec<NearCandidate>, out: &mut Vec<BallisticEvent>) {
    if matches!(p.kind, ProjectileKind::Fragment(_)) {
        return;
    }
    buf.clear();
    world.near_actors(a, b, NEAR_MISS_RADIUS, p.shooter, buf);
    for c in buf.iter() {
        if p.whizzed.contains(c.actor) || p.hit_actors.contains(c.actor) {
            continue;
        }
        p.whizzed.insert(c.actor);
        let sup = p.supersonic();
        out.push(BallisticEvent::NearMiss { victim: c.actor, distance: c.distance, pos: c.pos, supersonic: sup });
        if sup {
            out.push(BallisticEvent::Crack { pos: c.pos, loudness: 0.5 * p.caliber.props().loudness });
        }
    }
}

/// Advances `p` by `dt` seconds. Semi-implicit Euler (v first, then x with the new v)
/// in sub-steps of at most `MAX_SUB_DT`; each sub-step segment is ray-tested exactly
/// against solids and bodies, and every interaction consumes the matching share of
/// the sub-step time so the round keeps flying after a pass/ricochet.
pub fn step_into<W: BallisticWorld>(p: &mut Projectile, dt: f32, world: &W, rng: &mut Rng, out: &mut Vec<BallisticEvent>) {
    if !p.alive || dt <= 0.0 {
        return;
    }
    let n = ((dt / MAX_SUB_DT).ceil() as usize).max(1);
    let h = dt / n as f32;
    let mut near_buf: Vec<NearCandidate> = Vec::new();
    // Reused for every segment of this call; allocates only if a capsule is actually pierced.
    let mut bodies: Vec<BodyCandidate> = Vec::new();
    for _ in 0..n {
        if !p.alive {
            break;
        }
        let speed = p.speed();
        let acc = GRAVITY - p.drag_eff() * speed * p.vel;
        p.vel += acc * h;
        let mut t_left = h;
        let mut guard = 0;
        while t_left > 1e-7 && p.alive && guard < MAX_INTERACTIONS_PER_SUBSTEP {
            guard += 1;
            let speed = p.speed();
            if speed < 1e-3 {
                p.alive = false;
                break;
            }
            let dir = p.vel / speed;
            let len = speed * t_left;
            let ray = Ray { origin: p.pos, dir };
            let solid = world.raycast_solids(&ray, len).filter(|(_, h)| h.t_enter <= len);
            bodies.clear();
            world.raycast_bodies_into(&ray, len, p.shooter, &mut bodies);
            bodies.retain(|c| !p.hit_actors.contains(c.actor) && c.hit.t_exit >= 0.0 && c.hit.t_enter <= len);
            let first_body = bodies.iter().min_by(|a, b| a.hit.t_enter.total_cmp(&b.hit.t_enter)).copied();
            let solid_t = solid.map(|(_, h)| h.t_enter.max(0.0)).unwrap_or(f32::INFINITY);
            let body_t = first_body.map(|c| c.hit.t_enter.max(0.0)).unwrap_or(f32::INFINITY);
            let t_first = solid_t.min(body_t).min(len);
            near_misses(p, p.pos, ray.at(t_first), world, &mut near_buf, out);
            if solid.is_none() && first_body.is_none() {
                p.pos += dir * len;
                p.travelled += len;
                break;
            }
            p.pos = ray.at(t_first);
            p.travelled += t_first;
            t_left -= t_first / speed;
            p.interactions = p.interactions.saturating_add(1);
            if body_t <= solid_t {
                let fb = first_body.expect("body first");
                bodies.retain(|c| c.actor == fb.actor);
                let res = traverse_body(p, &ray, &bodies);
                let mat = if res.armour_j > 0.0 { MaterialId::Kevlar } else { MaterialId::Flesh };
                out.push(BallisticEvent::Impact { pos: res.entry, normal: fb.hit.normal_enter, material: mat, energy_j: res.energy_in, solid: None });
                out.push(BallisticEvent::BodyHit {
                    victim: fb.actor,
                    part: res.part,
                    pos: res.entry,
                    dir,
                    damage: res.damage,
                    energy_j: res.tissue_j,
                    armour_j: res.armour_j,
                    armour_stopped: res.armour_stopped,
                    exit: res.exit,
                });
                p.hit_actors.insert(fb.actor);
                p.deform = res.deform_after;
                match res.exit {
                    Some(x) => {
                        p.set_energy(res.energy_out);
                        p.pos = x + dir * 0.001;
                        p.travelled += res.path_m;
                        t_left -= res.path_m / speed;
                    }
                    None => p.alive = false,
                }
            } else {
                let (sref, hit) = solid.expect("solid first");
                let path = (hit.t_exit - hit.t_enter.max(0.0)).max(0.0);
                let roll = p.rng.f32();
                let scatter = gauss3(&mut p.rng);
                let r = penetrate(p, dir, hit.normal_enter, hit.normal_exit, path, sref.material, roll, scatter);
                let entry = p.pos;
                out.push(BallisticEvent::Impact { pos: entry, normal: hit.normal_enter, material: sref.material, energy_j: r.energy_in, solid: Some(sref) });
                p.deform = r.deform_after;
                match r.outcome {
                    Outcome::Pass => {
                        let exit = ray.at(hit.t_exit);
                        out.push(BallisticEvent::Penetration {
                            entry,
                            exit,
                            material: sref.material,
                            energy_in_j: r.energy_in,
                            energy_left_j: r.energy_out,
                            solid: Some(sref),
                        });
                        spall(p, sref.material, exit, r.dir_out, r.cost_j, rng, out);
                        p.set_energy(r.energy_out);
                        p.set_dir(r.dir_out);
                        p.pos = exit + r.dir_out * 0.001;
                        p.travelled += path;
                        t_left -= path / speed;
                    }
                    Outcome::Ricochet => {
                        p.set_energy(r.energy_out);
                        p.set_dir(r.dir_out);
                        p.pos = entry + r.dir_out * 0.002;
                        out.push(BallisticEvent::Ricochet { pos: entry, new_dir: r.dir_out, material: sref.material, energy_left_j: r.energy_out, solid: Some(sref) });
                    }
                    Outcome::Stop => {
                        p.alive = false;
                        out.push(BallisticEvent::Stopped { pos: entry, material: sref.material, solid: Some(sref) });
                    }
                }
            }
        }
        p.age += h;
        if p.alive && (p.energy() < MIN_ENERGY_J || p.age > p.max_age || p.pos.y < -100.0) {
            p.alive = false;
            out.push(BallisticEvent::Expired { pos: p.pos });
        }
    }
}
