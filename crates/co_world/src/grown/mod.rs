//! Wave 6, I3: plants that grew. A small species record -> one closed-form mesh, five variants per species, shared by all
//! instances. No collider: the trunk solids of the maps stay what they are. Leaves of one clump borrow their normals from
//! the egg they sit on, so the ink pass draws the outline of the crown and not every leaf (SCULPT, WORLD I3).
use co_core::Vec3;
use glam::Quat;
use serde::{Deserialize, Serialize};
use std::f32::consts::{PI, TAU};

pub mod boats;
pub mod foliage;
pub mod ring;

/// Vertex-coloured triangles, linear RGB. Draw with culling off and WITHOUT flipping back-face normals.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrownMesh {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub rgba: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl GrownMesh {
    pub fn tris(&self) -> usize {
        self.idx.len() / 3
    }
    pub(crate) fn vert(&mut self, p: Vec3, n: Vec3, c: [f32; 3]) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.normalize_or(Vec3::Y).to_array());
        self.rgba.push([c[0], c[1], c[2], 1.0]);
        self.pos.len() as u32 - 1
    }
    /// Triangle with three given normals.
    /// Wound to agree with its normals.
    pub(crate) fn tri(&mut self, p: [Vec3; 3], n: [Vec3; 3], c: [[f32; 3]; 3]) {
        let front = (p[1] - p[0]).cross(p[2] - p[0]).dot(n[0] + n[1] + n[2]) >= 0.0;
        for i in if front { [0, 1, 2] } else { [0, 2, 1] } {
            let k = self.vert(p[i], n[i], c[i]);
            self.idx.push(k);
        }
    }
    /// Flat triangle.
    pub(crate) fn flat(&mut self, a: Vec3, b: Vec3, c: Vec3, col: [f32; 3]) {
        let n = (b - a).cross(c - a);
        self.tri([a, b, c], [n; 3], [col; 3]);
    }
    pub(crate) fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: [f32; 3]) {
        self.flat(a, b, c, col);
        self.flat(a, c, d, col);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Species {
    Spruce,
    SpruceSnow,
    LarchBare,
    AleppoPine,
    Cypress,
    Mangrove,
    CoconutPalm,
    DatePalm,
    FanPalm,
    Birch,
    PlanePollard,
    Kapok,
    ShadeTree,
    Shrub,
    Cushion,
}

impl Species {
    pub const ALL: [Species; 15] = [
        Species::Spruce, Species::SpruceSnow, Species::LarchBare, Species::AleppoPine, Species::Cypress, Species::Mangrove, Species::CoconutPalm, Species::DatePalm,
        Species::FanPalm, Species::Birch, Species::PlanePollard, Species::Kapok, Species::ShadeTree, Species::Shrub, Species::Cushion,
    ];
    /// Height the mesh is grown at, metres. Instances scale it by `height / nominal`.
    pub fn nominal(self) -> f32 {
        match self {
            Species::Spruce | Species::SpruceSnow | Species::LarchBare => 12.0,
            Species::AleppoPine => 10.0,
            Species::Cypress => 10.0,
            Species::Mangrove => 6.0,
            Species::CoconutPalm => 9.0,
            Species::DatePalm => 8.0,
            Species::FanPalm => 16.0,
            Species::Birch => 8.0,
            Species::PlanePollard => 8.0,
            Species::Kapok => 28.0,
            Species::ShadeTree => 12.0,
            Species::Shrub => 1.3,
            Species::Cushion => 0.35,
        }
    }
}

pub const VARIANTS: u8 = 5;

/// What stands there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Grown {
    Plant(Species, u8),
    Boat(boats::Boat),
    /// Far landscape of a mission: draw it unlit, without fog, without shadow.
    Ring(u32),
}

impl Grown {
    pub fn mesh(self) -> GrownMesh {
        match self {
            Grown::Plant(s, v) => plant(s, v),
            Grown::Boat(b) => boats::boat(b),
            Grown::Ring(m) => ring::ring(m),
        }
    }
}

