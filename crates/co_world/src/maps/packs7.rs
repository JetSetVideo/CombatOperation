//! Wave 7, C1: where the medical packs lie. Owner: PLACES7. Reader: `co_game/src/plugins/packs.rs`.
use co_core::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PackSpot {
    /// Unique in its level.
    pub id: u32,
    /// Middle of its underside, metres.
    pub pos: Vec3,
    /// Radians; 0 = front to -Z.
    pub yaw: f32,
}

/// The packs of a level. Empty = none placed yet: rows C1 and C2 must not ship on such a level (D5).
pub fn packs(_mission_id: u32) -> &'static [PackSpot] {
    &[]
}
