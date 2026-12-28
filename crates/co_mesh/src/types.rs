//! Rings, caps, faces, selections.
use crate::GREY;
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Quad, or triangle when `v[3] == v[2]`. `rgb` is sRGB.
/// Low 14 bits of `smooth` = smoothing group: an edge between two different groups is always split.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Face {
    pub v: [u32; 4],
    pub rgb: [u8; 3],
    pub smooth: u16,
    pub tag: u8,
}

impl Face {
    pub fn quad(a: u32, b: u32, c: u32, d: u32) -> Self {
        Self { v: [a, b, c, d], rgb: GREY, smooth: 0, tag: 0 }
    }
    pub fn tri(a: u32, b: u32, c: u32) -> Self {
        Self::quad(a, b, c, c)
    }
    pub fn ids(&self) -> &[u32] {
        if self.v[3] == self.v[2] {
            &self.v[..3]
        } else {
            &self.v
        }
    }
    /// Same look as `self`, new vertices. Repeated neighbours collapse; fewer than 3 left = `None`.
    pub(crate) fn with(&self, ids: &[u32]) -> Option<Self> {
        let mut v: Vec<u32> = ids.to_vec();
        v.dedup();
        while v.len() > 1 && v.first() == v.last() {
            v.pop();
        }
        match v.len() {
            3 if v[0] != v[2] => Some(Self { v: [v[0], v[1], v[2], v[2]], ..*self }),
            4 if v[0] != v[2] && v[1] != v[3] => Some(Self { v: [v[0], v[1], v[2], v[3]], ..*self }),
            _ => None,
        }
    }
}

/// Cross-section: centre, frame (local +Y runs along the loft, -Z is the front), half width and front depth, back depth,
/// squareness (2 = ellipse, 4 = box-like, 1.5 = pointed).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ring {
    pub c: Vec3,
    pub q: Quat,
    pub half: Vec2,
    pub back: f32,
    pub sq: f32,
}

impl Ring {
    pub fn new(c: Vec3, half_x: f32, front: f32, back: f32) -> Self {
        Self { c, q: Quat::IDENTITY, half: Vec2::new(half_x, front), back, sq: 2.0 }
    }
    pub fn round(c: Vec3, r: f32) -> Self {
        Self::new(c, r, r, r)
    }
    pub fn turned(self, q: Quat) -> Self {
        Self { q, ..self }
    }
    pub fn squared(self, sq: f32) -> Self {
        Self { sq, ..self }
    }
    /// Direction of the loft at this ring.
    pub fn axis(&self) -> Vec3 {
        self.q * Vec3::Y
    }
}

/// How a tube ends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Cap {
    Open,
    Flat,
    /// Rounded, this many metres high, with this many extra rings.
    Dome(f32, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Caps {
    pub start: Cap,
    pub end: Cap,
}

impl Caps {
    pub const OPEN: Self = Self { start: Cap::Open, end: Cap::Open };
    pub const FLAT: Self = Self { start: Cap::Flat, end: Cap::Flat };
    pub fn dome(height: f32, rings: u8) -> Self {
        Self { start: Cap::Dome(height, rings), end: Cap::Dome(height, rings) }
    }
}

/// Face ids.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sel(pub Vec<u32>);

/// Vertex ids of an open edge, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loop(pub Vec<u32>);

/// `blend` got two meshes with different faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mismatch;

impl std::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("blend needs two meshes with the same vertices and faces")
    }
}
impl std::error::Error for Mismatch {}
