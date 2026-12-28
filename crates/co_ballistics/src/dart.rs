//! Sleep dart in flight (wave 6 ARMS, E6): 3 g, 100 m/s, useful to about 20 m. It stops at the first thing it meets; a vest,
//! plate or helmet stops it without effect. It is not a `Projectile`: it never penetrates, cracks or makes a `BodyHit`.
use crate::world::BallisticWorld;
use crate::MAX_SUB_DT;
use co_core::{BodyPart, EntityId, Ray, Vec3, GRAVITY};

pub const DART_V: f32 = 100.0;
pub const DART_DRAG_K: f32 = 0.004;
pub const DART_LIFE_S: f32 = 1.2;

#[derive(Clone, Debug, PartialEq)]
pub struct Dart {
    pub shooter: EntityId,
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DartHit {
    Body { victim: EntityId, part: BodyPart, pos: Vec3, dir: Vec3, armoured: bool },
    Solid { pos: Vec3, normal: Vec3 },
}

impl Dart {
    pub fn new(shooter: EntityId, origin: Vec3, dir: Vec3) -> Self {
        Self { shooter, pos: origin, vel: dir.normalize_or_zero() * DART_V, age: 0.0, alive: true }
    }

    pub fn step<W: BallisticWorld>(&mut self, dt: f32, world: &W) -> Option<DartHit> {
        let n = ((dt / MAX_SUB_DT).ceil() as usize).max(1);
        let h = dt / n as f32;
        let mut bodies = Vec::new();
        for _ in 0..n {
            self.age += h;
            self.alive &= self.age < DART_LIFE_S;
            if !self.alive || dt <= 0.0 {
                return None;
            }
            self.vel += (GRAVITY - DART_DRAG_K * self.vel.length() * self.vel) * h;
            let (len, dir) = (self.vel.length() * h, self.vel.normalize_or(Vec3::NEG_Y));
            let ray = Ray { origin: self.pos, dir };
            let wall = world.raycast_solids(&ray, len).map(|(_, r)| (r.t_enter.max(0.0), r.normal_enter));
            bodies.clear();
            world.raycast_bodies_into(&ray, len, self.shooter, &mut bodies);
            let man = bodies.iter().filter(|c| c.hit.t_exit >= 0.0).min_by(|a, b| a.hit.t_enter.total_cmp(&b.hit.t_enter));
            if let Some(c) = man.filter(|c| wall.is_none_or(|w| c.hit.t_enter < w.0)) {
                self.alive = false;
                self.pos = ray.at(c.hit.t_enter.max(0.0));
                return Some(DartHit::Body { victim: c.actor, part: c.part, pos: self.pos, dir, armoured: c.armour.is_some() });
            }
            if let Some((t, normal)) = wall {
                self.alive = false;
                self.pos = ray.at(t);
                return Some(DartHit::Solid { pos: self.pos, normal });
            }
            self.pos = ray.at(len);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockWorld;
    use co_core::MaterialId;

    fn fly(w: &MockWorld, aim_y: f32) -> (Option<DartHit>, f32) {
        let from = Vec3::new(0.0, 1.42, 0.0);
        let mut d = Dart::new(EntityId(1), from, Vec3::new(0.0, aim_y, -20.0) - from);
        for _ in 0..90 {
            if let Some(h) = d.step(1.0 / 60.0, w) {
                return (Some(h), d.age);
            }
        }
        (None, d.age)
    }

    #[test]
    fn twenty_metres_and_what_stops_it() {
        let man = |vest| MockWorld::default().actor(EntityId(9), Vec3::new(0.0, 0.0, -20.0), vest, false);
        let (hit, t) = fly(&man(false), 1.3);
        let Some(DartHit::Body { victim, armoured, pos, .. }) = hit else { panic!("{hit:?}") };
        println!("20 m in {t:.3} s, drop {:.2} m", 1.3 - pos.y);
        assert!(victim == EntityId(9) && !armoured && (1.3 - pos.y) < 0.35);
        assert!(matches!(fly(&man(true), 1.3).0, Some(DartHit::Body { armoured: true, .. })), "vest");
        let walled = man(false).solid(Vec3::new(0.0, 1.0, -10.0), Vec3::new(4.0, 4.0, 0.02), MaterialId::Plywood);
        assert!(matches!(fly(&walled, 1.3).0, Some(DartHit::Solid { .. })), "a dart penetrates nothing");
    }
}
