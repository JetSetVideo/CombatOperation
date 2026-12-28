//! Round makers: loft and lathe.
use crate::shapes::area2;
use crate::{Cap, Caps, Face, PMesh, Ring, CREASE, TAG_CAP0, TAG_CAP1, WRAP_U};
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

fn snap(x: f32) -> f32 {
    if x.abs() < 1e-6 { 0.0 } else { x }
}

impl Ring {
    /// Point on the outline. `a` = 0 is the middle of the back, then the left side (-X), the front, the right side.
    pub fn point(&self, a: f32) -> Vec3 {
        let (s, c) = (a + FRAC_PI_2).sin_cos();
        let e = 2.0 / self.sq.max(0.5);
        let f = |v: f32| snap(v).abs().powf(e) * if v < 0.0 { -1.0 } else { 1.0 };
        self.place(Vec2::new(f(c), f(s)))
    }
    /// Profile point (x, z) scaled by the ring and put in its frame.
    pub fn place(&self, p: Vec2) -> Vec3 {
        let z = p.y * if p.y < 0.0 { self.half.y } else { self.back };
        self.c + self.q * Vec3::new(p.x * self.half.x, 0.0, z)
    }
}

/// Quads between consecutive rows of vertex ids. Rows that repeat one id are poles.
pub(crate) fn skin_rows(m: &mut PMesh, rows: &[Vec<u32>], around: bool, flip: bool, like: &dyn Fn(usize) -> Face) {
    for (k, w) in rows.windows(2).enumerate() {
        let (a, b, n) = (&w[0], &w[1], w[0].len());
        for i in 0..if around { n } else { n - 1 } {
            let j = (i + 1) % n;
            let mut q = [a[i], b[i], b[j], a[j]];
            if flip {
                q.reverse();
            }
            m.faces.extend(like(k).with(&q));
        }
    }
}

/// Strip of quads across a convex ring, no centre vertex. Normal follows the order of `ids`.
pub(crate) fn strip_cap(m: &mut PMesh, ids: &[u32], like: Face) {
    let n = ids.len();
    if n <= 4 {
        m.faces.extend(like.with(ids));
        return;
    }
    m.faces.extend(like.with(&[ids[0], ids[1], ids[n - 1]]));
    let (mut a, mut b) = (1, n - 1);
    while b - a >= 2 {
        m.faces.extend(like.with(&[ids[a], ids[a + 1], ids[b - 1], ids[b]]));
        a += 1;
        b -= 1;
    }
}

pub(crate) fn push(m: &mut PMesh, p: Vec3, uv: Vec2) -> u32 {
    m.pos.push(p);
    m.uv.push(uv);
    m.pos.len() as u32 - 1
}

/// Skin over a row of cross-sections. `seg` points around (use a multiple of 4), index 0 at the back.
pub fn loft(rings: &[Ring], seg: u16, caps: Caps) -> PMesh {
    let outline: Vec<f32> = (0..seg).map(|i| i as f32 / seg as f32 * TAU).collect();
    tube(rings, seg as usize, caps, false, &|r, i| r.point(outline[i]), None)
}

