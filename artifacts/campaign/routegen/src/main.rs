//! CAMPAIGN route generator: for every mission level, A* (clearance-weighted, MAPS' walk grid)
//! spawn -> positional objectives (best order) -> end zone, simplified into goto waypoints,
//! plus bot spawns/patrols/roles and per-waypoint exposure. Output: artifacts/campaign/routes/m<id>.json
use co_core::Vec3;
use co_world::analysis::{WalkGrid, CELL, EYE, STEP_UP};
use co_world::{maps, missions, ObjectiveKind};
use serde_json::json;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

fn clearance(g: &WalkGrid) -> Vec<u8> {
    let n = g.nodes.len();
    let mut d = vec![u8::MAX; n];
    let mut q = VecDeque::new();
    let mut nb = Vec::new();
    for i in 0..n as u32 {
        g.neighbours(i, &mut nb);
        let me = g.nodes[i as usize];
        let mut cells = 0;
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                if nb.iter().any(|&(m, _)| {
                    let o = g.nodes[m as usize];
                    o.cx as i32 - me.cx as i32 == dx && o.cz as i32 - me.cz as i32 == dz && (o.y - me.y).abs() <= STEP_UP
                }) {
                    cells += 1;
                }
            }
        }
        if cells < 8 {
            d[i as usize] = 0;
            q.push_back(i);
        }
    }
    while let Some(i) = q.pop_front() {
        let di = d[i as usize];
        if di >= 8 {
            continue;
        }
        g.neighbours(i, &mut nb);
        let me = g.nodes[i as usize];
        for &(m, _) in &nb {
            let o = g.nodes[m as usize];
            if (o.cx as i32 - me.cx as i32).abs() > 1 || (o.cz as i32 - me.cz as i32).abs() > 1 {
                continue;
            }
            if d[m as usize] > di + 1 {
                d[m as usize] = di + 1;
                q.push_back(m);
            }
        }
    }
    d
}

fn penalty(c: u8) -> f32 {
    match c {
        0 => 4.0,
        1 => 2.0,
        2 => 0.8,
        3 => 0.3,
        _ => 0.0,
    }
}

/// Bot-watch cost per node: for every bot, distance to its beat (spawn -> patrol points, same floor
/// within 2.5 m); within WATCH_M and with eye-to-eye sight (crouched player eye 1.0 m), cost grows
/// quadratically toward the beat. Steers routes around patrol lines instead of across them.
fn watch_cost(g: &WalkGrid, l: &co_world::LevelDef, weight: f32) -> Vec<f32> {
    // radius: env CAMPAIGN_WATCH_M (default 14 m; day missions want ~30 m: daylight detection reaches 20-35 m)
    let watch_m: f32 = std::env::var("CAMPAIGN_WATCH_M").ok().and_then(|v| v.parse().ok()).unwrap_or(14.0);
    let mut out = vec![0.0f32; g.nodes.len()];
    if weight <= 0.0 {
        return out;
    }
    let beats: Vec<Vec<Vec3>> = l.bots.iter().filter(|b| b.role != "civilian").map(|b| std::iter::once(b.pos).chain(b.patrol.iter().copied()).collect()).collect();
    for (n, o) in out.iter_mut().enumerate() {
        let p = g.pos(n as u32);
        for beat in &beats {
            let mut best: Option<(f32, Vec3)> = None;
            for i in 0..beat.len() {
                let (a, b) = (beat[i], beat[(i + 1) % beat.len()]);
                if (a.y - p.y).abs() > 2.5 && (b.y - p.y).abs() > 2.5 {
                    continue;
                }
                let ab = b - a;
                let t = if ab.length_squared() > 1e-6 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
                let q = a + ab * t;
                let d = Vec3::new(p.x - q.x, 0.0, p.z - q.z).length();
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, q));
                }
            }
            if let Some((d, q)) = best {
                if d < watch_m && g.visible(p + Vec3::Y * 1.0, q + Vec3::Y * EYE) {
                    let k = 1.0 - d / watch_m;
                    *o += weight * k * k;
                }
            }
        }
    }
    out
}

