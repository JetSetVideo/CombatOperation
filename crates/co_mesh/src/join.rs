//! Putting meshes together: append, mirror, move, remove, weld, open loops.
use crate::topo::{key, Topo};
use crate::{Loop, PMesh, Sel};
use glam::{Affine3A, Vec3};
use std::collections::{HashMap, HashSet};

const ROOT: [(u8, f32); 4] = [(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)];

impl PMesh {
    /// Adds `o` as a separate part. If only one side has skin weights the other hangs on bone 0.
    pub fn append(&mut self, o: PMesh) {
        let n = self.pos.len() as u32;
        if !self.skin.is_empty() || !o.skin.is_empty() {
            self.skin.resize(self.pos.len(), ROOT);
            self.skin.extend(&o.skin);
            self.skin.resize(self.pos.len() + o.pos.len(), ROOT);
        }
        self.pos.extend(o.pos);
        self.uv.extend(o.uv);
        self.faces.extend(o.faces.into_iter().map(|mut f| {
            f.v = f.v.map(|v| v + n);
            f
        }));
        self.hard.extend(o.hard.into_iter().map(|e| (e.0 + n, e.1 + n)));
        self.lent.extend(o.lent.into_iter().map(|l| (l.0 + n, l.1, l.2)));
    }

    /// Mirror image on the other side of x = 0, still facing outward. Bone numbers are copied as they are.
    pub fn mirror_x(&self) -> PMesh {
        let mut m = self.clone();
        let flip = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
        m.pos.iter_mut().for_each(|p| *p = flip(*p));
        m.lent.iter_mut().for_each(|l| l.1 = flip(l.1));
        m.flip();
        m
    }

    /// Turns every face around.
    pub(crate) fn flip(&mut self) {
        for f in &mut self.faces {
            let [a, b, c, d] = f.v;
            f.v = if d == c { [a, c, b, b] } else { [a, d, c, b] };
        }
    }

    /// Moves, turns or scales everything. A mirroring matrix keeps the faces outward.
    pub fn transform(&mut self, t: Affine3A) {
        let n = t.matrix3.inverse().transpose();
        self.pos.iter_mut().for_each(|p| *p = t.transform_point3(*p));
        self.lent.iter_mut().for_each(|l| l.1 = (n * l.1).normalize_or(l.1));
        if t.matrix3.determinant() < 0.0 {
            self.flip();
        }
    }

    pub fn moved(mut self, by: Vec3) -> PMesh {
        self.pos.iter_mut().for_each(|p| *p += by);
        self
    }

    /// Deletes faces and returns the openings they leave, ready for `bridge` or `fill`.
    pub fn remove(&mut self, s: &Sel) -> Vec<Loop> {
        let gone: HashSet<u32> = s.0.iter().copied().collect();
        let mut rim: HashSet<u32> = s.0.iter().flat_map(|i| self.faces[*i as usize].v).collect();
        let mut i = 0;
        self.faces.retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
        let map = self.tidy();
        rim = rim.into_iter().filter_map(|v| map[v as usize]).collect();
        self.open_loops().into_iter().filter(|l| l.0.iter().all(|v| rim.contains(v))).collect()
    }

    /// Drops vertices no face uses. Returns old id -> new id.
    fn tidy(&mut self) -> Vec<Option<u32>> {
        let mut used = vec![false; self.pos.len()];
        self.faces.iter().for_each(|f| f.v.iter().for_each(|v| used[*v as usize] = true));
        let mut n = 0;
        let map: Vec<Option<u32>> = used.iter().map(|u| u.then(|| { n += 1; n - 1 })).collect();
        self.renumber(&map, &used);
        map
    }

