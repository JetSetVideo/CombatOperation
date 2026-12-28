//! Joining openings and shapes: bridge, fill, blend, borrow_normals, loft_open, loft_rows.
use crate::make::{push, skin_rows, strip_cap};
use crate::shapes::triangulate;
use crate::topo::Topo;
use crate::{Caps, Face, Loop, Mismatch, PMesh, Ring, Sel, CREASE, WRAP_U};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// Open tube with its two edges: `start` at the first ring, `end` at the last one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenLoft {
    pub mesh: PMesh,
    pub start: Loop,
    pub end: Loop,
}

/// Loft without caps, for hulls and sleeves. Put a deck on with `mesh.fill(&end)`, join it with `mesh.bridge`.
pub fn loft_open(rings: &[Ring], seg: u16) -> OpenLoft {
    let mesh = crate::loft(rings, seg, Caps::OPEN);
    let mut l = mesh.open_loops();
    l.sort_by_key(|l| l.0.iter().min().copied());
    let end = l.pop().unwrap_or_default();
    OpenLoft { mesh, start: l.pop().unwrap_or_default(), end }
}

/// Skin over rows of free points, all of the same length: hull frames, sails, leaves. Rows advance along the first
/// direction, points along the second; the surface faces (point direction) x (row direction). `around` closes each row.
pub fn loft_rows(rows: &[Vec<Vec3>], around: bool) -> PMesh {
    let mut m = PMesh::default();
    let Some(n) = rows.first().map(Vec::len) else { return m };
    if n < 2 || rows.iter().any(|r| r.len() != n) {
        return m;
    }
    let mut ids: Vec<Vec<u32>> = vec![];
    for (k, r) in rows.iter().enumerate() {
        let uv = |i: usize| Vec2::new(i as f32 / if around { n } else { n - 1 } as f32, k as f32 / (rows.len() - 1).max(1) as f32);
        // Points that meet become one vertex: a stem or a tip closes by itself.
        let mut row: Vec<u32> = vec![];
        for (i, p) in r.iter().enumerate() {
            let same = |id: &u32| m.pos[*id as usize].distance(*p) < 1e-6;
            let up = ids.last().map(|x| x[i]).filter(same);
            let left = row.last().copied().filter(same);
            let round = if around && i == n - 1 { row.first().copied().filter(same) } else { None };
            row.push(up.or(left).or(round).unwrap_or_else(|| push(&mut m, *p, uv(i))));
        }
        ids.push(row);
    }
    skin_rows(&mut m, &ids, around, true, &|_| Face { smooth: if around { WRAP_U } else { 0 }, ..Face::tri(0, 0, 0) });
    m.soften(CREASE);
    m
}

impl PMesh {
    /// Reverses a loop whose edges the mesh already uses in that direction.
    fn fitted(&self, l: &Loop) -> Vec<u32> {
        let mut v = l.0.clone();
        if v.len() > 1 && Topo::new(self).half.contains_key(&(v[0], v[1])) {
            v.reverse();
        }
        v
    }

    fn look_at(&self, a: u32, b: u32) -> Face {
        let f = Topo::new(self).half.get(&(b, a)).map(|x| self.faces[x.0 as usize]);
        f.map_or(Face::tri(0, 0, 0), |f| Face { smooth: f.smooth & !WRAP_U, ..f })
    }

    /// Closes an opening with a flat lid: a deck, a sole, a lid.
    pub fn fill(&mut self, l: &Loop) -> Sel {
        let ids = self.fitted(l);
        let first = self.faces.len() as u32;
        if ids.len() < 3 {
            return Sel::default();
        }
        let p: Vec<Vec3> = ids.iter().map(|i| self.pos[*i as usize]).collect();
        let n = (1..p.len() - 1).map(|i| (p[i] - p[0]).cross(p[i + 1] - p[0])).sum::<Vec3>().normalize_or(Vec3::Y);
        let (x, y) = n.any_orthonormal_pair();
        let flat: Vec<Vec2> = p.iter().map(|p| Vec2::new(p.dot(x), p.dot(y))).collect();
        let like = self.look_at(ids[0], ids[1]);
        if ids.len() <= 4 {
            strip_cap(self, &ids, like);
        } else {
            self.faces.extend(triangulate(&flat).iter().filter_map(|t| like.with(&t.map(|k| ids[k]))));
        }
        Sel((first..self.faces.len() as u32).collect())
    }

