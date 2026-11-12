//! What the simulation needs from the world. The client adapts `WorldSolids` +
//! the hit-box history; tests use `mock::MockWorld`.
use crate::body::Armour;
use co_core::{BodyPart, Capsule, EntityId, MaterialId, Ray, RayHit, Vec3};

/// A solid the ray met. `index` is the caller's index (e.g. into `WorldSolids`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolidRef {
    pub index: u32,
    pub material: MaterialId,
    /// Destruction chunk id (u32::MAX = indestructible).
    pub chunk: u32,
}

/// One hit-box part pierced by the ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyCandidate {
    pub actor: EntityId,
    pub part: BodyPart,
    pub capsule: Capsule,
    pub hit: RayHit,
    /// Armour covering this part (None = bare).
    pub armour: Option<Armour>,
}

/// An actor whose reference point passes within `distance` of the segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NearCandidate {
    pub actor: EntityId,
    pub distance: f32,
    /// Closest point on the projectile segment.
    pub pos: Vec3,
}

pub trait BallisticWorld {
    /// First live solid whose entry lies in `[0, max_t]` along `ray`.
    /// The returned `RayHit` MUST carry the true exit (`t_exit` may exceed `max_t`):
    /// penetration uses the full path length through the solid.
    fn raycast_solids(&self, ray: &Ray, max_t: f32) -> Option<(SolidRef, RayHit)>;

    /// Every hit-box part of every actor (except `exclude`) the ray pierces
    /// within `[0, max_t]`. Order does not matter.
    fn raycast_bodies(&self, ray: &Ray, max_t: f32, exclude: EntityId) -> Vec<BodyCandidate>;

    /// Same as `raycast_bodies`, appending into a caller-owned buffer (the integrator's hot
    /// path). Override it to stay allocation-free; the default forwards to `raycast_bodies`.
    fn raycast_bodies_into(&self, ray: &Ray, max_t: f32, exclude: EntityId, out: &mut Vec<BodyCandidate>) {
        out.extend(self.raycast_bodies(ray, max_t, exclude));
    }

    /// Actors (except `exclude`) whose head passes within `radius` of segment `a -> b`.
    fn near_actors(&self, _a: Vec3, _b: Vec3, _radius: f32, _exclude: EntityId, _out: &mut Vec<NearCandidate>) {}
}

/// Distance from point `p` to segment `a -> b`, and the closest point.
pub fn point_segment(p: Vec3, a: Vec3, b: Vec3) -> (f32, Vec3) {
    let ab = b - a;
    let l2 = ab.length_squared();
    let t = if l2 < 1e-12 { 0.0 } else { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) };
    let c = a + ab * t;
    (p.distance(c), c)
}
