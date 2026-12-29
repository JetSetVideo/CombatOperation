//! MAPS lane. Level analysis on a multi-layer walk grid:
//! - **height map**: top of the highest solid per 0.5 m cell (top view).
//! - **LOS / visibility map**: per 2 m cell, fraction of sampled reachable points
//!   visible eye-to-eye at 1.6 m (glass is see-through).
//! - **concentration map**: A* route start -> objectives -> end (player traffic,
//!   red) + bot patrol coverage (blue); overlap = magenta hot spots; yellow =
//!   chokepoints (route width <= 2 m).
//! Walk rules mirror the controller: a surface is walkable when nothing occupies
//! [y+0.55, y+1.8] within 0.35 m; steps up <= 0.55 m, drops <= 4 m, straight
//! jumps over gaps <= 2 m landing no higher than +0.3 m.
use crate::def::{InteractiveKind, LevelDef};
use co_core::{Aabb, MaterialId, Ray, Rng, Vec3};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

pub const CELL: f32 = 0.5;
pub const STEP_UP: f32 = 0.55;
pub const HEADROOM: f32 = 1.8;
/// Controller capsule radius (player.rs RADIUS).
pub const RADIUS: f32 = 0.35;
pub const MAX_DROP: f32 = 4.0;
pub const EYE: f32 = 1.6;

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub cx: u16,
    pub cz: u16,
    pub y: f32,
}

pub struct WalkGrid {
    pub x0: f32,
    pub z0: f32,
    pub nx: usize,
    pub nz: usize,
    pub nodes: Vec<Node>,
    /// Node indices per cell, ascending y.
    pub cell_nodes: Vec<Vec<u32>>,
    /// Highest solid top per cell (0 = ground).
    pub top: Vec<f32>,
    /// Solid AABBs that block sight (non-glass).
    pub opaque: Vec<Aabb>,
}

impl WalkGrid {
    pub fn build(l: &LevelDef) -> Self {
        let x0 = l.bounds.min.x;
        let z0 = l.bounds.min.z;
        let nx = ((l.bounds.max.x - x0) / CELL).ceil() as usize;
        let nz = ((l.bounds.max.z - z0) / CELL).ceil() as usize;
        let mut near: Vec<Vec<u32>> = vec![Vec::new(); nx * nz];
        let cell_of = |x: f32, z: f32| (((x - x0) / CELL).floor() as i64, ((z - z0) / CELL).floor() as i64);
        for (i, s) in l.solids.iter().enumerate() {
            let h = s.size * 0.5;
            let (ax, az) = cell_of(s.center.x - h.x - RADIUS, s.center.z - h.z - RADIUS);
            let (bx, bz) = cell_of(s.center.x + h.x + RADIUS, s.center.z + h.z + RADIUS);
            for cz in az.max(0)..=bz.min(nz as i64 - 1) {
                for cx in ax.max(0)..=bx.min(nx as i64 - 1) {
                    near[cz as usize * nx + cx as usize].push(i as u32);
                }
            }
        }
        let waters: Vec<Aabb> = l
            .interactives
            .iter()
            .filter(|i| i.kind == InteractiveKind::Water)
            .map(|i| Aabb::from_center_half(i.center, i.size * 0.5))
            .collect();
        let terrain = l.terrain();
        let mut nodes = Vec::new();
        let mut cell_nodes = vec![Vec::new(); nx * nz];
        let mut top = vec![0.0f32; nx * nz];
        for cz in 0..nz {
            for cx in 0..nx {
                let c = cz * nx + cx;
                let px = x0 + (cx as f32 + 0.5) * CELL;
                let pz = z0 + (cz as f32 + 0.5) * CELL;
                let base = terrain.base(px, pz);
                top[c] = base;
                let mut cands = vec![base];
                for &i in &near[c] {
                    let s = &l.solids[i as usize];
                    let h = s.size * 0.5;
                    let t = s.center.y + h.y;
                    // height map: any overlap with the cell square
                    if (px - s.center.x).abs() < h.x + CELL * 0.5 && (pz - s.center.z).abs() < h.z + CELL * 0.5 {
                        top[c] = top[c].max(t);
                    }
                    // walkable candidates: tops of solids overlapping the cell square (a
                    // 0.4 m stair run never hides from a 0.5 m cell)
                    let overlap = (px - s.center.x).abs() < h.x + CELL * 0.5 && (pz - s.center.z).abs() < h.z + CELL * 0.5;
                    if !overlap {
                        continue;
                    }
                    if s.size.x.min(s.size.z) >= 0.25 && !matches!(s.material, MaterialId::Water | MaterialId::Glass) && s.tag != "railing" {
                        cands.push(t);
                    }
                }
                cands.sort_by(|a, b| a.total_cmp(b));
                cands.dedup_by(|a, b| (*a - *b).abs() < 0.05);
                for y in cands {
                    if y > l.bounds.max.y {
                        continue;
                    }
                    let blocked = near[c].iter().any(|&i| {
                        let s = &l.solids[i as usize];
                        let h = s.size * 0.5;
                        let lo = s.center.y - h.y;
                        let hi = s.center.y + h.y;
                        lo < y + HEADROOM && hi > y + STEP_UP && (px - s.center.x).abs() < h.x + RADIUS && (pz - s.center.z).abs() < h.z + RADIUS
                    });
                    // buried: a solid under the cell centre spans through this surface
                    let buried = near[c].iter().any(|&i| {
                        let s = &l.solids[i as usize];
                        let h = s.size * 0.5;
                        (px - s.center.x).abs() <= h.x && (pz - s.center.z).abs() <= h.z && s.center.y - h.y <= y + 0.01 && s.center.y + h.y > y + 0.01
                    });
                    if blocked || buried {
                        continue;
                    }
                    let p = Vec3::new(px, y + 0.1, pz);
                    if waters.iter().any(|w| p.x >= w.min.x && p.x <= w.max.x && p.z >= w.min.z && p.z <= w.max.z && p.y <= w.max.y) {
                        continue;
                    }
                    cell_nodes[c].push(nodes.len() as u32);
                    nodes.push(Node { cx: cx as u16, cz: cz as u16, y });
                }
            }
        }
        let opaque = l.solids.iter().filter(|s| s.material != MaterialId::Glass).map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
        Self { x0, z0, nx, nz, nodes, cell_nodes, top, opaque }
    }

