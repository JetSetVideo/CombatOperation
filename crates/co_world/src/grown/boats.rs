//! Wave 6, I2: hulls lofted from stations, and the submarine. Four things a sailor sees first: sheer, flare, a raked stem,
//! a boot-top. Local space: metres, waterline y = 0, bow toward -Z, origin amidships. Colliders stay the boxes of the maps,
//! so where a deck solid lies under a hull (`flat`), the drawn side is upright and just outside that box.
use super::{lin, mul, tube, GrownMesh};
use co_core::Vec3;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Boat {
    /// M4 `Calypso Nera`: converted warship hull, 94 x 18 m.
    CalypsoNera,
    /// M6: US coaster of type C1-M-AV1, 103 x 17 m.
    Freighter,
    /// Riva Aquarama, 8.4 x 2.62 m.
    Runabout,
    /// Long-keel sloop, 11 x 3 m, mast 14 m.
    Sloop,
    /// Barquette marseillaise, 7 x 2.4 m, both ends pointed.
    Barquette(u8),
    /// Whale catcher wreck, bow half.
    CatcherBow,
    /// German Type 206A, 48.6 x 4.6 m.
    Type206,
}

impl Boat {
    pub const ALL: [Boat; 7] = [Boat::CalypsoNera, Boat::Freighter, Boat::Runabout, Boat::Sloop, Boat::Barquette(0), Boat::CatcherBow, Boat::Type206];
    /// Length over all and beam, metres (council table I2).
    pub fn loa_beam(self) -> (f32, f32) {
        match self {
            Boat::CalypsoNera => (94.0, 18.0),
            Boat::Freighter => (103.0, 17.0),
            Boat::Runabout => (8.4, 2.62),
            Boat::Sloop => (11.0, 3.0),
            Boat::Barquette(_) => (7.0, 2.4),
            Boat::CatcherBow => (14.0, 6.0),
            Boat::Type206 => (48.6, 4.6),
        }
    }
}

struct Hull {
    /// Bow and stern end of the deck line (bow < 0).
    bow: f32,
    stern: f32,
    beam: f32,
    /// Deck height amidships, and how much higher it is at the ends.
    deck: f32,
    sheer: [f32; 2],
    /// z range with full beam and a level deck (bow side, stern side).
    flat: [f32; 2],
    /// How far the waterline ends lie inside the deck ends (rake of the stem, overhang of the stern).
    rake: [f32; 2],
    /// Beam at the waterline / beam at the deck, at the ends (flare).
    flare: f32,
    /// Fullness of the bow and stern lines at the deck: 1 = straight wedge, 3 = round.
    full: [f32; 2],
    /// Half beam left at the stern end, share of the beam (0 = pointed, 0.8 = transom).
    transom: f32,
    boot: f32,
    draught: f32,
    side: [f32; 3],
    boot_c: [f32; 3],
    under: [f32; 3],
    deck_c: [f32; 3],
    /// Height of a bulwark above the deck edge; the deck lies that much under the rim.
    bulwark: f32,
}

impl Hull {
    /// Rim point: s = 0 stern .. 1 bow, y between -draught and the rim. Half beam and z.
    fn at(&self, s: f32, k: usize) -> Vec3 {
        let zd = self.stern + (self.bow - self.stern) * s;
        let (tb, ts) = (((self.flat[0] - zd) / (self.flat[0] - self.bow)).clamp(0.0, 1.0), ((zd - self.flat[1]) / (self.stern - self.flat[1])).clamp(0.0, 1.0));
        let rim = self.deck + self.bulwark + self.sheer[0] * tb * tb + self.sheer[1] * ts * ts;
        // levels: keel side, waterline, boot-top, half height, rim
        let y = [-self.draught, 0.0, self.boot, self.boot + (rim - self.boot) * 0.5, rim][k];
        let v = (y / rim).clamp(0.0, 1.0);
        let z = zd + self.rake[0] * tb * (1.0 - v) - self.rake[1] * ts * (1.0 - v);
        // fuller at the deck than at the water: that difference is the flare
        let e = |full: f32| 1.0 + (full - 1.0) * (0.35 + 0.65 * v);
        let bow = 1.0 - tb.powf(e(self.full[0]));
        let stern = self.transom + (1.0 - self.transom) * (1.0 - ts.powf(e(self.full[1])));
        let t = tb.max(ts);
        let fl = 1.0 - (1.0 - self.flare) * (1.0 - v) * t.min(0.999).powf(0.7);
        let low = if k == 0 { 0.8 } else { 1.0 };
        Vec3::new(self.beam * 0.5 * bow.min(stern) * fl * low, y, z)
    }