/// One grown thing in a level: drawn only, no collider.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GrownDef {
    pub what: Grown,
    /// Foot of the trunk; waterline amidships of a boat.
    pub pos: Vec3,
    /// Yaw, pitch, roll as in `PropDef::rot`.
    pub rot: Vec3,
    pub scale: f32,
}

fn lin(c: [f32; 3]) -> [f32; 3] {
    c.map(|x: f32| x.powf(2.2))
}
fn mul(c: [f32; 3], f: f32) -> [f32; 3] {
    c.map(|x| (x * f).min(1.0))
}

/// Small seeded generator (splitmix), so a plant is the same on every machine.
struct Rng(u64);
impl Rng {
    fn new(s: Species, variant: u8) -> Self {
        Self(((s as u64) << 32) ^ ((variant as u64 + 1) * 0x9E37_79B9))
    }
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
    fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

/// Smooth tube through points with a radius each.
fn tube(m: &mut GrownMesh, path: &[(Vec3, f32)], seg: usize, col: [f32; 3]) {
    let base = m.pos.len() as u32;
    let mut side = Vec3::X;
    for (i, (p, r)) in path.iter().enumerate() {
        let d = (path[(i + 1).min(path.len() - 1)].0 - path[i.saturating_sub(1)].0).normalize_or(Vec3::Y);
        side = (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector());
        let up = d.cross(side);
        for k in 0..seg {
            let (s, c) = (k as f32 / seg as f32 * TAU).sin_cos();
            let n = side * c + up * s;
            m.vert(*p + n * *r, n, col);
        }
    }
    let n = seg as u32;
    for i in 0..path.len() as u32 - 1 {
        for k in 0..n {
            let (a, b) = (base + i * n + k, base + i * n + (k + 1) % n);
            m.idx.extend([a, b, a + n, b, b + n, a + n]);
        }
    }
}

/// Lumpy egg plus a fringe of leaf cards that all share the egg's normals.
fn clump(m: &mut GrownMesh, g: &mut Rng, c: Vec3, r: Vec3, col: [f32; 3], cards: usize) {
    let (lat, lon) = (5usize, 9usize);
    let phase = g.f() * TAU;
    let bump: Vec<f32> = (0..(lat + 1) * lon).map(|_| g.r(0.86, 1.10)).collect();
    let point = |i: usize, k: usize| {
        let t = i as f32 / lat as f32 * PI;
        let a = k as f32 / lon as f32 * TAU + phase;
        let n = Vec3::new(t.sin() * a.cos(), t.cos(), t.sin() * a.sin());
        let b = if i == 0 || i == lat { 1.0 } else { bump[i * lon + k % lon] };
        (c + n * r * b, n / r)
    };
    let base = m.pos.len() as u32;
    for i in 0..=lat {
        for k in 0..lon {
            let (p, n) = point(i, k);
            m.vert(p, n, col);
        }
    }
    let l = lon as u32;
    for i in 0..lat as u32 {
        for k in 0..l {
            let (a, b) = (base + i * l + k, base + i * l + (k + 1) % l);
            m.idx.extend([a, b, a + l, b, b + l, a + l]);
        }
    }
    for _ in 0..cards {
        let y = g.r(-0.75, 0.8);
        let a = g.f() * TAU;
        let q = (1.0 - y * y as f32).sqrt();
        let n = Vec3::new(q * a.cos(), y, q * a.sin());
        let p = c + n * r * 0.93;
        let nn = n / r;
        let out = (n + Vec3::Y * g.r(-0.5, 0.35)).normalize();
        // turned at random about its own axis, so some sprays always show their face on the outline
        let side = Quat::from_axis_angle(out, g.f() * PI) * out.any_orthonormal_vector();
        let s = r.min_element().min(r.max_element() * 0.6) * g.r(0.42, 0.66);
        // a leaf spray: five points, widest in the middle
        let (tip, l0, r0, back) = (p + out * s * 1.25, p + side * s * 0.55 + out * s * 0.35, p - side * s * 0.55 + out * s * 0.35, p - out * s * 0.3);
        m.tri([back, l0, tip], [nn; 3], [col; 3]);
        m.tri([back, tip, r0], [nn; 3], [col; 3]);
    }
}

/// Curved branch: `len` metres from `p` along `d`, bent by `tropism` (up > 0). Returns the points.
fn bend(p: Vec3, d: Vec3, len: f32, tropism: f32, r0: f32, r1: f32, n: usize) -> Vec<(Vec3, f32)> {
    let mut out = vec![(p, r0)];
    let (mut q, mut dir) = (p, d.normalize());
    for i in 1..=n {
        dir = (dir + Vec3::Y * tropism / n as f32).normalize();
        q += dir * len / n as f32;
        out.push((q, r0 + (r1 - r0) * i as f32 / n as f32));
    }
    out
}

/// Feather leaf: a drooping rib with leaflets on both sides, held in a V.
#[allow(clippy::too_many_arguments)]
fn frond(m: &mut GrownMesh, p: Vec3, yaw: f32, rise: f32, len: f32, droop: f32, width: f32, pairs: usize, col: [f32; 3]) {
    let flat = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let rib = bend(p, flat * rise.cos() + Vec3::Y * rise.sin(), len, droop, 0.045, 0.012, 7);
    tube(m, &rib, 3, mul(col, 1.15));
    let side = flat.cross(Vec3::Y);
    let at = |t: f32| {
        let x = t * 7.0;
        let i = (x as usize).min(6);
        (rib[i].0.lerp(rib[i + 1].0, x - i as f32), (rib[i + 1].0 - rib[i].0).normalize())
    };
    for i in 0..pairs {
        let t = 0.16 + 0.82 * i as f32 / pairs as f32;
        let (a, d) = at(t);
        let (b, _) = at((t + 0.9 / pairs as f32).min(1.0));
        let w = width * (1.0 - (2.0 * t - 0.85).abs().powi(2) * 0.55).max(0.2);
        for sd in [-1.0f32, 1.0] {
            // V section: leaflets rise from the rib and their tips hang
            let out = side * sd * w + d * w * 0.55 + Vec3::Y * (0.16 * w - 0.30 * w * t);
            let n = (d.cross(out) * -sd).normalize_or(Vec3::Y);
            let n = if n.y < 0.0 { -n } else { n };
            m.tri([a, b, (a + b) * 0.5 + out], [n; 3], [mul(col, 0.92), mul(col, 0.92), col]);
        }
    }
}

/// Trunk points with a gentle S and a lean.
fn trunk(g: &mut Rng, h: f32, r0: f32, r1: f32, lean: f32, wob: f32, n: usize) -> Vec<(Vec3, f32)> {
    let (a, b) = (g.f() * TAU, g.f() * TAU);
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let off = Vec3::new(a.sin(), 0.0, a.cos()) * lean * t * t * h + Vec3::new(b.sin(), 0.0, b.cos()) * wob * (t * PI).sin() * (0.6 + 0.4 * (t * 9.0).sin());
            (off + Vec3::Y * h * t, (r0 + (r1 - r0) * t) * if i == 0 { 1.35 } else { 1.0 })
        })
        .collect()
}
fn along(path: &[(Vec3, f32)], t: f32) -> (Vec3, f32) {
    let x = t.clamp(0.0, 0.9999) * (path.len() - 1) as f32;
    let i = x as usize;
    (path[i].0.lerp(path[i + 1].0, x - i as f32), path[i].1 + (path[i + 1].1 - path[i].1) * (x - i as f32))
}

