//! Wave 6, I1: the far landscape. One mesh per mission: two or three flat silhouettes 430 to 590 m from the middle of the level, after the real
//! place. Angles are real, sizes are not: height = tan(real elevation angle) x distance (council WORLD, scale rule).
//! Drawn unlit and without fog; the paper tones are in the vertices. Nothing of it stands inside a level.
use super::{lin, mul, GrownMesh};
use co_core::Vec3;
use std::f32::consts::TAU;

pub const NEAR: f32 = 430.0;
/// From the far end of a level this is still nearer than 700 m, where the ink pass starts to call things sky.
pub const FAR: f32 = 590.0;
const N: usize = 256;
/// Feet of the silhouettes: deep enough that nobody sees under them over the edge of the drawn ground.
const FOOT: f32 = -70.0;
/// Bearings (share of the circle, 0 = north, 0.25 = east) of the towers on M5 and M8.
const TV_TOWER: f32 = 0.78;
const FRAME_TOWER: f32 = 0.0;

fn hash(i: i32, s: i32) -> f32 {
    let mut x = (i.wrapping_mul(374_761_393) ^ s.wrapping_mul(668_265_263)) as u32;
    x = (x ^ (x >> 13)).wrapping_mul(1_274_126_177);
    ((x ^ (x >> 16)) & 0xffff) as f32 / 65535.0
}
/// Smooth noise that closes over the circle: `k` waves around.
fn wave(t: f32, k: i32, s: i32) -> f32 {
    let x = t.rem_euclid(1.0) * k as f32;
    let (i, f) = (x.floor() as i32, x.fract());
    let u = f * f * (3.0 - 2.0 * f);
    hash(i.rem_euclid(k), s) * (1.0 - u) + hash((i + 1).rem_euclid(k), s) * u
}
/// Distance on the circle from bearing `at` (0 = north, 0.25 = east), as a share of the half width `w`: 0 middle, 1 edge.
fn off(t: f32, at: f32, w: f32) -> f32 {
    let d = (t - at + 0.5).rem_euclid(1.0) - 0.5;
    (d.abs() / w).min(1.0)
}
fn deg(a: f32, r: f32) -> f32 {
    a.to_radians().tan() * r
}
fn dir(t: f32) -> Vec3 {
    let a = t * TAU;
    Vec3::new(a.sin(), 0.0, -a.cos())
}

/// One silhouette: heights around the circle in metres (<= 0 = open sea or sky there), `cap` = colour of what lies above
/// `snow` metres.
fn strip(m: &mut GrownMesh, r: f32, h: &dyn Fn(f32) -> f32, col: [f32; 3], cap: Option<(f32, [f32; 3])>) {
    for i in 0..N {
        let (t0, t1) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
        let (h0, h1) = (h(t0), h(t1));
        if h0 <= 0.0 && h1 <= 0.0 {
            continue;
        }
        let p = |t: f32, y: f32| dir(t) * r + Vec3::Y * y;
        // one normal for the whole sheet piece: gullies and facets must not ink at this distance, only the skyline
        let n = [-dir((t0 + t1) * 0.5); 3];
        let mut quad = |a0: f32, a1: f32, b0: f32, b1: f32, c: [f32; 3]| {
            m.tri([p(t0, a0), p(t1, a1), p(t1, b1)], n, [c; 3]);
            m.tri([p(t0, a0), p(t1, b1), p(t0, b0)], n, [c; 3]);
        };
        let (h0, h1) = (h0.max(0.0), h1.max(0.0));
        match cap {
            Some((y, c)) if h0 > y || h1 > y => {
                let e = |t: f32, h: f32| (y - 26.0 * wave(t, 64, 91)).min(h);
                let (y0, y1) = (e(t0, h0), e(t1, h1));
                quad(FOOT, FOOT, y0, y1, col);
                quad(y0, y1, h0, h1, c);
            }
            _ => quad(FOOT, FOOT, h0, h1, col),
        }
    }
}