    fn build(&self, m: &mut GrownMesh) {
        // stations close together where the lines bend
        let zs: Vec<f32> = (0..=12)
            .map(|i| self.bow + (self.flat[0] - self.bow) * (i as f32 / 12.0).powf(1.4))
            .chain((1..4).map(|i| self.flat[0] + (self.flat[1] - self.flat[0]) * i as f32 / 4.0))
            .chain((0..=8).map(|i| self.stern + (self.flat[1] - self.stern) * (1.0 - i as f32 / 8.0).powf(1.4)))
            .collect();
        let ss: Vec<f32> = zs.iter().map(|z| (z - self.stern) / (self.bow - self.stern)).collect();
        let cols = [self.under, self.boot_c, self.side, self.side];
        for sd in [1.0f32, -1.0] {
            let p = |i: usize, k: usize| self.at(ss[i], k) * Vec3::new(sd, 1.0, 1.0);
            // smooth along the hull, split at the boot-top and the rim
            let normal = |i: usize, k: usize, band: usize| {
                let a = p((i + 1).min(ss.len() - 1), k) - p(i.saturating_sub(1), k);
                let up = p(i, band + 1) - p(i, band);
                let n = up.cross(a) * sd;
                if n.length_squared() < 1e-9 { Vec3::NEG_Z } else { n.normalize() }
            };
            for i in 0..ss.len() - 1 {
                for k in 0..4 {
                    let (a, b, c, d) = (p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1));
                    let (na, nb) = (normal(i, k, k), normal(i + 1, k, k));
                    let (nc, nd) = (normal(i + 1, k + 1, k), normal(i, k + 1, k));
                    m.tri([a, b, c], [na, nb, nc], [cols[k]; 3]);
                    m.tri([a, c, d], [na, nc, nd], [cols[k]; 3]);
                }
                // inside of the bulwark, then the deck to the middle line
                let (a, b) = (p(i, 4), p(i + 1, 4));
                let (al, bl) = (a - Vec3::Y * self.bulwark, b - Vec3::Y * self.bulwark);
                if self.bulwark > 0.0 {
                    m.quad(a, b, bl, al, mul(self.side, 1.2));
                }
                let n = [Vec3::Y; 3];
                let (ac, bc) = (al * Vec3::new(0.0, 1.0, 1.0), bl * Vec3::new(0.0, 1.0, 1.0));
                m.tri([al, bl, bc], n, [self.deck_c; 3]);
                m.tri([al, bc, ac], n, [self.deck_c; 3]);
            }
        }
        // transom
        if self.transom > 0.01 {
            for k in 0..4 {
                let (a, d) = (self.at(0.0, k), self.at(0.0, k + 1));
                let f = Vec3::new(-1.0, 1.0, 1.0);
                m.quad(a * f, a, d, d * f, cols[k]);
            }
        }
    }
}

fn bx(m: &mut GrownMesh, lo: Vec3, hi: Vec3, c: [f32; 3]) {
    let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    m.quad(v(lo.x, hi.y, lo.z), v(lo.x, hi.y, hi.z), v(hi.x, hi.y, hi.z), v(hi.x, hi.y, lo.z), c);
    m.quad(v(lo.x, lo.y, hi.z), v(hi.x, lo.y, hi.z), v(hi.x, hi.y, hi.z), v(lo.x, hi.y, hi.z), c);
    m.quad(v(hi.x, lo.y, lo.z), v(lo.x, lo.y, lo.z), v(lo.x, hi.y, lo.z), v(hi.x, hi.y, lo.z), c);
    m.quad(v(hi.x, lo.y, hi.z), v(hi.x, lo.y, lo.z), v(hi.x, hi.y, lo.z), v(hi.x, hi.y, hi.z), c);
    m.quad(v(lo.x, lo.y, lo.z), v(lo.x, lo.y, hi.z), v(lo.x, hi.y, hi.z), v(lo.x, hi.y, lo.z), c);
}

