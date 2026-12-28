//! Pure mesh operators (wave 6, SCULPT-1): build, deform and check closed meshes. No Bevy, no I/O.
//!
//! Space: metres, +Y up, characters face -Z, +X = character's right. Faces are counter-clockwise seen from outside.
//! Same numbers in, same bytes out: hash maps are only looked up, never walked.
//!
//! The ink pass reads normals (SCULPT-2). An edge is either smooth (shared normal, no line) or split (two normals, a
//! drawn line). Makers return softened meshes; after `extrude`, `inset`, `bevel`, `bridge`, `fill` or a strong deform
//! call [`PMesh::soften`] with [`CREASE`] again, then [`PMesh::check`], then [`PMesh::bake`].
use glam::{Affine3A, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

mod bevel;
pub mod body;
mod bridge;
mod deform;
mod edit;
pub mod figure;
mod finish;
mod join;
mod make;
mod measure;
mod normals;
mod shapes;
mod topo;
mod tree;
mod types;

pub use bridge::{loft_open, loft_rows, OpenLoft};
pub use finish::{Baked, Corner, Report};
pub use make::{lathe, loft};
pub use measure::{mask, Mask, View};
pub use shapes::{ellipsoid, frames, slab, sweep};
pub use tree::{tube_tree, Node};
pub use types::{Cap, Caps, Face, Loop, Mismatch, Ring, Sel};

/// Standard argument of `soften`: edges bent more than this become drawn lines. The law forbids splits under 40 deg.
pub const CREASE: f32 = 40.0;
/// `bevel` on every tag.
pub const ALL_TAGS: u8 = 255;
/// Tag of the strips made by `bevel`.
pub const TAG_BEVEL: u8 = 254;
/// Tag of the inner side made by `shell`. Remove it where the body hides it.
pub const TAG_LINING: u8 = 253;
/// Tags of the first and last cap of `loft`, `lathe`, `sweep` and `tube_tree`.
pub const TAG_CAP0: u8 = 252;
pub const TAG_CAP1: u8 = 251;
/// Tags of the six sides of `slab`: -X, +X, -Y, +Y, -Z (front), +Z.
pub const TAG_SLAB: [u8; 6] = [1, 2, 3, 4, 5, 6];
/// Bit of `Face::smooth`: no overshoot corners here (faces, hands, hats).
pub const QUIET: u16 = 0x8000;
/// Bit of `Face::smooth`: u wraps around at 1.
pub const WRAP_U: u16 = 0x4000;
pub(crate) const GROUP: u16 = 0x3fff;
pub(crate) const GREY: [u8; 3] = [190, 190, 190];

/// Polygon mesh. `uv` has one entry per vertex, `skin` is empty or has one entry per vertex.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PMesh {
    pub pos: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    pub faces: Vec<Face>,
    pub skin: Vec<[(u8, f32); 4]>,
    /// Split edges (low id, high id), sorted. Written by `soften`.
    pub hard: Vec<(u32, u32)>,
    /// Borrowed normals: vertex, normal, weight. Sorted by vertex, written by `borrow_normals`.
    pub lent: Vec<(u32, Vec3, f32)>,
}

pub(crate) fn mat(q: Quat, c: Vec3) -> Affine3A {
    Affine3A::from_rotation_translation(q, c)
}
