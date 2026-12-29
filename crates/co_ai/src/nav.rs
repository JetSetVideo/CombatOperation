//! Navigation for bots: a multi-layer walkable grid built from the level's AABB
//! solids, A* over it, string pulling (greedy line-of-walk smoothing), local
//! rebuild when solids appear/disappear (destruction), a path follower and
//! local avoidance between bots.
//!
//! Grid: square columns of `cell` metres over the level bounds. Each column holds
//! up to [`LAYERS`] standing heights (multi-floor): the base ground (y = 0) plus the
//! top of every solid whose footprint covers the column centre, kept when an agent
//! of `radius` fits there: no solid (inflated by `radius` in x/z) occupies the body
//! span `[y + step, y + height]` (anything lower than `step` is steppable).
//! Neighbours: 8-connected, |dy| <= `step`, diagonals only when both orthogonal
//! moves exist (no corner cutting through a wall).
use co_core::{Aabb, Terrain, Vec3};
use std::cmp::Reverse;
use std::sync::atomic::{AtomicU16, Ordering};
use std::collections::BinaryHeap;

/// Standing heights kept per column (ground + floors/roofs).
pub const LAYERS: usize = 8;
/// Spatial-hash tile size for the solids, metres.
const BUCKET: f32 = 4.0;
/// Half foot span used to bridge floor cracks (metres). The client's bot mover uses the same rule.
pub const FOOT_SPAN: f32 = 0.15;
/// Body radius of the client's bot mover (`bots.rs::body_blocked`).
pub const BODY_R: f32 = 0.3;
/// Longest straight segment string pulling may produce (metres).
pub const MAX_SEGMENT: f32 = 40.0;
/// Hard cap on columns per axis (a 300 m map at 0.5 m).
const MAX_COLS: usize = 640;

#[derive(Clone, Copy, Debug)]
pub struct NavParams {
    /// Column size, metres.
    pub cell: f32,
    /// Agent radius (clearance to walls), metres.
    pub radius: f32,
    /// Max step up/down between neighbours, metres.
    pub step: f32,
    /// Standing clearance, metres.
    pub height: f32,
    /// A* expansion budget per query.
    pub max_expand: usize,
    /// Wall-clock budget per query in µs (checked every 128 expansions; over budget -> Partial
    /// toward the closest explored node, string pulling skipped). Infinite by default (tests);
    /// the client sets 1000 µs so one plan can never eat a frame.
    pub max_plan_us: f32,
}