    pub fn pos(&self, n: u32) -> Vec3 {
        let n = self.nodes[n as usize];
        Vec3::new(self.x0 + (n.cx as f32 + 0.5) * CELL, n.y, self.z0 + (n.cz as f32 + 0.5) * CELL)
    }

    fn cell(&self, cx: i64, cz: i64) -> Option<&Vec<u32>> {
        if cx < 0 || cz < 0 || cx >= self.nx as i64 || cz >= self.nz as i64 {
            None
        } else {
            Some(&self.cell_nodes[cz as usize * self.nx + cx as usize])
        }
    }

    /// Node in cell (cx,cz) that a walker at height y can step to.
    fn step_to(&self, cx: i64, cz: i64, y: f32) -> Option<u32> {
        let mut best: Option<(u32, f32)> = None;
        for &n in self.cell(cx, cz)? {
            let dy = self.nodes[n as usize].y - y;
            if dy <= STEP_UP && dy >= -MAX_DROP {
                let score = dy.abs();
                if best.is_none_or(|(_, s)| score < s) {
                    best = Some((n, score));
                }
            }
        }
        best.map(|b| b.0)
    }

    /// Outgoing edges (node, cost).
    pub fn neighbours(&self, n: u32, out: &mut Vec<(u32, f32)>) {
        out.clear();
        let nd = self.nodes[n as usize];
        let (cx, cz, y) = (nd.cx as i64, nd.cz as i64, nd.y);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            if dx != 0 && dz != 0 && (self.step_to(cx + dx, cz, y).is_none() || self.step_to(cx, cz + dz, y).is_none()) {
                continue;
            }
            let flat = if dx != 0 && dz != 0 { CELL * std::f32::consts::SQRT_2 } else { CELL };
            if let Some(c) = self.cell(cx + dx, cz + dz) {
                for &m in c {
                    let dy = self.nodes[m as usize].y - y;
                    if (-MAX_DROP..=STEP_UP).contains(&dy) {
                        out.push((m, flat + dy.abs() * 0.5));
                    }
                }
            }
        }
        // jumps over gaps (straight, 4 directions)
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if self.step_to(cx + dx, cz + dz, y).is_some_and(|m| (self.nodes[m as usize].y - y).abs() < 1.0) {
                continue; // solid floor ahead: walk, no jump
            }
            for k in 2..=4i64 {
                // the cell just crossed must be a gap (nothing standing above take-off height)
                let gx = cx + dx * (k - 1);
                let gz = cz + dz * (k - 1);
                if gx < 0 || gz < 0 || gx >= self.nx as i64 || gz >= self.nz as i64 || self.top[gz as usize * self.nx + gx as usize] > y + 0.3 {
                    break;
                }
                let land = self.cell(cx + dx * k, cz + dz * k).and_then(|c| c.iter().copied().find(|&m| {
                    let dy = self.nodes[m as usize].y - y;
                    (-1.5..=0.3).contains(&dy)
                }));
                if let Some(m) = land {
                    out.push((m, k as f32 * CELL + 1.0));
                    break;
                }
            }
        }
    }

    /// Closest node to a world point (same cell first, then rings up to 3 m).
    pub fn nearest(&self, p: Vec3) -> Option<u32> {
        let cx = ((p.x - self.x0) / CELL).floor() as i64;
        let cz = ((p.z - self.z0) / CELL).floor() as i64;
        for r in 0..=6i64 {
            let mut best: Option<(u32, f32)> = None;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    if let Some(c) = self.cell(cx + dx, cz + dz) {
                        for &n in c {
                            let q = self.pos(n);
                            let dy = q.y - p.y;
                            if dy > STEP_UP + 0.1 || dy < -3.0 {
                                continue;
                            }
                            let d = (q - p).length();
                            if best.is_none_or(|(_, b)| d < b) {
                                best = Some((n, d));
                            }
                        }
                    }
                }
            }
            if best.is_some() {
                return best.map(|b| b.0);
            }
        }
        None
    }

    /// Flood fill from a node: reachable mask.
    pub fn flood(&self, from: u32) -> Vec<bool> {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![from];
        seen[from as usize] = true;
        let mut nb = Vec::new();
        while let Some(n) = stack.pop() {
            self.neighbours(n, &mut nb);
            for &(m, _) in &nb {
                if !seen[m as usize] {
                    seen[m as usize] = true;
                    stack.push(m);
                }
            }
        }
        seen
    }

    /// A* between two nodes. Returns (path nodes, cost).
    pub fn astar(&self, a: u32, b: u32) -> Option<(Vec<u32>, f32)> {
        #[derive(PartialEq)]
        struct S(f32, u32);
        impl Eq for S {}
        impl Ord for S {
            fn cmp(&self, o: &Self) -> Ordering {
                o.0.total_cmp(&self.0)
            }
        }
        impl PartialOrd for S {
            fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
                Some(self.cmp(o))
            }
        }
        let goal = self.pos(b);
        let mut g = vec![f32::INFINITY; self.nodes.len()];
        let mut prev = vec![u32::MAX; self.nodes.len()];
        let mut open = BinaryHeap::new();
        g[a as usize] = 0.0;
        open.push(S((self.pos(a) - goal).length(), a));
        let mut nb = Vec::new();
        while let Some(S(_, n)) = open.pop() {
            if n == b {
                let mut path = vec![b];
                let mut c = b;
                while prev[c as usize] != u32::MAX {
                    c = prev[c as usize];
                    path.push(c);
                }
                path.reverse();
                return Some((path, g[b as usize]));
            }
            let gn = g[n as usize];
            self.neighbours(n, &mut nb);
            for &(m, c) in &nb {
                let t = gn + c;
                if t < g[m as usize] {
                    g[m as usize] = t;
                    prev[m as usize] = n;
                    open.push(S(t + (self.pos(m) - goal).length(), m));
                }
            }
        }
        None
    }

    /// Eye-to-eye line of sight (opaque solids only).
    pub fn visible(&self, a: Vec3, b: Vec3) -> bool {
        let d = b - a;
        let dist = d.length();
        if dist < 1e-3 {
            return true;
        }
        let ray = Ray::new(a, d / dist);
        let (lo, hi) = (a.min(b), a.max(b));
        for s in &self.opaque {
            if s.max.x < lo.x || s.min.x > hi.x || s.max.y < lo.y || s.min.y > hi.y || s.max.z < lo.z || s.min.z > hi.z {
                continue;
            }
            if let Some(h) = s.ray(&ray, dist) {
                if h.t_exit > 0.02 && h.t_enter < dist - 0.05 {
                    return false;
                }
            }
        }
        true
    }

    /// Width of the walkable band perpendicular to (dx,dz) through node n, metres.
    pub fn width_at(&self, n: u32, dx: f32, dz: f32) -> f32 {
        let nd = self.nodes[n as usize];
        let (px, pz) = if dx.abs() > dz.abs() { (0i64, 1i64) } else { (1, 0) };
        let mut w = 1;
        for sgn in [-1i64, 1] {
            let mut y = nd.y;
            for k in 1..=6i64 {
                match self.step_to(nd.cx as i64 + px * k * sgn, nd.cz as i64 + pz * k * sgn, y) {
                    Some(m) if (self.nodes[m as usize].y - y).abs() <= STEP_UP => {
                        y = self.nodes[m as usize].y;
                        w += 1;
                    }
                    _ => break,
                }
            }
        }
        w as f32 * CELL
    }
}

