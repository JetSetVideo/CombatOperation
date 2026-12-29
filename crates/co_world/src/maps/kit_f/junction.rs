//! F2: every line where two surfaces meet is covered. Each wall face is walked in half-metre steps; each step asks what is
//! before, under and above it, equal neighbours join into one long piece.
//!
//! | Place | Piece |
//! |---|---|
//! | wall on a floor, inside | skirting |
//! | wall on the ground, outside | band |
//! | wall under a ceiling | cornice |
//! | wall under the next storey, outside | string course over the edge of the slab |
//! | wall under a flat roof | fascia with overhang, gutter, downpipe (`eave`); under a parapet a main cornice |
//! | low edge of a sloped roof | gutter, barge boards (`eave`) |
//! | top of a free wall or parapet | coping |
//! | outer corner | quoins or a corner board |
use super::*;

/// A line where rain leaves a roof. `y` = height of the drip edge, `out` = away from the house.
#[derive(Clone, Debug, PartialEq)]
pub struct Eave {
    pub a: Vec3,
    pub b: Vec3,
    pub out: Vec3,
    pub y: f32,
    /// Flat roof (its fascia is drawn too) or the foot of a slope.
    pub flat: bool,
}

const STEP: f32 = 0.5;
const GUTTER_M: f32 = 0.12;

fn is_wall(tag: &str) -> bool {
    matches!(tag, "wall" | "sill" | "lintel" | "house" | "set lodge" | "set church" | "set church tower" | "range office")
}

/// One vertical face of a wall solid.
struct Face {
    solid: usize,
    n: Vec3,
    /// Ends at the foot, `b` = `a` + `u` * len.
    a: Vec3,
    u: Vec3,
    len: f32,
    y1: f32,
}