impl Default for NavParams {
    fn default() -> Self {
        Self { cell: 0.5, radius: 0.35, step: 0.55, height: 1.7, max_expand: 8_000, max_plan_us: f32::INFINITY }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathStatus {
    /// Full path to the (snapped) goal.
    Found,
    /// Goal unreachable (or budget exhausted): path to the explored node closest to it.
    Partial,
    /// Start or goal could not be snapped onto the grid.
    NoGrid,
}

#[derive(Debug, Default)]
pub struct NavGrid {
    pub p: NavParams,
    pub min_x: f32,
    pub min_z: f32,
    pub w: usize,
    pub h: usize,
    /// `w * h * LAYERS` standing heights; NaN = no node.
    ys: Vec<f32>,
    /// Solid whose top supports each node (u32::MAX = base ground).
    sup: Vec<u32>,
    /// Lazy cache of the expensive edge checks per node: bit 8+k = direction k computed,
    /// bit k = walkable. Cleared for rebuilt columns (+1 ring).
    edges: Vec<AtomicU16>,
    solids: Vec<Aabb>,
    /// Holes and height patches of the base ground (flat by default).
    terrain: Terrain,
    bw: usize,
    bh: usize,
    bstart: Vec<u32>,
    bitems: Vec<u32>,
    /// Bumped by every (re)build; agents replan when their version differs.
    pub version: u32,
}

/// Re-usable A* buffers (no allocation per query once warm).
#[derive(Clone, Debug, Default)]
pub struct NavScratch {
    g: Vec<f32>,
    parent: Vec<u32>,
    open_gen: Vec<u32>,
    closed_gen: Vec<u32>,
    gen: u32,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
    nodes: Vec<u32>,
    raw: Vec<Vec3>,
    /// Nodes expanded by the last query.
    pub expanded: usize,
}

const DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

impl NavGrid {
    /// Build over the x/z rectangle `[min, max]` from the live solids.
    pub fn build(min: Vec3, max: Vec3, solids: &[Aabb], p: NavParams) -> NavGrid {
        Self::build_on(min, max, solids, Terrain::default(), p)
    }

    /// Same, over a base ground with holes and height patches.
    pub fn build_on(min: Vec3, max: Vec3, solids: &[Aabb], terrain: Terrain, p: NavParams) -> NavGrid {
        let w = (((max.x - min.x) / p.cell).ceil().max(1.0) as usize).min(MAX_COLS);
        let h = (((max.z - min.z) / p.cell).ceil().max(1.0) as usize).min(MAX_COLS);
        let mut g = NavGrid { p, terrain, min_x: min.x, min_z: min.z, w, h, ys: vec![f32::NAN; w * h * LAYERS], sup: vec![u32::MAX; w * h * LAYERS], edges: (0..w * h * LAYERS).map(|_| AtomicU16::new(0)).collect(), ..Default::default() };
        g.set_solids(solids);
        for cz in 0..h {
            for cx in 0..w {
                g.build_column(cx, cz);
            }
        }
        g.version = 1;
        g
    }

    pub fn solids(&self) -> &[Aabb] {
        &self.solids
    }

    /// Number of standing nodes.
    pub fn node_count(&self) -> usize {
        self.ys.iter().filter(|y| !y.is_nan()).count()
    }

    fn set_solids(&mut self, solids: &[Aabb]) {
        self.solids.clear();
        self.solids.extend_from_slice(solids);
        self.bw = ((self.w as f32 * self.p.cell / BUCKET).ceil() as usize).max(1);
        self.bh = ((self.h as f32 * self.p.cell / BUCKET).ceil() as usize).max(1);
        let nb = self.bw * self.bh;
        let mut counts = vec![0u32; nb + 1];
        let pad = self.p.radius + 0.05;
        for pass in 0..2 {
            if pass == 1 {
                // prefix sums -> start offsets
                let mut acc = 0u32;
                for c in counts.iter_mut() {
                    let n = *c;
                    *c = acc;
                    acc += n;
                }
                self.bitems = vec![0; acc as usize];
                self.bstart = counts.clone();
            }
            let mut fill = if pass == 1 { counts.clone() } else { Vec::new() };
            for (i, b) in self.solids.iter().enumerate() {
                let (x0, z0) = self.bucket_xy(b.min.x - pad, b.min.z - pad);
                let (x1, z1) = self.bucket_xy(b.max.x + pad, b.max.z + pad);
                for bz in z0..=z1 {
                    for bx in x0..=x1 {
                        let k = bz * self.bw + bx;
                        if pass == 0 {
                            counts[k] += 1;
                        } else {
                            self.bitems[fill[k] as usize] = i as u32;
                            fill[k] += 1;
                        }
                    }
                }
            }
        }
    }

    fn bucket_xy(&self, x: f32, z: f32) -> (usize, usize) {
        let bx = ((x - self.min_x) / BUCKET).floor().clamp(0.0, (self.bw - 1) as f32) as usize;
        let bz = ((z - self.min_z) / BUCKET).floor().clamp(0.0, (self.bh - 1) as f32) as usize;
        (bx, bz)
    }

    fn bucket(&self, x: f32, z: f32) -> &[u32] {
        let (bx, bz) = self.bucket_xy(x, z);
        let k = bz * self.bw + bx;
        &self.bitems[self.bstart[k] as usize..self.bstart[k + 1] as usize]
    }

    /// Column indices of a world point (None outside the grid).
    pub fn col_of(&self, x: f32, z: f32) -> Option<(usize, usize)> {
        let cx = ((x - self.min_x) / self.p.cell).floor();
        let cz = ((z - self.min_z) / self.p.cell).floor();
        if cx < 0.0 || cz < 0.0 || cx >= self.w as f32 || cz >= self.h as f32 {
            return None;
        }
        Some((cx as usize, cz as usize))
    }

    fn center(&self, cx: usize, cz: usize) -> (f32, f32) {
        (self.min_x + (cx as f32 + 0.5) * self.p.cell, self.min_z + (cz as f32 + 0.5) * self.p.cell)
    }

    /// Does an agent of radius `r` standing at height `y` fit at (x, z)?
    pub fn clear(&self, x: f32, z: f32, y: f32, r: f32) -> bool {
        for &i in self.bucket(x, z) {
            let b = &self.solids[i as usize];
            if x > b.min.x - r && x < b.max.x + r && z > b.min.z - r && z < b.max.z + r && b.max.y > y + self.p.step && b.min.y < y + self.p.height {
                return false;
            }
        }
        true
    }

    /// Floor under (x, z) reachable from height `y`: highest live solid top
    /// covering the point that is at most `step` above `y` (0 = base ground),
    /// i.e. `WorldSolids::ground_height(x, z, y)`.
    pub fn ground_at(&self, x: f32, z: f32, y: f32) -> f32 {
        let g = self.ground_point(x, z, y);
        if g >= y - self.p.step {
            return g;
        }
        // Foot span: a crack narrower than ~0.3 m (slab-hole margins at stair tops) is not a drop.
        let mut best = g;
        for (dx, dz) in [(FOOT_SPAN, 0.0), (-FOOT_SPAN, 0.0), (0.0, FOOT_SPAN), (0.0, -FOOT_SPAN)] {
            best = best.max(self.ground_point(x + dx, z + dz, y));
        }
        best
    }

    /// `WorldSolids::ground_height` at exactly (x, z).
    pub fn ground_point(&self, x: f32, z: f32, y: f32) -> f32 {
        let mut g: f32 = self.terrain.base(x, z);
        for &i in self.bucket(x, z) {
            let b = &self.solids[i as usize];
            if x >= b.min.x && x <= b.max.x && z >= b.min.z && z <= b.max.z && b.max.y <= y + self.p.step {
                g = g.max(b.max.y);
            }
        }
        g
    }

    fn build_column(&mut self, cx: usize, cz: usize) {
        let (x, z) = self.center(cx, cz);
        let mut cand = [(self.terrain.base(x, z), u32::MAX); 32];
        let mut n = 1;
        for &i in self.bucket(x, z) {
            let b = &self.solids[i as usize];
            // Too thin to stand on (railings, wall caps) -> no node.
            if b.max.x - b.min.x < 0.3 || b.max.z - b.min.z < 0.3 {
                continue;
            }
            if x >= b.min.x && x <= b.max.x && z >= b.min.z && z <= b.max.z && n < cand.len() {
                cand[n] = (b.max.y, i);
                n += 1;
            }
        }
        let cand = &mut cand[..n];
        cand.sort_by(|a, b| a.0.total_cmp(&b.0));
        let base = (cz * self.w + cx) * LAYERS;
        let mut layers = 0;
        let mut last = f32::NEG_INFINITY;
        let mut out = [f32::NAN; LAYERS];
        let mut sup = [u32::MAX; LAYERS];
        for &(y, si) in cand.iter() {
            if !self.clear(x, z, y, self.p.radius) {
                continue;
            }
            if layers > 0 && y - last < 0.2 {
                out[layers - 1] = y; // thin slab on the floor: stand on its top
                sup[layers - 1] = si;
                last = y;
                continue;
            }
            if layers == LAYERS {
                break;
            }
            out[layers] = y;
            sup[layers] = si;
            layers += 1;
            last = y;
        }
        self.ys[base..base + LAYERS].copy_from_slice(&out);
        self.sup[base..base + LAYERS].copy_from_slice(&sup);
    }

    /// Recompute the columns touched by `region` after the solid list changed.
    pub fn rebuild_region(&mut self, solids: &[Aabb], region: Aabb) {
        self.set_solids(solids);
        let pad = self.p.radius + self.p.cell;
        let x0 = ((region.min.x - pad - self.min_x) / self.p.cell).floor().max(0.0) as usize;
        let z0 = ((region.min.z - pad - self.min_z) / self.p.cell).floor().max(0.0) as usize;
        let x1 = (((region.max.x + pad - self.min_x) / self.p.cell).ceil().max(0.0) as usize).min(self.w);
        let z1 = (((region.max.z + pad - self.min_z) / self.p.cell).ceil().max(0.0) as usize).min(self.h);
        for cz in z0..z1 {
            for cx in x0..x1 {
                self.build_column(cx, cz);
            }
        }
        // Edge cache: rebuilt columns and their neighbours.
        for cz in z0.saturating_sub(1)..(z1 + 1).min(self.h) {
            for cx in x0.saturating_sub(1)..(x1 + 1).min(self.w) {
                let base = (cz * self.w + cx) * LAYERS;
                for e in &self.edges[base..base + LAYERS] {
                    e.store(0, Ordering::Relaxed);
                }
            }
        }
        self.version = self.version.wrapping_add(1);
    }

    #[inline]
    fn y(&self, node: usize) -> f32 {
        self.ys[node]
    }

    /// World position of a node.
    pub fn node_pos(&self, node: usize) -> Vec3 {
        let col = node / LAYERS;
        let (x, z) = self.center(col % self.w, col / self.w);
        Vec3::new(x, self.ys[node], z)
    }

    /// Node of column (cx, cz) whose height is closest to `y` within `tol`.
    pub fn node_near(&self, cx: usize, cz: usize, y: f32, tol: f32) -> Option<usize> {
        let base = (cz * self.w + cx) * LAYERS;
        let mut best = None;
        let mut bd = tol;
        for l in 0..LAYERS {
            let ny = self.ys[base + l];
            if ny.is_nan() {
                break;
            }
            let d = (ny - y).abs();
            if d <= bd {
                bd = d;
                best = Some(base + l);
            }
        }
        best
    }

    /// Nearest node to `p` within `max_r` metres (prefers the floor at or just below `p`).
    pub fn snap(&self, p: Vec3, max_r: f32) -> Option<usize> {
        let (cx, cz) = {
            let cx = ((p.x - self.min_x) / self.p.cell).floor().clamp(0.0, (self.w - 1) as f32) as i32;
            let cz = ((p.z - self.min_z) / self.p.cell).floor().clamp(0.0, (self.h - 1) as f32) as i32;
            (cx, cz)
        };
        let rings = (max_r / self.p.cell).ceil() as i32;
        let mut best: Option<(f32, usize)> = None;
        for k in 0..=rings {
            for dz in -k..=k {
                for dx in -k..=k {
                    if dx.abs() != k && dz.abs() != k {
                        continue;
                    }
                    let (x, z) = (cx + dx, cz + dz);
                    if x < 0 || z < 0 || x >= self.w as i32 || z >= self.h as i32 {
                        continue;
                    }
                    let base = (z as usize * self.w + x as usize) * LAYERS;
                    for l in 0..LAYERS {
                        let ny = self.ys[base + l];
                        if ny.is_nan() {
                            break;
                        }
                        if ny > p.y + self.p.step + 0.25 {
                            continue;
                        }
                        let (wx, wz) = self.center(x as usize, z as usize);
                        let score = ((wx - p.x).powi(2) + (wz - p.z).powi(2)).sqrt() + 2.0 * (ny - p.y).abs();
                        if best.is_none_or(|(s, _)| score < s) {
                            best = Some((score, base + l));
                        }
                    }
                }
            }
            // Ring k+1 can't beat a candidate found within ring k by more than one cell.
            if best.is_some_and(|(s, _)| s < (k as f32) * self.p.cell) {
                break;
            }
        }
        best.map(|(_, n)| n)
    }

    /// Neighbour of `node` in direction `DIRS[k]` (step-height rule).
    fn neighbour(&self, node: usize, k: usize) -> Option<usize> {
        let d = DIRS[k];
        let col = node / LAYERS;
        let (cx, cz) = ((col % self.w) as i32, (col / self.w) as i32);
        let (nx, nz) = (cx + d.0, cz + d.1);
        if nx < 0 || nz < 0 || nx >= self.w as i32 || nz >= self.h as i32 {
            return None;
        }
        let y = self.y(node);
        // Stairs steeper than one step per cell (0.4 m rise / 0.4 m run vs 0.5 m cells): accept up to
        // 2.5 steps between centres when a fine walk along the segment never steps more than `step`.
        let n = self.node_near(nx as usize, nz as usize, y, self.p.step * 2.5)?;
        let ny = self.y(n);
        // One box top is a convex rectangle: continuous. Otherwise walk it finely (cracks, stairs).
        if self.sup[n] != self.sup[node] || (ny - y).abs() > self.p.step {
            let e = self.edges[node].load(Ordering::Relaxed);
            let ok = if e & (1 << (8 + k)) != 0 {
                e & (1 << k) != 0
            } else {
                let ok = self.ground_continuous(self.node_pos(node), self.node_pos(n));
                self.edges[node].fetch_or((1 << (8 + k)) | if ok { 1 << k } else { 0 }, Ordering::Relaxed);
                ok
            };
            if !ok {
                return None;
            }
        }
        if d.0 != 0 && d.1 != 0 {
            // No corner cutting.
            self.node_near((cx + d.0) as usize, cz as usize, y, self.p.step * 2.5)?;
            self.node_near(cx as usize, (cz + d.1) as usize, y, self.p.step * 2.5)?;
        }
        Some(n)
    }

    /// Fine (0.05 m) walk a -> b under the client's ground rule: every sample's floor
    /// is within `step` of the previous one and the walk ends within `step` of b.
    pub fn ground_continuous(&self, a: Vec3, b: Vec3) -> bool {
        let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
        let n = ((d.length() / 0.05).ceil() as usize).max(1);
        let mut y = a.y;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let (x, z) = (a.x + d.x * t, a.z + d.z * t);
            let g = self.ground_at(x, z, y);
            if (g - y).abs() > self.p.step {
                return false;
            }
            y = g;
            // Body clearance at the new feet height (the client's mover blocks at 0.3 m).
            if !self.clear(x, z, y, BODY_R) {
                return false;
            }
        }
        (y - b.y).abs() <= self.p.step
    }

    /// Can an agent walk the straight segment a -> b (ground continuity within
    /// `step` at every sample + body clearance at 0.8 x radius)?
    pub fn walkable_line(&self, a: Vec3, b: Vec3) -> bool {
        let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
        let len = d.length();
        let n = ((len / 0.08).ceil() as usize).max(1);
        let mut y = a.y;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let (x, z) = (a.x + d.x * t, a.z + d.z * t);
            let Some((cx, cz)) = self.col_of(x, z) else { return false };
            // Same support rule as the client's `WorldSolids::ground_height` under the centre.
            let g = self.ground_at(x, z, y);
            if (g - y).abs() > self.p.step {
                return false;
            }
            y = g;
            if self.node_near(cx, cz, y, self.p.step).is_none() || !self.clear(x, z, y, BODY_R + 0.04) {
                return false;
            }
        }
        (y - b.y).abs() <= self.p.step + 0.05
    }

