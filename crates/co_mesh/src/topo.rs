//! Who touches whom: directed edges, sectors around a vertex, union-find.
use crate::{Face, PMesh};
use glam::Vec3;
use std::collections::HashMap;

pub(crate) fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

pub(crate) struct Union(pub Vec<u32>);
impl Union {
    pub fn new(n: usize) -> Self {
        Self((0..n as u32).collect())
    }
    pub fn root(&mut self, mut a: u32) -> u32 {
        while self.0[a as usize] != a {
            self.0[a as usize] = self.0[self.0[a as usize] as usize];
            a = self.0[a as usize];
        }
        a
    }
    /// The lowest id stays the root, so the result does not depend on the order of the calls.
    pub fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

/// Newell normal times area.
pub(crate) fn area_normal(pos: &[Vec3], f: &Face) -> Vec3 {
    let p = |i: usize| pos[f.v[i] as usize];
    if f.v[3] == f.v[2] {
        (p(1) - p(0)).cross(p(2) - p(0)) * 0.5
    } else {
        (p(2) - p(0)).cross(p(3) - p(1)) * 0.5
    }
}

/// Directed edge (a, b) -> (face, corner of a). The face on the other side owns (b, a).
pub(crate) struct Topo {
    pub half: HashMap<(u32, u32), (u32, u8)>,
}

/// A run of faces around one vertex between two cut edges, counter-clockwise.
pub(crate) struct Sector {
    /// (face, corner)
    pub corners: Vec<(u32, u8)>,
    /// Neighbour vertex at the end of the run.
    pub to: u32,
    pub angle: f32,
    /// The run goes all the way round and no edge is cut.
    pub full: bool,
}

impl Topo {
    pub fn new(m: &PMesh) -> Self {
        let mut half = HashMap::with_capacity(m.faces.len() * 4);
        for (fi, f) in m.faces.iter().enumerate() {
            let ids = f.ids();
            for k in 0..ids.len() {
                half.entry((ids[k], ids[(k + 1) % ids.len()])).or_insert((fi as u32, k as u8));
            }
        }
        Self { half }
    }

    pub fn across(&self, a: u32, b: u32) -> Option<u32> {
        self.half.get(&(b, a)).map(|x| x.0)
    }

    /// Splits the faces around `v` at every edge for which `cut(v, other)` holds and at open edges.
    /// `around` = all (face, corner) at `v`, in face order.
    pub fn sectors(&self, m: &PMesh, v: u32, around: &[(u32, u8)], cut: &dyn Fn(u32, u32) -> bool) -> Vec<Sector> {
        let step = |c: (u32, u8)| {
            let ids = m.faces[c.0 as usize].ids();
            let (n, k) = (ids.len(), c.1 as usize);
            (ids[(k + 1) % n], ids[(k + n - 1) % n])
        };
        let mut seen = vec![false; around.len()];
        let mut out: Vec<Sector> = Vec::new();
        let is_start = |c: (u32, u8)| {
            let next = step(c).0;
            cut(v, next) || !self.half.contains_key(&(next, v))
        };
        let mut starts: Vec<usize> = (0..around.len()).filter(|i| is_start(around[*i])).collect();
        starts.extend(0..around.len());
        for s in starts {
            if seen[s] {
                continue;
            }
            let mut sec = Sector { corners: vec![], to: v, angle: 0.0, full: false };
            let mut c = around[s];
            loop {
                let Some(i) = around.iter().position(|x| *x == c) else { break };
                if seen[i] {
                    sec.full = true;
                    break;
                }
                seen[i] = true;
                let (next, prev) = step(c);
                let p = m.pos[v as usize];
                sec.angle += (m.pos[next as usize] - p).angle_between(m.pos[prev as usize] - p);
                sec.corners.push(c);
                sec.to = prev;
                if cut(v, prev) {
                    break;
                }
                match self.half.get(&(v, prev)) {
                    Some(n) => c = *n,
                    None => break,
                }
            }
            out.push(sec);
        }
        out
    }
}

/// All (face, corner) at each vertex, in face order.
pub(crate) fn corners_by_vertex(m: &PMesh) -> Vec<Vec<(u32, u8)>> {
    let mut out = vec![Vec::new(); m.pos.len()];
    for (fi, f) in m.faces.iter().enumerate() {
        for (k, v) in f.ids().iter().enumerate() {
            out[*v as usize].push((fi as u32, k as u8));
        }
    }
    out
}

impl Sector {
    /// Point on the surface, inside the sector, `w` away from both bounding edges. Slides along a sharp uncut edge.
    pub fn inside(&self, m: &PMesh, v: u32, w: f32) -> Vec3 {
        let p = m.pos[v as usize];
        let dir = |i: u32| (m.pos[i as usize] - p).normalize_or_zero();
        let (mut at, mut best) = (0.0f32, None);
        for (n, c) in self.corners.iter().enumerate() {
            let f = &m.faces[c.0 as usize];
            let (ids, k) = (f.ids(), c.1 as usize);
            let (a, b) = (dir(ids[(k + 1) % ids.len()]), dir(ids[(k + ids.len() - 1) % ids.len()]));
            if n > 0 {
                let g = &m.faces[self.corners[n - 1].0 as usize];
                let bend = area_normal(&m.pos, g).angle_between(area_normal(&m.pos, f)).to_degrees();
                let gap: f32 = at.min(self.angle - at);
                if bend > 35.0 && gap > 0.2 && best.is_none_or(|(g, _)| gap > g) {
                    best = Some((gap, a));
                }
            }
            at += a.angle_between(b);
        }
        let (mut at, half) = (0.0, self.angle * 0.5);
        let (gap, d) = best.unwrap_or_else(|| {
            for c in &self.corners {
                let ids = m.faces[c.0 as usize].ids();
                let k = c.1 as usize;
                let (a, b) = (dir(ids[(k + 1) % ids.len()]), dir(ids[(k + ids.len() - 1) % ids.len()]));
                let t = a.angle_between(b);
                if at + t >= half - 1e-4 {
                    let side = (b - a * a.dot(b)).normalize_or_zero();
                    let (s, co) = (half - at).sin_cos();
                    return (half, a * co + side * s);
                }
                at += t;
            }
            (half, Vec3::ZERO)
        });
        p + d * (w / gap.sin().max(0.35))
    }
}