/// Everything measured on one level.
pub struct Analysis {
    pub grid: WalkGrid,
    pub reach: Vec<bool>,
    pub start: Option<u32>,
    pub end: Option<u32>,
    pub direct: Option<(Vec<u32>, f32)>,
    /// Route start -> objectives -> end (concatenated nodes) and length.
    pub route: Vec<u32>,
    pub route_len: f32,
    pub unreachable_objectives: Vec<u32>,
    /// Per 2 m cell visibility fraction (NaN = no reachable node).
    pub los: Vec<f32>,
    pub los_nx: usize,
    pub los_nz: usize,
    pub longest_sightline: f32,
    pub path_heat: Vec<f32>,
    pub patrol_heat: Vec<f32>,
    pub chokepoints: Vec<Vec3>,
}

pub const LOS_CELL: f32 = 2.0;

/// Is `q` inside this drawn prop? Same shapes and turn (yaw, pitch, roll) as the client draws; a torus counts as empty.
pub(crate) fn inside_prop(p: &crate::PropDef, q: Vec3) -> bool {
    use crate::PropShape::*;
    let turn = glam::Quat::from_euler(glam::EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z);
    let u = turn.inverse() * (q - p.center) / p.size.max(Vec3::splat(1e-3));
    let r = u.x.hypot(u.z);
    match p.shape {
        Box => u.abs().max_element() < 0.5,
        Cylinder | Capsule => u.y.abs() < 0.5 && r < 0.5,
        Cone => u.y.abs() < 0.5 && r < 0.5 * (0.5 - u.y),
        Sphere => u.length() < 0.5,
        Wedge => u.abs().max_element() < 0.5 && u.y < -u.x,
        Torus => false,
    }
}