/// Broad-leaved record: branches from `bare` up, clumps at their ends and one on top.
struct Broad {
    r: f32,
    lean: f32,
    wob: f32,
    bare: f32,
    n: usize,
    /// Branch length at the lowest branch and at the top, share of the height.
    len: [f32; 2],
    rise: f32,
    tropism: f32,
    /// Clump half sizes (across, up), share of the height.
    clump: [f32; 2],
    cards: usize,
    bark: [f32; 3],
    leaf: [f32; 3],
}
fn broad(m: &mut GrownMesh, g: &mut Rng, h: f32, b: &Broad) -> Vec<(Vec3, f32)> {
    let t = trunk(g, h * 0.86, b.r, b.r * 0.35, b.lean, b.wob, 6);
    tube(m, &t, 7, b.bark);
    let turn = g.f() * TAU;
    for i in 0..b.n {
        let f = i as f32 / b.n.max(1) as f32;
        let (p, r) = along(&t, b.bare + (0.97 - b.bare) * f);
        let a = turn + i as f32 * 2.4 + g.r(-0.3, 0.3);
        let rise = b.rise + g.r(-0.15, 0.15);
        let len = h * (b.len[0] + (b.len[1] - b.len[0]) * f) * g.r(0.8, 1.15);
        let path = bend(p, Vec3::new(a.sin() * rise.cos(), rise.sin(), a.cos() * rise.cos()), len, b.tropism, r * 0.55, r * 0.18, 4);
        tube(m, &path, 5, b.bark);
        let e = path.last().unwrap().0;
        let s = g.r(0.8, 1.2);
        let deep = g.r(0.8, 1.0);
        clump(m, g, e, Vec3::new(b.clump[0], b.clump[1], b.clump[0] * deep) * h * s, mul(b.leaf, [0.82, 1.0, 1.14][i % 3]), b.cards);
    }
    let top = t.last().unwrap().0;
    clump(m, g, top, Vec3::new(b.clump[0] * 1.1, b.clump[1] * 1.1, b.clump[0]) * h, b.leaf, b.cards);
    t
}