/// Upright flat box standing on the ring at bearing `t`: buildings, masts. `w` metres wide, from y0 to y1.
fn block(m: &mut GrownMesh, t: f32, r: f32, w: f32, y0: f32, y1: f32, col: [f32; 3]) {
    let d = dir(t);
    let s = Vec3::new(-d.z, 0.0, d.x) * (w * 0.5);
    let c = d * r;
    let n = [-d; 3];
    let q = [c - s + Vec3::Y * y0, c + s + Vec3::Y * y0, c + s + Vec3::Y * y1, c - s + Vec3::Y * y1];
    m.tri([q[0], q[1], q[2]], n, [col; 3]);
    m.tri([q[0], q[2], q[3]], n, [col; 3]);
}

/// A city of flat blocks: `k` houses around, heights lo..hi, lit windows with chance `lit`.
#[allow(clippy::too_many_arguments)]
fn city(m: &mut GrownMesh, r: f32, k: i32, lo: f32, hi: f32, col: [f32; 3], lit: f32, glow: [f32; 3], seed: i32) {
    // low roofs close the gaps between the blocks
    strip(m, r + 2.0, &|t| lo * (0.55 + 0.35 * wave(t, 90, seed + 9)), mul(col, 0.94), None);
    for i in 0..k {
        let t = (i as f32 + 0.5 * hash(i, seed)) / k as f32;
        let w = TAU * r / k as f32 * (0.55 + 0.5 * hash(i, seed + 1));
        let h = lo + (hi - lo) * hash(i, seed + 2).powi(2);
        block(m, t, r, w, 0.0, h, mul(col, 0.9 + 0.2 * hash(i, seed + 3)));
        for j in 0..5 {
            if hash(i * 7 + j, seed + 4) < lit {
                let (x, y) = ((hash(i * 5 + j, seed + 5) - 0.5) * w * 0.7, h * (0.15 + 0.7 * hash(i * 3 + j, seed + 6)));
                block(m, t + x / (TAU * r), r - 1.5, 2.6, y, y + 1.7, glow);
            }
        }
    }
}