    /// A* from `from` to `to`, smoothed into `out` (first point = start node,
    /// last = `to` when reachable on foot, else the goal node).
    pub fn find_path(&self, sc: &mut NavScratch, from: Vec3, to: Vec3, out: &mut Vec<Vec3>) -> PathStatus {
        out.clear();
        let (Some(start), Some(goal)) = (self.snap(from, 2.0), self.snap(to, 3.0)) else {
            return PathStatus::NoGrid;
        };
        let total = self.ys.len();
        if sc.g.len() != total {
            sc.g = vec![0.0; total];
            sc.parent = vec![u32::MAX; total];
            sc.open_gen = vec![0; total];
            sc.closed_gen = vec![0; total];
            sc.gen = 0;
        }
        sc.gen = sc.gen.wrapping_add(1);
        if sc.gen == 0 {
            sc.open_gen.iter_mut().for_each(|x| *x = 0);
            sc.closed_gen.iter_mut().for_each(|x| *x = 0);
            sc.gen = 1;
        }
        let gen = sc.gen;
        let t0 = std::time::Instant::now();
        let mut timed_out = false;
        sc.heap.clear();
        sc.expanded = 0;
        let gp = self.node_pos(goal);
        let heur = |p: Vec3| {
            let dx = (p.x - gp.x).abs();
            let dz = (p.z - gp.z).abs();
            // Weighted (x1.2) octile: a little sub-optimal, far fewer expansions; string pulling straightens it.
            1.2 * (dx.max(dz) + 0.4142 * dx.min(dz) + (p.y - gp.y).abs())
        };
        sc.g[start] = 0.0;
        sc.parent[start] = u32::MAX;
        sc.open_gen[start] = gen;
        sc.heap.push(Reverse((heur(self.node_pos(start)).to_bits(), start as u32)));
        let mut best = (f32::INFINITY, start);
        let mut reached = false;
        while let Some(Reverse((_, n))) = sc.heap.pop() {
            let n = n as usize;
            if sc.closed_gen[n] == gen {
                continue;
            }
            sc.closed_gen[n] = gen;
            sc.expanded += 1;
            let np = self.node_pos(n);
            let h = heur(np);
            if h < best.0 {
                best = (h, n);
            }
            if n == goal {
                reached = true;
                break;
            }
            if sc.expanded >= self.p.max_expand {
                break;
            }
            if sc.expanded % 128 == 0 && self.p.max_plan_us.is_finite() && t0.elapsed().as_secs_f32() * 1e6 > self.p.max_plan_us {
                timed_out = true;
                break;
            }
            for (k, d) in DIRS.iter().enumerate() {
                let Some(m) = self.neighbour(n, k) else { continue };
                if sc.closed_gen[m] == gen {
                    continue;
                }
                let mp = self.node_pos(m);
                let step = if d.0 != 0 && d.1 != 0 { 1.4142 } else { 1.0 } * self.p.cell + 0.5 * (mp.y - np.y).abs();
                let ng = sc.g[n] + step;
                if sc.open_gen[m] != gen || ng < sc.g[m] {
                    sc.open_gen[m] = gen;
                    sc.g[m] = ng;
                    sc.parent[m] = n as u32;
                    sc.heap.push(Reverse(((ng + heur(mp)).to_bits(), m as u32)));
                }
            }
        }
        let end = if reached { goal } else { best.1 };
        sc.nodes.clear();
        let mut c = end as u32;
        while c != u32::MAX {
            sc.nodes.push(c);
            if c as usize == start {
                break;
            }
            c = sc.parent[c as usize];
        }
        sc.raw.clear();
        for &n in sc.nodes.iter().rev() {
            sc.raw.push(self.node_pos(n as usize));
        }
        if reached {
            let last = *sc.raw.last().unwrap_or(&gp);
            let exact = Vec3::new(to.x, last.y, to.z);
            if (to.y - last.y).abs() <= self.p.step + 0.25 && self.walkable_line(last, exact) {
                sc.raw.push(exact);
            }
        }
        if timed_out {
            // Out of time: keep every 4th raw node (still a walkable chain of grid edges is not
            // guaranteed between them, but each hop is <= 2 m and the mover slides).
            out.clear();
            for (i, p) in sc.raw.iter().enumerate() {
                if i % 4 == 0 || i + 1 == sc.raw.len() {
                    out.push(*p);
                }
            }
        } else {
            self.smooth(&sc.raw, out);
        }
        if reached && !timed_out {
            PathStatus::Found
        } else {
            PathStatus::Partial
        }
    }