fn conifer(m: &mut GrownMesh, g: &mut Rng, h: f32, snow: bool) {
    tube(m, &trunk(g, h * 0.96, 0.2, 0.03, 0.0, 0.05, 4), 6, lin([0.33, 0.24, 0.18]));
    let (green, dark, white) = (lin([0.15, 0.30, 0.21]), lin([0.11, 0.23, 0.17]), lin([0.90, 0.93, 0.98]));
    let tiers = 9;
    for i in 0..tiers {
        let f = i as f32 / (tiers - 1) as f32;
        let y = h * (0.20 + 0.76 * f);
        let r = h * (0.205 * (1.0 - f).powf(0.8) + 0.022) * g.r(0.92, 1.08);
        let drop = h * (0.085 - 0.03 * f) + r * 0.25;
        let n = 11 - (f * 4.0) as usize;
        let a0 = g.f() * TAU;
        let apex = Vec3::Y * (y + h * 0.045);
        let ring: Vec<(Vec3, Vec3, Vec3)> = (0..n * 2)
            .map(|k| {
                let a = a0 + k as f32 / (n * 2) as f32 * TAU;
                let d = Vec3::new(a.sin(), 0.0, a.cos());
                // long hanging boughs, short gaps between them
                let long = if k % 2 == 0 { g.r(0.88, 1.12) } else { 0.62 };
                let rim = d * r * long + Vec3::Y * (y - drop * if k % 2 == 0 { 1.0 } else { 0.45 });
                (apex.lerp(rim, 0.62) + Vec3::Y * h * 0.012, rim, d + Vec3::Y * 0.75)
            })
            .collect();
        for k in 0..ring.len() {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            let top = if snow { white } else { mul(green, 1.12) };
            m.tri([apex, a.0, b.0], [Vec3::Y, a.2, b.2], [top; 3]);
            m.tri([a.0, a.1, b.1], [a.2, a.2, b.2], [green; 3]);
            m.tri([a.0, b.1, b.0], [a.2, b.2, b.2], [green; 3]);
            m.tri([a.1, apex - Vec3::Y * drop, b.1], [a.2 - Vec3::Y * 1.4, Vec3::NEG_Y, b.2 - Vec3::Y * 1.4], [dark; 3]);
        }
    }
}