fn faces(l: &LevelDef) -> Vec<Face> {
    let mut out = Vec::new();
    for (solid, s) in l.solids.iter().enumerate().filter(|(_, s)| is_wall(&s.tag)) {
        let h = s.size * 0.5;
        for n in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let u = if n.x.abs() > 0.5 { Vec3::Z } else { Vec3::X };
            let len = s.size.dot(u);
            out.push(Face { solid, n, a: s.center + n * h.dot(n.abs()) - u * (len * 0.5) - Vec3::Y * h.y, u, len, y1: s.center.y + h.y });
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum What {
    Skirting,
    Band,
    Cornice,
    Course,
    Main,
    Fascia,
}

/// A straight piece on a face plane: which plane, how high, from where to where.
#[derive(Clone, Debug)]
struct Run {
    what: What,
    solid: usize,
    n: Vec3,
    u: Vec3,
    /// Position of the plane along `n`.
    plane: f32,
    y: [f32; 2],
    s: [f32; 2],
}

fn over(p: Vec3, b: &Aabb) -> bool {
    p.x > b.min.x && p.x < b.max.x && p.z > b.min.z && p.z < b.max.z
}

/// Wedges a level uses as roofs: (prop, low edge ends, out).
fn slopes(l: &LevelDef) -> impl Iterator<Item = (&PropDef, Vec3, Vec3, Vec3)> {
    l.props.iter().filter(|p| is_slope(p)).map(|p| {
        let q = glam::Quat::from_rotation_y(p.rot.x);
        let foot = p.center + q * v(p.size.x * 0.5, -p.size.y * 0.5, 0.0);
        let half = q * Vec3::Z * (p.size.z * 0.5);
        (p, foot - half, foot + half, q * Vec3::X)
    })
}

/// Walks all wall faces. `rows` do not matter here: geometry only.
fn runs(map: &Map, boxes: &[Aabb], holes: &[Opening], st: &FrameStyle) -> Vec<Run> {
    let l = map.l;
    let holes: Vec<Aabb> = holes.iter().map(|o| o.bounds(-0.01)).collect();
    let roofs: Vec<Aabb> = l.props.iter().zip(boxes).filter(|(p, _)| p.shape == PropShape::Wedge).map(|(_, b)| *b).collect();
    let mut out: Vec<Run> = Vec::new();
    for f in faces(l) {
        let y0 = f.a.y;
        let s0 = f.a.dot(f.u);
        let plane = f.a.dot(f.n);
        let k = (f.len / STEP).round().max(1.0) as usize;
        let mat = st.on(l.solids[f.solid].material);
        for i in 0..k {
            let s = [f.len * i as f32 / k as f32, f.len * (i + 1) as f32 / k as f32];
            let p = f.a + f.u * ((s[0] + s[1]) * 0.5);
            let mut add = |what, y: [f32; 2]| out.push(Run { what, solid: f.solid, n: f.n, u: f.u, plane, y, s: [s0 + s[0], s0 + s[1]] });
            let free = |y: f32| {
                let q = (p + f.n * 0.04).with_y(y);
                map.at(q).is_none() && !holes.iter().any(|h| h.contains((p + f.n * 0.03).with_y(y)))
            };
            // foot
            if free(y0 + 0.08) {
                let inside = map.roofed(p + f.n * 0.5 + Vec3::Y * 0.4);
                let floor = map.at(p + f.n * 0.15 - Vec3::Y * 0.05).is_some() || y0 < 0.05;
                let tall = f.y1 - y0;
                if floor && inside && mat.skirting_m > 0.0 {
                    add(What::Skirting, [y0, y0 + mat.skirting_m.min(tall * 0.5)]);
                } else if floor && !inside && mat.band_m > 0.0 && l.solids[f.solid].tag != "lintel" {
                    add(What::Band, [y0, y0 + mat.band_m.min(tall * 0.6)]);
                }
            }
            // head
            if !free(f.y1 - 0.08) {
                continue;
            }
            let on = (p - f.n * 0.06).with_y(f.y1 + 0.05);
            if map.at(on).is_none() && map.lid((p + f.n * 0.12).with_y(f.y1)) && mat.cornice_m > 0.0 {
                add(What::Cornice, [f.y1 - mat.cornice_m, f.y1]);
                continue;
            }
            let Some(slab) = map.at(on).filter(|j| !is_wall(&l.solids[*j].tag)) else { continue };
            let slab = &l.solids[slab];
            let top = slab.center.y + slab.size.y * 0.5;
            if slab.tag == "parapet" || slab.size.x.min(slab.size.z) < 0.3 || slab.size.x.max(slab.size.z) < 1.4 || top - f.y1 > 1.2 {
                continue;
            }
            if map.at((p + f.n * 0.12).with_y(f.y1 + 0.05)).is_some() {
                if mat.cornice_m > 0.0 {
                    add(What::Cornice, [f.y1 - mat.cornice_m, f.y1]);
                }
                continue;
            }
            let above = map.at((p - f.n * 0.06).with_y(top + 0.1));
            if above.is_some_and(|j| l.solids[j].tag == "parapet") {
                add(What::Main, [f.y1 - 0.10, top + 0.03]);
            } else if above.is_some() {
                add(What::Course, [f.y1 - 0.04, top + 0.04]);
            } else if !roofs.iter().any(|b| over(p - f.n * 0.3, b) && b.max.y > top + 0.2 && b.min.y < top + 0.4) {
                add(What::Fascia, [f.y1, top]);
            }
        }
    }
    join(out)
}

/// Equal pieces that touch become one.
fn join(mut runs: Vec<Run>) -> Vec<Run> {
    let mm = |x: f32| (x * 1000.0).round() as i64;
    let key = |r: &Run| (r.what as u8, mm(r.n.x), mm(r.n.z), mm(r.plane), mm(r.y[0]), mm(r.y[1]), mm(r.s[0]));
    runs.sort_by_key(|r| key(r));
    let mut out: Vec<Run> = Vec::new();
    for r in runs {
        match out.last_mut() {
            Some(q) if { let (a, b) = (key(q), key(&r)); (a.0, a.1, a.2, a.3, a.4, a.5) == (b.0, b.1, b.2, b.3, b.4, b.5) } && r.s[0] <= q.s[1] + 0.02 => q.s[1] = q.s[1].max(r.s[1]),
            _ => out.push(r),
        }
    }
    out
}

/// Where rain leaves the roofs of a level: flat roofs without a parapet and the feet of sloped ones.
pub fn eaves(l: &LevelDef) -> Vec<Eave> {
    let map = Map::new(l);
    let boxes: Vec<Aabb> = l.props.iter().map(prop_box).collect();
    let holes = find_openings(&map);
    let st = style(l.mission_id);
    find_eaves(&map, &runs(&map, &boxes, &holes, &st), &st)
}

fn find_eaves(map: &Map, runs: &[Run], st: &FrameStyle) -> Vec<Eave> {
    let mut out = Vec::new();
    for r in runs.iter().filter(|r| r.what == What::Fascia && r.s[1] - r.s[0] > 0.9) {
        let at = |s: f32| r.u * s + r.n * (r.plane + st.eave_m) + Vec3::Y * r.y[1];
        out.push(Eave { a: at(r.s[0]), b: at(r.s[1]), out: r.n, y: r.y[1] - 0.1, flat: true });
    }
    for (_, a, b, n) in slopes(map.l) {
        let mid = (a + b) * 0.5 + n * 0.1;
        let hidden = map.at(mid).is_some() || map.at(mid - Vec3::Y * 0.1).is_some();
        // a ridge of the backdrop or a roof far outside the level needs no gutter
        if !hidden && map.l.bounds.contains(mid) {
            out.push(Eave { a, b, out: n, y: a.y, flat: false });
        }
    }
    out
}

pub(super) fn build(map: &Map, boxes: &[Aabb], holes: &[Opening], st: &FrameStyle, rows: Rows, out: &mut Vec<Piece>) {
    let l = map.l;
    let runs = runs(map, boxes, holes, st);
    let look = |p: Vec3| if rows.f3 { vary(seed_at(l.mission_id, p)) } else { PLAIN };
    for r in &runs {
        let mat = st.on(l.solids[r.solid].material);
        // one tone for all runs of a wall material: they meet in the corners, and two tones on one plane flicker
        let c = mat.stone;
        let mut pen = Pen { out, o: r.n * r.plane, u: r.u, n: r.n, host: map.host(r.solid) };
        // at an outer corner a piece runs on by its own depth and closes the corner
        let ends = |d: f32| {
            let e = |s: f32, k: f32| {
                let q = r.u * (s + k * 0.06) + r.n * r.plane + Vec3::Y * ((r.y[0] + r.y[1]) * 0.5);
                if map.at(q + r.n * 0.05).is_none() && map.at(q - r.n * 0.05).is_none() && !holes.iter().any(|h| h.bounds(-0.01).contains(q - r.n * 0.05)) { k * d } else { 0.0 }
            };
            [r.s[0] + e(r.s[0], -1.0), r.s[1] + e(r.s[1], 1.0)]
        };
        let [y0, y1] = r.y;
        match r.what {
            What::Skirting => {
                let wood = if mat.quoins || mat.mat == MaterialId::Steel { c } else { mat.frame.map(|c| c * 0.92) };
                pen.bx(ends(0.026), [y0, y1], [-0.01, 0.026], wood, mat.mat, "junction skirting");
            }
            What::Band => {
                pen.bx(ends(0.034), [y0, y1], [-0.01, 0.034], c.map(|c| c * 0.86), MaterialId::Concrete, "junction band");
                pen.bx(ends(0.05), [y1, y1 + 0.045], [-0.01, 0.05], c, MaterialId::Concrete, "junction band top");
            }
            What::Cornice => {
                pen.bx(ends(0.06), [y0 + (y1 - y0) * 0.45, y1], [-0.01, 0.06], c, MaterialId::Plaster, "junction cornice");
                pen.bx(ends(0.03), [y0, y0 + (y1 - y0) * 0.45], [-0.01, 0.03], c, MaterialId::Plaster, "junction cornice");
            }
            What::Course => pen.bx(ends(0.05), [y0, y1], [-0.01, 0.05], c, MaterialId::Concrete, "junction string course"),
            What::Main => {
                pen.bx(ends(0.07), [y0, y1 - 0.12], [-0.01, 0.07], c, MaterialId::Concrete, "junction main cornice");
                pen.bx(ends(0.16), [y1 - 0.12, y1], [-0.01, 0.16], c, MaterialId::Concrete, "junction main cornice");
            }
            What::Fascia => {
                let e = st.eave_m.max(0.06);
                let fits = map.at(r.u * ((r.s[0] + r.s[1]) * 0.5) + r.n * (r.plane + e) + Vec3::Y * (y1 - 0.05)).is_none();
                let e = if fits { e } else { 0.06 };
                pen.bx(ends(e), [y1 - 0.10, y1 + 0.014], [-0.10, e], c, MaterialId::Concrete, if st.gutters { "junction roof edge" } else { "eave edge" });
                if y1 - y0 > 0.13 {
                    pen.bx(ends(0.03), [y0 - 0.03, y1 - 0.10], [-0.01, 0.03], c.map(|c| c * 0.86), MaterialId::Concrete, "junction roof edge");
                }
            }
        }
    }
    if st.gutters {
        let mut pipes: Vec<Vec3> = Vec::new();
        for e in find_eaves(map, &runs, st) {
            gutter(map, holes, st, &e, &mut pipes, out);
        }
    }
    for (p, _, _, n) in slopes(l) {
        barge(st, p, n, out);
    }
    copings(map, boxes, st, out);
    corners(map, holes, st, &look, out);
}

/// Trough along the eave, a downpipe where a wall stands behind one end, icicles where it freezes.
fn gutter(map: &Map, holes: &[Opening], st: &FrameStyle, e: &Eave, pipes: &mut Vec<Vec3>, out: &mut Vec<Piece>) {
    let len = e.a.distance(e.b);
    let u = (e.b - e.a) / len.max(0.01);
    let c = st.gutter;
    let m = MaterialId::SheetMetal;
    let mut pen = Pen { out, o: e.a.with_y(e.y), u, n: e.out, host: None };
    // the rim stands 3 cm over the foot of the roof: what runs off falls into it, and RAIN drips from the gutter alone
    pen.bx([-0.02, len + 0.02], [-0.10, 0.03], [0.012, GUTTER_M], c, m, "eave gutter");
    pen.bx([-0.03, len + 0.03], [0.03, 0.052], [GUTTER_M - 0.02, GUTTER_M + 0.018], c.map(|k| (k * 1.25).min(1.0)), m, "junction gutter lip");
    if map.l.ambient_c < 0.0 {
        let n = (len / 0.45) as u32;
        for i in 0..n {
            let r = |k: u32| jitter(seed_at(map.l.mission_id, e.a).wrapping_add(i * 7 + k));
            if r(0) < 0.3 {
                continue;
            }
            let h = 0.10 + 0.32 * r(1) * r(2);
            let at = pen.o + u * (len * (i as f32 + 0.2 + 0.6 * r(3)) / n as f32) + e.out * (GUTTER_M * 0.6) - Vec3::Y * (0.10 + h * 0.5);
            pen.push(PropShape::Cone, at, v(0.05, h, 0.05), v(0.0, std::f32::consts::PI, 0.0), [0.82, 0.92, 0.97], MaterialId::Ice, "junction icicle");
        }
    }
    if len < 3.0 {
        return;
    }
    for t in [0.35, len - 0.35] {
        let top = pen.o + u * t + e.out * (GUTTER_M * 0.5) - Vec3::Y * 0.10;
        // the wall behind the overhang
        let Some(back) = (0..20).map(|i| GUTTER_M * 0.5 + i as f32 * 0.05).find(|d| map.at(top - e.out * *d - Vec3::Y * 0.7).is_some()) else { continue };
        let foot = top - e.out * (back - 0.10);
        let floor = map.floor(foot - Vec3::Y * 0.75);
        let mid = foot.with_y((top.y + floor) * 0.5);
        let blocked = (1..=8).any(|i| map.at(foot.with_y(floor + 0.05 + (top.y - 0.8 - floor) * i as f32 / 8.0)).is_some());
        let in_hole = holes.iter().any(|h| {
            let b = h.bounds(0.32);
            (foot.x > b.min.x - 0.2 && foot.x < b.max.x + 0.2 && foot.z > b.min.z - 0.2 && foot.z < b.max.z + 0.2) && b.max.y > floor && b.min.y < top.y
        });
        if blocked || in_hole || top.y - floor < 1.5 || pipes.iter().any(|p| (*p - foot).with_y(0.0).length() < 1.0) {
            continue;
        }
        pipes.push(foot);
        let knee = foot.with_y(top.y - 0.45);
        pen.push(PropShape::Cylinder, v(mid.x, (knee.y + floor) * 0.5, mid.z), v(0.08, knee.y - floor, 0.08), Vec3::ZERO, c, m, "junction downpipe");
        let d = top - knee;
        let n = d.normalize();
        pen.push(PropShape::Cylinder, (top + knee) * 0.5, v(0.08, d.length() + 0.04, 0.08), v(n.x.atan2(n.z), n.y.clamp(-1.0, 1.0).acos(), 0.0), c, m, "junction downpipe");
        for y in [floor + 0.5, floor + (knee.y - floor) * 0.75] {
            pen.push(PropShape::Cylinder, foot.with_y(y), v(0.115, 0.04, 0.115), Vec3::ZERO, c.map(|k| k * 0.7), m, "junction pipe clip");
        }
        break;
    }
}

/// Boards along both sloping ends of a roof.
fn barge(st: &FrameStyle, p: &PropDef, n: Vec3, out: &mut Vec<Piece>) {
    let along = v(-n.z, 0.0, n.x);
    let slope = p.size.x.hypot(p.size.y);
    let roll = (-p.size.y).atan2(p.size.x);
    let mut pen = Pen { out, o: p.center, u: along, n, host: None };
    for sg in [-1.0f32, 1.0] {
        let at = p.center + along * (sg * (p.size.z * 0.5 + 0.012)) - Vec3::Y * 0.03;
        pen.push(PropShape::Box, at, v(slope + 0.04, 0.17, 0.05), v(p.rot.x, 0.0, roll), st.frame.map(|c| c * 0.9), MaterialId::Wood, "junction barge board");
    }
}

/// A slab over every parapet and free-standing wall.
fn copings(map: &Map, boxes: &[Aabb], st: &FrameStyle, out: &mut Vec<Piece>) {
    if st.coping_m <= 0.0 {
        return;
    }
    let l = map.l;
    for (i, s) in l.solids.iter().enumerate() {
        let thin = s.size.x.min(s.size.z);
        let long = s.size.x.max(s.size.z);
        if !matches!(s.tag.as_str(), "parapet" | "wall" | "lintel") || thin > 0.8 || long < 0.6 || s.material == MaterialId::SheetMetal {
            continue;
        }
        let top = s.center.y + s.size.y * 0.5;
        let up = s.center.with_y(top);
        let along = if s.size.x >= s.size.z { Vec3::X } else { Vec3::Z };
        let open = [-0.4f32, 0.0, 0.4].iter().all(|t| {
            let q = up + along * (long * t);
            map.at(q + Vec3::Y * 0.06).is_none() && !map.roofed(q + Vec3::Y * 0.02) && !l.props.iter().zip(boxes).any(|(p, b)| over(q, b) && (b.min.y < top + 0.25 && b.max.y > top + 0.012) && (p.shape == PropShape::Wedge || p.tag.contains("cap") || p.tag.contains("roof") || p.tag.contains("eaves") || p.tag.contains("coping")))
        });
        if !open {
            continue;
        }
        let g = 0.045;
        let at = v(s.center.x, top + 0.015 - st.coping_m * 0.5, s.center.z);
        out.push(Piece { prop: PropDef { shape: PropShape::Box, center: at, size: v(s.size.x + 2.0 * g, st.coping_m, s.size.z + 2.0 * g), rot: Vec3::ZERO, color: srgb(st.stone[0], st.stone[1], st.stone[2]), emissive: 0.0, material: MaterialId::Concrete, tag: "junction coping".into() }, host: map.host(i) });
    }
}

/// Outer corners: cut stones where the level builds with stone, else a slim corner board.
fn corners(map: &Map, holes: &[Opening], st: &FrameStyle, look: &dyn Fn(Vec3) -> Vary, out: &mut Vec<Piece>) {
    let l = map.l;
    let mut seen: Vec<Vec3> = Vec::new();
    for (i, s) in l.solids.iter().enumerate().filter(|(_, s)| is_wall(&s.tag) && s.tag != "sill" && s.tag != "lintel" && s.size.y > 1.8) {
        let mat = st.on(s.material);
        let h = s.size * 0.5;
        for (sx, sz) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
            let foot = v(s.center.x + sx * h.x, s.center.y - h.y, s.center.z + sz * h.z);
            let probe = |dx: f32, dz: f32, y: f32| foot + v(sx * dx, y, sz * dz);
            let clear = [0.3, s.size.y * 0.5, s.size.y - 0.3].iter().all(|y| [(0.08, -0.08), (-0.08, 0.08), (0.08, 0.08)].iter().all(|(dx, dz)| map.at(probe(*dx, *dz, *y)).is_none()));
            let q = probe(0.05, -0.05, 1.2);
            let r = probe(-0.05, 0.05, 1.2);
            let in_hole = holes.iter().any(|o| o.bounds(0.0).contains(q) || o.bounds(0.0).contains(r));
            let indoors = map.roofed(probe(0.4, 0.4, 1.0));
            if !clear || in_hole || indoors || seen.iter().any(|p| p.distance(foot) < 0.05) {
                continue;
            }
            seen.push(foot);
            let x = look(foot);
            let mut push = |a: Vec3, b: Vec3, c: Rgb, tag: &str| {
                let c = srgb(c[0], c[1], c[2]);
                out.push(Piece { prop: PropDef { shape: PropShape::Box, center: (a + b) * 0.5, size: (b - a).abs(), rot: Vec3::ZERO, color: c, emissive: 0.0, material: MaterialId::Concrete, tag: tag.into() }, host: map.host(i) });
            };
            if mat.quoins {
                // stones keep their height over the whole wall, whatever its length
                let n = (s.size.y / 0.42).round().max(1.0) as u32;
                let t = s.size.y / n as f32;
                for k in 0..n {
                    let j = |q: u32| x.r(k * 5 + q) - 0.5;
                    let (a, b) = if k % 2 == 0 { (0.46, 0.27) } else { (0.27, 0.46) };
                    let (a, b) = (a * (1.0 + 0.24 * j(0)), b * (1.0 + 0.24 * j(1)));
                    let tone = 1.0 + 0.14 * j(2);
                    let y = [t * k as f32 + 0.012, t * (k + 1) as f32 - 0.012];
                    push(probe(0.022, 0.022, y[0]), probe(-a, -b, y[1]), mat.stone.map(|c| c * tone), "junction quoin");
                }
            } else {
                push(probe(0.018, 0.018, 0.0), probe(-0.07, -0.07, s.size.y), mat.stone.map(|c| c * 0.92), "junction corner board");
            }
        }
    }
}