/// Open sight lines (no solid between) from a man on `route`, one eye per metre, to every bot's post and patrol points
/// within 70 m, and which drawn props cut them: (lines, [(tag, lines cut)], worst first). A line counts once, for its first prop.
pub fn sight_lines_cut(l: &LevelDef, route: &[Vec3]) -> (usize, Vec<(String, usize)>) {
    let g = WalkGrid::build(l);
    // glass and thin things do not hide a man
    let big: Vec<&crate::PropDef> = l.props.iter().filter(|p| p.size.max_element() > 1.5 && p.material != co_core::MaterialId::Glass && p.material != co_core::MaterialId::Water).collect();
    let (mut n, mut cut) = (0, std::collections::BTreeMap::<String, usize>::new());
    for w in route.windows(2) {
        let steps = w[0].distance(w[1]).ceil().max(1.0) as usize;
        for i in 0..steps {
            let eye = w[0].lerp(w[1], i as f32 / steps as f32) + Vec3::Y * EYE;
            for at in l.bots.iter().flat_map(|b| std::iter::once(b.pos).chain(b.patrol.iter().copied())) {
                let head = at + Vec3::Y * EYE;
                let d = eye.distance(head);
                if !(1.0..70.0).contains(&d) || !g.visible(eye, head) {
                    continue;
                }
                n += 1;
                let dir = (head - eye) / d;
                let near = big.iter().filter(|p| {
                    let t = (p.center - eye).dot(dir).clamp(0.0, d);
                    (eye + dir * t).distance(p.center) < p.size.length() * 0.5
                });
                let hit = near.filter_map(|p| (1..(d / 0.25) as usize).find(|k| inside_prop(p, eye + dir * (*k as f32 * 0.25))).map(|k| (k, &p.tag))).min();
                if let Some((_, tag)) = hit {
                    *cut.entry(tag.clone()).or_default() += 1;
                }
            }
        }
    }
    let mut cut: Vec<_> = cut.into_iter().collect();
    cut.sort_by(|a, b| b.1.cmp(&a.1));
    (n, cut)
}