/// Grow one plant, foot at the origin, `species.nominal()` tall.
pub fn plant(species: Species, variant: u8) -> GrownMesh {
    use Species::*;
    let g = &mut Rng::new(species, variant % VARIANTS);
    let mut mesh = GrownMesh::default();
    let m = &mut mesh;
    let h = species.nominal();
    match species {
        Spruce => conifer(m, g, h, false),
        SpruceSnow => conifer(m, g, h, true),
        LarchBare => {
            let bark = lin([0.36, 0.30, 0.26]);
            let t = trunk(g, h, 0.17, 0.02, 0.01, 0.12, 6);
            tube(m, &t, 6, bark);
            for i in 0..18 {
                let f = i as f32 / 18.0;
                let (p, r) = along(&t, 0.26 + 0.70 * f);
                let a = i as f32 * 2.4 + g.r(-0.3, 0.3);
                let d = Vec3::new(a.sin(), 0.12, a.cos());
                let len = h * (0.20 * (1.0 - f) + 0.03) * g.r(0.8, 1.15);
                let b = bend(p, d, len, 0.45, (r * 0.4).max(0.022), 0.012, 4);
                tube(m, &b, 3, bark);
                for (q, s) in [(1usize, 1.0f32), (2, -1.0), (3, 1.0)] {
                    let tw = (d + d.cross(Vec3::Y) * s * 0.9 - Vec3::Y * 0.25).normalize();
                    tube(m, &bend(b[q].0, tw, len * 0.34, -0.3, 0.014, 0.008, 2), 3, bark);
                }
            }
        }
        AleppoPine => {
            let lean = g.r(0.06, 0.16);
            broad(m, g, h, &Broad { r: 0.2, lean, wob: 0.35, bare: 0.52, n: 7, len: [0.30, 0.16], rise: 0.35, tropism: 0.35, clump: [0.145, 0.062], cards: 22, bark: lin([0.45, 0.33, 0.25]), leaf: lin([0.27, 0.42, 0.22]) });
        }
        Cypress => {
            tube(m, &trunk(g, h * 0.2, 0.15, 0.12, 0.0, 0.0, 2), 6, lin([0.38, 0.28, 0.20]));
            let leaf = lin([0.13, 0.27, 0.17]);
            // one flame: a spindle with long flat flutes, licks of foliage along it
            let ph = g.f() * TAU;
            let ring = |i: usize, k: usize| {
                let t = i as f32 / 9.0;
                let a = k as f32 / 11.0 * TAU + ph + t * 0.8;
                let r = 0.72 * (t * PI).sin().max(0.0).powf(0.55) * (1.0 - 0.45 * t) * if k % 2 == 0 { 1.0 } else { 0.86 };
                let d = Vec3::new(a.sin(), 0.0, a.cos());
                (d * r + Vec3::Y * h * (0.05 + 0.95 * t), d + Vec3::Y * 0.2)
            };
            for i in 0..9 {
                for k in 0..11 {
                    let (a, b, c, d) = (ring(i, k), ring(i, (k + 1) % 11), ring(i + 1, k), ring(i + 1, (k + 1) % 11));
                    m.tri([a.0, b.0, d.0], [a.1, b.1, d.1], [leaf; 3]);
                    m.tri([a.0, d.0, c.0], [a.1, d.1, c.1], [leaf; 3]);
                }
            }
            for _ in 0..34 {
                let (i, k) = ((g.f() * 7.0) as usize + 1, (g.f() * 11.0) as usize);
                let (p, n) = ring(i, k);
                let s = g.r(0.35, 0.7);
                let side = n.cross(Vec3::Y).normalize() * 0.13;
                m.tri([p - side, p + side, p + Vec3::Y * s + n.normalize() * 0.16], [n; 3], [leaf; 3]);
            }
        }
        Mangrove => {
            let bark = lin([0.40, 0.31, 0.25]);
            let fork = Vec3::Y * h * 0.30;
            for i in 0..9 {
                let a = i as f32 / 9.0 * TAU + g.r(-0.2, 0.2);
                let d = Vec3::new(a.sin(), 0.0, a.cos());
                let (out, up) = (g.r(0.9, 1.7), g.r(-0.05, 0.10) * h);
                // arch: leaves the trunk, rises a little, falls into the mud
                let path: Vec<(Vec3, f32)> = (0..=5)
                    .map(|k| {
                        let t = k as f32 / 5.0;
                        (d * out * (1.0 - (1.0 - t).powi(2)) + Vec3::Y * ((h * 0.30 + up) * (1.0 - t * t * t) - 0.3 * t), 0.075 - 0.03 * t)
                    })
                    .collect();
                tube(m, &path, 5, bark);
            }
            let t = [(fork - Vec3::Y * 0.2, 0.13), (fork + Vec3::Y * h * 0.2, 0.11), (Vec3::new(0.2, h * 0.75, -0.1), 0.06)];
            tube(m, &t, 6, bark);
            let leaf = lin([0.24, 0.42, 0.20]);
            for i in 0..6 {
                let a = i as f32 * 2.4 + g.f();
                let b = bend(along(&t, 0.45 + 0.08 * i as f32).0, Vec3::new(a.sin(), 0.5, a.cos()), g.r(1.1, 1.9), 0.0, 0.05, 0.02, 3);
                tube(m, &b, 4, bark);
                let s = g.r(0.8, 1.15);
                clump(m, g, b[3].0 + Vec3::Y * 0.25, Vec3::new(1.05, 0.62, 0.95) * s, mul(leaf, [0.85, 1.0, 1.15][i % 3]), 20);
            }
            clump(m, g, Vec3::new(0.1, h * 0.82, 0.0), Vec3::new(1.2, 0.8, 1.1), leaf, 22);
        }
        CoconutPalm | DatePalm => {
            let coco = species == CoconutPalm;
            let (r0, lean) = if coco { (0.15, g.r(0.10, 0.24)) } else { (0.33, 0.01) };
            let t = trunk(g, h, r0, r0 * if coco { 0.7 } else { 0.95 }, lean, if coco { 0.12 } else { 0.0 }, 8);
            tube(m, &t, 8, lin([0.50, 0.40, 0.29]));
            let top = t[8].0;
            let (n, len, col) = if coco { (17, 3.3, lin([0.33, 0.52, 0.20])) } else { (30, 3.0, lin([0.30, 0.44, 0.24])) };
            for i in 0..n {
                let f = i as f32 / n as f32;
                // young leaves stand, old ones hang
                let rise = if coco { 1.15 - 1.55 * f } else { 1.25 - 1.95 * f };
                frond(m, top + Vec3::Y * 0.05, i as f32 * 2.4 + g.r(-0.15, 0.15), rise, len * g.r(0.88, 1.08), -1.25, if coco { 0.62 } else { 0.42 }, 13, mul(col, [0.85, 1.0, 1.12][i % 3]));
            }
            if coco {
                for i in 0..5 {
                    let a = i as f32 * 1.3;
                    clump(m, g, top + Vec3::new(a.sin() * 0.2, -0.22, a.cos() * 0.2), Vec3::splat(0.14), lin([0.42, 0.42, 0.18]), 0);
                }
            } else {
                clump(m, g, top - Vec3::Y * 0.35, Vec3::new(0.5, 0.45, 0.5), lin([0.46, 0.34, 0.22]), 0);
            }
        }
        FanPalm => {
            let lean = g.r(0.0, 0.03);
            let t = trunk(g, h, 0.26, 0.15, lean, 0.10, 8);
            tube(m, &t, 7, lin([0.46, 0.38, 0.30]));
            let top = t[8].0;
            let (green, dead) = (lin([0.34, 0.48, 0.24]), lin([0.52, 0.42, 0.27]));
            // skirt of dead leaves
            for i in 0..14 {
                let a = i as f32 / 14.0 * TAU + g.r(-0.1, 0.1);
                let d = Vec3::new(a.sin(), 0.0, a.cos());
                let s = d.cross(Vec3::Y) * 0.24;
                let p = top - Vec3::Y * 0.15;
                let e = p + d * g.r(0.42, 0.6) - Vec3::Y * g.r(1.3, 2.2);
                let n = d + Vec3::Y * 0.3;
                m.tri([p + d * 0.15 - s * 0.5, p + d * 0.15 + s * 0.5, e], [n; 3], [dead; 3]);
                m.tri([p + d * 0.40 - s - Vec3::Y * 0.5, p + d * 0.40 + s - Vec3::Y * 0.5, e], [n; 3], [mul(dead, 0.85); 3]);
            }
            for i in 0..24 {
                let a = i as f32 * 2.4;
                let rise = 1.25 - 1.75 * i as f32 / 24.0;
                let d = Vec3::new(a.sin() * rise.cos(), rise.sin(), a.cos() * rise.cos());
                let stalk = bend(top, d, 0.95, -0.35, 0.022, 0.014, 2);
                tube(m, &stalk, 3, green);
                let c = stalk[2].0;
                let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
                let n = side.cross(d).normalize();
                let n = if n.y < 0.0 { -n } else { n };
                let col = mul(green, [0.85, 1.0, 1.12][i % 3]);
                // the fan: nine pointed fingers of one hand
                let fin = |k: f32, r: f32| {
                    let w = (k - 4.5) * 0.36;
                    c + (d * w.cos() + side * w.sin()) * r - Vec3::Y * r * r * 0.20
                };
                for k in 0..9 {
                    let k = k as f32;
                    m.tri([c, fin(k, 0.55), fin(k + 0.5, 1.05)], [n; 3], [col; 3]);
                    m.tri([c, fin(k + 0.5, 1.05), fin(k + 1.0, 0.55)], [n; 3], [col; 3]);
                }
            }
        }
        Birch => {
            let t = broad(m, g, h, &Broad { r: 0.085, lean: 0.03, wob: 0.18, bare: 0.34, n: 15, len: [0.21, 0.07], rise: 0.95, tropism: -1.3, clump: [0.042, 0.066], cards: 14, bark: lin([0.88, 0.87, 0.83]), leaf: lin([0.80, 0.66, 0.24]) });
            for i in 0..9 {
                let (p, r) = along(&t, 0.05 + 0.08 * i as f32);
                let a = g.f() * TAU;
                let d = Vec3::new(a.sin(), 0.0, a.cos());
                let s = d.cross(Vec3::Y) * r * 0.8;
                let c = p + d * r * 1.12;
                m.quad(c - s, c + s, c + s * 0.7 + Vec3::Y * 0.05, c - s * 0.7 + Vec3::Y * 0.05, lin([0.16, 0.15, 0.15]));
            }
        }
        PlanePollard => {
            let bark = lin([0.60, 0.56, 0.46]);
            let t = trunk(g, h * 0.55, 0.24, 0.2, 0.01, 0.06, 4);
            tube(m, &t, 8, bark);
            for i in 0..5 {
                let a = i as f32 / 5.0 * TAU + g.r(-0.25, 0.25);
                let b = bend(t[4].0 - Vec3::Y * 0.1, Vec3::new(a.sin(), 0.75, a.cos()), h * g.r(0.22, 0.30), 0.5, 0.13, 0.09, 4);
                tube(m, &b, 6, bark);
                // the fist, and the year's shoots out of it
                clump(m, g, b[4].0, Vec3::splat(0.2), mul(bark, 0.85), 0);
                for k in 0..7 {
                    let w = k as f32 * 2.4;
                    tube(m, &bend(b[4].0, Vec3::new(w.sin() * 0.6, 1.0, w.cos() * 0.6), g.r(0.7, 1.3), 0.2, 0.02, 0.008, 2), 3, mul(bark, 0.7));
                }
                clump(m, g, b[4].0 + Vec3::Y * 0.55, Vec3::new(0.26, 0.2, 0.24), lin([0.52, 0.36, 0.18]), 9);
            }
        }
        Kapok | ShadeTree => {
            let kapok = species == Kapok;
            let bark = if kapok { lin([0.50, 0.46, 0.38]) } else { lin([0.36, 0.28, 0.20]) };
            let r = if kapok { 0.55 } else { 0.24 };
            let b = Broad { r, lean: 0.02, wob: if kapok { 0.3 } else { 0.35 }, bare: if kapok { 0.68 } else { 0.55 }, n: 7, len: if kapok { [0.26, 0.17] } else { [0.24, 0.12] }, rise: 0.30, tropism: 0.25, clump: if kapok { [0.135, 0.05] } else { [0.15, 0.08] }, cards: 24, bark, leaf: lin([0.20, 0.40, 0.17]) };
            broad(m, g, h, &b);
            // plank buttresses
            for i in 0..if kapok { 6 } else { 4 } {
                let a = i as f32 / if kapok { 6.0 } else { 4.0 } * TAU + g.r(-0.25, 0.25);
                let d = Vec3::new(a.sin(), 0.0, a.cos());
                let (out, up, w) = (r * g.r(2.6, 3.6), h * if kapok { 0.13 } else { 0.10 }, d.cross(Vec3::Y) * r * 0.13);
                let (top, foot, mid) = (d * r * 0.8 + Vec3::Y * up, d * out - Vec3::Y * 0.1, d * (r + (out - r) * 0.35) + Vec3::Y * up * 0.32);
                for s in [-1.0f32, 1.0] {
                    let o = w * s;
                    let n = [w * s; 3];
                    m.tri([o - Vec3::Y * 0.1, foot + o, mid + o], n, [bark; 3]);
                    m.tri([o - Vec3::Y * 0.1, mid + o, top + o], n, [bark; 3]);
                }
                m.quad(foot - w, foot + w, mid + w, mid - w, bark);
                m.quad(mid - w, mid + w, top + w, top - w, bark);
            }
        }
        Shrub => {
            let leaf = lin([0.27, 0.44, 0.22]);
            for i in 0..4 {
                let a = i as f32 * 2.4 + g.f();
                let s = g.r(0.75, 1.1);
                clump(m, g, Vec3::new(a.sin() * 0.42, 0.48 * s + 0.14 * i as f32, a.cos() * 0.42), Vec3::new(0.50, 0.46, 0.48) * s, mul(leaf, [0.85, 1.0, 1.15][i % 3]), 34);
            }
        }
        Cushion => {
            for i in 0..5 {
                let a = i as f32 * 2.4 + g.f();
                let s = g.r(0.6, 1.1);
                let c = Vec3::new(a.sin(), 0.0, a.cos()) * 0.42 * (i as f32 / 2.0).min(1.4);
                clump(m, g, c, Vec3::new(0.48, 0.30, 0.42) * s, mul(lin([0.34, 0.46, 0.20]), [0.85, 1.0, 1.15][i % 3]), 0);
            }
        }
    }
    mesh
}