/// Wave 6: `CAMPAIGN_SNIPER=<weight>` adds that much to every node a sniper can see (standing eye to a standing chest or a
/// crouched head, any distance), so routes keep behind walls and roofs instead of only away from patrols.
fn sniper_cost(g: &WalkGrid, l: &co_world::LevelDef, out: &mut [f32]) {
    let Some(weight) = std::env::var("CAMPAIGN_SNIPER").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    let eyes: Vec<Vec3> = l.bots.iter().filter(|b| b.role == "sniper").map(|b| b.pos + Vec3::Y * EYE).collect();
    for (n, o) in out.iter_mut().enumerate() {
        let p = g.pos(n as u32) + Vec3::Y * 1.2;
        *o += weight * eyes.iter().filter(|e| g.visible(p, **e)).count() as f32;
    }
}

fn astar(g: &WalkGrid, clear: &[u8], watch: &[f32], a: u32, b: u32) -> Option<(Vec<u32>, f32)> {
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
    let goal = g.pos(b);
    let mut gs = vec![f32::INFINITY; g.nodes.len()];
    let mut prev = vec![u32::MAX; g.nodes.len()];
    let mut open = BinaryHeap::new();
    gs[a as usize] = 0.0;
    open.push(S((g.pos(a) - goal).length(), a));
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
            return Some((path, gs[b as usize]));
        }
        let gn = gs[n as usize];
        g.neighbours(n, &mut nb);
        for &(m, c) in &nb {
            // Drops: MAPS' grid links a floor edge to a lower node 0.5 m away even when a wall stands on the
            // upper floor in between (m10 house at (31.25, 3.25, -26.15): stuck, r2m10 stuck.json). Require a
            // clear horizontal body line at the upper floor before stepping off.
            let (pn, pm) = (g.pos(n), g.pos(m));
            if pm.y < pn.y - 0.6
                && (!g.visible(pn + Vec3::Y * 0.9, Vec3::new(pm.x, pn.y + 0.9, pm.z)) || !g.visible(Vec3::new(pm.x, pn.y + 0.9, pm.z), pm + Vec3::Y * 0.9))
            {
                // second test: the column above the landing must be open (no floor slab between the two levels)
                continue;
            }
            let t = gn + c * (1.0 + penalty(clear[m as usize]) + watch[m as usize]);
            if t < gs[m as usize] {
                gs[m as usize] = t;
                prev[m as usize] = n;
                open.push(S(t + (g.pos(m) - goal).length(), m));
            }
        }
    }
    None
}

fn is_jump(g: &WalkGrid, a: u32, b: u32) -> bool {
    let (p, q) = (g.nodes[a as usize], g.nodes[b as usize]);
    (p.cx as i32 - q.cx as i32).abs() > 1 || (p.cz as i32 - q.cz as i32).abs() > 1
}

