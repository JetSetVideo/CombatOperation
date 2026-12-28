//! Measuring finished meshes: inside/outside, outline masks, overlap.
use crate::PMesh;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Side the outline is seen from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Looking along +Z at the character's front.
    Front,
    Back,
    /// From the character's right.
    Side,
    Top,
}

impl View {
    /// (right on the page, up on the page, distance away from the viewer).
    pub fn project(self, p: Vec3) -> (Vec2, f32) {
        match self {
            View::Front => (Vec2::new(-p.x, p.y), p.z),
            View::Back => (Vec2::new(p.x, p.y), -p.z),
            View::Side => (Vec2::new(-p.z, p.y), -p.x),
            View::Top => (Vec2::new(p.x, -p.z), -p.y),
        }
    }
}

/// Black shape on a grid with cells of `cell` metres. The grid is anchored at the origin, so feet stay aligned.
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub cell: f32,
    pub w: usize,
    pub h: usize,
    pub on: Vec<bool>,
}

impl Mask {
    /// Covers x -1.5..1.5 m and y -0.2..2.3 m.
    pub fn new(cell: f32) -> Self {
        let (w, h) = ((3.0 / cell).ceil() as usize, (2.5 / cell).ceil() as usize);
        Self { cell, w, h, on: vec![false; w * h] }
    }

    pub fn draw(&mut self, m: &PMesh, view: View) {
        for t in m.triangles() {
            let p = t.map(|i| (view.project(m.pos[i as usize]).0 + Vec2::new(1.5, 0.2)) / self.cell - 0.5);
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            if area == 0.0 {
                continue;
            }
            for y in lo.y.ceil().max(0.0) as usize..=(hi.y.floor().max(-1.0) + 1.0) as usize {
                for x in lo.x.ceil().max(0.0) as usize..=(hi.x.floor().max(-1.0) + 1.0) as usize {
                    let q = Vec2::new(x as f32, y as f32);
                    let inside = (0..3).all(|k| (p[(k + 1) % 3] - p[k]).perp_dot(q - p[k]) * area.signum() >= 0.0);
                    if inside && x < self.w && y < self.h {
                        self.on[y * self.w + x] = true;
                    }
                }
            }
        }
    }

    /// Shared area / joint area. 1 = same outline.
    pub fn overlap(&self, o: &Mask) -> f32 {
        let both = self.on.iter().zip(&o.on).filter(|(a, b)| **a && **b).count();
        let any = self.on.iter().zip(&o.on).filter(|(a, b)| **a || **b).count();
        both as f32 / any.max(1) as f32
    }
    pub fn area(&self) -> f32 {
        self.on.iter().filter(|x| **x).count() as f32 * self.cell * self.cell
    }
    /// Widest filled row between two heights, metres, counting from the first to the last filled cell.
    pub fn width(&self, y0: f32, y1: f32) -> f32 {
        let row = |y: f32| (((y + 0.2) / self.cell) as usize).min(self.h - 1);
        (row(y0)..=row(y1)).map(|y| {
            let r = &self.on[y * self.w..(y + 1) * self.w];
            match (r.iter().position(|x| *x), r.iter().rposition(|x| *x)) {
                (Some(a), Some(b)) => (b - a + 1) as f32 * self.cell,
                _ => 0.0,
            }
        }).fold(0.0, f32::max)
    }
}

/// Outline of a mesh seen from one side, cells of 5 mm.
pub fn mask(m: &PMesh, view: View) -> Mask {
    let mut k = Mask::new(0.005);
    k.draw(m, view);
    k
}

impl PMesh {
    /// Winding number: about 1 inside a closed outward surface, 0 outside, -1 inside an inverted one.
    pub fn winding(&self, p: Vec3) -> f32 {
        let solid = |t: [u32; 3]| {
            let [a, b, c] = t.map(|i| self.pos[i as usize] - p);
            let (x, y, z) = (a.length(), b.length(), c.length());
            2.0 * a.dot(b.cross(c)).atan2(x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y)
        };
        self.triangles().into_iter().map(solid).sum::<f32>() / (2.0 * TAU)
    }

    /// Lowest and highest corner.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.pos.iter().fold((Vec3::MAX, Vec3::MIN), |b, p| (b.0.min(*p), b.1.max(*p)))
    }
}