/// The ring of a mission, centred on the origin of its level.
pub fn ring(mission: u32) -> GrownMesh {
    let mut mesh = GrownMesh::default();
    let m = &mut mesh;
    let (a, b, c) = (FAR, 520.0, NEAR);
    match mission {
        // Tennengebirge above Werfen: one flat-topped wall with gullies, 16 deg; forest hills in front
        1 => {
            let (rock, snow, wood) = (lin([0.27, 0.33, 0.44]), lin([0.62, 0.69, 0.80]), lin([0.14, 0.20, 0.27]));
            strip(m, a, &|t| {
                let wall = 1.0 - off(t, 0.02, 0.24).powi(6);
                let notch = 1.0 - 0.16 * wave(t, 46, 1).powi(3) - 0.05 * wave(t, 120, 2);
                deg(16.0, a) * wall.max(0.0) * notch + deg(5.0 + 5.0 * wave(t, 11, 3), a) * (1.0 - wall)
            }, rock, Some((108.0, snow)));
            strip(m, b, &|t| deg(4.0 + 4.0 * wave(t, 13, 4), b), lin([0.19, 0.26, 0.35]), None);
            strip(m, c, &|t| deg(1.6 + 2.4 * wave(t, 17, 5) + 0.5 * wave(t, 128, 6), c), wood, None);
        }
        // Cap Ferrat: Mont Agel 9 deg to the north-east, the cape with its lighthouse, open sea south
        2 => {
            strip(m, a, &|t| deg(9.0, a) * (1.0 - off(t, 0.08, 0.20).powf(1.7)) * (0.93 + 0.07 * wave(t, 40, 1)) + deg(3.2 * wave(t, 9, 2), a) * (1.0 - off(t, 0.05, 0.36)).min(0.4) * 2.5, lin([0.62, 0.50, 0.55]), None);
            strip(m, c, &|t| deg(2.6, c) * (1.0 - off(t, 0.78, 0.09).powi(2)) * (0.8 + 0.2 * wave(t, 60, 3)) + deg(3.4, c) * (1.0 - off(t, 0.12, 0.12).powi(2)) * (0.8 + 0.2 * wave(t, 70, 4)), lin([0.42, 0.36, 0.40]), None);
            block(m, 0.725, c - 2.0, 5.0, 6.0, 38.0, lin([0.92, 0.86, 0.80]));
            block(m, 0.725, c - 3.0, 6.0, 38.0, 42.0, [1.0, 0.72, 0.30]);
        }
        // Kingfisher Cay: karst cones on the horizon, sea between them
        3 => {
            let cones = |t: f32, k: i32, s: i32, hi: f32| {
                let x = t * k as f32;
                let i = x.floor() as i32;
                (-1..=1).map(|d| {
                    let j = (i + d).rem_euclid(k);
                    let u = (x - (i + d) as f32 - 0.5 - 0.3 * (hash(j, s) - 0.5)) / (0.34 + 0.3 * hash(j, s + 1));
                    if hash(j, s + 2) < 0.36 { 0.0 } else { hi * (0.35 + 0.65 * hash(j, s + 3)) * (1.0 - u * u).max(0.0).powf(0.6) }
                }).fold(0.0, f32::max)
            };
            strip(m, a, &|t| cones(t, 26, 1, deg(7.0, a)), lin([0.52, 0.70, 0.74]), None);
            strip(m, b, &|t| cones(t, 19, 9, deg(5.2, b)), lin([0.36, 0.58, 0.54]), None);
        }
        // Monaco: Tete de Chien 21 deg, sheer to the sea side; terraces of lit windows below
        4 => {
            strip(m, a, &|t| {
                let d = (t - 0.90 + 0.5).rem_euclid(1.0) - 0.5;
                let head = if d < 0.0 { (1.0 + d / 0.05).max(0.0).powf(0.35) } else { (1.0 - d / 0.30).max(0.0).powf(0.8) };
                (deg(21.0, a) * head * (0.94 + 0.06 * wave(t, 50, 1))).max(deg(7.0 + 4.0 * wave(t, 12, 2), a) * (1.0 - off(t, 0.0, 0.40).powi(4)))
            }, lin([0.13, 0.22, 0.29]), None);
            strip(m, b, &|t| deg(4.5 + 3.5 * wave(t, 15, 3), b) * (1.0 - off(t, 0.0, 0.34).powi(4)), lin([0.10, 0.18, 0.24]), None);
            for i in 0..190 {
                let t = (hash(i, 40) - 0.5) * 0.52;
                let y = 5.0 + deg(4.2, b) * hash(i, 41) * (1.0 - off(t, 0.0, 0.34).powi(4));
                block(m, t, b - 2.5, 3.2, y, y + 1.9, [1.0, 0.70, 0.34]);
            }
        }
        // East Berlin in fog: two silhouettes only, and red lamps
        5 => {
            city(m, b, 70, 14.0, 34.0, lin([0.60, 0.48, 0.38]), 0.0, [0.0; 3], 3);
            let pale = lin([0.62, 0.50, 0.40]);
            let t = TV_TOWER;
            block(m, t, a, 7.0, 0.0, 30.0, pale);
            block(m, t, a, 4.0, 30.0, 58.0, pale);
            block(m, t, a, 10.0, 34.0, 41.0, pale);
            block(m, t, a - 1.0, 2.6, 58.0, 61.0, [1.0, 0.10, 0.06]);
            for (i, h) in [(0, 8.0f32), (1, 6.8)] {
                let t = 0.28 + i as f32 * 0.012;
                block(m, t, b, 7.0, 0.0, deg(h, b), pale);
                block(m, t, b - 1.0, 2.4, deg(h, b) - 5.0, deg(h, b) - 2.6, [1.0, 0.10, 0.06]);
            }
        }
        // Marseille: white limestone hills; the basilica hill itself stands nearer, in the map
        6 => {
            strip(m, a, &|t| deg(2.2 + 4.2 * wave(t, 10, 1), a) * if off(t, 0.25, 0.17) < 1.0 { 0.0 } else { 1.0 }, lin([0.62, 0.62, 0.64]), None);
            strip(m, a - 20.0, &|t| deg(1.5, a) * (1.0 - off(t, 0.22, 0.03).powi(2)) + deg(1.1, a) * (1.0 - off(t, 0.29, 0.02).powi(2)), lin([0.70, 0.66, 0.60]), None);
            city(m, c, 96, 8.0, 21.0, lin([0.52, 0.50, 0.52]), 0.0, [0.0; 3], 7);
        }
        // Costa Sombra: three tones of forest ridges, 12 deg
        7 => {
            strip(m, a, &|t| deg(6.0 + 6.0 * wave(t, 9, 1) + 0.7 * wave(t, 60, 2), a), lin([0.56, 0.66, 0.63]), None);
            strip(m, b, &|t| deg(3.6 + 5.0 * wave(t, 12, 3) + 0.7 * wave(t, 80, 4), b), lin([0.42, 0.56, 0.49]), None);
            strip(m, c, &|t| deg(2.0 + 3.4 * wave(t, 15, 5) + 0.8 * wave(t, 128, 6), c), lin([0.28, 0.43, 0.34]), None);
        }
        // Los Angeles, December 1988: the Library Tower is a bare steel frame with a crane
        8 => {
            let steel = lin([0.30, 0.27, 0.34]);
            strip(m, a, &|t| deg(1.8 + 2.0 * wave(t, 9, 1), a), lin([0.15, 0.13, 0.20]), None);
            city(m, b, 90, 12.0, 74.0, lin([0.13, 0.13, 0.19]), 0.55, [1.0, 0.78, 0.46], 11);
            let (t, r, w, h) = (FRAME_TOWER, c, 26.0f32, deg(14.0, c));
            let floors = 15;
            for i in 0..=floors {
                let y = h * i as f32 / floors as f32;
                block(m, t, r, w, y, y + 0.9, steel);
            }
            for i in 0..=5 {
                let x = (i as f32 / 5.0 - 0.5) * (w - 1.0);
                block(m, t + x / (TAU * r), r - 0.5, 0.9, -4.0, h + if i % 2 == 0 { 4.0 } else { 0.0 }, steel);
            }
            block(m, t + 4.0 / (TAU * r), r - 1.0, 1.4, h, h + 17.0, steel);
            block(m, t + 14.0 / (TAU * r), r - 1.0, 38.0, h + 13.0, h + 14.2, steel);
            block(m, t + 32.0 / (TAU * r), r - 1.5, 1.8, h + 14.2, h + 16.0, [1.0, 0.12, 0.08]);
        }
        // Hong Kong: Victoria Peak, its top lost in the rain cloud; the lights of the harbour front
        9 => {
            strip(m, a, &|t| (deg(8.0, a) * (1.0 - off(t, 0.97, 0.21).powi(2)) * (0.86 + 0.14 * wave(t, 26, 1))).min(deg(6.6, a)) + deg(2.0 * wave(t, 11, 2), a), lin([0.24, 0.20, 0.32]), None);
            city(m, b, 100, 12.0, 58.0, lin([0.17, 0.14, 0.24]), 0.6, [1.0, 0.74, 0.40], 21);
        }
        // Tangier: the Strait, Spain as a pale strip, Jebel Musa to the east
        10 => {
            strip(m, a, &|t| deg(1.5 + 0.6 * wave(t, 40, 1), a) * (1.0 - off(t, 0.0, 0.17).powi(6)), lin([0.80, 0.76, 0.76]), None);
            strip(m, b, &|t| deg(4.0, b) * (1.0 - off(t, 0.23, 0.05).powf(1.4)) + deg(2.2 * (0.6 + 0.4 * wave(t, 30, 2)), b) * (1.0 - off(t, 0.36, 0.17).powi(4)), lin([0.74, 0.64, 0.58]), None);
            strip(m, c, &|t| deg(1.8 * (0.6 + 0.4 * wave(t, 34, 3)), c) * (1.0 - off(t, 0.60, 0.22).powi(4)), lin([0.78, 0.66, 0.50]), None);
        }
        // Kerguelen: basalt benches, level steps with snow on the treads
        11 => {
            let bench = |t: f32, hi: f32, s: i32, steps: f32| {
                let h = wave(t, 7, s) * 0.75 + wave(t, 19, s + 1) * 0.25;
                hi * (h * steps).floor() / steps
            };
            let (rock, snow) = (lin([0.17, 0.20, 0.27]), lin([0.44, 0.50, 0.60]));
            // the tread behind each step shows as a thin pale line on top of it
            strip(m, a, &|t| { let h = bench(t, deg(12.5, a), 1, 9.0); if h > 0.0 { h + 3.0 } else { 0.0 } }, snow, None);
            strip(m, a - 4.0, &|t| bench(t, deg(12.5, a), 1, 9.0), rock, None);
            strip(m, c, &|t| { let h = bench(t, deg(8.0, c), 5, 6.0); if h > 0.0 { h + 2.0 } else { 0.0 } }, mul(snow, 0.8), None);
            strip(m, c - 4.0, &|t| bench(t, deg(8.0, c), 5, 6.0), mul(rock, 0.62), None);
        }
        _ => {}
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Share of the scripted route (eye height, every waypoint) that has in the picture a landmark at bearing `t` and `h` m high.
    fn seen(l: &crate::LevelDef, route: &[Vec3], t: f32, r: f32, h: f32) -> f32 {
        let boxes: Vec<(Vec3, Vec3)> = l.solids.iter().map(|s| (s.center, s.size * 0.5)).chain(l.props.iter().filter(|p| p.size.min_element() > 1.5).map(|p| (p.center, p.size * 0.5))).collect();
        let top = dir(t) * r + Vec3::Y * h;
        let (mut n, mut ok) = (0, 0);
        for w in route.windows(2) {
            let eye = w[0] + Vec3::Y * 1.62;
            let d = (top - eye).normalize();
            let blocked = boxes.iter().any(|(c, hs)| {
                let (a, b) = ((*c - *hs - eye) / d, (*c + *hs - eye) / d);
                let (lo, hi) = (a.min(b).max_element(), a.max(b).min_element());
                hi > lo.max(0.05)
            });
            // in the picture, not behind him: within 40 deg of the way he walks
            let ahead = (w[1] - w[0]).with_y(0.0).normalize_or_zero().dot(d.with_y(0.0).normalize()) > 0.766;
            n += 1;
            ok += (!blocked && ahead) as u32;
        }
        ok as f32 / n.max(1) as f32
    }

    /// The two drawn towers of M5 and M8 stand where the route has them in the picture most often (16 % and 6 %: M8 is mostly
    /// indoors or between high blocks); prints the best bearings.
    #[test]
    fn landmarks_are_seen_from_the_route() {
        for (id, t, r, h) in [(5u32, TV_TOWER, FAR, 50.0f32), (8, FRAME_TOWER, NEAR, 80.0)] {
            let l = crate::maps::level(id).unwrap();
            let route = crate::maps::tests::run_route(id);
            let mut best: Vec<(f32, f32)> = (0..50).map(|i| (seen(&l, &route, i as f32 / 50.0, r, h), i as f32 / 50.0)).collect();
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("M{id}: at {t} seen from {:.0} % of the route; best {:?}", seen(&l, &route, t, r, h) * 100.0, &best[..8]);
            assert!(seen(&l, &route, t, r, h) >= 0.06, "M{id}");
        }
    }

    /// Council I1 (a) asked for 420 to 650 m from every route point. A fixed ring cannot do that around levels 180 m long:
    /// it stands 430 to 590 m from the middle, never nearer than 320 m and never past the 700 m where the sky begins.
    #[test]
    fn the_ring_stands_far_from_every_level() {
        for id in 1..=11u32 {
            let l = crate::maps::level(id).unwrap();
            let m = ring(id);
            let mut pts = vec![l.player_spawn, l.end_zone.center()];
            pts.extend(l.objectives.iter().map(|o| o.pos));
            pts.extend(crate::maps::tests::run_route(id));
            let (mut lo, mut hi, mut top) = (f32::MAX, 0.0f32, 0.0f32);
            for v in &m.pos {
                top = top.max((v[1] / v[0].hypot(v[2])).atan().to_degrees());
                for p in &pts {
                    let d = (v[0] - p.x).hypot(v[2] - p.z);
                    (lo, hi) = (lo.min(d), hi.max(d));
                }
            }
            println!("M{id}: {} tris, {lo:.0} to {hi:.0} m away, highest {top:.1} deg", m.tris());
            assert!(lo > 320.0 && hi < 700.0 && m.pos.iter().all(|v| v[0].hypot(v[2]) < FAR + 1.0), "M{id}: {lo:.0}..{hi:.0}");
            assert!(m.tris() > 100 && m.tris() < 6000 && m.pos.iter().flatten().all(|x| x.is_finite()), "M{id}: {} tris", m.tris());
        }
    }
}