    /// One frame of the bot mover (shared by the client and the tests): move from
    /// `cur` by `step` (horizontal) with wall sliding (full move, then x-only, then
    /// z-only) and the floor rule (new floor within `step` of the feet, foot span over
    /// cracks, body of radius [`BODY_R`] clear of solids). Returns the new position.
    pub fn move_body(&self, cur: Vec3, step: Vec3) -> Vec3 {
        for cand in [step, Vec3::new(step.x, 0.0, 0.0), Vec3::new(0.0, 0.0, step.z)] {
            if cand.length_squared() < 1e-10 {
                continue;
            }
            let (x, z) = (cur.x + cand.x, cur.z + cand.z);
            if self.col_of(x, z).is_none() {
                continue;
            }
            let g = self.ground_at(x, z, cur.y);
            if (g - cur.y).abs() > self.p.step + 0.05 {
                continue;
            }
            if self.clear(x, z, g, BODY_R) {
                return Vec3::new(x, g, z);
            }
        }
        cur
    }

    /// String pulling: from each kept waypoint, jump to the farthest raw node still
    /// reachable in a straight walk (exponential probe + binary search: O(log n)
    /// line tests per waypoint instead of O(n)).
    pub fn smooth(&self, raw: &[Vec3], out: &mut Vec<Vec3>) {
        out.clear();
        if raw.is_empty() {
            return;
        }
        out.push(raw[0]);
        let n = raw.len();
        let mut a = 0;
        while a + 1 < n {
            // ok = farthest index known walkable from a (a+1 always: grid neighbours).
            let mut ok = a + 1;
            let mut step = 2;
            let mut bad = n;
            while ok + 1 < n {
                let j = (a + step).min(n - 1);
                if j <= ok {
                    break;
                }
                if raw[a].distance(raw[j]) <= MAX_SEGMENT && self.walkable_line(raw[a], raw[j]) {
                    ok = j;
                    if j == n - 1 {
                        break;
                    }
                    step *= 2;
                } else {
                    bad = j;
                    break;
                }
            }
            // Binary search in (ok, bad).
            while bad < n && bad > ok + 1 {
                let mid = (ok + bad) / 2;
                if raw[a].distance(raw[mid]) <= MAX_SEGMENT && self.walkable_line(raw[a], raw[mid]) {
                    ok = mid;
                } else {
                    bad = mid;
                }
            }
            out.push(raw[ok]);
            a = ok;
        }
    }
}

