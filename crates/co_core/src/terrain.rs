//! The base ground under a level (gate 6.0): the plane y = 0, minus `GroundHole`s (water, pits), plus `HeightPatch`es
//! (ramps, banks, eroded ground). ONE description read by everybody: drawn mesh, feet, bot navigation, walk analysis,
//! sight lines and bullets. A patch is a grid of heights split into two triangles per cell, and `height` interpolates on
//! those same triangles, so what is drawn and what is walked on are the same surface.
use crate::{MaterialId, Ray, RayHit, Vec3};
use serde::{Deserialize, Serialize};

/// Ground height reported inside a hole that has no patch (deeper than any level's floor; beds are solids or patches).
pub const HOLE_FLOOR_Y: f32 = -3.0;

/// A rectangle without base ground. `water_y` = surface of the opaque water that fills it (bullets splash there).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundHole {
    /// (x, z) corners, metres.
    pub min: [f32; 2],
    pub max: [f32; 2],
    #[serde(default)]
    pub water_y: Option<f32>,
}

impl GroundHole {
    pub fn contains(&self, x: f32, z: f32) -> bool {
        x > self.min[0] && x < self.max[0] && z > self.min[1] && z < self.max[1]
    }
}

/// A small grid of heights over a rectangle of the base ground. 2 x 2 points = a plain ramp.
/// Outside a hole the ground never drops below 0; inside a hole heights may be negative (a beach running into the sea).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeightPatch {
    /// (x, z) of point (0, 0).
    pub min: [f32; 2],
    /// Point spacing along x and z, metres.
    pub cell: [f32; 2],
    /// Points along x and z (>= 2 each).
    pub nx: usize,
    pub nz: usize,
    /// `nx * nz` heights, x fastest.
    pub h: Vec<f32>,
    pub material: MaterialId,
    /// Linear RGB; None = the level's ground colour.
    #[serde(default)]
    pub color: Option<[f32; 3]>,
}

