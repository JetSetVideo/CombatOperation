//! Debris particles: small boxes approximated by a sphere for contacts, with
//! restitution (bounce), Coulomb-style friction and sleeping.
use co_core::{Aabb, MaterialId, Quat, Vec3, GRAVITY};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Debris {
    /// Slot id in the world's debris pool (stable while alive).
    pub id: u32,
    pub pos: Vec3,
    pub vel: Vec3,
    pub half: Vec3,
    pub rot: Quat,
    /// Angular velocity (rad/s, world axes).
    pub spin: Vec3,
    pub material: MaterialId,
    /// 0..1 bounce (material elasticity).
    pub restitution: f32,
    /// 0..1 tangential loss per contact.
    pub friction: f32,
    pub sleeping: bool,
    pub still_time: f32,
    pub age: f32,
    pub alive: bool,
    /// Charred by fire (render darker).
    pub charred: bool,
}

pub const SLEEP_SPEED: f32 = 0.18;
pub const SLEEP_AFTER: f32 = 0.35;
pub const MAX_SPEED: f32 = 60.0;

impl Debris {
    pub fn new(pos: Vec3, vel: Vec3, half: Vec3, material: MaterialId) -> Self {
        let p = material.props();
        let friction = match material {
            MaterialId::Glass | MaterialId::SheetMetal | MaterialId::Steel | MaterialId::Ice => 0.25,
            MaterialId::Fabric | MaterialId::Rubber => 0.8,
            _ => 0.5,
        };
        Self {
            id: u32::MAX,
            pos,
            vel,
            half,
            rot: Quat::IDENTITY,
            spin: Vec3::ZERO,
            material,
            restitution: p.elasticity.clamp(0.0, 0.95),
            friction,
            sleeping: false,
            still_time: 0.0,
            age: 0.0,
            alive: true,
            charred: false,
        }
    }
    pub fn radius(&self) -> f32 {
        (self.half.x + self.half.y + self.half.z) / 3.0
    }
    pub fn wake(&mut self) {
        self.sleeping = false;
        self.still_time = 0.0;
    }
    pub fn mass(&self) -> f32 {
        let v = 8.0 * self.half.x * self.half.y * self.half.z;
        (v * self.material.props().density).max(0.01)
    }

    /// Resolve a contact against an outward normal `n` with penetration `depth`.
    fn contact(&mut self, n: Vec3, depth: f32) -> bool {
        self.pos += n * depth;
        let vn = self.vel.dot(n);
        if vn < 0.0 {
            let vt = self.vel - n * vn;
            let jn = -(1.0 + self.restitution) * vn;
            // Kill tiny bounces so resting contact settles instead of jittering.
            let new_vn = if -vn < 0.6 { 0.0 } else { -vn * self.restitution };
            let vt_len = vt.length();
            let vt_new = if vt_len > 1e-6 {
                let drop = self.friction * jn;
                vt * ((vt_len - drop).max(0.0) / vt_len)
            } else {
                Vec3::ZERO
            };
            self.vel = vt_new + n * new_vn;
            self.spin *= 1.0 - self.friction * 0.5;
            return true;
        }
        depth > 0.0
    }

    /// One integration step against the ground plane and live solid boxes.
    pub fn step(&mut self, dt: f32, ground_y: f32, solids: &[Aabb]) {
        if !self.alive {
            return;
        }
        self.age += dt;
        if self.sleeping {
            return;
        }
        self.vel += GRAVITY * dt;
        self.vel = self.vel.clamp_length_max(MAX_SPEED);
        self.pos += self.vel * dt;
        let ang = self.spin.length();
        if ang > 1e-5 {
            self.rot = (Quat::from_axis_angle(self.spin / ang, ang * dt) * self.rot).normalize();
        }
        let r = self.radius();
        let mut touching = false;
        if self.pos.y - r < ground_y {
            touching |= self.contact(Vec3::Y, ground_y - (self.pos.y - r));
        }
        for b in solids {
            let c = self.pos.clamp(b.min, b.max);
            let d = self.pos - c;
            let dist2 = d.length_squared();
            if dist2 >= r * r {
                continue;
            }
            let (n, depth) = if dist2 > 1e-10 {
                let dist = dist2.sqrt();
                (d / dist, r - dist)
            } else {
                // Centre inside the box: push out along the axis of least penetration.
                let to_min = self.pos - b.min;
                let to_max = b.max - self.pos;
                let mut best = (Vec3::Y, to_max.y + r);
                for (n, v) in [
                    (Vec3::X, to_max.x),
                    (-Vec3::X, to_min.x),
                    (Vec3::Y, to_max.y),
                    (-Vec3::Y, to_min.y),
                    (Vec3::Z, to_max.z),
                    (-Vec3::Z, to_min.z),
                ] {
                    if v + r < best.1 {
                        best = (n, v + r);
                    }
                }
                best
            };
            touching |= self.contact(n, depth);
        }
        if touching && self.vel.length() < SLEEP_SPEED {
            self.still_time += dt;
            if self.still_time >= SLEEP_AFTER {
                self.sleeping = true;
                self.vel = Vec3::ZERO;
                self.spin = Vec3::ZERO;
            }
        } else {
            self.still_time = 0.0;
        }
    }

    /// Kick from an explosion or impact (impulse in N*s).
    pub fn impulse(&mut self, j: Vec3) {
        let m = self.mass();
        self.vel = (self.vel + j / m).clamp_length_max(MAX_SPEED);
        self.wake();
    }
}