pub fn analyse(l: &LevelDef, los_samples: usize) -> Analysis {
    let grid = WalkGrid::build(l);
    let start = grid.nearest(l.player_spawn);
    let reach = start.map(|s| grid.flood(s)).unwrap_or_else(|| vec![false; grid.nodes.len()]);
    let end = grid.nearest(l.end_zone.center().with_y(l.end_zone.min.y)).filter(|&e| reach[e as usize]);
    let direct = match (start, end) {
        (Some(a), Some(b)) => grid.astar(a, b),
        _ => None,
    };
    // route: greedy nearest objective order
    let mut route = Vec::new();
    let mut route_len = 0.0;
    let mut unreachable = Vec::new();
    if let Some(s) = start {
        let mut cur = s;
        let mut left: Vec<(u32, u32)> = Vec::new();
        for o in &l.objectives {
            match grid.nearest(o.pos).filter(|&n| reach[n as usize]) {
                Some(n) => left.push((o.id, n)),
                None => unreachable.push(o.id),
            }
        }
        while !left.is_empty() {
            let here = grid.pos(cur);
            let (i, _) = left.iter().enumerate().min_by(|a, b| (grid.pos(a.1 .1) - here).length().total_cmp(&(grid.pos(b.1 .1) - here).length())).unwrap();
            let (_, n) = left.remove(i);
            if let Some((p, c)) = grid.astar(cur, n) {
                route.extend(p);
                route_len += c;
                cur = n;
            }
        }
        if let Some(e) = end {
            if let Some((p, c)) = grid.astar(cur, e) {
                route.extend(p);
                route_len += c;
            }
        }
    }
    // concentration
    let mut path_heat = vec![0.0f32; grid.nx * grid.nz];
    let mut patrol_heat = vec![0.0f32; grid.nx * grid.nz];
    for &n in &route {
        splat(&grid, &mut path_heat, grid.pos(n), 3);
    }
    for b in &l.bots {
        let mut pts = vec![b.pos];
        pts.extend(b.patrol.iter().copied());
        if pts.len() == 1 {
            for _ in 0..30 {
                splat(&grid, &mut patrol_heat, b.pos, 6);
            }
            continue;
        }
        pts.push(b.pos);
        for w in pts.windows(2) {
            let leg = grid.nearest(w[0]).zip(grid.nearest(w[1])).and_then(|(a, c)| grid.astar(a, c));
            match leg {
                Some((p, _)) => p.iter().for_each(|&n| splat(&grid, &mut patrol_heat, grid.pos(n), 4)),
                None => {
                    let steps = ((w[1] - w[0]).length() / CELL).ceil().max(1.0) as usize;
                    for i in 0..=steps {
                        splat(&grid, &mut patrol_heat, w[0].lerp(w[1], i as f32 / steps as f32), 4);
                    }
                }
            }
        }
    }
    // chokepoints along the direct route
    let mut chokepoints: Vec<Vec3> = Vec::new();
    if let Some((p, _)) = &direct {
        for i in 1..p.len().saturating_sub(1) {
            let a = grid.pos(p[i - 1]);
            let b = grid.pos(p[i + 1]);
            let w = grid.width_at(p[i], b.x - a.x, b.z - a.z);
            let here = grid.pos(p[i]);
            if w <= 2.0 && chokepoints.iter().all(|c| (*c - here).length() > 4.0) {
                chokepoints.push(here);
            }
        }
    }
    // LOS map
    let reach_nodes: Vec<u32> = (0..grid.nodes.len() as u32).filter(|&n| reach[n as usize]).collect();
    let mut rng = Rng::new(0x5EED_0000 + l.mission_id as u64);
    let samples: Vec<Vec3> = if reach_nodes.is_empty() {
        vec![]
    } else {
        (0..los_samples).map(|_| grid.pos(reach_nodes[(rng.next_u64() % reach_nodes.len() as u64) as usize]) + Vec3::Y * EYE).collect()
    };
    let k = (LOS_CELL / CELL) as usize;
    let los_nx = grid.nx.div_ceil(k);
    let los_nz = grid.nz.div_ceil(k);
    let mut los = vec![f32::NAN; los_nx * los_nz];
    let mut longest = 0.0f32;
    if !samples.is_empty() {
        for lz in 0..los_nz {
            for lx in 0..los_nx {
                // topmost reachable node in the block's centre-most cell
                let mut eye: Option<Vec3> = None;
                'find: for r in 0..k as i64 {
                    for (dx, dz) in [(0, 0), (r, 0), (0, r), (-r, 0), (0, -r), (r, r), (-r, -r)] {
                        let cx = (lx * k + k / 2) as i64 + dx;
                        let cz = (lz * k + k / 2) as i64 + dz;
                        if let Some(c) = grid.cell(cx, cz) {
                            if let Some(&n) = c.iter().rev().find(|&&n| reach[n as usize]) {
                                eye = Some(grid.pos(n) + Vec3::Y * EYE);
                                break 'find;
                            }
                        }
                    }
                }
                let Some(e) = eye else { continue };
                let mut vis = 0;
                for s in &samples {
                    if grid.visible(e, *s) {
                        vis += 1;
                        longest = longest.max((*s - e).length());
                    }
                }
                los[lz * los_nx + lx] = vis as f32 / samples.len() as f32;
            }
        }
    }
    Analysis {
        grid,
        reach,
        start,
        end,
        direct,
        route,
        route_len,
        unreachable_objectives: unreachable,
        los,
        los_nx,
        los_nz,
        longest_sightline: longest,
        path_heat,
        patrol_heat,
        chokepoints,
    }
}

fn splat(g: &WalkGrid, heat: &mut [f32], p: Vec3, r: i64) {
    let cx = ((p.x - g.x0) / CELL).floor() as i64;
    let cz = ((p.z - g.z0) / CELL).floor() as i64;
    for dz in -r..=r {
        for dx in -r..=r {
            let (x, z) = (cx + dx, cz + dz);
            if x < 0 || z < 0 || x >= g.nx as i64 || z >= g.nz as i64 {
                continue;
            }
            let d2 = (dx * dx + dz * dz) as f32 / (r * r) as f32;
            if d2 <= 1.0 {
                heat[z as usize * g.nx + x as usize] += 1.0 - d2;
            }
        }
    }
}