impl GrownDef {
    /// `height` = total height wanted, `seed` picks the variant and the turn.
    pub fn plant(species: Species, pos: Vec3, height: f32, seed: u32) -> Self {
        let h = seed.wrapping_mul(2_654_435_761) >> 8;
        Self { what: Grown::Plant(species, (h % VARIANTS as u32) as u8), pos, rot: Vec3::new((h >> 4) as f32 % 6283.0 / 1000.0, 0.0, 0.0), scale: height / species.nominal() }
    }
    /// `length` = length over all wanted.
    pub fn boat(b: boats::Boat, pos: Vec3, yaw: f32, length: f32) -> Self {
        Self { what: Grown::Boat(b), pos, rot: Vec3::new(yaw, 0.0, 0.0), scale: length / b.loa_beam().0 }
    }
    pub fn quat(&self) -> Quat {
        Quat::from_euler(glam::EulerRot::YXZ, self.rot.x, self.rot.y, self.rot.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_are_sound_small_and_the_same_every_time() {
        for s in Species::ALL {
            for v in 0..VARIANTS {
                let m = plant(s, v);
                assert!(m == plant(s, v), "{s:?} {v}: not the same twice");
                assert!(m.idx.iter().all(|i| (*i as usize) < m.pos.len()) && m.pos.iter().flatten().chain(m.nrm.iter().flatten()).all(|x| x.is_finite()), "{s:?}");
                let (lo, hi) = m.pos.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
                if v == 0 {
                    println!("{s:?}: {} tris, y {lo:.2}..{hi:.2}", m.tris());
                }
                assert!(m.tris() <= 2600, "{s:?} {v}: {} triangles", m.tris());
                assert!((0.75..1.35).contains(&(hi / s.nominal())) && lo > -0.8, "{s:?} {v}: y {lo:.2}..{hi:.2}, nominal {}", s.nominal());
            }
            assert!(plant(s, 0) != plant(s, 1), "{s:?}: variants differ");
        }
    }
}