fn seg_dist_xz(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (p, a, b) = (co_core::Vec2::new(p.x, p.z), co_core::Vec2::new(a.x, a.z), co_core::Vec2::new(b.x, b.z));
    let ab = b - a;
    let t = if ab.length_squared() > 1e-6 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// A stair flight (MAPS step solids tagged stairs / ladder / gangway / steps / ramp, grouped by shared x- or z-range and adjacency).
struct Flight {
    min: Vec3,
    max: Vec3,
    /// Walk-on point 0.6 m before the first step, centred on the run, at the base floor height.
    foot: Vec3,
    /// Walk-off point 0.7 m past the last step, centred, at the top step height.
    top: Vec3,
}

fn flights(l: &co_world::LevelDef) -> Vec<Flight> {
    let steps: Vec<(Vec3, Vec3)> = l.solids.iter().filter(|s| matches!(s.tag.as_str(), "stairs" | "ladder" | "gangway" | "steps" | "ramp")).map(|s| (s.center - s.size * 0.5, s.center + s.size * 0.5)).collect();
    let n = steps.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut Vec<usize>, i: usize) -> usize {
        let mut i = i;
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let close = |a: f32, b: f32| (a - b).abs() < 0.02;
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (steps[i], steps[j]);
            let same_x = close(a.0.x, b.0.x) && close(a.1.x, b.1.x);
            let same_z = close(a.0.z, b.0.z) && close(a.1.z, b.1.z);
            let touch_z = close(a.1.z, b.0.z) || close(b.1.z, a.0.z);
            let touch_x = close(a.1.x, b.0.x) || close(b.1.x, a.0.x);
            let rise = (a.1.y - b.1.y).abs();
            if ((same_x && touch_z) || (same_z && touch_x)) && rise > 0.05 && rise < 0.6 && close(a.0.y, b.0.y) {
                let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                parent[ri] = rj;
            }
        }
    }
    let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for i in 0..n {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let mut out = Vec::new();
    for (_, mut idx) in groups {
        if idx.len() < 3 {
            continue;
        }
        idx.sort_by(|&a, &b| steps[a].1.y.total_cmp(&steps[b].1.y));
        let (lo, hi) = (steps[idx[0]], steps[*idx.last().unwrap()]);
        let mut min = lo.0;
        let mut max = lo.1;
        for &i in &idx {
            min = min.min(steps[i].0);
            max = max.max(steps[i].1);
        }
        let along_z = close(lo.0.x, hi.0.x) && close(lo.1.x, hi.1.x);
        let (foot, top) = if along_z {
            let cx = (lo.0.x + lo.1.x) * 0.5;
            let up = if (hi.0.z + hi.1.z) > (lo.0.z + lo.1.z) { 1.0 } else { -1.0 };
            let low_edge = if up > 0.0 { lo.0.z } else { lo.1.z };
            let high_edge = if up > 0.0 { hi.1.z } else { hi.0.z };
            (Vec3::new(cx, lo.0.y, low_edge - up * 0.6), Vec3::new(cx, hi.1.y, high_edge + up * 0.7))
        } else {
            let cz = (lo.0.z + lo.1.z) * 0.5;
            let up = if (hi.0.x + hi.1.x) > (lo.0.x + lo.1.x) { 1.0 } else { -1.0 };
            let low_edge = if up > 0.0 { lo.0.x } else { lo.1.x };
            let high_edge = if up > 0.0 { hi.1.x } else { hi.0.x };
            (Vec3::new(low_edge - up * 0.6, lo.0.y, cz), Vec3::new(high_edge + up * 0.7, hi.1.y, cz))
        };
        out.push(Flight { min, max, foot, top });
    }
    out
}

fn on_flight(f: &Flight, p: Vec3) -> bool {
    p.x >= f.min.x - 0.3 && p.x <= f.max.x + 0.3 && p.z >= f.min.z - 0.3 && p.z <= f.max.z + 0.3 && p.y > f.min.y + 0.05 && p.y <= f.max.y + 0.3
}