fn submarine(m: &mut GrownMesh) {
    let (loa, r) = (48.6f32, 2.3f32);
    let (steel, dark, red) = (lin([0.42, 0.46, 0.50]), lin([0.26, 0.28, 0.31]), lin([0.52, 0.18, 0.14]));
    // about one metre of the pressure hull shows
    let c = 1.0 - r;
    let shape = |t: f32| {
        // t = 0 bow .. 1 stern: blunt bow, long tapered tail
        let nose = (1.0 - (1.0 - (t / 0.10).min(1.0)).powi(2)).max(0.0).sqrt();
        let tail = if t < 0.62 { 1.0 } else { (1.0 - ((t - 0.62) / 0.38).powf(1.9)).max(0.0) };
        r * nose.min(tail)
    };
    let (n, seg) = (28usize, 16usize);
    let ring: Vec<(f32, f32)> = (0..=n).map(|i| {
        let u = i as f32 / n as f32;
        let t = u * u * (1.6 - 0.6 * u);
        (t, shape(t))
    }).collect();
    let point = |i: usize, k: usize| {
        let (t, rr) = ring[i];
        let a = k as f32 / seg as f32 * TAU;
        // the tail rises to the waterline side a little, as the casing runs out
        Vec3::new(a.sin() * rr, c + a.cos() * rr, -loa * 0.5 + loa * t)
    };
    for i in 0..n {
        for k in 0..seg {
            let (p, q, s, u) = (point(i, k), point(i, k + 1), point(i + 1, k + 1), point(i + 1, k));
            let nn = |j: usize, k: usize| {
                let a = k as f32 / seg as f32 * TAU;
                let slope = (ring[(j + 1).min(n)].1 - ring[j.saturating_sub(1)].1) / ((ring[(j + 1).min(n)].0 - ring[j.saturating_sub(1)].0).max(1e-3) * loa);
                Vec3::new(a.sin(), a.cos(), -slope)
            };
            let col = if (p.y + s.y) * 0.5 < 0.12 { red } else { steel };
            m.tri([p, s, q], [nn(i, k), nn(i + 1, k + 1), nn(i, k + 1)], [col; 3]);
            m.tri([p, u, s], [nn(i, k), nn(i + 1, k), nn(i + 1, k + 1)], [col; 3]);
        }
    }
    // flat casing deck
    bx(m, Vec3::new(-0.75, 0.7, -19.5), Vec3::new(0.75, 1.08, 11.0), dark);
    // sonar dome on the foredeck, the mark of the class
    let dome: Vec<(Vec3, f32)> = [(0.0, 0.85f32), (0.45, 0.82), (0.85, 0.55), (1.0, 0.05)].map(|(y, rr)| (Vec3::new(0.0, 0.75 + y, -21.3), rr)).to_vec();
    tube(m, &dome, 10, steel);
    // fin: 7 m long, 3.3 m tall, forward of midships, rounded front, sharp back
    let fin = |k: usize, y: f32| {
        let a = k as f32 / 12.0 * TAU;
        let z = a.cos();
        let w = 0.82 * (1.0 - ((z + 0.35).abs() / 1.36).powi(2)).max(0.0).sqrt();
        let lean = (y - 0.9) * 0.10;
        Vec3::new(a.sin().signum() * w * a.sin().abs().powf(0.6) * (1.0 - (y - 0.9) * 0.05), y, -4.5 + z * 3.5 * (1.0 - (y - 0.9) * 0.035) + lean)
    };
    for (y0, y1) in [(0.9f32, 2.5f32), (2.5, 4.2)] {
        for k in 0..12 {
            let (a, b, d, e) = (fin(k, y0), fin(k + 1, y0), fin(k + 1, y1), fin(k, y1));
            let nn = |p: Vec3| Vec3::new(p.x * 5.0, 0.0, (p.z + 4.5) * 0.35);
            m.tri([a, b, d], [nn(a), nn(b), nn(d)], [steel; 3]);
            m.tri([a, d, e], [nn(a), nn(d), nn(e)], [steel; 3]);
        }
    }
    for k in 0..12 {
        m.tri([Vec3::new(0.0, 4.2, -4.8), fin(k, 4.2), fin(k + 1, 4.2)], [Vec3::Y; 3], [dark; 3]);
    }
    // periscopes, snorkel, radar
    for (z, h, rr) in [(-5.6f32, 7.0f32, 0.09f32), (-4.7, 6.2, 0.12), (-3.6, 5.6, 0.16)] {
        tube(m, &[(Vec3::new(0.0, 4.1, z), rr), (Vec3::new(0.0, h, z), rr), (Vec3::new(0.0, h + 0.02, z), 0.01)], 6, dark);
    }
    // forward planes, upper rudder
    for sd in [-1.0f32, 1.0] {
        bx(m, Vec3::new(if sd > 0.0 { 1.2 } else { -3.1 }, 0.42, -20.2), Vec3::new(if sd > 0.0 { 3.1 } else { -1.2 }, 0.56, -19.0), dark);
    }
    bx(m, Vec3::new(-0.09, -1.5, 21.2), Vec3::new(0.09, 0.9, 23.0), dark);
    // open hatch with its red light, and the coaming
    tube(m, &[(Vec3::new(0.0, 1.05, 3.0), 0.46), (Vec3::new(0.0, 1.38, 3.0), 0.46), (Vec3::new(0.0, 1.39, 3.0), 0.30)], 10, steel);
    tube(m, &[(Vec3::new(0.0, 1.36, 3.0), 0.30), (Vec3::new(0.0, 1.37, 3.0), 0.01)], 10, [1.0, 0.05, 0.03]);
}