impl HeightPatch {
    /// Plain ramp over a rectangle from the four corner heights (x0z0, x1z0, x0z1, x1z1).
    pub fn ramp(min: [f32; 2], max: [f32; 2], corners: [f32; 4], material: MaterialId) -> Self {
        Self { min, cell: [max[0] - min[0], max[1] - min[1]], nx: 2, nz: 2, h: corners.to_vec(), material, color: None }
    }
    pub fn max(&self) -> [f32; 2] {
        [self.min[0] + self.cell[0] * (self.nx - 1) as f32, self.min[1] + self.cell[1] * (self.nz - 1) as f32]
    }
    pub fn at(&self, ix: usize, iz: usize) -> f32 {
        self.h[iz * self.nx + ix]
    }
    /// World position of a grid point.
    pub fn point(&self, ix: usize, iz: usize) -> Vec3 {
        Vec3::new(self.min[0] + self.cell[0] * ix as f32, self.at(ix, iz), self.min[1] + self.cell[1] * iz as f32)
    }
    /// Height and unit normal at (x, z); None outside the rectangle.
    pub fn sample(&self, x: f32, z: f32) -> Option<(f32, Vec3)> {
        let max = self.max();
        if x < self.min[0] || z < self.min[1] || x > max[0] || z > max[1] {
            return None;
        }
        let (fx, fz) = ((x - self.min[0]) / self.cell[0], (z - self.min[1]) / self.cell[1]);
        let (ix, iz) = ((fx as usize).min(self.nx - 2), (fz as usize).min(self.nz - 2));
        let (u, v) = (fx - ix as f32, fz - iz as f32);
        let (a, b, c, d) = (self.at(ix, iz), self.at(ix + 1, iz), self.at(ix, iz + 1), self.at(ix + 1, iz + 1));
        // Cell split along the b-c diagonal: (a, c, b) and (d, b, c).
        let (h, dx, dz) = if u + v <= 1.0 { (a + (b - a) * u + (c - a) * v, b - a, c - a) } else { (d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v), d - c, d - b) };
        Some((h, Vec3::new(-dx / self.cell[0], 1.0, -dz / self.cell[1]).normalize()))
    }
    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        self.sample(x, z).map(|s| s.0)
    }
    /// Steepest slope of the patch, degrees.
    pub fn max_slope_deg(&self) -> f32 {
        let mut m: f32 = 0.0;
        for iz in 0..self.nz - 1 {
            for ix in 0..self.nx - 1 {
                for (u, v) in [(0.25, 0.25), (0.75, 0.75)] {
                    let n = self.sample(self.min[0] + (ix as f32 + u) * self.cell[0], self.min[1] + (iz as f32 + v) * self.cell[1]).map_or(Vec3::Y, |s| s.1);
                    m = m.max(n.y.clamp(-1.0, 1.0).acos().to_degrees());
                }
            }
        }
        m
    }
    /// Triangles (counter-clockwise seen from above) of the surface, as grid point triples.
    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        let mut t = Vec::with_capacity((self.nx - 1) * (self.nz - 1) * 2);
        for iz in 0..self.nz - 1 {
            for ix in 0..self.nx - 1 {
                let (a, b, c, d) = (self.point(ix, iz), self.point(ix + 1, iz), self.point(ix, iz + 1), self.point(ix + 1, iz + 1));
                t.push([a, c, b]);
                t.push([d, b, c]);
            }
        }
        t
    }
    /// First time the ray meets the surface from above within `max_t`. Walks the grid cells under the ray and stops at the
    /// first hit, so a fine patch costs a sight line about as much as a coarse one.
    pub fn ray(&self, ray: &Ray, max_t: f32) -> Option<(f32, Vec3)> {
        let (o, d, max) = (ray.origin, ray.dir, self.max());
        // the stretch of the ray above the rectangle
        let (mut t0, mut t1) = (0.0f32, max_t);
        for (p, v, lo, hi) in [(o.x, d.x, self.min[0], max[0]), (o.z, d.z, self.min[1], max[1])] {
            if v.abs() < 1e-9 {
                if p < lo || p > hi {
                    return None;
                }
            } else {
                let (a, b) = ((lo - p) / v, (hi - p) / v);
                (t0, t1) = (t0.max(a.min(b)), t1.min(a.max(b)));
            }
        }
        if t0 > t1 {
            return None;
        }
        let q = ray.at(t0);
        let cell = |p: f32, lo: f32, size: f32, n: usize| (((p - lo) / size).floor().max(0.0) as usize).min(n - 2) as i32;
        let (mut ix, mut iz) = (cell(q.x, self.min[0], self.cell[0], self.nx), cell(q.z, self.min[1], self.cell[1], self.nz));
        let mut t = t0;
        loop {
            // where the ray leaves this cell
            let leave = |p: f32, v: f32, lo: f32, size: f32, i: i32| if v.abs() < 1e-9 { f32::INFINITY } else { (lo + size * (i + (v > 0.0) as i32) as f32 - p) / v };
            let (tx, tz) = (leave(o.x, d.x, self.min[0], self.cell[0], ix), leave(o.z, d.z, self.min[1], self.cell[1], iz));
            let out = tx.min(tz).min(t1).max(t);
            let (ux, uz) = (ix as usize, iz as usize);
            let top = self.at(ux, uz).max(self.at(ux + 1, uz)).max(self.at(ux, uz + 1)).max(self.at(ux + 1, uz + 1));
            if (o.y + d.y * t).min(o.y + d.y * out) <= top + 1e-3 {
                if let Some(hit) = self.ray_cell(ray, max_t, ux, uz) {
                    return Some(hit);
                }
            }
            if out >= t1 {
                return None;
            }
            if tx <= tz {
                ix += if d.x > 0.0 { 1 } else { -1 };
            } else {
                iz += if d.z > 0.0 { 1 } else { -1 };
            }
            if ix < 0 || iz < 0 || ix as usize > self.nx - 2 || iz as usize > self.nz - 2 {
                return None;
            }
            t = out;
        }
    }
    /// The two triangles of one cell.
    fn ray_cell(&self, ray: &Ray, max_t: f32, ix: usize, iz: usize) -> Option<(f32, Vec3)> {
        let (a, b, c, d) = (self.point(ix, iz), self.point(ix + 1, iz), self.point(ix, iz + 1), self.point(ix + 1, iz + 1));
        let mut best: Option<(f32, Vec3)> = None;
        for [p, q, r] in [[a, c, b], [d, b, c]] {
            let n = (q - p).cross(r - p);
            let den = n.dot(ray.dir);
            if den >= -1e-9 {
                continue; // from below or parallel
            }
            let t = n.dot(p - ray.origin) / den;
            if t < 0.0 || t > max_t || best.is_some_and(|b| t >= b.0) {
                continue;
            }
            let x = ray.at(t);
            let e = -1e-4 * n.length();
            if n.dot((q - p).cross(x - p)) >= e && n.dot((r - q).cross(x - q)) >= e && n.dot((p - r).cross(x - r)) >= e {
                best = Some((t, n.normalize()));
            }
        }
        best
    }
}