impl Analysis {
    /// Walkable % = reachable cells / all cells in bounds.
    pub fn walkable_pct(&self) -> f32 {
        let g = &self.grid;
        let n = g.cell_nodes.iter().filter(|c| c.iter().any(|&n| self.reach[n as usize])).count();
        100.0 * n as f32 / (g.nx * g.nz) as f32
    }
    /// % of reachable cells that have 2+ reachable layers (multi-level floors).
    pub fn multilevel_pct(&self) -> f32 {
        let g = &self.grid;
        let walk = g.cell_nodes.iter().filter(|c| c.iter().any(|&n| self.reach[n as usize])).count().max(1);
        let multi = g.cell_nodes.iter().filter(|c| c.iter().filter(|&&n| self.reach[n as usize]).count() >= 2).count();
        100.0 * multi as f32 / walk as f32
    }
    pub fn max_reach_height(&self) -> f32 {
        self.grid.nodes.iter().zip(&self.reach).filter(|(_, r)| **r).map(|(n, _)| n.y).fold(0.0, f32::max)
    }
    pub fn mean_visibility(&self) -> f32 {
        let v: Vec<f32> = self.los.iter().copied().filter(|x| x.is_finite()).collect();
        if v.is_empty() {
            0.0
        } else {
            v.iter().sum::<f32>() / v.len() as f32
        }
    }
}

// ------------------------------------------------------------------ images
/// Simple RGB raster in top view (x right, north = -Z up).
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 3]>,
}

impl Img {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[30, 30, 34]; w * h] }
    }
    pub fn set(&mut self, x: i64, y: i64, c: [u8; 3]) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
    pub fn rect(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: [u8; 3], fill: bool) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                if fill || x == x0 || x == x1 || y == y0 || y == y1 {
                    self.set(x, y, c);
                }
            }
        }
    }
    pub fn write_png(&self, path: &std::path::Path) -> std::io::Result<()> {
        let f = std::fs::File::create(path)?;
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().map_err(std::io::Error::other)?;
        let data: Vec<u8> = self.px.iter().flat_map(|p| p.iter().copied()).collect();
        wr.write_image_data(&data).map_err(std::io::Error::other)?;
        Ok(())
    }
}

/// Colour ramp 0..1: dark blue -> teal -> green -> yellow -> white.
pub fn ramp(t: f32) -> [u8; 3] {
    let stops: [(f32, [f32; 3]); 5] = [(0.0, [20.0, 30.0, 90.0]), (0.25, [20.0, 140.0, 160.0]), (0.5, [60.0, 190.0, 70.0]), (0.75, [240.0, 220.0, 40.0]), (1.0, [255.0, 255.0, 255.0])];
    let t = t.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        if t <= w[1].0 {
            let f = (t - w[0].0) / (w[1].0 - w[0].0);
            let c = |i: usize| (w[0].1[i] + (w[1].1[i] - w[0].1[i]) * f) as u8;
            return [c(0), c(1), c(2)];
        }
    }
    [255, 255, 255]
}

/// Pixels per 0.5 m cell in exported images.
pub const SCALE: usize = 2;

impl Analysis {
    fn to_px(&self, p: Vec3) -> (i64, i64) {
        let g = &self.grid;
        (((p.x - g.x0) / CELL * SCALE as f32) as i64, ((p.z - g.z0) / CELL * SCALE as f32) as i64)
    }
    fn markers(&self, l: &LevelDef, img: &mut Img) {
        for b in &l.bots {
            let (x, y) = self.to_px(b.pos);
            img.rect(x - 2, y - 2, x + 2, y + 2, [10, 10, 10], true);
        }
        for (z, c) in [(&l.start_zone, [40, 220, 60]), (&l.end_zone, [230, 40, 40])] {
            let (a, b) = (self.to_px(z.min), self.to_px(z.max));
            img.rect(a.0, a.1, b.0, b.1, c, false);
            img.rect(a.0 + 1, a.1 + 1, b.0 - 1, b.1 - 1, c, false);
        }
        for o in &l.objectives {
            let (x, y) = self.to_px(o.pos);
            for d in -6i64..=6 {
                let w = 6 - d.abs();
                img.rect(x - w, y + d, x + w, y + d, [0, 0, 0], true);
                if w > 1 {
                    img.rect(x - w + 2, y + d, x + w - 2, y + d, [255, 210, 0], true);
                }
            }
        }
    }
    fn blank(&self) -> Img {
        Img::new(self.grid.nx * SCALE, self.grid.nz * SCALE)
    }
    fn fill_cell(img: &mut Img, cx: usize, cz: usize, k: usize, c: [u8; 3]) {
        for y in 0..k {
            for x in 0..k {
                img.set((cx * k + x) as i64, (cz * k + y) as i64, c);
            }
        }
    }