/// The mesh of a boat.
pub fn boat(b: Boat) -> GrownMesh {
    let mut mesh = GrownMesh::default();
    let m = &mut mesh;
    let white = lin([0.93, 0.92, 0.88]);
    let teak = lin([0.62, 0.46, 0.29]);
    let red = lin([0.55, 0.14, 0.11]);
    match b {
        Boat::CalypsoNera => Hull { bow: -48.0, stern: 46.0, beam: 18.12, deck: 2.17, sheer: [2.2, 0.8], flat: [-30.0, 30.0], rake: [2.6, 0.5], flare: 0.62, full: [2.0, 2.4], transom: 0.52, boot: 0.45, draught: 0.8, side: lin([0.09, 0.09, 0.11]), boot_c: lin([0.70, 0.55, 0.22]), under: red, deck_c: teak, bulwark: 0.0 }.build(m),
        Boat::Freighter => {
            Hull { bow: -68.0, stern: 35.0, beam: 17.12, deck: 5.77, sheer: [2.6, 1.0], flat: [-30.0, 30.0], rake: [4.5, 2.0], flare: 0.55, full: [2.3, 2.4], transom: 0.0, boot: 1.1, draught: 0.8, side: lin([0.25, 0.30, 0.35]), boot_c: red, under: red, deck_c: lin([0.42, 0.36, 0.30]), bulwark: 0.0 }.build(m);
            // hawse pipes with the anchors
            for sd in [-1.0f32, 1.0] {
                bx(m, Vec3::new(sd * 3.6 - 0.35, 4.2, -60.2), Vec3::new(sd * 3.6 + 0.35, 5.6, -59.3), lin([0.10, 0.10, 0.11]));
            }
        }
        Boat::Runabout => {
            let maho = lin([0.46, 0.20, 0.10]);
            Hull { bow: -4.2, stern: 4.2, beam: 2.62, deck: 0.62, sheer: [0.38, -0.10], flat: [-0.6, 1.2], rake: [1.1, 0.25], flare: 0.55, full: [2.1, 2.0], transom: 0.80, boot: 0.12, draught: 0.35, side: maho, boot_c: white, under: lin([0.16, 0.30, 0.34]), deck_c: mul(maho, 1.35), bulwark: 0.0 }.build(m);
            bx(m, Vec3::new(-0.95, 0.60, -0.5), Vec3::new(0.95, 0.66, 2.0), lin([0.20, 0.09, 0.06]));
            for z in [0.4f32, 1.5] {
                bx(m, Vec3::new(-0.9, 0.62, z), Vec3::new(0.9, 0.98, z + 0.35), lin([0.88, 0.84, 0.74]));
            }
            // raked windscreen
            m.quad(Vec3::new(-1.0, 0.66, -0.75), Vec3::new(1.0, 0.66, -0.75), Vec3::new(0.85, 1.12, -0.30), Vec3::new(-0.85, 1.12, -0.30), lin([0.62, 0.78, 0.82]));
            m.quad(Vec3::new(-0.85, 1.12, -0.29), Vec3::new(0.85, 1.12, -0.29), Vec3::new(1.0, 0.66, -0.74), Vec3::new(-1.0, 0.66, -0.74), lin([0.62, 0.78, 0.82]));
        }
        Boat::Sloop => {
            Hull { bow: -5.5, stern: 5.5, beam: 3.0, deck: 0.95, sheer: [0.45, 0.22], flat: [-0.3, 0.9], rake: [1.9, 1.7], flare: 0.55, full: [1.9, 1.9], transom: 0.16, boot: 0.14, draught: 0.4, side: white, boot_c: lin([0.12, 0.20, 0.42]), under: red, deck_c: teak, bulwark: 0.0 }.build(m);
            bx(m, Vec3::new(-0.75, 0.93, -1.7), Vec3::new(0.75, 1.38, 1.3), white);
            bx(m, Vec3::new(-0.76, 1.08, -1.2), Vec3::new(0.76, 1.24, 0.9), lin([0.12, 0.16, 0.20]));
            let spar = lin([0.72, 0.56, 0.36]);
            tube(m, &[(Vec3::new(0.0, 0.9, -0.9), 0.085), (Vec3::new(0.0, 14.0, -0.7), 0.045)], 6, spar);
            tube(m, &[(Vec3::new(0.0, 2.1, -0.85), 0.05), (Vec3::new(0.0, 2.0, 3.6), 0.045)], 5, spar);
            // furled sail, forestay, backstay, shrouds
            tube(m, &[(Vec3::new(0.0, 2.24, -0.7), 0.07), (Vec3::new(0.0, 2.24, 1.2), 0.15), (Vec3::new(0.0, 2.16, 3.4), 0.06)], 7, white);
            let wire = lin([0.10, 0.10, 0.11]);
            let top = Vec3::new(0.0, 13.7, -0.7);
            for e in [Vec3::new(0.0, 1.35, -5.2), Vec3::new(0.0, 1.15, 5.2), Vec3::new(1.35, 0.95, -0.6), Vec3::new(-1.35, 0.95, -0.6)] {
                tube(m, &[(top, 0.012), (e, 0.012)], 3, wire);
            }
        }
        Boat::Barquette(i) => {
            let col = [lin([0.16, 0.38, 0.62]), lin([0.80, 0.76, 0.66]), lin([0.66, 0.18, 0.12]), lin([0.18, 0.44, 0.32])][i as usize % 4];
            let strake = [lin([0.93, 0.82, 0.30]), lin([0.72, 0.16, 0.12]), white, lin([0.94, 0.60, 0.20])][i as usize % 4];
            Hull { bow: -3.5, stern: 3.5, beam: 2.4, deck: 0.42, sheer: [0.50, 0.38], flat: [-0.4, 0.4], rake: [0.55, 0.45], flare: 0.6, full: [2.0, 2.0], transom: 0.0, boot: 0.12, draught: 0.35, side: col, boot_c: white, under: red, deck_c: lin([0.60, 0.47, 0.30]), bulwark: 0.30 }.build(m);
            // bright strake under the rim: short boards that follow the sheer
            let h = Hull { bow: -3.5, stern: 3.5, beam: 2.46, deck: 0.42, sheer: [0.50, 0.38], flat: [-0.4, 0.4], rake: [0.55, 0.45], flare: 0.6, full: [2.0, 2.0], transom: 0.0, boot: 0.12, draught: 0.35, side: col, boot_c: white, under: red, deck_c: col, bulwark: 0.30 };
            for sd in [1.0f32, -1.0] {
                for k in 0..14 {
                    let (a, b) = (h.at(0.02 + 0.96 * k as f32 / 14.0, 4), h.at(0.02 + 0.96 * (k + 1) as f32 / 14.0, 4));
                    let f = Vec3::new(sd, 1.0, 1.0);
                    let (a, b) = (a * f + Vec3::X * sd * 0.012, b * f + Vec3::X * sd * 0.012);
                    let d = Vec3::Y * 0.13;
                    let n = (b - a).cross(Vec3::Y) * -sd;
                    m.tri([a, b, b - d], [n; 3], [strake; 3]);
                    m.tri([a, b - d, a - d], [n; 3], [strake; 3]);
                }
            }
            // the carved stem post: taller than the rim, that is how you know one
            tube(m, &[(Vec3::new(0.0, 0.0, -3.0), 0.09), (Vec3::new(0.0, 1.1, -3.52), 0.09), (Vec3::new(0.0, 1.75, -3.62), 0.10), (Vec3::new(0.0, 1.95, -3.50), 0.05)], 6, strake);
            tube(m, &[(Vec3::new(0.0, 0.1, 3.1), 0.07), (Vec3::new(0.0, 1.25, 3.5), 0.07)], 6, strake);
            for (z, w) in [(-1.5f32, 0.78f32), (0.0, 1.05), (1.4, 0.82)] {
                bx(m, Vec3::new(-w, 0.50, z), Vec3::new(w, 0.58, z + 0.28), teak);
            }
        }
        Boat::CatcherBow => {
            let rust = lin([0.66, 0.38, 0.24]);
            Hull { bow: -7.0, stern: 7.0, beam: 6.0, deck: 2.3, sheer: [2.1, -0.2], flat: [3.0, 5.0], rake: [2.4, 0.0], flare: 0.40, full: [1.8, 2.0], transom: 0.97, boot: 0.7, draught: 0.5, side: rust, boot_c: mul(rust, 0.6), under: mul(rust, 0.5), deck_c: mul(rust, 1.25), bulwark: 0.0 }.build(m);
            // harpoon platform and gun
            let p = Vec3::new(0.0, 4.35, -5.6);
            tube(m, &[(p - Vec3::Y * 0.9, 0.35), (p, 0.40)], 8, mul(rust, 0.8));
            tube(m, &[(p + Vec3::Y * 0.05, 1.25), (p + Vec3::Y * 0.18, 1.25), (p + Vec3::Y * 0.19, 0.01)], 10, mul(rust, 1.1));
            tube(m, &[(p + Vec3::Y * 0.1, 0.16), (p + Vec3::Y * 0.95, 0.12)], 6, lin([0.14, 0.13, 0.13]));
            tube(m, &[(p + Vec3::new(0.0, 1.0, 0.8), 0.11), (p + Vec3::new(0.0, 1.12, -1.2), 0.08)], 6, lin([0.14, 0.13, 0.13]));
        }
        Boat::Type206 => submarine(m),
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hulls_keep_the_real_proportions() {
        for b in Boat::ALL {
            let m = boat(b);
            let (loa, beam) = b.loa_beam();
            let ext = |k: usize, col: bool| m.pos.iter().zip(&m.rgba).filter(|_| col || true).fold((f32::MAX, f32::MIN), |a, (p, _)| (a.0.min(p[k]), a.1.max(p[k])));
            let (z, x) = (ext(2, false), ext(0, false));
            let (l, w) = (z.1 - z.0, x.1 - x.0);
            // the submarine's planes stand out of the hull
            let w = if b == Boat::Type206 { 4.6 } else { w };
            println!("{b:?}: {l:.1} x {w:.1} m, L/B {:.2} (real {:.2}), {} tris", l / w, loa / beam, m.tris());
            assert!(((l / w) / (loa / beam) - 1.0).abs() < 0.05, "{b:?}: L/B {:.2}, wanted {:.2}", l / w, loa / beam);
            assert!(m.tris() <= 6000 && m.pos.iter().flatten().chain(m.nrm.iter().flatten()).all(|v| v.is_finite()), "{b:?}");
            // outside is outside: on the widest part of the hull the normals point away from the middle line
            let (mut good, mut bad) = (0, 0);
            for (p, n) in m.pos.iter().zip(&m.nrm).filter(|(p, n)| p[0].abs() > beam * m.pos.len().min(1) as f32 * 0.40 && n[0].abs() > 0.5 && p[1] < 2.0) {
                if p[0] * n[0] > 0.0 { good += 1 } else { bad += 1 }
            }
            assert!(good > 2 * bad, "{b:?}: {bad} normals point into the hull, {good} out of it");
        }
    }
}