/// Union of the boxes that differ between two solid snapshots `(aabb, alive)`
/// (index-aligned; appended/removed entries count). None = no change.
pub fn changed_region(old: &[(Aabb, bool)], new: &[(Aabb, bool)]) -> Option<Aabb> {
    let mut v = vec![];
    changes(old, new, &mut v);
    v.into_iter().reduce(|a, b| Aabb::new(a.min.min(b.min), a.max.max(b.max)))
}

/// The same, box by box: where each changed solid was and where it is.
pub fn changes(old: &[(Aabb, bool)], new: &[(Aabb, bool)], out: &mut Vec<Aabb>) {
    for i in 0..old.len().max(new.len()) {
        match (old.get(i), new.get(i)) {
            (Some(o), Some(n)) => {
                // A thing that is not solid may move as it likes (the glass of a searchlight, every frame).
                if o.1 != n.1 || (n.1 && (o.0.min != n.0.min || o.0.max != n.0.max)) {
                    out.extend([o.0, n.0]);
                }
            }
            (Some(o), None) => out.push(o.0),
            (None, Some(n)) => out.push(n.0),
            (None, None) => {}
        }
    }
}

/// Path follower state of one bot.
#[derive(Clone, Debug, Default)]
pub struct NavAgent {
    pub path: Vec<Vec3>,
    pub idx: usize,
    pub goal: Vec3,
    pub version: u32,
    pub has_path: bool,
    pub status: Option<PathStatus>,
    /// Seconds without progress toward the current waypoint.
    pub stuck: f32,
    best_dist: f32,
    pub replans: u32,
    /// Seconds before an unreachable (Partial) goal may be planned again.
    pub cool: f32,
}