    pub fn height_png(&self, l: &LevelDef) -> Img {
        let g = &self.grid;
        let mut img = self.blank();
        let hmax = g.top.iter().copied().fold(1.0f32, f32::max);
        for cz in 0..g.nz {
            for cx in 0..g.nx {
                let c = cz * g.nx + cx;
                let mut col = ramp(g.top[c] / hmax);
                if !g.cell_nodes[c].iter().any(|&n| self.reach[n as usize]) {
                    col = [col[0] / 3, col[1] / 3, col[2] / 3];
                }
                Self::fill_cell(&mut img, cx, cz, SCALE, col);
            }
        }
        self.markers(l, &mut img);
        img
    }

    pub fn los_png(&self, l: &LevelDef) -> Img {
        let mut img = self.blank();
        let k = (LOS_CELL / CELL) as usize * SCALE;
        for lz in 0..self.los_nz {
            for lx in 0..self.los_nx {
                let v = self.los[lz * self.los_nx + lx];
                let col = if v.is_finite() { ramp(v) } else { [45, 40, 40] };
                Self::fill_cell(&mut img, lx, lz, k, col);
            }
        }
        self.markers(l, &mut img);
        img
    }

    pub fn concentration_png(&self, l: &LevelDef) -> Img {
        let g = &self.grid;
        let mut img = self.blank();
        let pm = self.path_heat.iter().copied().fold(1e-3, f32::max);
        let bm = self.patrol_heat.iter().copied().fold(1e-3, f32::max);
        for cz in 0..g.nz {
            for cx in 0..g.nx {
                let c = cz * g.nx + cx;
                let walk = g.cell_nodes[c].iter().any(|&n| self.reach[n as usize]);
                let base = if walk { 70.0 } else { 25.0 };
                let r = (self.path_heat[c] / pm).sqrt();
                let b = (self.patrol_heat[c] / bm).sqrt();
                let col = [(base + 185.0 * r) as u8, (base * (1.0 - 0.6 * r.max(b))) as u8, (base + 185.0 * b) as u8];
                Self::fill_cell(&mut img, cx, cz, SCALE, col);
            }
        }
        for &n in &self.route {
            let (x, y) = self.to_px(self.grid.pos(n));
            img.set(x, y, [255, 240, 220]);
        }
        for c in &self.chokepoints {
            let (x, y) = self.to_px(*c);
            img.rect(x - 4, y - 4, x + 4, y + 4, [255, 255, 0], false);
        }
        self.markers(l, &mut img);
        img
    }

    /// One markdown table row for stats.md.
    pub fn stats_row(&self, l: &LevelDef) -> String {
        let size = l.bounds.max - l.bounds.min;
        let shadows = l.lights.iter().filter(|x| x.shadows).count();
        let direct = self.direct.as_ref().map(|d| format!("{:.0}", d.1)).unwrap_or("UNREACHABLE".into());
        let chokes: Vec<String> = self.chokepoints.iter().take(6).map(|c| format!("({:.0},{:.0},{:.0})", c.x, c.y, c.z)).collect();
        format!(
            "| {} {} | {:.0}x{:.0} | {} | {} | {}/{} | {} | {:.1}% | {:.1}% | {:.1} | {:.0} | {:.2} | {} | {:.0} | {} {} |",
            l.mission_id,
            l.name,
            size.x,
            size.z,
            l.solids.len(),
            l.interactives.len(),
            l.lights.len(),
            shadows,
            l.bots.len(),
            self.walkable_pct(),
            self.multilevel_pct(),
            self.max_reach_height(),
            self.longest_sightline,
            self.mean_visibility(),
            direct,
            self.route_len,
            self.chokepoints.len(),
            chokes.join(" ")
        )
    }
}

pub const STATS_HEADER: &str = "| level | size m | solids | interactives | lights/shadow | bots | walkable % | multi-level % | max reach h m | longest sightline m | mean visibility | path start->end m | route via objectives m | chokepoints |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|";