/// Path nodes -> (point, forced, jump). Every run of nodes on a stair flight is replaced by the flight's
/// foot -> top (or top -> foot) points, both forced, so the agent always enters a flight along its axis
/// instead of clipping a step from the side (stuck on m8's stairwell side at x -17.9 in run r2).
fn stair_anchors(g: &WalkGrid, path: &[u32], fl: &[Flight]) -> Vec<(Vec3, bool, bool)> {
    let mut out: Vec<(Vec3, bool, bool)> = Vec::new();
    let mut i = 0;
    while i < path.len() {
        let p = g.pos(path[i]);
        let jump = i > 0 && is_jump(g, path[i - 1], path[i]);
        if let Some(f) = fl.iter().find(|f| on_flight(f, p)) {
            let mut j = i;
            while j + 1 < path.len() && on_flight(f, g.pos(path[j + 1])) {
                j += 1;
            }
            let (a, b) = (g.pos(path[i]), g.pos(path[j]));
            let before = if i > 0 { g.pos(path[i - 1]).y } else { a.y };
            let after = if j + 1 < path.len() { g.pos(path[j + 1]).y } else { b.y };
            if (after - before).abs() > 0.5 {
                let (first, second) = if after > before { (f.foot, f.top) } else { (f.top, f.foot) };
                // mid-flight point: its xz is only reachable ON the flight, so the harness' xz-only arrival
                // cannot be satisfied from another floor (stacked flights share foot/top xz, r3m8).
                out.push((first, true, false));
                out.push(((first + second) * 0.5, true, false));
                out.push((second, true, false));
            } else {
                // crossed the flight's footprint without changing floor (e.g. under it): keep nodes
                for k in i..=j {
                    out.push((g.pos(path[k]), false, k > 0 && is_jump(g, path[k - 1], path[k])));
                }
            }
            i = j + 1;
            continue;
        }
        out.push((p, jump, jump));
        i += 1;
    }
    out
}

/// Keep the fewest points such that the straight goto line never strays > 0.3 m from the path;
/// forced points (stair ends, jump landings and take-offs) are always kept.
fn simplify_pts(pts: &[(Vec3, bool, bool)]) -> Vec<(Vec3, bool)> {
    // (forced && !jump) points are stair anchors; they keep jump = false here and are re-identified by the caller
    let mut out: Vec<(Vec3, bool)> = Vec::new();
    if pts.is_empty() {
        return out;
    }
    let mut a = 0usize;
    let mut j = 1usize;
    while j < pts.len() {
        let forced = pts[j].1;
        if forced {
            if j - 1 > a && !pts[j - 1].1 {
                out.push((pts[j - 1].0, false));
            }
            out.push((pts[j].0, pts[j].2));
            a = j;
            j += 1;
            continue;
        }
        let (pa, pj) = (pts[a].0, pts[j].0);
        let ok = (a + 1..j).all(|k| seg_dist_xz(pts[k].0, pa, pj) <= 0.3) && Vec3::new(pj.x - pa.x, 0.0, pj.z - pa.z).length() <= 9.0;
        if !ok {
            out.push((pts[j - 1].0, false));
            a = j - 1;
        } else {
            j += 1;
        }
    }
    let l = pts.last().unwrap().0;
    if out.last().is_none_or(|(q, _)| q.distance(l) > 0.05) {
        out.push((l, false));
    }
    out
}

/// Keep the fewest path nodes such that the straight goto line never strays > 0.3 m from the A* path.
#[allow(dead_code)]
fn simplify(g: &WalkGrid, path: &[u32]) -> Vec<(Vec3, bool)> {
    let mut out: Vec<(Vec3, bool)> = Vec::new();
    let mut a = 0usize;
    let mut j = 1usize;
    while j < path.len() {
        let jump = is_jump(g, path[j - 1], path[j]);
        if jump {
            // keep take-off and landing points explicitly
            if j - 1 > a {
                out.push((g.pos(path[j - 1]), false));
            }
            out.push((g.pos(path[j]), true));
            a = j;
            j += 1;
            continue;
        }
        let pa = g.pos(path[a]);
        let pj = g.pos(path[j]);
        let ok = (a + 1..j).all(|k| seg_dist_xz(g.pos(path[k]), pa, pj) <= 0.3) && Vec3::new(pj.x - pa.x, 0.0, pj.z - pa.z).length() <= 9.0;
        if !ok {
            out.push((g.pos(path[j - 1]), false));
            a = j - 1;
        } else {
            j += 1;
        }
    }
    if let Some(&l) = path.last() {
        let p = g.pos(l);
        if out.last().is_none_or(|(q, _)| q.distance(p) > 0.05) {
            out.push((p, false));
        }
    }
    out
}

fn permutations(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut out = Vec::new();
    for p in permutations(n - 1) {
        for i in 0..=p.len() {
            let mut q = p.clone();
            q.insert(i, n - 1);
            out.push(q);
        }
    }
    out
}

fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../routes");
    std::fs::create_dir_all(root).unwrap();
    let only: Option<u32> = std::env::args().nth(1).and_then(|s| s.parse().ok());
    for id in 0..=11u32 {
        if only.is_some_and(|o| o != id) {
            continue;
        }
        let Some(mut l) = maps::level(id) else { continue };
        missions::apply_specs(&mut l);
        let g = WalkGrid::build(&l);
        let clear = clearance(&g);
        let fl = flights(&l);
        let wweight: f32 = std::env::var("CAMPAIGN_WATCH").ok().and_then(|v| v.parse().ok()).unwrap_or(8.0);
        let mut watch = watch_cost(&g, &l, wweight);
        sniper_cost(&g, &l, &mut watch);
        let end_c = l.end_zone.center();
        // positional goals
        let mut goals: Vec<(String, Vec3, u32)> = Vec::new();
        for o in &l.objectives {
            let skip_opt = std::env::var("CAMPAIGN_SKIP_OPT").is_ok_and(|v| v == "1");
            if o.radius > 0.0 && !(skip_opt && o.optional) && matches!(o.kind, ObjectiveKind::Reach | ObjectiveKind::Retrieve | ObjectiveKind::Sabotage | ObjectiveKind::Rescue) {
                goals.push((format!("{:?}", o.kind), o.pos, o.id));
            }
        }
        let spawn_n = g.nearest(l.player_spawn).expect("spawn node");
        let end_n = g.nearest(Vec3::new(end_c.x, l.end_zone.min.y.max(0.0) + 0.2, end_c.z)).or_else(|| g.nearest(end_c)).expect("end node");
        let goal_n: Vec<Option<u32>> = goals.iter().map(|(_, p, _)| g.nearest(*p + Vec3::Y * 0.1)).collect();
        // pairwise legs: index 0 = spawn, 1..=k goals, k+1 = end
        let mut pts = vec![spawn_n];
        let mut unreachable = Vec::new();
        let mut kept = Vec::new();
        for (i, n) in goal_n.iter().enumerate() {
            match n {
                Some(n) => {
                    pts.push(*n);
                    kept.push(i);
                }
                None => unreachable.push(goals[i].2),
            }
        }
        pts.push(end_n);
        let k = pts.len();
        let mut cost = vec![vec![f32::INFINITY; k]; k];
        let mut paths = vec![vec![None; k]; k];
        for i in 0..k {
            for j in 0..k {
                if i != j {
                    if let Some((p, c)) = astar(&g, &clear, &watch, pts[i], pts[j]) {
                        cost[i][j] = c;
                        paths[i][j] = Some(p);
                    }
                }
            }
        }
        let ng = k - 2;
        let mut best: Option<(f32, Vec<usize>)> = None;
        for perm in permutations(ng) {
            let mut seq = vec![0];
            seq.extend(perm.iter().map(|p| p + 1));
            seq.push(k - 1);
            let c: f32 = seq.windows(2).map(|w| cost[w[0]][w[1]]).sum();
            if best.as_ref().is_none_or(|(b, _)| c < *b) {
                best = Some((c, seq));
            }
        }
        let (total, seq) = best.unwrap();
        let mut wps = Vec::new();
        let mut legs = Vec::new();
        let mut ok = total.is_finite();
        for w in seq.windows(2) {
            let to = if w[1] == k - 1 { "end".to_string() } else { goals[kept[w[1] - 1]].2.to_string() };
            match &paths[w[0]][w[1]] {
                Some(p) => {
                    if std::env::var("CAMPAIGN_DUMP").is_ok() {
                        for w2 in p.windows(2) {
                            let (a, b) = (g.pos(w2[0]), g.pos(w2[1]));
                            if (a.y - b.y).abs() > 0.6 {
                                eprintln!("leg->{to} edge {:?} -> {:?} jump={}", a, b, is_jump(&g, w2[0], w2[1]));
                            }
                        }
                    }
                    let anchors = stair_anchors(&g, p, &fl);
                    let stair_pts: Vec<Vec3> = anchors.iter().filter(|a| a.1 && !a.2).map(|a| a.0).collect();
                    let s = simplify_pts(&anchors);
                    let len: f32 = p.windows(2).map(|e| (g.pos(e[1]) - g.pos(e[0])).length()).sum();
                    legs.push(json!({"to": to, "len": len, "n": s.len()}));
                    for (q, jump) in s {
                        // exposure: nearest bot (spawn or patrol point) with eye-to-eye sight
                        let mut expo = f32::INFINITY;
                        let mut near = f32::INFINITY;
                        for b in &l.bots {
                            for bp in std::iter::once(b.pos).chain(b.patrol.iter().copied()) {
                                let d = (bp - q).length();
                                near = near.min(d);
                                if d < expo && d < 40.0 && g.visible(q + Vec3::Y * EYE, bp + Vec3::Y * EYE) {
                                    expo = d;
                                }
                            }
                        }
                        let stair = stair_pts.iter().any(|sp| sp.distance(q) < 0.01);
                        wps.push(json!({"p": [q.x, q.y, q.z], "jump": jump, "stair": stair, "to": to, "clear": clear[g.nearest(q).unwrap_or(0) as usize] as f32 * CELL, "watch": watch[g.nearest(q).unwrap_or(0) as usize], "snipers": l.bots.iter().enumerate().filter(|(_, b)| b.role == "sniper" && g.visible(q + Vec3::Y * 1.2, b.pos + Vec3::Y * EYE)).map(|(i, _)| i).collect::<Vec<_>>(), "seen_by_m": if expo.is_finite() { json!(expo) } else { json!(null) }, "near_m": near}));
                    }
                }
                None => {
                    ok = false;
                    legs.push(json!({"to": to, "len": null}));
                }
            }
        }
        let target = l.bots.iter().position(|b| b.role == "officer").or_else(|| {
            let e = l.objectives.iter().find(|o| o.kind == ObjectiveKind::Eliminate)?;
            l.bots.iter().enumerate().min_by(|a, b| a.1.pos.distance(e.pos).total_cmp(&b.1.pos.distance(e.pos))).map(|x| x.0)
        });
        let out = json!({
            "mission": id, "name": l.name, "ok": ok, "cost": total,
            "spawn": [l.player_spawn.x, l.player_spawn.y, l.player_spawn.z], "yaw": l.player_yaw,
            "start_zone": [[l.start_zone.min.x, l.start_zone.min.y, l.start_zone.min.z], [l.start_zone.max.x, l.start_zone.max.y, l.start_zone.max.z]],
            "end_zone": [[l.end_zone.min.x, l.end_zone.min.y, l.end_zone.min.z], [l.end_zone.max.x, l.end_zone.max.y, l.end_zone.max.z]],
            "objectives": l.objectives.iter().map(|o| json!({"id": o.id, "kind": format!("{:?}", o.kind), "pos": [o.pos.x, o.pos.y, o.pos.z], "radius": o.radius, "optional": o.optional, "score": o.score, "label": o.label})).collect::<Vec<_>>(),
            "unreachable": unreachable,
            "target_bot": target,
            "bots": l.bots.iter().enumerate().map(|(i, b)| json!({"i": i, "actor": 100 + i, "role": b.role, "pos": [b.pos.x, b.pos.y, b.pos.z], "yaw": b.yaw, "patrol": b.patrol.iter().map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "legs": legs,
            "waypoints": wps,
        });
        let path = format!("{root}/m{id}.json");
        std::fs::write(&path, serde_json::to_string_pretty(&out).unwrap()).unwrap();
        println!("m{id} flights={} ", fl.len());
        println!("m{id} {} ok={ok} cost={total:.0} wps={} legs={} unreachable={:?}", l.name, out["waypoints"].as_array().unwrap().len(), out["legs"], unreachable);
    }
}
