//! tube_tree: branches that share one skin at each fork, so no crossing is drawn.
use crate::make::{push, skin_rows, strip_cap};
use crate::{Face, PMesh, Ring, TAG_CAP0, TAG_CAP1, WRAP_U};
use glam::{DVec3, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::f32::consts::TAU;

/// Point of a tree. `parent` must stand earlier in the list; the first node has none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub p: Vec3,
    pub r: f32,
    pub parent: Option<u32>,
}

/// Tubes along a tree of nodes, `seg` points around, flat ends. At a fork the branch rings sit on a small sphere and their
/// convex hull joins them: closed for any number of branches. Branches closer than their own thickness get thinner there.
/// Softened with 75 deg, so forks stay free of lines; use the same value if you call `soften` again.
pub fn tube_tree(nodes: &[Node], seg: u16) -> PMesh {
    let mut m = PMesh::default();
    let n = seg.max(3) as usize;
    let mut kids: Vec<Vec<usize>> = vec![vec![]; nodes.len()];
    for (i, x) in nodes.iter().enumerate() {
        if let Some(p) = x.parent.filter(|p| (*p as usize) < i) {
            kids[p as usize].push(i);
        }
    }
    if nodes.len() < 2 || kids[0].is_empty() {
        return m;
    }
    let dir = |a: usize, b: usize| (nodes[b].p - nodes[a].p).normalize_or(Vec3::Y);
    let girth = TAU * nodes[0].r.max(1e-3);
    let ring = |m: &mut PMesh, c: Vec3, q: Quat, r: f32, len: f32| -> Vec<u32> {
        let ring = Ring::round(c, r).turned(q);
        (0..n).map(|i| push(m, ring.point(i as f32 / n as f32 * TAU), Vec2::new(i as f32 / n as f32, len / girth))).collect()
    };
    let wall = |_: usize| Face { smooth: WRAP_U, ..Face::tri(0, 0, 0) };
    // Open tube ends still to be continued: (last ring, its frame, its node, next node, length so far).
    let mut todo: Vec<(Vec<u32>, Quat, usize, usize, f32)> = vec![];
    // Fork at node `i`, entered through a tube with frame `q` from node `up`.
    let fork = |m: &mut PMesh, i: usize, enter: Option<(usize, Quat)>, len: f32| {
        let mut arms: Vec<(Vec3, f32, Quat, usize)> = vec![];
        if let Some((up, q)) = enter {
            arms.push((dir(i, up), nodes[i].r, q, up));
        }
        for k in &kids[i] {
            let d = dir(i, *k);
            arms.push((d, nodes[i].r.min(nodes[*k].r * 1.1), Quat::from_rotation_arc(Vec3::Y, d), *k));
        }
        let room = arms.iter().map(|a| nodes[a.3].p.distance(nodes[i].p)).fold(f32::MAX, f32::min) * 0.45;
        let fits = |arms: &[(Vec3, f32, Quat, usize)], big: f32| {
            arms.iter().all(|a| a.1 < big * 0.95) && (0..arms.len()).all(|x| (0..x).all(|y| {
                (arms[x].1 / big).asin() + (arms[y].1 / big).asin() < arms[x].0.angle_between(arms[y].0) * 0.9
            }))
        };
        let mut big = arms.iter().map(|a| a.1).fold(0.0, f32::max) * 1.1;
        while !fits(&arms, big) {
            if big * 1.05 < room {
                big *= 1.05;
            } else if arms.iter().all(|a| a.1 < 1e-5) {
                break;
            } else {
                arms.iter_mut().for_each(|a| a.1 *= 0.95);
            }
        }
        let rows: Vec<Vec<u32>> = arms.iter().map(|a| ring(m, nodes[i].p + a.0 * (big * big - a.1 * a.1).sqrt(), a.2, a.1, len)).collect();
        let all: Vec<u32> = rows.iter().flatten().copied().collect();
        // Measured from the node itself, not from the stored positions: thin branches far from the origin need the digits.
        let pts: Vec<DVec3> = arms.iter().flat_map(|a| {
            let r = Ring::round(a.0 * (big * big - a.1 * a.1).sqrt(), a.1).turned(a.2);
            (0..n).map(move |i| r.point(i as f32 / n as f32 * TAU).as_dvec3().normalize())
        }).collect();
        for t in hull(&pts) {
            if !(t[0] / n == t[1] / n && t[1] / n == t[2] / n) {
                m.faces.extend(Face::tri(0, 0, 0).with(&t.map(|k| all[k])));
            }
        }
        (rows, arms)
    };
    let strip = |m: &mut PMesh, row: &[u32], tag: u8| {
        let mut ids = row.to_vec();
        if tag == TAG_CAP1 {
            ids[1..].reverse();
        }
        strip_cap(m, &ids, Face { tag, ..Face::tri(0, 0, 0) });
    };
    if kids[0].len() == 1 {
        let q = Quat::from_rotation_arc(Vec3::Y, dir(0, kids[0][0]));
        let row = ring(&mut m, nodes[0].p, q, nodes[0].r, 0.0);
        strip(&mut m, &row, TAG_CAP0);
        todo.push((row, q, 0, kids[0][0], 0.0));
    } else {
        let (rows, arms) = fork(&mut m, 0, None, 0.0);
        todo.extend(rows.into_iter().zip(arms).map(|(r, a)| (r, a.2, 0, a.3, 0.0)));
    }
    while let Some((row, q, from, i, len)) = todo.pop() {
        let len = len + nodes[from].p.distance(nodes[i].p);
        let along = dir(from, i);
        match kids[i].len() {
            0 | 1 => {
                let t = kids[i].first().map_or(along, |k| (along + dir(i, *k)).normalize_or(along));
                let q = (Quat::from_rotation_arc(q * Vec3::Y, t) * q).normalize();
                let next = ring(&mut m, nodes[i].p, q, nodes[i].r, len);
                skin_rows(&mut m, &[row, next.clone()], true, false, &wall);
                match kids[i].first() {
                    Some(k) => todo.push((next, q, i, *k, len)),
                    None => strip(&mut m, &next, TAG_CAP1),
                }
            }
            _ => {
                let q = (Quat::from_rotation_arc(q * Vec3::Y, along) * q).normalize();
                let (mut rows, arms) = fork(&mut m, i, Some((from, q)), len);
                skin_rows(&mut m, &[row, rows.remove(0)], true, false, &wall);
                todo.extend(rows.into_iter().zip(&arms[1..]).map(|(r, a)| (r, a.2, i, a.3, len)));
            }
        }
    }
    m.soften(75.0);
    m
}

