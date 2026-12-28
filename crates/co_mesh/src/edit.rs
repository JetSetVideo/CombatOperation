//! Selections, extrude, inset.
use crate::topo::{area_normal, corners_by_vertex, Topo, Union};
use crate::{Face, PMesh, Sel};
use glam::Vec3;
use std::collections::HashSet;

impl Sel {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl PMesh {
    /// Faces for which `f(centre, normal, tag)` holds.
    pub fn select(&self, f: impl Fn(Vec3, Vec3, u8) -> bool) -> Sel {
        let hit = |x: &Face| f(self.centre(x), area_normal(&self.pos, x).normalize_or_zero(), x.tag);
        Sel((0..self.faces.len() as u32).filter(|i| hit(&self.faces[*i as usize])).collect())
    }
    pub fn tagged(&self, tag: u8) -> Sel {
        self.select(|_, _, t| t == tag)
    }
    pub fn all(&self) -> Sel {
        Sel((0..self.faces.len() as u32).collect())
    }
    fn centre(&self, f: &Face) -> Vec3 {
        f.ids().iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / f.ids().len() as f32
    }
    fn each(&mut self, s: &Sel, f: impl Fn(&mut Face)) {
        s.0.iter().for_each(|i| f(&mut self.faces[*i as usize]));
    }
    pub fn paint(&mut self, s: &Sel, rgb: [u8; 3]) {
        self.each(s, |f| f.rgb = rgb);
    }
    pub fn set_tag(&mut self, s: &Sel, tag: u8) {
        self.each(s, |f| f.tag = tag);
    }
    /// Puts faces in a smoothing group (0..=16383). The border to every other group is a drawn line after `soften`.
    pub fn set_group(&mut self, s: &Sel, group: u16) {
        self.each(s, |f| f.smooth = f.smooth & !crate::GROUP | group & crate::GROUP);
    }
    /// No overshoot corners on this mesh: faces, hands, hats.
    pub fn quiet(&mut self) {
        self.faces.iter_mut().for_each(|f| f.smooth |= crate::QUIET);
    }

    /// Copy of vertex `v` at `p`, with its uv and skin.
    pub(crate) fn copy_vertex(&mut self, v: u32, p: Vec3) -> u32 {
        self.pos.push(p);
        self.uv.push(self.uv[v as usize]);
        if let Some(s) = self.skin.get(v as usize).copied() {
            self.skin.push(s);
        }
        self.pos.len() as u32 - 1
    }

    /// Cuts the selection loose along its border and closes the gap with new quads, still without area.
    /// The selected faces keep their ids and get new border vertices, placed by `at(mesh, sector, old vertex)`.
    fn detach(&mut self, s: &Sel, at: &dyn Fn(&PMesh, &crate::topo::Sector, u32) -> Vec3) -> Vec<bool> {
        let topo = Topo::new(self);
        let mut on = vec![false; self.faces.len()];
        s.0.iter().for_each(|i| on[*i as usize] = true);
        let side = |a: u32, b: u32| topo.half.get(&(a, b)).is_some_and(|f| on[f.0 as usize]);
        let cut = |a: u32, b: u32| side(a, b) != side(b, a);
        let mut new_ids: Vec<(u32, u8, u32)> = vec![];
        let around = corners_by_vertex(self);
        let count = self.pos.len() as u32;
        for v in 0..count {
            let here = &around[v as usize];
            if !here.iter().any(|c| on[c.0 as usize]) {
                continue;
            }
            for sec in topo.sectors(self, v, here, &cut) {
                if !sec.full && on[sec.corners[0].0 as usize] {
                    let p = at(self, &sec, v);
                    let id = self.copy_vertex(v, p);
                    new_ids.extend(sec.corners.iter().map(|c| (c.0, c.1, id)));
                }
            }
        }
        let old = self.faces.clone();
        let mut fresh: Vec<Vec<u32>> = old.iter().map(|f| f.ids().to_vec()).collect();
        new_ids.iter().for_each(|(f, k, id)| fresh[*f as usize][*k as usize] = *id);
        for i in &s.0 {
            let (f, to) = (old[*i as usize], &fresh[*i as usize]);
            self.faces[*i as usize] = f.with(to).unwrap_or(f);
            let ids = f.ids();
            for k in 0..ids.len() {
                let j = (k + 1) % ids.len();
                if cut(ids[k], ids[j]) {
                    self.faces.extend(f.with(&[ids[k], ids[j], to[j], to[k]]));
                }
            }
        }
        on
    }