/// What a ray met on the base ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GroundHit {
    /// The plane y = 0.
    Plane,
    Patch(usize),
    /// Surface of the water in hole `usize`.
    Water(usize),
    /// Bottom of a dry hole.
    Pit(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Terrain {
    pub holes: Vec<GroundHole>,
    pub patches: Vec<HeightPatch>,
}

impl Terrain {
    pub fn is_flat(&self) -> bool {
        self.holes.is_empty() && self.patches.is_empty()
    }
    pub fn hole_at(&self, x: f32, z: f32) -> Option<usize> {
        self.holes.iter().position(|h| h.contains(x, z))
    }
    /// Base ground height at (x, z): 0 on the plane, the patch where one lies, the floor of a hole.
    pub fn base(&self, x: f32, z: f32) -> f32 {
        if self.is_flat() {
            return 0.0;
        }
        let patch = self.patches.iter().filter_map(|p| p.height(x, z)).fold(f32::NEG_INFINITY, f32::max);
        if self.hole_at(x, z).is_some() {
            if patch > f32::NEG_INFINITY { patch } else { HOLE_FLOOR_Y }
        } else {
            patch.max(0.0)
        }
    }
    /// First base-ground surface under a falling ray. The exit lies 50 m further: the earth stops everything.
    pub fn raycast(&self, ray: &Ray, max_t: f32) -> Option<(GroundHit, RayHit)> {
        let hit = |t: f32, n: Vec3| RayHit { t_enter: t, t_exit: t + 50.0, normal_enter: n, normal_exit: -n };
        let mut best: Option<(GroundHit, RayHit)> = None;
        let plane = |y: f32| (ray.dir.y < -1e-6 && ray.origin.y >= y).then(|| (y - ray.origin.y) / ray.dir.y).filter(|t| *t <= max_t);
        for (i, p) in self.patches.iter().enumerate() {
            if let Some((t, n)) = p.ray(ray, max_t) {
                // Under the plane (outside a hole) or under water the patch is covered by something nearer.
                let q = ray.at(t);
                if (q.y >= -1e-3 || self.hole_at(q.x, q.z).is_some()) && best.is_none_or(|(_, b)| t < b.t_enter) {
                    best = Some((GroundHit::Patch(i), hit(t, n)));
                }
            }
        }
        if let Some(t) = plane(0.0) {
            let q = ray.at(t);
            if self.hole_at(q.x, q.z).is_none() && best.is_none_or(|(_, b)| t < b.t_enter) {
                best = Some((GroundHit::Plane, hit(t, Vec3::Y)));
            }
        }
        for (i, h) in self.holes.iter().enumerate() {
            let (y, kind) = h.water_y.map_or((HOLE_FLOOR_Y, GroundHit::Pit(i)), |y| (y, GroundHit::Water(i)));
            if let Some(t) = plane(y) {
                let q = ray.at(t);
                if h.contains(q.x, q.z) && best.is_none_or(|(_, b)| t < b.t_enter) {
                    best = Some((kind, hit(t, Vec3::Y)));
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bumpy() -> HeightPatch {
        let (nx, nz) = (9, 7);
        let h = (0..nx * nz).map(|i| 0.6 + 0.5 * ((i % nx) as f32 * 0.9).sin() * ((i / nx) as f32 * 0.7).cos()).collect();
        HeightPatch { min: [-2.0, 3.0], cell: [0.5, 0.5], nx, nz, h, material: MaterialId::Dirt, color: None }
    }

    /// The cell walk finds what testing every triangle finds, from above, from the side and along the grid lines.
    #[test]
    fn the_cell_walk_finds_what_all_triangles_find() {
        let (nx, nz) = (49, 41);
        let h = (0..nx * nz).map(|i| (0.7 * ((i % nx) as f32 * 0.31).sin() * ((i / nx) as f32 * 0.23).cos()).max(0.0)).collect();
        let p = HeightPatch { min: [-12.0, 3.0], cell: [0.5, 0.5], nx, nz, h, material: MaterialId::Dirt, color: None };
        let all = |ray: &Ray, max_t: f32| {
            let mut best: Option<(f32, Vec3)> = None;
            for iz in 0..nz - 1 {
                for ix in 0..nx - 1 {
                    if let Some(h) = p.ray_cell(ray, max_t, ix, iz).filter(|h| best.is_none_or(|b| h.0 < b.0)) {
                        best = Some(h);
                    }
                }
            }
            best
        };
        let mut rng = crate::Rng::new(9);
        let rays: Vec<Ray> = (0..4000)
            .map(|i| {
                let o = Vec3::new(rng.range(-20.0, 20.0), rng.range(0.05, 3.0), rng.range(-5.0, 30.0));
                let mut e = Vec3::new(rng.range(-20.0, 20.0), rng.range(-0.5, 2.0), rng.range(-5.0, 30.0));
                match i % 10 {
                    0 => e.x = o.x,
                    1 => e.z = o.z,
                    _ => {}
                }
                Ray::new(o, (e - o).normalize())
            })
            .collect();
        let mut hits = 0;
        for (i, r) in rays.iter().enumerate() {
            let (a, b) = (p.ray(r, 60.0), all(r, 60.0));
            hits += b.is_some() as u32;
            assert!(match (a, b) { (None, None) => true, (Some(a), Some(b)) => (a.0 - b.0).abs() < 1e-3, _ => false }, "ray {i}: {a:?} vs {b:?}");
        }
        assert!(hits > 800, "{hits}");
        let time = |f: &dyn Fn(&Ray) -> bool| {
            let t = std::time::Instant::now();
            let n = rays.iter().filter(|r| f(r)).count();
            (t.elapsed().as_secs_f64() * 1e6 / rays.len() as f64, n)
        };
        println!("{} triangles, {hits} of 4000 rays hit: cell walk {:.2} us, all triangles {:.2} us per ray", (nx - 1) * (nz - 1) * 2, time(&|r| p.ray(r, 60.0).is_some()).0, time(&|r| all(r, 60.0).is_some()).0);
    }

    #[test]
    fn height_and_ray_agree_everywhere() {
        let t = Terrain { holes: vec![], patches: vec![bumpy()] };
        let mut rng = crate::Rng::new(5);
        for _ in 0..1000 {
            let (x, z) = (rng.range(-1.99, 1.99), rng.range(3.01, 5.99));
            let y = t.base(x, z);
            let (k, h) = t.raycast(&Ray::new(Vec3::new(x, 5.0, z), Vec3::NEG_Y), 50.0).unwrap();
            assert_eq!(k, GroundHit::Patch(0));
            assert!((5.0 - h.t_enter - y).abs() < 1e-3, "{y} vs {}", 5.0 - h.t_enter);
        }
        assert_eq!(t.base(9.0, 9.0), 0.0);
    }

    #[test]
    fn ramp_is_a_plane() {
        // 4 m wide, 12 m long, 2.4 m high = 11.3 degrees (the drum ramp).
        let r = HeightPatch::ramp([0.0, 0.0], [4.0, 12.0], [2.4, 2.4, 0.0, 0.0], MaterialId::Dirt);
        assert!((r.height(1.0, 6.0).unwrap() - 1.2).abs() < 1e-5 && (r.height(3.9, 3.0).unwrap() - 1.8).abs() < 1e-5);
        assert!((r.max_slope_deg() - 11.31).abs() < 0.05, "{}", r.max_slope_deg());
    }

    #[test]
    fn holes_have_water_and_a_beach() {
        let sea = GroundHole { min: [-10.0, 0.0], max: [10.0, 20.0], water_y: Some(-0.1) };
        let beach = HeightPatch::ramp([-10.0, 0.0], [10.0, 6.0], [0.0, 0.0, -1.2, -1.2], MaterialId::Sand);
        let t = Terrain { holes: vec![sea], patches: vec![beach] };
        assert_eq!(t.base(0.0, -1.0), 0.0);
        assert!((t.base(0.0, 3.0) + 0.6).abs() < 1e-5);
        assert_eq!(t.base(0.0, 12.0), HOLE_FLOOR_Y);
        let down = |x: f32, z: f32| t.raycast(&Ray::new(Vec3::new(x, 2.0, z), Vec3::NEG_Y), 50.0).unwrap().0;
        assert_eq!((down(0.0, -1.0), down(0.0, 0.2), down(0.0, 3.0), down(0.0, 12.0)), (GroundHit::Plane, GroundHit::Patch(0), GroundHit::Water(0), GroundHit::Water(0)));
        // A flat shot over the shore meets the water, not the plane that used to be there.
        let (k, h) = t.raycast(&Ray::new(Vec3::new(0.0, 1.0, -5.0), Vec3::new(0.0, -0.1, 1.0)), 60.0).unwrap();
        assert_eq!(k, GroundHit::Water(0));
        assert!(h.t_enter > 10.0);
    }
}