/// Write `<dir>/<id>_{height,los,concentration}.png`; returns the stats row.
pub fn export(l: &LevelDef, dir: &std::path::Path, los_samples: usize) -> std::io::Result<String> {
    std::fs::create_dir_all(dir)?;
    let a = analyse(l, los_samples);
    a.height_png(l).write_png(&dir.join(format!("{}_height.png", l.mission_id)))?;
    a.los_png(l).write_png(&dir.join(format!("{}_los.png", l.mission_id)))?;
    a.concentration_png(l).write_png(&dir.join(format!("{}_concentration.png", l.mission_id)))?;
    Ok(a.stats_row(l))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps::kit::*;
    use co_core::MaterialId::*;

    fn tiny() -> LevelDef {
        let mut k = Kit::new(0, "tiny", 10.0, 10.0, 20.0);
        // wall across the map with one door gap at x in [-0.65, 0.65]
        k.wall(-10.0, 0.0, 10.0, 0.0, 0.0, 3.0, 0.3, Concrete, None, &[door(10.0)]);
        // platform 2 m high reachable by stairs
        k.block(4.0, 4.0, 8.0, 8.0, 0.0, 2.1, Concrete, "platform");
        k.stairs(v(4.0 - 7.0 * STEP_RUN, 0.0, 6.0), Dir::E, 1.2, 2.1, Concrete);
        k.spawn(v(0.0, 0.0, 8.0), 0.0, v(1.0, 1.0, 1.0));
        k.end(v(0.0, 0.0, -8.0), v(1.0, 1.0, 1.0));
        k.finish()
    }

    #[test]
    fn door_gap_is_the_only_way_and_a_chokepoint() {
        let l = tiny();
        let a = analyse(&l, 32);
        let (path, len) = a.direct.clone().expect("end reachable through the door");
        assert!(len >= 15.5 && len < 20.0, "len {len}");
        // every path node crossing z=0 is inside the door gap
        for &n in &path {
            let p = a.grid.pos(n);
            if p.z.abs() < 0.3 {
                assert!(p.x.abs() < 0.7, "crossed the wall at x={}", p.x);
            }
        }
        assert!(!a.chokepoints.is_empty(), "door should be a chokepoint");
    }

    #[test]
    fn stairs_reach_platform_and_wall_blocks_sight() {
        let l = tiny();
        let a = analyse(&l, 16);
        assert!((a.max_reach_height() - 2.1).abs() < 0.05, "max h {}", a.max_reach_height());
        let g = &a.grid;
        assert!(!g.visible(v(-5.0, 1.6, 5.0), v(-5.0, 1.6, -5.0)));
        assert!(g.visible(v(-5.0, 1.6, 5.0), v(5.0, 1.6, 2.0)));
    }

    #[test]
    fn closed_wall_makes_end_unreachable() {
        let mut k = Kit::new(0, "closed", 10.0, 10.0, 20.0);
        k.wall(-10.0, 0.0, 10.0, 0.0, 0.0, 3.0, 0.3, Concrete, None, &[]);
        k.spawn(v(0.0, 0.0, 8.0), 0.0, v(1.0, 1.0, 1.0));
        k.end(v(0.0, 0.0, -8.0), v(1.0, 1.0, 1.0));
        let a = analyse(&k.finish(), 8);
        assert!(a.direct.is_none());
    }

    #[test]
    fn jump_gap_of_1_5m_is_crossable_but_3m_is_not() {
        for (gap, ok) in [(1.5f32, true), (3.0, false)] {
            let mut k = Kit::new(0, "roofs", 20.0, 10.0, 30.0);
            k.block(-20.0, -10.0, -gap * 0.5, 10.0, 0.0, 6.0, Brick, "house");
            k.block(gap * 0.5, -10.0, 20.0, 10.0, 0.0, 6.0, Brick, "house");
            k.spawn(v(-10.0, 6.0, 0.0), 0.0, v(1.0, 1.0, 1.0));
            k.end(v(10.0, 6.0, 0.0), v(1.0, 1.0, 1.0));
            let a = analyse(&k.finish(), 8);
            assert_eq!(a.direct.is_some(), ok, "gap {gap}");
        }
    }

    #[test]
    fn house_floors_are_all_reachable() {
        let mut k = Kit::new(0, "house", 15.0, 15.0, 30.0);
        let b = k.house(&House { x0: -5.0, z0: -6.0, x1: 5.0, z1: 6.0, floors: 3, roof_access: true, ..Default::default() });
        k.spawn(v(0.0, 0.0, 12.0), 0.0, v(1.0, 1.0, 1.0));
        k.end(v(0.0, b.floor_y[3], 0.0), v(1.0, 1.0, 1.0));
        let a = analyse(&k.finish(), 8);
        assert!(a.direct.is_some(), "roof unreachable");
        assert!((a.max_reach_height() - b.floor_y[3] - 0.9).abs() < 0.05 || (a.max_reach_height() - b.floor_y[3]).abs() < 0.05);
        assert!(a.multilevel_pct() > 8.0, "multi {}", a.multilevel_pct());
    }

    #[test]
    fn ramp_is_monotonic() {
        let mut last = 0u32;
        for i in 0..=10 {
            let c = ramp(i as f32 / 10.0);
            let s = c.iter().map(|&x| x as u32).sum::<u32>();
            assert!(s + 40 >= last);
            last = s;
        }
    }
}
