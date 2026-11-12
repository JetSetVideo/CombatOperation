//! In-memory world for tests, the penetration table and quick experiments.
use crate::body::Armour;
use crate::history::HitboxFrame;
use crate::world::{BallisticWorld, BodyCandidate, NearCandidate, SolidRef};
use co_core::{Aabb, BodyPart, Capsule, EntityId, MaterialId, Ray, RayHit, Vec3};

#[derive(Clone, Debug, Default)]
pub struct MockWorld {
    pub solids: Vec<(Aabb, MaterialId)>,
    pub bodies: HitboxFrame,
}

impl MockWorld {
    pub fn solid(mut self, center: Vec3, size: Vec3, m: MaterialId) -> Self {
        self.solids.push((Aabb::from_center_half(center, size * 0.5), m));
        self
    }

    /// A standing 1.8 m humanoid (simplified 13-part set) with feet at `feet`, facing +Z/-Z.
    pub fn actor(mut self, id: EntityId, feet: Vec3, vest: bool, helmet: bool) -> Self {
        let parts = humanoid(feet);
        self.bodies.push_actor(id, &parts, vest.then_some(Armour::VEST), helmet.then_some(Armour::HELMET));
        self
    }
}

/// Simplified test humanoid: capsules for the main parts (world space).
pub fn humanoid(feet: Vec3) -> Vec<(BodyPart, Capsule)> {
    let v = |x: f32, y: f32, z: f32| feet + Vec3::new(x, y, z);
    vec![
        (BodyPart::Head, Capsule::new(v(0.0, 1.66, 0.0), v(0.0, 1.72, 0.0), 0.1)),
        (BodyPart::Neck, Capsule::new(v(0.0, 1.50, 0.0), v(0.0, 1.56, 0.0), 0.06)),
        (BodyPart::Chest, Capsule::new(v(-0.1, 1.32, 0.0), v(0.1, 1.32, 0.0), 0.14)),
        (BodyPart::Heart, Capsule::new(v(-0.04, 1.30, 0.0), v(-0.02, 1.30, 0.0), 0.05)),
        (BodyPart::Abdomen, Capsule::new(v(-0.08, 1.08, 0.0), v(0.08, 1.08, 0.0), 0.13)),
        (BodyPart::Hips, Capsule::new(v(-0.1, 0.92, 0.0), v(0.1, 0.92, 0.0), 0.12)),
        (BodyPart::UpperArmL, Capsule::new(v(-0.26, 1.40, 0.0), v(-0.28, 1.12, 0.0), 0.05)),
        (BodyPart::UpperArmR, Capsule::new(v(0.26, 1.40, 0.0), v(0.28, 1.12, 0.0), 0.05)),
        (BodyPart::LowerArmL, Capsule::new(v(-0.28, 1.10, 0.0), v(-0.29, 0.86, 0.0), 0.04)),
        (BodyPart::LowerArmR, Capsule::new(v(0.28, 1.10, 0.0), v(0.29, 0.86, 0.0), 0.04)),
        (BodyPart::UpperLegFrontL, Capsule::new(v(-0.1, 0.82, 0.0), v(-0.1, 0.50, 0.0), 0.075)),
        (BodyPart::UpperLegFrontR, Capsule::new(v(0.1, 0.82, 0.0), v(0.1, 0.50, 0.0), 0.075)),
        (BodyPart::LowerLegFrontL, Capsule::new(v(-0.1, 0.45, 0.0), v(-0.1, 0.10, 0.0), 0.055)),
        (BodyPart::LowerLegFrontR, Capsule::new(v(0.1, 0.45, 0.0), v(0.1, 0.10, 0.0), 0.055)),
    ]
}

impl BallisticWorld for MockWorld {
    fn raycast_solids(&self, ray: &Ray, max_t: f32) -> Option<(SolidRef, RayHit)> {
        let mut best: Option<(SolidRef, RayHit)> = None;
        for (i, (b, m)) in self.solids.iter().enumerate() {
            if let Some(h) = b.ray(ray, max_t) {
                // Entries down to -1 cm count: a round leaving one box sits 1 mm inside an abutting one.
                if h.t_enter >= -0.01 && h.t_exit > 1e-4 && best.is_none_or(|(_, bh)| h.t_enter < bh.t_enter) {
                    best = Some((SolidRef { index: i as u32, material: *m, chunk: u32::MAX }, h));
                }
            }
        }
        best
    }
    fn raycast_bodies(&self, ray: &Ray, max_t: f32, exclude: EntityId) -> Vec<BodyCandidate> {
        let mut out = Vec::new();
        self.bodies.raycast_into(ray, max_t, exclude, &mut out);
        out
    }
    fn raycast_bodies_into(&self, ray: &Ray, max_t: f32, exclude: EntityId, out: &mut Vec<BodyCandidate>) {
        self.bodies.raycast_into(ray, max_t, exclude, out);
    }
    fn near_actors(&self, a: Vec3, b: Vec3, radius: f32, exclude: EntityId, out: &mut Vec<NearCandidate>) {
        self.bodies.near_into(a, b, radius, exclude, out);
    }
}
