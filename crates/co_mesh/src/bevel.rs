//! Bevel: every selected edge becomes a strip, every corner a small patch.
use crate::topo::{area_normal, corners_by_vertex, key, Topo};
use crate::{Face, PMesh, Sel, ALL_TAGS, TAG_BEVEL};
use glam::Vec3;
use std::collections::{HashMap, HashSet};

impl PMesh {
    /// Cuts the convex edges (bent 35 deg or more) of all faces with `tag` (or `ALL_TAGS`) back by `width`, with 1 flat or
    /// 2 rounded steps. On a box both come out smooth after `soften`: one line from afar, a highlight up close. Returns the new faces, which carry `TAG_BEVEL`. Narrow faces limit the width by themselves.
    pub fn bevel(&mut self, tag: u8, width: f32, steps: u8) -> Sel {
        let topo = Topo::new(self);
        let normal = |m: &PMesh, f: u32| area_normal(&m.pos, &m.faces[f as usize]);
        let edges: Vec<(u32, u32, u32, u32)> = self.edges(&topo).into_iter().filter(|(a, _, f, g)| {
            let (x, y) = (&self.faces[*f as usize], &self.faces[*g as usize]);
            let (nx, ny) = (normal(self, *f), normal(self, *g));
            let mid = y.ids().iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / y.ids().len() as f32;
            (tag == ALL_TAGS || x.tag == tag || y.tag == tag)
                && nx.angle_between(ny).to_degrees() >= 35.0
                && nx.dot(mid - self.pos[*a as usize]) < 0.0
        }).collect();
        let first = self.faces.len() as u32;
        if edges.is_empty() || width <= 0.0 {
            return Sel::default();
        }
        let chosen: HashSet<(u32, u32)> = edges.iter().map(|e| key(e.0, e.1)).collect();
        let cut = |a: u32, b: u32| chosen.contains(&key(a, b));
        let around = corners_by_vertex(self);
        let count = self.pos.len() as u32;
        let ends: HashSet<u32> = edges.iter().flat_map(|e| [e.0, e.1]).collect();
        let round = steps >= 2;
        let mut place: HashMap<(u32, u8), u32> = HashMap::new(); // (face, corner) -> new vertex
        let mut middle: HashMap<(u32, u32), u32> = HashMap::new(); // (vertex, far end of the edge) -> middle of a round strip
        let mut patches: Vec<(Face, Vec<u32>)> = vec![];
        for v in (0..count).filter(|v| ends.contains(v)) {
            let here = &around[v as usize];
            let p = self.pos[v as usize];
            let far = here.iter().flat_map(|c| {
                let ids = self.faces[c.0 as usize].ids();
                let (n, k) = (ids.len(), c.1 as usize);
                [ids[(k + 1) % n], ids[(k + n - 1) % n]]
            });
            let room = far.map(|o| self.pos[o as usize].distance(p)).fold(f32::MAX, f32::min) * 0.45;
            let secs = topo.sectors(self, v, here, &cut);
            let whole = secs.iter().map(|s| s.corners.len()).sum::<usize>() == here.len()
                && secs.iter().all(|s| cut(v, s.to));
            let mut spots: Vec<u32> = vec![];
            for s in &secs {
                // A line that ends here runs out into the old corner point.
                let id = if s.full || secs.len() == 1 {
                    v
                } else {
                    let mut q = s.inside(self, v, width);
                    let d = q.distance(p);
                    if d > room {
                        q = p + (q - p) * (room / d);
                    }
                    self.copy_vertex(v, q)
                };
                spots.push(id);
                s.corners.iter().for_each(|c| {
                    place.insert(*c, id);
                });
            }
            let n = secs.len();
            if n < 2 {
                continue;
            }
            // Sectors run counter-clockwise, but the list starts anywhere: follow the shared edges.
            let next = |i: usize| secs.iter().position(|s| {
                let c = s.corners[0];
                let ids = self.faces[c.0 as usize].ids();
                ids[(c.1 as usize + 1) % ids.len()] == secs[i].to
            });
            let mut order = vec![0usize];
            while let Some(j) = next(order[order.len() - 1]) {
                if order.contains(&j) {
                    break;
                }
                order.push(j);
            }
            let like = Face { tag: TAG_BEVEL, ..self.faces[secs[0].corners[0].0 as usize] };
            let mut mids: Vec<u32> = vec![];
            if round {
                for w in 0..n {
                    let (a, b) = (order[w % order.len()], order[(w + 1) % order.len()]);
                    if !cut(v, secs[a].to) {
                        continue;
                    }
                    let id = if n == 2 && !mids.is_empty() {
                        mids[0]
                    } else {
                        let (x, y) = (self.pos[spots[a] as usize], self.pos[spots[b] as usize]);
                        // Three equal bends across the strip (30-30-30 on a box edge), so no bend reaches the crease.
                        let chord = (x + y) * 0.5;
                        let along = (self.pos[secs[a].to as usize] - p).normalize_or_zero();
                        let edge = if n == 2 { p } else { p + along * (chord - p).dot(along) };
                        let (h, c) = (edge.distance(chord), x.distance(y) * 0.5);
                        let rise = c * (h.atan2(c) / 3.0).tan();
                        self.copy_vertex(v, chord + (edge - chord) * (rise / h.max(1e-9)))
                    };
                    middle.insert((v, secs[a].to), id);
                    mids.push(id);
                }
            }
            if n < 3 || !whole {
                continue;
            }
            let ring: Vec<u32> = order.iter().map(|i| spots[*i]).collect();
            if !round && n <= 4 {
                patches.push((like, ring));
                continue;
            }
            let mean = |m: &PMesh, l: &[u32]| l.iter().map(|i| m.pos[*i as usize]).sum::<Vec3>() / l.len() as f32;
            let outer = mean(self, &ring);
            let c = if round { mean(self, &mids).lerp(p, 0.15) } else { outer };
            let c = self.copy_vertex(v, c);
            for i in 0..n {
                patches.push(if round {
                    (like, vec![c, mids[(i + n - 1) % n], ring[i], mids[i]])
                } else {
                    (like, vec![c, ring[i], ring[(i + 1) % n]])
                });
            }
        }
        let old = self.faces.clone();
        let corner = |f: u32, v: u32| {
            let k = old[f as usize].ids().iter().position(|x| *x == v).unwrap_or(0);
            place.get(&(f, k as u8)).copied().unwrap_or(v)
        };
        for (fi, f) in self.faces.iter_mut().enumerate() {
            let ids: Vec<u32> = old[fi].ids().iter().map(|v| corner(fi as u32, *v)).collect();
            *f = f.with(&ids).unwrap_or(*f);
        }
        for (a, b, f, g) in edges {
            let like = Face { tag: TAG_BEVEL, ..old[f as usize] };
            let (fa, fb, ga, gb) = (corner(f, a), corner(f, b), corner(g, a), corner(g, b));
            if round {
                let ma = middle.get(&(a, b)).copied().unwrap_or(a);
                let mb = middle.get(&(b, a)).copied().unwrap_or(b);
                self.faces.extend(like.with(&[fb, fa, ma, mb]));
                self.faces.extend(like.with(&[mb, ma, ga, gb]));
            } else {
                self.faces.extend(like.with(&[fb, fa, ga, gb]));
            }
        }
        self.faces.extend(patches.into_iter().filter_map(|(f, ids)| f.with(&ids)));
        Sel((first..self.faces.len() as u32).collect())
    }
}