impl NavAgent {
    /// A new plan is needed: no path, the grid changed, stuck, or the goal moved
    /// more than max(0.75 m, 20 % of the remaining distance) (far goals replan less).
    pub fn needs_plan(&self, pos: Vec3, goal: Vec3, version: u32) -> bool {
        if self.has_path && self.version == version && self.cool > 0.0 {
            return false; // last plan was Partial: don't hammer an unreachable goal
        }
        let tol = (0.2 * pos.distance(goal)).max(0.75);
        !self.has_path || self.version != version || self.goal.distance(goal) > tol || self.stuck > 1.5
    }

    pub fn plan(&mut self, grid: &NavGrid, sc: &mut NavScratch, from: Vec3, goal: Vec3) -> PathStatus {
        let st = grid.find_path(sc, from, goal, &mut self.path);
        self.goal = goal;
        self.version = grid.version;
        self.idx = if self.path.len() > 1 { 1 } else { 0 };
        self.has_path = st != PathStatus::NoGrid && !self.path.is_empty();
        self.status = Some(st);
        self.stuck = 0.0;
        self.best_dist = f32::INFINITY;
        self.replans += 1;
        self.cool = if st == PathStatus::Partial { 1.5 } else { 0.0 };
        st
    }

    pub fn clear(&mut self) {
        self.has_path = false;
        self.path.clear();
        self.idx = 0;
    }