/// Convex hull of points on the unit sphere, outward. A tiny fixed shift per point settles which way flat quads are cut.
fn hull(p: &[DVec3]) -> Vec<[usize; 3]> {
    let p: Vec<DVec3> = p.iter().enumerate().map(|(i, x)| *x * (1.0 + 1e-9 * ((i * 7919 % 97) as f64))).collect();
    let vol = |a: usize, b: usize, c: usize, d: usize| (p[b] - p[a]).cross(p[c] - p[a]).dot(p[d] - p[a]);
    let far = |f: &dyn Fn(usize) -> f64| (0..p.len()).fold(0, |a, b| if f(b) > f(a) { b } else { a });
    let a = 0;
    let b = far(&|i| p[i].distance(p[a]));
    let c = far(&|i| (p[b] - p[a]).cross(p[i] - p[a]).length());
    let d = far(&|i| vol(a, b, c, i).abs());
    let mut faces = if vol(a, b, c, d) > 0.0 { vec![[a, c, b], [a, b, d], [b, c, d], [c, a, d]] } else { vec![[a, b, c], [b, a, d], [c, b, d], [a, c, d]] };
    for i in (0..p.len()).filter(|i| ![a, b, c, d].contains(i)) {
        let (seen, keep): (Vec<_>, Vec<_>) = faces.iter().copied().partition(|f| vol(f[0], f[1], f[2], i) > 0.0);
        let rim: HashSet<(usize, usize)> = seen.iter().flat_map(|f| [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])]).collect();
        faces = keep;
        for f in &seen {
            for e in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                if !rim.contains(&(e.1, e.0)) {
                    faces.push([e.0, e.1, i]);
                }
            }
        }
    }
    faces
}