    /// Connected parts of a selection, as one part number per selected face.
    fn parts(&self, s: &Sel) -> Vec<u32> {
        let mut u = Union::new(self.pos.len());
        for i in &s.0 {
            let ids = self.faces[*i as usize].ids();
            ids.iter().for_each(|v| u.join(ids[0], *v));
        }
        s.0.iter().map(|i| u.root(self.faces[*i as usize].v[0])).collect()
    }

    /// Pulls the selected faces out (or pushes them in) by `by`, scaled around the middle of each connected part.
    /// Returns the moved faces; the new side walls stand at the end of `faces`.
    pub fn extrude(&mut self, s: &Sel, by: Vec3, scale: f32) -> Sel {
        self.detach(s, &|m, _, v| m.pos[v as usize]);
        let part = self.parts(s);
        let mut names = part.clone();
        names.sort_unstable();
        names.dedup();
        for name in names {
            let mine: Vec<Face> = s.0.iter().zip(&part).filter(|x| *x.1 == name).map(|x| self.faces[*x.0 as usize]).collect();
            let (mut c, mut w) = (Vec3::ZERO, 0.0);
            for f in &mine {
                let a = area_normal(&self.pos, f).length();
                c += self.centre(f) * a;
                w += a;
            }
            let c = if w > 0.0 { c / w } else { self.centre(&mine[0]) };
            let ids: HashSet<u32> = mine.iter().flat_map(|f| f.v).collect();
            for v in 0..self.pos.len() as u32 {
                if ids.contains(&v) {
                    let p = &mut self.pos[v as usize];
                    *p = c + (*p - c) * scale + by;
                }
            }
        }
        s.clone()
    }

    /// Shrinks each connected part of the selection inside its own border by `width` and moves it `depth` along its
    /// normal (below 0 = cut in). Returns the moved faces.
    pub fn inset(&mut self, s: &Sel, width: f32, depth: f32) -> Sel {
        let normal = |m: &PMesh, corners: &mut dyn Iterator<Item = u32>| {
            let n: Vec<Vec3> = corners.map(|f| area_normal(&m.pos, &m.faces[f as usize]).normalize_or_zero()).collect();
            let sum = n.iter().sum::<Vec3>().normalize_or_zero();
            let lean = n.iter().map(|x| x.dot(sum)).sum::<f32>() / n.len().max(1) as f32;
            sum * depth / lean.max(0.5)
        };
        // Depth first, on the untouched surface: border sectors carry it in `at`, inner vertices get it here.
        let around = corners_by_vertex(self);
        let on: HashSet<u32> = s.0.iter().copied().collect();
        let topo = Topo::new(self);
        let inner: Vec<(usize, Vec3)> = (0..self.pos.len()).filter(|v| {
            let here = &around[*v];
            let closed = |c: &(u32, u8)| {
                let ids = self.faces[c.0 as usize].ids();
                topo.half.contains_key(&(ids[(c.1 as usize + 1) % ids.len()], *v as u32))
            };
            !here.is_empty() && here.iter().all(|c| on.contains(&c.0) && closed(c))
        }).map(|v| (v, normal(self, &mut around[v].iter().map(|c| c.0)))).collect();
        self.detach(s, &|m, sec, v| sec.inside(m, v, width) + normal(m, &mut sec.corners.iter().map(|c| c.0)));
        inner.into_iter().for_each(|(v, d)| self.pos[v] += d);
        s.clone()
    }
}
