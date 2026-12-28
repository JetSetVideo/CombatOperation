//! The normal law: which edges are drawn, and the normal at every face corner.
use crate::topo::{area_normal, key, Topo, Union};
use crate::{PMesh, GROUP, TAG_BEVEL};
use glam::Vec3;
use std::collections::{BTreeMap, HashSet};

pub(crate) struct Shading {
    /// Normal per face corner.
    pub n: Vec<[Vec3; 4]>,
    /// Smooth run per face corner; two corners share a normal when they have the same run.
    pub run: Vec<[u32; 4]>,
}

/// Angle between the two sides of an edge, taken at its middle, in degrees.
pub(crate) fn mid_angle(s: &Shading, m: &PMesh, f: u32, g: u32, a: u32, b: u32) -> f32 {
    let side = |f: u32| {
        let ids = m.faces[f as usize].ids();
        (0..ids.len()).filter(|k| ids[*k] == a || ids[*k] == b).map(|k| s.n[f as usize][k]).sum::<Vec3>()
    };
    let (x, y) = (side(f), side(g));
    if x == Vec3::ZERO || y == Vec3::ZERO {
        return 0.0;
    }
    x.angle_between(y).to_degrees()
}

impl PMesh {
    /// Every edge with a face on both sides once: (a, b, face with a->b, face with b->a), a < b.
    pub(crate) fn edges(&self, t: &Topo) -> Vec<(u32, u32, u32, u32)> {
        let mut out = Vec::with_capacity(self.faces.len() * 2);
        for (fi, f) in self.faces.iter().enumerate() {
            let ids = f.ids();
            for k in 0..ids.len() {
                let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                if let (true, Some(g)) = (a < b, t.across(a, b)) {
                    out.push((a, b, fi as u32, g));
                }
            }
        }
        out
    }

    /// Smooth below `crease_deg`, split above. A split whose two sides end up less than 40 deg apart becomes smooth again,
    /// because the ink pass would draw it as a grey, flickering line. Edges between two smoothing groups stay split.
    pub fn soften(&mut self, crease_deg: f32) {
        self.soften_where(crease_deg, |_, _| true);
    }

    /// Same, but only edges with `may(a, b)` (vertex ids, a < b) can become lines. For round parts with few sides.
    /// Edges sharper than 75 deg ignore `may`: they are folds, not roundness.
    pub fn soften_where(&mut self, crease_deg: f32, may: impl Fn(u32, u32) -> bool) {
        let topo = Topo::new(self);
        let flat: Vec<Vec3> = self.faces.iter().map(|f| area_normal(&self.pos, f).normalize_or_zero()).collect();
        let forced = |m: &PMesh, f: u32, g: u32| (m.faces[f as usize].smooth ^ m.faces[g as usize].smooth) & GROUP != 0;
        let mut split: Vec<_> = self.edges(&topo).into_iter().filter(|(a, b, f, g)| {
            let (x, y) = (flat[*f as usize], flat[*g as usize]);
            let bend = if x == Vec3::ZERO || y == Vec3::ZERO { 0.0 } else { x.angle_between(y).to_degrees() };
            (bend > crease_deg && (bend > 75.0 || may(*a, *b))) || forced(self, *f, *g)
        }).collect();
        loop {
            self.hard = split.iter().map(|e| key(e.0, e.1)).collect();
            self.hard.sort_unstable();
            let s = self.shading(&topo);
            let before = split.len();
            split.retain(|(a, b, f, g)| forced(self, *f, *g) || mid_angle(&s, self, *f, *g, *a, *b) >= 40.0);
            if split.len() == before {
                return;
            }
        }
    }

    pub(crate) fn shading(&self, topo: &Topo) -> Shading {
        let hard: HashSet<(u32, u32)> = self.hard.iter().copied().collect();
        let mut runs = Union::new(self.faces.len() * 4);
        for (fi, f) in self.faces.iter().enumerate() {
            let ids = f.ids();
            for k in 0..ids.len() {
                let j = (k + 1) % ids.len();
                let (a, b) = (ids[k], ids[j]);
                if hard.contains(&key(a, b)) {
                    continue;
                }
                if let Some((g, gk)) = topo.half.get(&(b, a)) {
                    let n = self.faces[*g as usize].ids().len();
                    // In the neighbour, corner gk sits at b and the next one at a.
                    runs.join(fi as u32 * 4 + j as u32, g * 4 + *gk as u32);
                    runs.join(fi as u32 * 4 + k as u32, g * 4 + ((*gk as usize + 1) % n) as u32);
                }
            }
        }
        // Wide corners weigh more. A bevel takes the normals of its neighbours and gives none, so flat sides stay flat.
        let mut sum = vec![[Vec3::ZERO; 2]; self.faces.len() * 4];
        for (fi, f) in self.faces.iter().enumerate() {
            let (ids, n) = (f.ids(), area_normal(&self.pos, f).normalize_or_zero());
            for k in 0..ids.len() {
                let p = |i: usize| self.pos[ids[i % ids.len()] as usize];
                let (a, b) = (p(k + 1) - p(k), p(k + ids.len() - 1) - p(k));
                if a != Vec3::ZERO && b != Vec3::ZERO {
                    sum[runs.root((fi * 4 + k) as u32) as usize][(f.tag == TAG_BEVEL) as usize] += n * a.angle_between(b);
                }
            }
        }
        let lent: BTreeMap<u32, (Vec3, f32)> = self.lent.iter().map(|l| (l.0, (l.1, l.2))).collect();
        let mut out = Shading { n: vec![[Vec3::ZERO; 4]; self.faces.len()], run: vec![[0; 4]; self.faces.len()] };
        for (fi, f) in self.faces.iter().enumerate() {
            for (k, v) in f.ids().iter().enumerate() {
                let r = runs.root((fi * 4 + k) as u32);
                let [main, bevel] = sum[r as usize];
                let own = main.try_normalize().unwrap_or(bevel.normalize_or(Vec3::Y));
                out.run[fi][k] = r;
                out.n[fi][k] = match lent.get(v) {
                    Some((n, w)) => (own * (1.0 - w) + *n * *w).normalize_or(own),
                    None => own,
                };
            }
        }
        out
    }

    /// One averaged normal per vertex, ignoring splits.
    pub fn vertex_normals(&self) -> Vec<Vec3> {
        let mut out = vec![Vec3::ZERO; self.pos.len()];
        for f in &self.faces {
            let (ids, n) = (f.ids(), area_normal(&self.pos, f).normalize_or_zero());
            for k in 0..ids.len() {
                let p = |i: usize| self.pos[ids[i % ids.len()] as usize];
                let (a, b) = (p(k + 1) - p(k), p(k + ids.len() - 1) - p(k));
                if a != Vec3::ZERO && b != Vec3::ZERO {
                    out[ids[k] as usize] += n * a.angle_between(b);
                }
            }
        }
        out.iter_mut().for_each(|n| *n = n.normalize_or_zero());
        out
    }
}
