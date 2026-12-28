//! Sweep, slab, ellipsoid and the frames along a path.
use crate::make::{push, tube};
use crate::{Caps, Face, PMesh, Ring, CREASE, TAG_SLAB};
use glam::{Mat3, Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::f32::consts::PI;

/// Twice the signed area of a closed polygon.
pub(crate) fn area2(p: &[Vec2]) -> f32 {
    (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum()
}

/// Ear clipping of a counter-clockwise polygon without holes.
pub(crate) fn triangulate(p: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = Vec::new();
    let turn = |a: usize, b: usize, c: usize| (p[b] - p[a]).perp_dot(p[c] - p[a]);
    while left.len() > 3 {
        let n = left.len();
        // Among the valid ears take the fattest one: no slivers, and the choice never depends on rounding order.
        let mut best: Option<(f32, usize)> = None;
        for i in 0..n {
            let (a, b, c) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
            let t = turn(a, b, c);
            if t <= 0.0 || left.iter().any(|k| ![a, b, c].contains(k) && turn(a, b, *k) >= 0.0 && turn(b, c, *k) >= 0.0 && turn(c, a, *k) >= 0.0) {
                continue;
            }
            let long = p[a].distance_squared(p[c]).max(p[a].distance_squared(p[b])).max(p[b].distance_squared(p[c]));
            if best.is_none_or(|(s, _)| t / long > s + 1e-6) {
                best = Some((t / long, i));
            }
        }
        let i = best.map_or(0, |b| b.1);
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    out.push([left[0], left[1], left[2]]);
    out
}

/// Profile (a closed outline in x, z; any direction, may be concave) moved along a path. Each ring scales the profile:
/// width by `half.x`, its front (z < 0) by `half.y`, its back by `back`. `closed` joins the last ring to the first.
pub fn sweep(profile: &[Vec2], path: &[Ring], closed: bool) -> PMesh {
    let mut p = profile.to_vec();
    if p.len() > 1 && p[0] == p[p.len() - 1] {
        p.pop();
    }
    if p.len() < 3 {
        return PMesh::default();
    }
    if area2(&p) < 0.0 {
        p.reverse();
    }
    let tris = triangulate(&p);
    tube(path, p.len(), if closed { Caps::OPEN } else { Caps::FLAT }, closed, &|r, i| r.place(p[i]), Some(&tris))
}

/// Unit rings along a path for `sweep`: no twist between neighbours, front (-Z) of the first one turned to `front`.
/// Keep the path rounded: a corner over 30 deg pinches the profile.
pub fn frames(points: &[Vec3], front: Vec3, closed: bool) -> Vec<Ring> {
    let n = points.len();
    if n < 2 {
        return vec![];
    }
    let tangent = |i: usize| {
        let (a, b) = if closed { ((i + n - 1) % n, (i + 1) % n) } else { (i.saturating_sub(1), (i + 1).min(n - 1)) };
        let (x, y) = ((points[i] - points[a]).normalize_or_zero(), (points[b] - points[i]).normalize_or_zero());
        (x + y).normalize_or(Vec3::Y)
    };
    let t0 = tangent(0);
    let z = -(front - t0 * front.dot(t0)).try_normalize().unwrap_or_else(|| t0.any_orthonormal_vector());
    let mut q = Quat::from_mat3(&Mat3::from_cols(t0.cross(z), t0, z));
    let first = q;
    let mut out = Vec::with_capacity(n);
    for (i, p) in points.iter().enumerate() {
        if i > 0 {
            q = (Quat::from_rotation_arc(tangent(i - 1), tangent(i)) * q).normalize();
        }
        out.push(Ring::round(*p, 1.0).turned(q));
    }
    if closed {
        // Going once around leaves a twist; share it out over the whole path.
        let end = Quat::from_rotation_arc(tangent(n - 1), t0) * q;
        let (a, b) = (first * Vec3::X, end * Vec3::X);
        let rest = a.cross(b).dot(t0).atan2(a.dot(b));
        for (i, r) in out.iter_mut().enumerate() {
            r.q *= Quat::from_rotation_y(-rest * i as f32 / n as f32);
        }
    }
    out
}

/// Box centred on the origin. `cuts` = extra edge loops per axis. Sides carry `TAG_SLAB`.
pub fn slab(size: Vec3, cuts: [u16; 3]) -> PMesh {
    let mut m = PMesh::default();
    let n = cuts.map(|c| c as usize + 1);
    let mut known: HashMap<[usize; 3], u32> = HashMap::new();
    for d in 0..3 {
        let (u, w) = ((d + 1) % 3, (d + 2) % 3);
        for side in 0..2 {
            for i in 0..n[u] {
                for j in 0..n[w] {
                    let mut id = |a: usize, b: usize| {
                        let mut at = [0; 3];
                        at[d] = side * n[d];
                        at[u] = i + a;
                        at[w] = j + b;
                        *known.entry(at).or_insert_with(|| {
                            let p = Vec3::from_array(std::array::from_fn(|k| (at[k] as f32 / n[k] as f32 - 0.5) * size[k]));
                            push(&mut m, p, Vec2::new(p.x + p.z, p.y))
                        })
                    };
                    let mut q = [id(0, 0), id(1, 0), id(1, 1), id(0, 1)];
                    if side == 0 {
                        q.reverse();
                    }
                    m.faces.push(Face { tag: TAG_SLAB[d * 2 + side], ..Face::quad(q[0], q[1], q[2], q[3]) });
                }
            }
        }
    }
    m.soften(CREASE);
    m
}

/// Smooth egg: `half` = half size per axis. Also the usual lender for `borrow_normals`.
pub fn ellipsoid(c: Vec3, half: Vec3, seg: u16, rings: u16) -> PMesh {
    let n = rings.max(2);
    let arc: Vec<Vec2> = (0..=n).map(|i| {
        let (s, co) = (i as f32 / n as f32 * PI).sin_cos();
        Vec2::new(if i == 0 || i == n { 0.0 } else { s }, -co)
    }).collect();
    let mut m = crate::lathe(&arc, seg);
    m.pos.iter_mut().for_each(|p| *p = c + *p * half);
    m.hard.clear();
    m
}
