//! B1 (ARMS, wave 5b): 40 mm launcher round flight — gravity + quadratic drag, exact segment tests against the
//! world each sub-step, arming distance, impact detonation when armed, bounce when not (a bounced round never
//! arms: it lies there until the time fuse), time fuse.
//! Also the aim trajectory preview (same integrator, solids only) so the drawn arc is the arc the round flies.
use crate::world::BallisticWorld;
use crate::MAX_SUB_DT;
use co_core::{EntityId, Ray, Vec3, GRAVITY};

/// Launcher round parameters (the client copies them from `co_combat::LauncherSpec`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrenadeParams {
    pub muzzle_velocity: f32,
    pub mass_kg: f32,
    pub drag_k: f32,
    pub arm_m: f32,
    pub fuse_s: f32,
}

/// Normal restitution of an unarmed round bouncing off a surface, and tangential friction keep.
pub const BOUNCE_E: f32 = 0.3;
pub const BOUNCE_KEEP: f32 = 0.6;
/// Below this speed after a bounce the round lies still until its fuse.
pub const REST_SPEED: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetonateCause {
    Impact,
    Fuse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GrenadeEvent {
    /// Unarmed impact: bounced (`body` = hit an actor's hit box: blunt hit, no blast).
    Bounce { pos: Vec3, normal: Vec3, speed: f32, body: Option<EntityId> },
    Detonate { pos: Vec3, normal: Vec3, cause: DetonateCause, body: Option<EntityId> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct GrenadeRound {
    pub id: u32,
    pub shooter: EntityId,
    pub pos: Vec3,
    pub vel: Vec3,
    pub params: GrenadeParams,
    pub age: f32,
    pub travelled: f32,
    pub armed: bool,
    pub resting: bool,
    pub alive: bool,
    pub bounces: u32,
}

impl GrenadeRound {
    pub fn new(id: u32, shooter: EntityId, origin: Vec3, dir: Vec3, params: GrenadeParams) -> Self {
        Self { id, shooter, pos: origin, vel: dir.normalize_or_zero() * params.muzzle_velocity, params, age: 0.0, travelled: 0.0, armed: false, resting: false, alive: true, bounces: 0 }
    }
}

/// First thing the segment `pos -> pos + dir * len` meets: (t, normal, body actor).
fn first_hit<W: BallisticWorld>(world: &W, ray: &Ray, len: f32, exclude: EntityId, bodies: bool) -> Option<(f32, Vec3, Option<EntityId>)> {
    let mut best: Option<(f32, Vec3, Option<EntityId>)> = world.raycast_solids(ray, len).filter(|(_, h)| h.t_enter <= len).map(|(_, h)| (h.t_enter.max(0.0), h.normal_enter, None));
    if bodies {
        let mut buf = Vec::new();
        world.raycast_bodies_into(ray, len, exclude, &mut buf);
        for c in buf {
            if c.hit.t_exit >= 0.0 && c.hit.t_enter <= len && best.is_none_or(|b| c.hit.t_enter < b.0) {
                best = Some((c.hit.t_enter.max(0.0), c.hit.normal_enter, Some(c.actor)));
            }
        }
    }
    best
}

/// Advances the round by `dt`. Events are appended to `out`; a detonation kills the round.
pub fn step_grenade<W: BallisticWorld>(g: &mut GrenadeRound, dt: f32, world: &W, out: &mut Vec<GrenadeEvent>) {
    if !g.alive || dt <= 0.0 {
        return;
    }
    let n = ((dt / MAX_SUB_DT).ceil() as usize).max(1);
    let h = dt / n as f32;
    for _ in 0..n {
        g.age += h;
        if g.age >= g.params.fuse_s {
            g.alive = false;
            out.push(GrenadeEvent::Detonate { pos: g.pos, normal: Vec3::ZERO, cause: DetonateCause::Fuse, body: None });
            return;
        }
        if g.resting {
            continue;
        }
        let speed = g.vel.length();
        g.vel += (GRAVITY - g.params.drag_k * speed * g.vel) * h;
        let speed = g.vel.length();
        if speed < 1e-4 {
            continue;
        }
        let dir = g.vel / speed;
        let len = speed * h;
        let ray = Ray { origin: g.pos, dir };
        match first_hit(world, &ray, len, g.shooter, g.bounces == 0) {
            None => {
                g.pos += dir * len;
                g.travelled += len;
                // The fuze arms only in clean flight from the muzzle: a round that already bounced is a dud
                // until its time fuse (no impact detonation after a ricochet).
                if g.bounces == 0 && g.travelled >= g.params.arm_m {
                    g.armed = true;
                }
            }
            Some((t, normal, body)) => {
                let hit = ray.at(t);
                g.travelled += t;
                if g.bounces == 0 && g.travelled >= g.params.arm_m {
                    g.armed = true;
                }
                if g.armed {
                    g.alive = false;
                    // Detonate just in front of the surface (blast + fragments start on the open side).
                    out.push(GrenadeEvent::Detonate { pos: hit - dir * 0.05, normal, cause: DetonateCause::Impact, body });
                    return;
                }
                // Unarmed: bounce (normal restitution + tangential friction).
                let vn = normal * g.vel.dot(normal);
                let vt = g.vel - vn;
                g.vel = vt * BOUNCE_KEEP - vn * BOUNCE_E;
                g.pos = hit + normal * 0.03;
                g.bounces += 1;
                out.push(GrenadeEvent::Bounce { pos: hit, normal, speed, body });
                if g.vel.length() < REST_SPEED {
                    g.vel = Vec3::ZERO;
                    g.resting = true;
                }
            }
        }
    }
}

/// Aim preview: the arc a round fired now would fly, sampled every `sample_s` (solids only, no bodies).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Preview {
    pub points: Vec<Vec3>,
    /// First surface met: (point, normal).
    pub impact: Option<(Vec3, Vec3)>,
    pub flight_s: f32,
    /// Horizontal distance muzzle -> impact (or -> last point).
    pub range_m: f32,
    /// The round would be armed when it lands (false = it bounces, then the time fuse).
    pub armed_at_impact: bool,
}

/// `h` = integration step (the client uses 1/30 s to bound the per-frame ray cost; the flown round uses 1/120 s).
pub fn preview<W: BallisticWorld>(params: &GrenadeParams, origin: Vec3, dir: Vec3, world: &W, max_s: f32, sample_s: f32, h: f32) -> Preview {
    let mut pv = Preview { points: vec![origin], ..Default::default() };
    let mut pos = origin;
    let mut vel = dir.normalize_or_zero() * params.muzzle_velocity;
    let h = h.max(1e-3);
    let mut t = 0.0;
    let mut next_sample = sample_s;
    let mut travelled = 0.0;
    while t < max_s.min(params.fuse_s) {
        let speed = vel.length();
        vel += (GRAVITY - params.drag_k * speed * vel) * h;
        let speed = vel.length().max(1e-4);
        let d = vel / speed;
        let len = speed * h;
        let ray = Ray { origin: pos, dir: d };
        t += h;
        if let Some((tt, n, _)) = first_hit(world, &ray, len, EntityId(u32::MAX), false) {
            pos = ray.at(tt);
            travelled += tt;
            pv.points.push(pos);
            pv.impact = Some((pos, n));
            pv.armed_at_impact = travelled >= params.arm_m;
            break;
        }
        pos += d * len;
        travelled += len;
        if t >= next_sample {
            pv.points.push(pos);
            next_sample += sample_s;
        }
    }
    pv.flight_s = t;
    let last = *pv.points.last().unwrap_or(&origin);
    pv.range_m = Vec3::new(last.x - origin.x, 0.0, last.z - origin.z).length();
    pv
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockWorld;
    use co_core::MaterialId;

    pub const P: GrenadeParams = GrenadeParams { muzzle_velocity: 76.0, mass_kg: 0.23, drag_k: 0.0009, arm_m: 8.0, fuse_s: 9.0 };

    fn ground() -> MockWorld {
        MockWorld::default().solid(Vec3::new(0.0, -0.5, -200.0), Vec3::new(400.0, 1.0, 800.0), MaterialId::Dirt)
    }

    #[test]
    fn arc_detonates_on_armed_impact_and_matches_preview() {
        let w = ground();
        let dir = Vec3::new(0.0, 15f32.to_radians().sin(), -15f32.to_radians().cos());
        let origin = Vec3::new(0.0, 1.4, 0.0);
        let pv = preview(&P, origin, dir, &w, 9.0, 0.05, MAX_SUB_DT);
        let coarse = preview(&P, origin, dir, &w, 9.0, 0.1, 1.0 / 30.0);
        let mut g = GrenadeRound::new(1, EntityId(1), origin, dir, P);
        let mut ev = Vec::new();
        let mut frames = 0;
        while g.alive && frames < 400 {
            step_grenade(&mut g, 1.0 / 60.0, &w, &mut ev);
            frames += 1;
        }
        let Some(GrenadeEvent::Detonate { pos, cause, .. }) = ev.last().copied() else { panic!("{ev:?}") };
        assert_eq!(cause, DetonateCause::Impact);
        let (ip, _) = pv.impact.expect("preview lands");
        println!("15 deg: preview range {:.1} m flight {:.2} s; flown impact z {:.1}", pv.range_m, pv.flight_s, pos.z);
        assert!(pv.armed_at_impact);
        assert!(ip.distance(pos) < 1.0, "preview {ip:?} vs flown {pos:?}");
        // The client's coarse (1/30 s) preview lands within 2 % of the range.
        let (cp, _) = coarse.impact.expect("coarse lands");
        println!("coarse preview impact error {:.2} m", cp.distance(pos));
        assert!(cp.distance(pos) < 0.02 * pv.range_m);
        // Gravity + drag: shorter than the vacuum range v^2 sin(2a)/g.
        let vac = 76.0f32.powi(2) * 30f32.to_radians().sin() / 9.81;
        assert!(pv.range_m < vac && pv.range_m > 0.6 * vac, "{} vs vacuum {vac}", pv.range_m);
    }

    #[test]
    fn unarmed_round_bounces_then_fuse() {
        // A wall 4 m ahead: inside the arming distance -> bounce, then the time fuse.
        let w = ground().solid(Vec3::new(0.0, 1.5, -4.5), Vec3::new(6.0, 3.0, 1.0), MaterialId::Concrete);
        let mut g = GrenadeRound::new(1, EntityId(1), Vec3::new(0.0, 1.4, 0.0), -Vec3::Z, P);
        let mut ev = Vec::new();
        let mut frames = 0;
        while g.alive && frames < 600 {
            step_grenade(&mut g, 1.0 / 60.0, &w, &mut ev);
            frames += 1;
        }
        assert!(matches!(ev.first(), Some(GrenadeEvent::Bounce { .. })), "{ev:?}");
        assert!(matches!(ev.last(), Some(GrenadeEvent::Detonate { cause: DetonateCause::Fuse, .. })), "{ev:?}");
        assert!((g.age - P.fuse_s).abs() < 0.05, "age {} {ev:?}", g.age);
    }

    #[test]
    fn deterministic() {
        let w = ground();
        let run = || {
            let mut g = GrenadeRound::new(1, EntityId(1), Vec3::new(0.0, 1.4, 0.0), Vec3::new(0.1, 0.3, -1.0), P);
            let mut ev = Vec::new();
            for _ in 0..300 {
                step_grenade(&mut g, 1.0 / 60.0, &w, &mut ev);
            }
            ev
        };
        assert_eq!(run(), run());
    }
}