    /// Joins two openings with a tube, with `rings` extra rings in between. The openings may have different vertex counts.
    /// The start points are matched so that the tube does not twist.
    pub fn bridge(&mut self, a: &Loop, b: &Loop, rings: u8) -> Sel {
        let (a, mut b) = (self.fitted(a), self.fitted(b));
        let first = self.faces.len() as u32;
        if a.len() < 3 || b.len() < 3 {
            return Sel::default();
        }
        b.reverse();
        let like = self.look_at(a[0], a[1]);
        let at = |m: &PMesh, l: &[u32]| -> Vec<Vec3> { l.iter().map(|i| m.pos[*i as usize]).collect() };
        // Share of the way round at each vertex, with the closing 1.0 at the end.
        let share = |p: &[Vec3]| -> Vec<f32> {
            let mut s = vec![0.0];
            for i in 0..p.len() {
                s.push(s[i] + p[i].distance(p[(i + 1) % p.len()]));
            }
            let all = s[p.len()].max(1e-9);
            s.iter().map(|x| x / all).collect()
        };
        let on = |p: &[Vec3], s: &[f32], t: f32| {
            let i = s.partition_point(|x| *x <= t).clamp(1, p.len()) - 1;
            let k = (t - s[i]) / (s[i + 1] - s[i]).max(1e-9);
            p[i].lerp(p[(i + 1) % p.len()], k)
        };
        let equal = a.len() == b.len();
        let pa = at(self, &a);
        let sa = share(&pa);
        let cost = |m: &PMesh, b: &[u32]| {
            let pb = at(m, b);
            let (sb, mid) = (share(&pb), |p: &[Vec3]| p.iter().sum::<Vec3>() / p.len() as f32);
            let shift = mid(&pa) - mid(&pb);
            (0..pa.len()).map(|i| (pa[i] - if equal { pb[i] } else { on(&pb, &sb, sa[i]) } - shift).length_squared()).sum::<f32>()
        };
        let mut best = (f32::MAX, 0);
        for k in 0..b.len() {
            let c = cost(self, &b);
            if c < best.0 * 0.9999 {
                best = (c, k);
            }
            b.rotate_left(1);
        }
        b.rotate_left(best.1);
        let pb = at(self, &b);
        let sb = share(&pb);
        let mut row = a.clone();
        for r in 1..=rings {
            let t = r as f32 / (rings + 1) as f32;
            let next: Vec<u32> = (0..a.len()).map(|i| {
                let goal = if equal { pb[i] } else { on(&pb, &sb, sa[i]) };
                self.copy_vertex(if equal && t > 0.5 { b[i] } else { a[i] }, pa[i].lerp(goal, t))
            }).collect();
            skin_rows(self, &[row, next.clone()], true, true, &|_| like);
            row = next;
        }
        if equal {
            skin_rows(self, &[row, b], true, true, &|_| like);
        } else {
            let (mut i, mut j) = (0, 0);
            while i < a.len() || j < b.len() {
                let (x, y) = (row[i % a.len()], b[j % b.len()]);
                if j == b.len() || (i < a.len() && sa[i + 1] <= sb[j + 1]) {
                    i += 1;
                    self.faces.extend(like.with(&[x, row[i % a.len()], y]));
                } else {
                    j += 1;
                    self.faces.extend(like.with(&[x, b[j % b.len()], y]));
                }
            }
        }
        Sel((first..self.faces.len() as u32).collect())
    }

    /// Shape between two meshes with the same faces: t = 0 is `self`, t = 1 is `to`.
    /// Splits come from the nearer end; `soften` again if the middle bends more than both.
    pub fn blend(&self, to: &PMesh, t: f32) -> Result<PMesh, Mismatch> {
        let same = self.pos.len() == to.pos.len() && self.faces.len() == to.faces.len();
        if !same || self.faces.iter().zip(&to.faces).any(|(a, b)| a.v != b.v) {
            return Err(Mismatch);
        }
        let mut m = if t < 0.5 { self.clone() } else { to.clone() };
        for i in 0..m.pos.len() {
            m.pos[i] = self.pos[i] + (to.pos[i] - self.pos[i]) * t;
            m.uv[i] = self.uv[i] + (to.uv[i] - self.uv[i]) * t;
        }
        Ok(m)
    }

    /// Takes the normals of a simpler shape where that shape is near: full up to `within / 2`, fading out at `within`.
    /// No line is drawn at such vertices. Call it last, after `soften`; `f32::INFINITY` lends to every vertex (leaves).
    pub fn borrow_normals(&mut self, from: &PMesh, within: f32) {
        let tris = from.triangles();
        let n = from.vertex_normals();
        for (i, p) in self.pos.iter().enumerate() {
            let mut best = (f32::MAX, Vec3::ZERO);
            for t in &tris {
                let [a, b, c] = t.map(|k| from.pos[k as usize]);
                let w = nearest(*p, a, b, c);
                let d = p.distance_squared(a * w.x + b * w.y + c * w.z);
                if d < best.0 {
                    best = (d, n[t[0] as usize] * w.x + n[t[1] as usize] * w.y + n[t[2] as usize] * w.z);
                }
            }
            let w = if within.is_infinite() { 1.0 } else { (2.0 - 2.0 * best.0.sqrt() / within.max(1e-9)).clamp(0.0, 1.0) };
            if w > 0.0 && best.1 != Vec3::ZERO {
                self.lent.retain(|l| l.0 != i as u32);
                self.lent.push((i as u32, best.1.normalize(), w));
            }
        }
        self.lent.sort_by_key(|l| l.0);
    }
}

/// Barycentric weights of the point of a triangle nearest to `p`.
fn nearest(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let n = (b - a).cross(c - a);
    let k = n.length_squared().max(1e-20);
    let w = Vec3::new((b - p).cross(c - p).dot(n), (c - p).cross(a - p).dot(n), (a - p).cross(b - p).dot(n)) / k;
    if w.min_element() >= 0.0 {
        return w;
    }
    let edge = |x: Vec3, y: Vec3| ((p - x).dot(y - x) / (y - x).length_squared().max(1e-20)).clamp(0.0, 1.0);
    let (s, t, u) = (edge(a, b), edge(b, c), edge(c, a));
    [Vec3::new(1.0 - s, s, 0.0), Vec3::new(0.0, 1.0 - t, t), Vec3::new(u, 0.0, 1.0 - u)]
        .into_iter()
        .min_by(|x, y| {
            let d = |w: &Vec3| p.distance_squared(a * w.x + b * w.y + c * w.z);
            d(x).total_cmp(&d(y))
        })
        .unwrap_or(Vec3::X)
}
