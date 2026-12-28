//! `check` (is the mesh sound?) and `bake` (buffers for a renderer).
use crate::normals::mid_angle;
use crate::topo::{area_normal, Topo, Union};
use crate::{Face, PMesh, QUIET, WRAP_U};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub tris: usize,
    /// Edges with a face on one side only.
    pub open_edges: usize,
    /// Directed edges used by two faces: flipped neighbours or more than two faces on one edge.
    pub bad_edges: usize,
    /// Separate parts whose surface faces inward.
    pub inside_out: usize,
    /// Faces without area.
    pub flat_faces: usize,
    /// Quads folded over themselves.
    pub folded: usize,
    pub split_edges: usize,
    /// Split edges whose sides differ by 20 to 40 deg: forbidden, they flicker.
    pub band_edges: usize,
    /// Smooth edges bent more than 75 deg that `soften` would split: it was forgotten after an edit.
    pub unsoftened: usize,
    pub volume: f32,
}

impl Report {
    /// Closed, facing outward, no broken face.
    pub fn solid(&self) -> bool {
        self.open_edges == 0 && self.sound()
    }
    /// Same, but openings are allowed.
    pub fn sound(&self) -> bool {
        self.tris > 0 && self.bad_edges + self.inside_out + self.flat_faces + self.folded == 0
    }
    /// The normal law of SCULPT-2 holds.
    pub fn lawful(&self) -> bool {
        self.band_edges + self.unsoftened == 0
    }
}

/// Drawn corner for overshoot strokes: two split edges leave `pos` along `dir_a` and `dir_b`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Corner {
    pub pos: Vec3,
    pub dir_a: Vec3,
    pub dir_b: Vec3,
}

/// Buffers with split vertices. `rgba` is linear, as Bevy's `ATTRIBUTE_COLOR` wants it. `joints`/`weights` may be empty.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Baked {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub rgba: Vec<[f32; 4]>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
    pub corners: Vec<Corner>,
}