/// Loft body shared with `sweep`. `fill` = triangles of a cap that is not convex.
pub(crate) fn tube(rings: &[Ring], n: usize, caps: Caps, closed: bool, at: &dyn Fn(&Ring, usize) -> Vec3, fill: Option<&[[usize; 3]]>) -> PMesh {
    let mut m = PMesh::default();
    if rings.len() < 2 || n < 3 {
        return m;
    }
    let along: f32 = rings.windows(2).map(|w| (w[1].c - w[0].c).dot(w[0].axis() + w[1].axis())).sum();
    let up = if along < 0.0 { -1.0 } else { 1.0 };
    let girth: f32 = rings.iter().map(|r| (0..n).map(|i| at(r, i).distance(at(r, (i + 1) % n))).sum::<f32>()).sum::<f32>() / rings.len() as f32;
    let dome = |r: &Ring, h: f32, k: u8, sign: f32| -> Vec<(Ring, u8)> {
        (1..=k + 1).map(|j| {
            let (s, c) = (j as f32 / (k + 1) as f32 * FRAC_PI_2).sin_cos();
            let c = if j == k + 1 { 0.0 } else { c };
            (Ring { c: r.c + r.axis() * (h * s * sign), half: r.half * c, back: r.back * c, ..*r }, j)
        }).collect()
    };
    let mut rows: Vec<(Ring, u8)> = Vec::new();
    if let (Cap::Dome(h, k), false) = (caps.start, closed) {
        rows.extend(dome(&rings[0], h, k, -up).into_iter().rev().map(|(r, _)| (r, TAG_CAP0)));
    }
    rows.extend(rings.iter().map(|r| (*r, 0)));
    if let (Cap::Dome(h, k), false) = (caps.end, closed) {
        rows.extend(dome(&rings[rings.len() - 1], h, k, up).into_iter().map(|(r, _)| (r, TAG_CAP1)));
    }
    let (mut ids, mut len, mut last) = (Vec::new(), 0.0, rows[0].0.c);
    for (r, _) in &rows {
        len += r.c.distance(last) / girth.max(1e-6);
        last = r.c;
        let pole = r.half == Vec2::ZERO && r.back == 0.0;
        let row: Vec<u32> = if pole {
            vec![push(&mut m, r.c, Vec2::new(0.5, len)); n]
        } else {
            (0..n).map(|i| push(&mut m, at(r, i), Vec2::new(i as f32 / n as f32, len))).collect()
        };
        ids.push(row);
    }
    if closed {
        ids.push(ids[0].clone());
    }
    let tag = |k: usize| rows[k].1.max(rows[(k + 1) % rows.len()].1);
    skin_rows(&mut m, &ids, true, up < 0.0, &|k| Face { smooth: WRAP_U, tag: if closed { 0 } else { tag(k) }, ..Face::tri(0, 0, 0) });
    if !closed {
        for (cap, row, tag, back) in [(caps.start, &ids[0], TAG_CAP0, up < 0.0), (caps.end, &ids[ids.len() - 1], TAG_CAP1, up > 0.0)] {
            if cap != Cap::Flat {
                continue;
            }
            let like = Face { tag, ..Face::tri(0, 0, 0) };
            let mut order: Vec<u32> = row.clone();
            match fill {
                Some(tris) => m.faces.extend(tris.iter().filter_map(|t| {
                    let (a, b, c) = (row[t[0]], row[t[1]], row[t[2]]);
                    like.with(&if back { [c, b, a] } else { [a, b, c] })
                })),
                None => {
                    if back {
                        order[1..].reverse();
                    }
                    strip_cap(&mut m, &order, like);
                }
            }
        }
    }
    m.soften(CREASE);
    m
}

/// Turned part around +Y. `profile` = (radius, height). Start and end at radius 0 for a solid; a closed profile gives a ring.
pub fn lathe(profile: &[Vec2], seg: u16) -> PMesh {
    let mut m = PMesh::default();
    if profile.len() < 2 {
        return m;
    }
    let looped = profile.len() > 3 && profile[0] == profile[profile.len() - 1];
    let mut outline = profile.to_vec();
    if !looped {
        outline.extend([Vec2::new(0.0, profile[profile.len() - 1].y), Vec2::new(0.0, profile[0].y)]);
    }
    let flip = area2(&outline) < 0.0;
    let (n, mut len) = (seg.max(3) as usize, 0.0);
    let mut ids: Vec<Vec<u32>> = Vec::new();
    for (k, p) in profile[..profile.len() - looped as usize].iter().enumerate() {
        len += if k > 0 { p.distance(profile[k - 1]) } else { 0.0 };
        if p.x.abs() < 1e-6 {
            ids.push(vec![push(&mut m, Vec3::new(0.0, p.y, 0.0), Vec2::new(0.5, len)); n]);
            continue;
        }
        let r = Ring::round(Vec3::Y * p.y, p.x);
        ids.push((0..n).map(|i| push(&mut m, r.point(i as f32 / n as f32 * TAU), Vec2::new(i as f32 / n as f32, len))).collect());
    }
    if looped {
        ids.push(ids[0].clone());
    }
    skin_rows(&mut m, &ids, true, flip, &|_| Face { smooth: WRAP_U, ..Face::tri(0, 0, 0) });
    m.soften(CREASE);
    m
}