    /// Current waypoint (advancing past reached ones); None once the path is done.
    pub fn waypoint(&mut self, pos: Vec3, dt: f32) -> Option<Vec3> {
        self.cool -= dt;
        if !self.has_path {
            return None;
        }
        while self.idx < self.path.len() {
            let w = self.path[self.idx];
            let d = Vec3::new(w.x - pos.x, 0.0, w.z - pos.z).length();
            let last = self.idx + 1 == self.path.len();
            if d < if last { 0.3 } else { 0.2 } {
                self.idx += 1;
                self.best_dist = f32::INFINITY;
                continue;
            }
            if d < self.best_dist - 0.05 {
                self.best_dist = d;
                self.stuck = 0.0;
            } else {
                self.stuck += dt;
            }
            return Some(w);
        }
        None
    }

    /// Remaining waypoints (debug drawing).
    pub fn remaining(&self) -> &[Vec3] {
        if self.idx < self.path.len() {
            &self.path[self.idx..]
        } else {
            &[]
        }
    }
}

/// Local avoidance: bend the walking direction `dir` away from nearby agents
/// (`others`, own position skipped). Separation falls off with distance inside
/// `radius`; an agent straight ahead also adds a pass-on-the-right bias so two
/// bots meeting head-on both side-step the same way. Returns a unit direction.
pub fn avoid(me: Vec3, dir: Vec3, others: &[Vec3], radius: f32) -> Vec3 {
    let mut push = Vec3::ZERO;
    let right = Vec3::new(-dir.z, 0.0, dir.x);
    for &o in others {
        let mut d = me - o;
        d.y = 0.0;
        let dist = d.length();
        if dist < 1e-3 || dist > radius || (me.y - o.y).abs() > 1.5 {
            continue;
        }
        let w = 1.0 - dist / radius;
        push += d / dist * (w * w * 1.6);
        if (-d / dist).dot(dir) > 0.5 {
            push += right * (w * 0.8);
        }
    }
    let out = (dir + push).with_y(0.0);
    if out.length_squared() < 1e-6 {
        dir
    } else {
        out.normalize()
    }
}

#[cfg(test)]
mod changes_tests {
    use super::*;

    #[test]
    fn only_solid_things_change_the_grid() {
        let b = |x: f32| Aabb::from_center_half(Vec3::X * x, Vec3::splat(0.5));
        assert_eq!(changed_region(&[(b(0.0), false)], &[(b(9.0), false)]), None, "a ghost moved");
        assert_eq!(changed_region(&[(b(0.0), true)], &[(b(0.0), true)]), None);
        let mut v = vec![];
        changes(&[(b(0.0), true), (b(50.0), true)], &[(b(1.0), true), (b(50.0), false), (b(99.0), true)], &mut v);
        assert_eq!(v, vec![b(0.0), b(1.0), b(50.0), b(50.0), b(99.0)]);
        assert!(changed_region(&[(b(0.0), false)], &[(b(9.0), true)]).is_some());
    }
}