fn linear(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

impl PMesh {
    /// Corner numbers (0..4) of the triangles of a face. Quads are cut so they do not fold, else along the short diagonal.
    pub(crate) fn cut(&self, f: &Face) -> ([[usize; 3]; 2], usize) {
        if f.v[3] == f.v[2] {
            return ([[0, 1, 2]; 2], 1);
        }
        let p = f.v.map(|i| self.pos[i as usize]);
        let n = area_normal(&self.pos, f);
        let worst = |t: [[usize; 3]; 2]| t.map(|t| (p[t[1]] - p[t[0]]).cross(p[t[2]] - p[t[0]]).dot(n)).into_iter().fold(f32::MAX, f32::min);
        let (x, y) = ([[0, 1, 2], [0, 2, 3]], [[0, 1, 3], [1, 2, 3]]);
        let (wx, wy) = (worst(x), worst(y));
        let short = p[1].distance(p[3]) < p[0].distance(p[2]) * 0.999;
        let second = if wx <= 0.0 || wy <= 0.0 { wy > wx } else { short };
        (if second { y } else { x }, 2)
    }

    /// Triangles as vertex ids.
    pub fn triangles(&self) -> Vec<[u32; 3]> {
        self.faces.iter().flat_map(|f| {
            let (t, n) = self.cut(f);
            (0..n).map(move |i| t[i].map(|k| f.v[k]))
        }).collect()
    }

    pub fn check(&self) -> Report {
        let topo = Topo::new(self);
        let mut r = Report::default();
        let mut parts = Union::new(self.pos.len());
        for f in &self.faces {
            let (t, n) = self.cut(f);
            r.tris += n;
            let an = area_normal(&self.pos, f);
            r.flat_faces += (an.length() < 1e-10) as usize;
            r.folded += t[..n].iter().any(|t| {
                let p = t.map(|k| self.pos[f.v[k] as usize]);
                (p[1] - p[0]).cross(p[2] - p[0]).dot(an) < 0.0
            }) as usize;
            let ids = f.ids();
            r.bad_edges += ids.len();
            for k in 0..ids.len() {
                parts.join(ids[k], ids[(k + 1) % ids.len()]);
                r.open_edges += topo.across(ids[k], ids[(k + 1) % ids.len()]).is_none() as usize;
            }
        }
        r.bad_edges -= topo.half.len();
        // Volume of each part, measured from its own middle so that an open part still has a clear sign.
        let mut mid = vec![(Vec3::ZERO, 0.0f32); self.pos.len()];
        let tris = self.triangles();
        for t in &tris {
            let m = &mut mid[parts.root(t[0]) as usize];
            m.0 += t.iter().map(|i| self.pos[*i as usize]).sum::<Vec3>();
            m.1 += 3.0;
        }
        let mut vol = vec![0.0f32; self.pos.len()];
        for t in &tris {
            let k = parts.root(t[0]) as usize;
            let p = t.map(|i| self.pos[i as usize] - mid[k].0 / mid[k].1);
            vol[k] += p[0].dot(p[1].cross(p[2])) / 6.0;
        }
        r.inside_out = vol.iter().filter(|v| **v < -1e-10).count();
        r.volume = vol.iter().sum();
        let s = self.shading(&topo);
        let mut sharp = vec![];
        for (a, b, f, g) in self.edges(&topo) {
            if self.hard.binary_search(&(a, b)).is_ok() {
                r.split_edges += 1;
                r.band_edges += (20.0..40.0).contains(&mid_angle(&s, self, f, g, a, b)) as usize;
            } else {
                let n = |f: u32| area_normal(&self.pos, &self.faces[f as usize]);
                let flat = n(f).length() < 1e-10 || n(g).length() < 1e-10;
                let lent = self.lent.iter().any(|l| l.0 == a || l.0 == b);
                if !flat && !lent && n(f).angle_between(n(g)).to_degrees() > 75.0 {
                    sharp.push((a, b));
                }
            }
        }
        // Some sharp edges are smooth by the law (their sides end up under 40 deg apart): ask `soften` itself.
        if !sharp.is_empty() {
            let mut again = self.clone();
            again.soften_where(crate::CREASE, |a, b| self.hard.binary_search(&(a, b)).is_ok());
            r.unsoftened = sharp.iter().filter(|e| again.hard.binary_search(e).is_ok()).count();
        }
        r
    }

    /// Splits vertices where normal, colour or the uv seam differ.
    pub fn bake(&self) -> Baked {
        let topo = Topo::new(self);
        let s = self.shading(&topo);
        let mut out = Baked { corners: self.corners(&topo), ..Baked::default() };
        let mut known: HashMap<(u32, u32, [u8; 3], bool), u32> = HashMap::new();
        for (fi, f) in self.faces.iter().enumerate() {
            let ids = f.ids();
            let u = |v: u32| self.uv[v as usize].x;
            let (lo, hi) = ids.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(u(*v)), a.1.max(u(*v))));
            let seam = f.smooth & WRAP_U != 0 && hi - lo > 0.5;
            let (t, n) = self.cut(f);
            for k in t[..n].iter().flatten() {
                let v = f.v[*k];
                let shift = seam && u(v) < 0.5;
                let id = *known.entry((v, s.run[fi][*k], f.rgb, shift)).or_insert_with(|| {
                    out.pos.push(self.pos[v as usize].to_array());
                    out.nrm.push(s.n[fi][*k].to_array());
                    out.uv.push((self.uv[v as usize] + Vec2::X * shift as u8 as f32).to_array());
                    let [r, g, b] = f.rgb.map(linear);
                    out.rgba.push([r, g, b, 1.0]);
                    if let Some(w) = self.skin.get(v as usize) {
                        out.joints.push(w.map(|x| x.0 as u16));
                        out.weights.push(w.map(|x| x.1));
                    }
                    out.pos.len() as u32 - 1
                });
                out.idx.push(id);
            }
        }
        out
    }

    /// `bake`, cut into one buffer per face tag (ascending), for a renderer with one material per part. Normals are those of
    /// the whole mesh, so a seam between two colours stays smooth. `corners` stay in the first one.
    pub fn bake_by_tag(&self) -> Vec<(u8, Baked)> {
        let all = self.bake();
        let of: Vec<u8> = self.faces.iter().flat_map(|f| std::iter::repeat_n(f.tag, self.cut(f).1)).collect();
        let mut tags = of.clone();
        tags.sort_unstable();
        tags.dedup();
        let mut out: Vec<(u8, Baked)> = tags.iter().map(|tag| {
            let (mut b, mut new) = (Baked::default(), HashMap::new());
            for (t, _) in all.idx.chunks(3).zip(&of).filter(|(_, k)| *k == tag) {
                for i in t {
                    let id = *new.entry(*i).or_insert_with(|| {
                        let i = *i as usize;
                        b.pos.push(all.pos[i]);
                        b.nrm.push(all.nrm[i]);
                        b.uv.push(all.uv[i]);
                        b.rgba.push(all.rgba[i]);
                        b.joints.extend(all.joints.get(i));
                        b.weights.extend(all.weights.get(i));
                        b.pos.len() as u32 - 1
                    });
                    b.idx.push(id);
                }
            }
            (*tag, b)
        }).collect();
        if let Some(first) = out.first_mut() {
            first.1.corners = all.corners;
        }
        out
    }

    /// One entry per vertex where at least two convex split edges meet at an angle of 20 to 130 deg.
    fn corners(&self, topo: &Topo) -> Vec<Corner> {
        let mut at: Vec<Vec<Vec3>> = vec![vec![]; self.pos.len()];
        for (a, b, f, g) in self.edges(topo) {
            let (f, g) = (&self.faces[f as usize], &self.faces[g as usize]);
            if self.hard.binary_search(&(a, b)).is_err() || (f.smooth | g.smooth) & QUIET != 0 {
                continue;
            }
            let (pa, pb) = (self.pos[a as usize], self.pos[b as usize]);
            let mid = |f: &Face| f.ids().iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / f.ids().len() as f32;
            if area_normal(&self.pos, f).dot(mid(g) - pa) < 0.0 {
                at[a as usize].push(pb - pa);
                at[b as usize].push(pa - pb);
            }
        }
        let mut out = vec![];
        for (v, d) in at.iter_mut().enumerate() {
            d.sort_by(|x, y| y.length().total_cmp(&x.length()));
            let pair = d.iter().enumerate().find_map(|(i, x)| d[i + 1..].iter().find(|y| (20.0..130.0).contains(&x.angle_between(**y).to_degrees())).map(|y| (*x, *y)));
            if let Some((x, y)) = pair {
                out.push(Corner { pos: self.pos[v], dir_a: x.normalize(), dir_b: y.normalize() });
            }
        }
        out
    }
}