    fn renumber(&mut self, map: &[Option<u32>], keep: &[bool]) {
        fn filter<T: Copy>(v: &mut Vec<T>, keep: &[bool]) {
            let mut i = 0;
            v.retain(|_| { i += 1; keep[i - 1] });
        }
        filter(&mut self.pos, keep);
        filter(&mut self.uv, keep);
        if !self.skin.is_empty() {
            filter(&mut self.skin, keep);
        }
        let at = |v: u32| map[v as usize];
        self.faces = self.faces.iter().filter_map(|f| {
            let ids: Option<Vec<u32>> = f.ids().iter().map(|v| at(*v)).collect();
            f.with(&ids?)
        }).collect();
        self.hard = self.hard.iter().filter_map(|e| Some(key(at(e.0)?, at(e.1)?))).filter(|e| e.0 != e.1).collect();
        self.hard.sort_unstable();
        self.hard.dedup();
        self.lent = self.lent.iter().filter_map(|l| Some((at(l.0)?, l.1, l.2))).collect();
        self.lent.sort_by_key(|l| l.0);
        self.lent.dedup_by_key(|l| l.0);
    }

    /// Joins vertices closer than `eps`; the lowest id keeps its place. Two faces glued back to back vanish.
    pub fn weld(&mut self, eps: f32) {
        let eps = eps.max(1e-7);
        let cell = |p: Vec3| (p / eps).floor().as_i64vec3();
        let mut grid: HashMap<glam::I64Vec3, Vec<u32>> = HashMap::new();
        let mut to: Vec<u32> = Vec::with_capacity(self.pos.len());
        for (i, p) in self.pos.iter().enumerate() {
            let mut found = u32::MAX;
            for d in 0..27 {
                let c = cell(*p) + glam::I64Vec3::new(d % 3 - 1, d / 3 % 3 - 1, d / 9 - 1);
                let near = grid.get(&c).into_iter().flatten().filter(|j| self.pos[**j as usize].distance(*p) <= eps);
                found = near.fold(found, |a, b| a.min(*b));
            }
            if found == u32::MAX {
                found = i as u32;
                grid.entry(cell(*p)).or_default().push(found);
            }
            to.push(found);
        }
        let mut seen: HashMap<Vec<u32>, (usize, u32)> = HashMap::new();
        let mut dead = vec![false; self.faces.len()];
        for (i, f) in self.faces.iter_mut().enumerate() {
            let ids: Vec<u32> = f.ids().iter().map(|v| to[*v as usize]).collect();
            let Some(g) = f.with(&ids) else { dead[i] = true; continue };
            *f = g;
            let mut k = g.ids().to_vec();
            let turn = (0..k.len()).min_by_key(|j| k[*j]).unwrap_or(0);
            k.rotate_left(turn);
            let mut back = k.clone();
            back[1..].reverse();
            if let Some((j, _)) = seen.remove(&back) {
                dead[i] = true;
                dead[j] = true;
            } else {
                seen.insert(k, (i, 0));
            }
        }
        self.hard.iter_mut().for_each(|e| *e = key(to[e.0 as usize], to[e.1 as usize]));
        self.hard.retain(|e| e.0 != e.1);
        self.lent.iter_mut().for_each(|l| l.0 = to[l.0 as usize]);
        let mut i = 0;
        self.faces.retain(|_| { i += 1; !dead[i - 1] });
        self.tidy();
    }

    /// Openings of the mesh. Ids run so that a face using them in this order fits the surface around it.
    pub fn open_loops(&self) -> Vec<Loop> {
        let topo = Topo::new(self);
        let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut order = vec![];
        for f in &self.faces {
            let ids = f.ids();
            for k in 0..ids.len() {
                let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                if topo.across(a, b).is_none() {
                    next.entry(b).or_default().push(a);
                    order.push(b);
                }
            }
        }
        let mut out = vec![];
        for s in order {
            let mut l = vec![];
            let mut v = s;
            while let Some(n) = next.get_mut(&v).and_then(|x| x.pop()) {
                l.push(v);
                v = n;
            }
            if l.len() > 2 {
                out.push(Loop(l));
            }
        }
        out
    }
}
