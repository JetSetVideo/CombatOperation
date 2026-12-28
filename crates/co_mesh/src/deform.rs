//! Deforms. They move vertices only. Rings must exist where it bends: one per 15 deg or closer.
//! Local frame of `at`: +Y runs along the part, the deform starts at `at.c` and leaves everything below it alone.
use crate::{mat, PMesh, Ring, Sel, TAG_LINING};
use crate::topo::{area_normal, corners_by_vertex, Topo};
use glam::{Quat, Vec3};
use std::collections::{HashMap, HashSet};

impl PMesh {
    fn local(&mut self, at: &Ring, f: impl Fn(Vec3) -> Vec3) {
        let to = mat(at.q, at.c);
        let back = to.inverse();
        self.pos.iter_mut().for_each(|p| {
            let q = back.transform_point3(*p);
            let r = f(q);
            // Untouched points keep their exact bytes.
            if r != q {
                *p = to.transform_point3(r);
            }
        });
    }

    /// Bends around local X over `span` metres; what lies beyond turns with it. A positive `angle` (radians) leads +Y
    /// towards local +Z (the back), a negative one to the front.
    pub fn bend(&mut self, at: Ring, angle: f32, span: f32) {
        if angle.abs() < 1e-6 {
            return;
        }
        let span = span.max(1e-4);
        let r = span / angle;
        self.local(&at, |p| {
            if p.y <= 0.0 {
                return p;
            }
            let (s, c) = (angle * (p.y / span).min(1.0)).sin_cos();
            let past = (p.y - span).max(0.0);
            Vec3::new(p.x, (r - p.z) * s + past * c, r - (r - p.z) * c + past * s)
        });
    }

    /// Turns around local Y, from nothing at `at` to `angle` (radians) after `span` metres.
    pub fn twist(&mut self, at: Ring, angle: f32, span: f32) {
        self.local(&at, |p| if p.y <= 0.0 { p } else { Quat::from_rotation_y(angle * (p.y / span.max(1e-4)).min(1.0)) * p });
    }

    /// Scales x and z by a curve of (height along local Y, scale), straight between its points, constant outside.
    pub fn taper(&mut self, at: Ring, curve: &[(f32, f32)]) {
        let scale = |y: f32| {
            let i = curve.partition_point(|k| k.0 <= y);
            match (i.checked_sub(1).map(|i| curve[i]), curve.get(i)) {
                (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (y - a.0) / (b.0 - a.0),
                (Some(a), None) => a.1,
                (None, Some(b)) => b.1,
                (None, None) => 1.0,
            }
        };
        self.local(&at, |p| {
            let k = scale(p.y);
            if k == 1.0 { p } else { Vec3::new(p.x * k, p.y, p.z * k) }
        });
    }

    /// Moves every vertex along its averaged normal by `f(position, normal)` metres: folds, dents, bark.
    pub fn displace(&mut self, f: impl Fn(Vec3, Vec3) -> f32) {
        let n = self.vertex_normals();
        self.pos.iter_mut().zip(n).for_each(|(p, n)| *p += n * f(*p, n));
    }

    /// Garment: a copy of the selected faces `ease` metres further out, closed with a hem and an inner side on the body.
    /// The inner side carries `TAG_LINING`; remove it where nobody sees it. A selection without a border gives the outer
    /// skin only (a glove without a cuff). Call `soften` when all edits are done.
    pub fn shell(&self, s: &Sel, ease: f32) -> PMesh {
        let on: HashSet<u32> = s.0.iter().copied().collect();
        let topo = Topo::new(self);
        let around = corners_by_vertex(self);
        let mut out = PMesh::default();
        let mut ids: HashMap<(u32, u32), [u32; 2]> = HashMap::new(); // (face, vertex) -> outer and inner copy
        let border = |a: u32, b: u32| {
            let has = |a, b| topo.half.get(&(a, b)).is_some_and(|f: &(u32, u8)| on.contains(&f.0));
            has(a, b) != has(b, a)
        };
        let any = s.0.iter().any(|f| {
            let v = self.faces[*f as usize].ids();
            (0..v.len()).any(|k| border(v[k], v[(k + 1) % v.len()]))
        });
        for v in 0..self.pos.len() as u32 {
            if !around[v as usize].iter().any(|c| on.contains(&c.0)) {
                continue;
            }
            for sec in topo.sectors(self, v, &around[v as usize], &border) {
                if !on.contains(&sec.corners[0].0) {
                    continue;
                }
                let n: Vec<Vec3> = sec.corners.iter().map(|c| area_normal(&self.pos, &self.faces[c.0 as usize]).normalize_or_zero()).collect();
                let sum = n.iter().sum::<Vec3>().normalize_or_zero();
                let lean = n.iter().map(|x| x.dot(sum)).sum::<f32>() / n.len() as f32;
                let p = self.pos[v as usize];
                let mut add = |p: Vec3| {
                    out.uv.push(self.uv[v as usize]);
                    out.skin.extend(self.skin.get(v as usize));
                    out.pos.push(p);
                    out.pos.len() as u32 - 1
                };
                let outer = add(p + sum * ease / lean.max(0.5));
                let inner = if any { add(p) } else { outer };
                sec.corners.iter().for_each(|c| {
                    ids.insert((c.0, v), [outer, inner]);
                });
            }
        }
        for side in 0..if any { 3 } else { 1 } {
            for i in &s.0 {
                let f = self.faces[*i as usize];
                let v = f.ids();
                let at = |v: u32, k: usize| ids[&(*i, v)][k];
                match side {
                    0 => out.faces.extend(f.with(&v.iter().map(|x| at(*x, 0)).collect::<Vec<_>>())),
                    1 => out.faces.extend((0..v.len()).map(|k| (v[k], v[(k + 1) % v.len()])).filter(|e| border(e.0, e.1)).filter_map(|(a, b)| {
                        f.with(&[at(a, 1), at(b, 1), at(b, 0), at(a, 0)])
                    })),
                    _ => out.faces.extend(f.with(&v.iter().rev().map(|x| at(*x, 1)).collect::<Vec<_>>()).map(|f| crate::Face { tag: TAG_LINING, ..f })),
                }
            }
        }
        out
    }
}
