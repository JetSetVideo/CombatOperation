//! GROUND (G1 G2 G3): relief that is real, patterns that are only drawn, flags in the wind, quiet zones behind signs.
//!
//! ONE HEIGHT: `relief_grid` bakes heights for a wave-6 `HeightPatch`. After that nobody calls `relief` again: feet, bullets,
//! routes and guards read the grid. `drawn` is ink on top of it and never a height: whatever would stand up more than
//! `DRAWN_MAX_M` has to be relief or a solid.
use crate::tunable;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, SQRT_2, TAU};

/// Highest rise any relief may have, metres. Under the eye of a prone man (0.35 m, `co_ai::senses`).
pub const RELIEF_MAX_M: f32 = 0.30;
/// Thickness a drawn-only pattern may pretend to have (joint, ripple, crack), metres.
pub const DRAWN_MAX_M: f32 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ground { Hardpan, Snow, Gravel, Sand, Planks, Ballast, Setts, Mud, Tarmac, Pavers, Flagstone, Tussock, Grass }
use Ground::*;

impl Ground {
    pub const ALL: [Ground; 13] = [Hardpan, Snow, Gravel, Sand, Planks, Ballast, Setts, Mud, Tarmac, Pavers, Flagstone, Tussock, Grass];
    /// Share of the relief height this ground may use. 0 = laid by men: flat, its pattern is only drawn.
    pub fn swell(self) -> f32 {
        match self { Snow => 1.0, Sand => 0.9, Tussock => 0.8, Mud => 0.6, Grass => 0.5, Hardpan => 0.4, Ballast => 0.35, _ => 0.0 }
    }
    /// How it is drawn: (family, size m, length m, line width m).
    fn look(self) -> (Fam, f32, f32, f32) {
        match self {
            Snow => (Fam::Lines, 0.48, 2.4, 0.024),
            Sand => (Fam::Lines, 0.32, 1.5, 0.020),
            Mud => (Fam::Lines, 0.42, 0.9, 0.034),
            Hardpan => (Fam::Cells, 0.42, 1.0, 0.012),
            Flagstone => (Fam::Cells, 0.80, 0.50, 0.026),
            Ballast => (Fam::Cells, 0.21, 0.95, 0.014),
            Planks => (Fam::Courses, 0.20, 2.60, 0.012),
            Setts => (Fam::Courses, 0.16, 0.22, 0.018),
            Pavers => (Fam::Courses, 0.40, 0.60, 0.012),
            Tarmac => (Fam::Cells, 2.10, 1.0, 0.026),
            Gravel => (Fam::Strokes, 0.16, 0.045, 0.020),
            Grass => (Fam::Strokes, 0.33, 0.17, 0.013),
            Tussock => (Fam::Strokes, 0.42, 0.24, 0.020),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Fam { Lines, Cells, Courses, Strokes }

/// A ground in a level: its kind, the way the wind blows (radians, same angle as `Environment::of_level`), its seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place { pub kind: Ground, pub wind_yaw: f32, pub seed: u32 }

/// Main ground of level 0..=12 (`Ground::ALL` is in level order); any other id gives level 0.
pub fn place_of(level: u32) -> Place {
    let i = if level < 13 { level } else { 0 };
    Place { kind: Ground::ALL[i as usize], wind_yaw: i as f32 * 2.399, seed: i * 101 + 7 }
}

tunable!(GroundLaw, "ground", {
    height_m = 0.28, 0.0, 0.30, "m", "drifts and dunes swell higher beside the paths";
    k_relief = 1.0, 0.0, 2.0, "x", "this level has rougher land";
    slope_deg = 20.0, 3.0, 28.0, "deg", "swells keep more of their height (a cap, worst cases added up)";
    ease_m = 2.5, 1.0, 6.0, "m", "land starts to rise further from the path";
    blank = 0.45, 0.10, 0.90, "ratio", "more empty paper between the drawn patches";
    k_line = 1.0, 0.5, 2.0, "x", "thicker ground lines";
    k_ink = 1.0, 0.0, 1.5, "x", "darker ground lines";
});

fn ok(v: f32) -> f32 { if v.is_finite() { v.clamp(-1.0e4, 1.0e4) } else { 0.0 } }
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// 0..1 from an integer cell. Integer arithmetic, so the shader port gives the same bits.
fn hash(i: i32, j: i32, s: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B9) ^ (j as u32).wrapping_mul(0x85EB_CA6B) ^ s.wrapping_mul(0xC2B2_AE35);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_216.0
}
/// Value noise 0..1; its slope is at most 1.5 per cell along each axis.
fn noise(p: Vec2, s: u32) -> f32 {
    let (c, f) = (p.floor(), p - p.floor());
    let u = f * f * (3.0 - 2.0 * f);
    let h = |a, b| hash(c.x as i32 + a, c.y as i32 + b, s);
    (h(0, 0) * (1.0 - u.x) + h(1, 0) * u.x) * (1.0 - u.y) + (h(0, 1) * (1.0 - u.x) + h(1, 1) * u.x) * u.y
}

// ------------------------------------------------------------------ G1a: relief, real
/// (wavelength m, angle to the wind rad, weight); weights add up to 1. No two lengths share a short common multiple.
fn waves(k: Ground) -> [(f32, f32, f32); 3] {
    match k {
        Sand => [(8.3, 0.12, 0.5), (13.7, -0.25, 0.3), (6.1, 0.4, 0.2)], // crests across the wind
        Snow => [(12.1, 1.25, 0.5), (19.3, 0.5, 0.3), (7.7, 1.75, 0.2)], // drifts drawn out along the wind
        _ => [(9.7, 0.3, 0.4), (6.7, 1.5, 0.35), (15.1, 2.4, 0.25)],
    }
}
const WARP: (f32, f32) = (2.5, 23.0); // radians, metres

/// Height in metres the relief may use so that its slope stays under `slope_deg` after it was cut into triangles.
/// The bound is exact: slope of the waves + slope of the edge ramp, times sqrt 2 because a triangle takes one difference per axis.
pub fn amplitude(kind: Ground, law: &GroundLaw) -> f32 {
    let warp = WARP.0 * 1.5 * SQRT_2 / WARP.1;
    let g: f32 = 0.5 * waves(kind).iter().map(|w| w.2 * (TAU / w.0 + warp)).sum::<f32>();
    let cap = law.slope_deg.to_radians().tan() / (SQRT_2 * (g + 1.5 / law.ease_m.max(0.1)));
    (law.height_m * law.k_relief * kind.swell()).min(cap).clamp(0.0, RELIEF_MAX_M)
}
/// Metres above the plane, 0..=RELIEF_MAX_M. `free_m` = metres to the next thing that keeps its ground (path, wall, post).
pub fn relief(at: &Place, x: f32, z: f32, free_m: f32, law: &GroundLaw) -> f32 {
    let a = amplitude(at.kind, law);
    if a <= 0.0 || !(free_m > 0.0) { return 0.0; }
    let p = Vec2::new(ok(x), ok(z));
    let warp = WARP.0 * noise(p / WARP.1, at.seed);
    let mut w = 0.5;
    for (i, (len, ang, k)) in waves(at.kind).into_iter().enumerate() {
        let phase = TAU * hash(i as i32, 3, at.seed);
        w += 0.5 * k * (p.dot(Vec2::from_angle(at.wind_yaw + ang)) * TAU / len + phase + warp).sin();
    }
    a * w.clamp(0.0, 1.0) * smooth(0.0, law.ease_m.max(0.1), free_m)
}
/// Heights for a `HeightPatch` (`nx * nz`, x fastest). The outer rim is always 0. `free` must be a distance (1 m further = at
/// most 1 m more) that is 0 closer than one cell diagonal to whatever keeps its ground; then those places stay exactly at 0.
pub fn relief_grid(at: &Place, min: [f32; 2], cell: f32, n: [usize; 2], free: impl Fn(f32, f32) -> f32, law: &GroundLaw) -> Vec<f32> {
    let (w, d) = ((n[0].max(2) - 1) as f32 * cell, (n[1].max(2) - 1) as f32 * cell);
    (0..n[0] * n[1]).map(|i| {
        let (x, z) = ((i % n[0]) as f32 * cell, (i / n[0]) as f32 * cell);
        let rim = x.min(w - x).min(z).min(d - z);
        relief(at, min[0] + x, min[1] + z, free(min[0] + x, min[1] + z).min(rim), law)
    }).collect()
}

// ------------------------------------------------------------------ G1b: pattern, drawn
/// Ink of a line: distance to its middle, width, pixel footprint, all metres.
fn stroke(d: f32, w: f32, px: f32) -> f32 {
    let h = (0.5 * w).max(0.55 * px);
    1.0 - smooth(h - 0.5 * px, h + 0.5 * px + 1e-5, d)
}
/// Ink of the ground pattern, 0..1. `px` = metres one pixel covers there. Far away it fades to clean paper, it never shimmers.
pub fn drawn(at: &Place, x: f32, z: f32, px: f32, law: &GroundLaw) -> f32 {
    let q = Vec2::new(ok(x), ok(z));
    let px = if px.is_finite() { px.clamp(1e-4, 10.0) } else { 10.0 };
    let (fam, size, len, w) = at.kind.look();
    let (w, s) = (w * law.k_line, at.seed);
    // The artist draws the ground in patches: two noises whose cells never line up again.
    let m = 0.62 * noise(q / 4.7, s + 1) + 0.38 * noise(Vec2::from_angle(0.7).rotate(q) / 1.9, s + 2);
    let blank = law.blank - if fam == Fam::Strokes { 0.08 } else { 0.0 }; // loose marks need more room to be seen
    let patch = smooth(blank - 0.10, blank + 0.14, m);
    let fade = |size: f32| 1.0 - smooth(0.14, 0.34, px / size);
    if patch <= 0.0 { return 0.0; }
    let ink = match fam {
        Fam::Lines => {
            // x across the crests. Snow lies along the wind, sand stands across it, mud follows the traffic.
            let p = Vec2::from_angle(-(at.wind_yaw + if at.kind == Sand { 0.0 } else { PI * 0.5 })).rotate(q);
            let layer = |size: f32, w: f32, s: u32| {
                let bend = (noise(Vec2::new(p.x / (6.0 * size), p.y / (len * size / 0.32)), s) - 0.5) * 5.0;
                let r = p.x / size + bend;
                let row = r.floor();
                let swell = noise(Vec2::new(row * 7.3, p.y / len + hash(row as i32, 9, s) * 31.0), s + 1);
                stroke(((r - row) - 0.5).abs() * size, w * 2.2 * (swell - 0.38).max(0.0), px) * smooth(0.38, 0.50, swell) * fade(size)
            };
            layer(size, w, s + 3).max(layer(size * 5.3, w * 2.2, s + 5))
        }
        Fam::Cells => {
            let (g, mut f1, mut f2, mut id) = (q / size, (9.0f32, Vec2::ZERO), (9.0f32, Vec2::ZERO), 0.0);
            for k in 0..9 {
                let c = g.floor() + Vec2::new((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
                let (i, j) = (c.x as i32, c.y as i32);
                let o = c + 0.5 + len * (Vec2::new(hash(i, j, s), hash(i, j, s + 1)) - 0.5);
                let d = o.distance_squared(g);
                if d < f1.0 { f2 = f1; f1 = (d, o); id = hash(i, j, s + 2); } else if d < f2.0 { f2 = (d, o); }
            }
            let edge = (0.5 * (f1.1 + f2.1) - g).dot((f2.1 - f1.1).normalize_or_zero()).abs() * size;
            let weight = 0.45 + 1.1 * noise(q / (0.55 * size + 0.1), s + 4);
            // earth and tarmac: only some of the cracks have opened; ballast: some stones carry their own shadow
            let open = match at.kind { Tarmac => smooth(0.36, 0.5, noise(q / 3.1, s + 6)), Hardpan => smooth(0.36, 0.5, noise(q / 0.8, s + 6)), _ => 1.0 };
            let dark = if at.kind == Ballast && id > 0.86 { 0.8 * smooth(0.0, 0.02 + px, edge) } else { 0.0 };
            (stroke(edge, w * weight, px) * open).max(dark) * fade(size)
        }
        Fam::Courses => {
            // Rows with hand-laid widths that wander a little; joints in a row start where they like.
            let r = q.x / size + 0.9 * (noise(q / Vec2::new(5.3, 1.7), s + 9) - 0.5);
            let line = |i: f32| i + 0.22 * (hash(i as i32, 1, s) - 0.5);
            let mut row = r.floor();
            if r < line(row) { row -= 1.0 } else if r >= line(row + 1.0) { row += 1.0 }
            let along = |i: f32| i + 0.35 * (hash(i as i32, row as i32, s + 2) - 0.5);
            let t = q.y / len + 17.0 * hash(row as i32, 5, s);
            let mut c = t.floor();
            if t < along(c) { c -= 1.0 } else if t >= along(c + 1.0) { c += 1.0 }
            let side = (r - line(row)).min(line(row + 1.0) - r) * size;
            let end = (t - along(c)).min(along(c + 1.0) - t) * len;
            // a pen that lifts: every line has gaps of its own
            let pen = noise(q / Vec2::new(0.8 * size, (0.9 * len).min(0.6)), s + 4);
            let weight = 0.3 + 1.4 * pen;
            let grain = if at.kind == Planks {
                let g = q.x / size * 4.0 + 1.6 * noise(Vec2::new(row * 3.7, q.y / 0.7), s + 6) + 9.0 * hash(c as i32, row as i32, s + 7);
                0.55 * stroke((g - g.floor() - 0.5).abs() * size * 0.25, w * 0.4, px) * smooth(0.55, 0.7, noise(Vec2::new(g.floor() * 5.1, q.y / 0.45), s + 8)) * fade(size * 0.25)
            } else { 0.0 };
            (stroke(side.min(end), w * weight, px) * smooth(0.22, 0.38, pen) * fade(size)).max(grain)
        }
        Fam::Strokes => {
            let (g, mut ink) = (q / size, 0.0f32);
            for k in 0..9 {
                let c = g.floor() + Vec2::new((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
                let h = |n: u32| hash(c.x as i32, c.y as i32, s + n);
                if h(0) < 0.35 { continue; }
                let root = (c + Vec2::new(h(1), h(2))) * size;
                // blades lean with the wind, three to a tuft; a pebble is one short stroke any way round
                let blades = if at.kind == Gravel { 1 } else { 3 };
                for b in 0..blades {
                    let a = if blades == 1 { TAU * h(3) } else { at.wind_yaw + (b as f32 - 1.0) * 0.55 + 0.7 * (h(4) - 0.5) };
                    let tip = Vec2::from_angle(a) * len * (0.6 + 0.4 * h(5 + b));
                    let v = q - root;
                    let t = (v.dot(tip) / tip.length_squared()).clamp(0.0, 1.0);
                    ink = ink.max(stroke((v - tip * t).length(), w * (1.1 - 0.8 * t), px));
                }
            }
            ink * fade(size)
        }
    };
    (ink * patch * law.k_ink).clamp(0.0, 1.0)
}

// ------------------------------------------------------------------ G2: cloth
tunable!(FlagLaw, "flag", {
    half_wind = 3.0, 1.0, 10.0, "m/s", "flags need more wind before they fly";
    wave_speed = 0.6, 0.2, 1.0, "ratio", "folds run faster along the cloth";
    fold_rad = 0.65, 0.0, 0.9, "rad", "deeper folds, harder to read";
    k_wet = 1.0, 0.0, 2.0, "x", "rain weighs the cloth down more";
    rate_max = 4.0, 1.0, 6.0, "Hz", "quicker flutter in a storm";
});
/// How far wind lifts the cloth, 0 (hangs) ..1 (level). `wet01` = `Environment::wet01`.
pub fn lift(wind_mps: f32, wet01: f32, law: &FlagLaw) -> f32 {
    let v = ok(wind_mps).max(0.0);
    let h = law.half_wind * (1.0 + 0.6 * law.k_wet * ok(wet01).clamp(0.0, 1.0));
    v * v / (v * v + h * h)
}
/// Next fold phase, 0..4 pi. Keep it per flag: `rate * time` would jump each time a gust changes the rate.
pub fn flag_phase(phase: f32, dt: f32, wind_mps: f32, length_m: f32, law: &FlagLaw) -> f32 {
    let f = (law.wave_speed * ok(wind_mps).max(0.0) / ok(length_m).max(0.2)).min(law.rate_max);
    (ok(phase) + TAU * f * ok(dt).clamp(0.0, 0.25)).rem_euclid(2.0 * TAU)
}
/// A point of the cloth in metres: x downwind from the pole, y up from the top corner, z sideways. `u` 0 pole..1 free edge,
/// `v` 0 top..1 bottom. No thread is longer than it was cut. A hanging flag gathers at the pole: a lower thread gives away just so
/// much of its reach that no point is further from the pole's top than on the flat flag.
pub fn cloth(size: Vec2, u: f32, v: f32, phase: f32, lift01: f32, law: &FlagLaw) -> Vec3 {
    let (u, v, up) = (ok(u).clamp(0.0, 1.0), ok(v).clamp(0.0, 1.0), ok(lift01).clamp(0.0, 1.0));
    let droop = (1.0 - up) * 80f32.to_radians();
    let (sd, cd) = droop.sin_cos();
    let phase = ok(phase);
    let mut p = Vec3::new(0.0, -v * size.y, 0.0);
    let slack = v * sd * ok(size.y / size.x.max(1e-3)).clamp(0.0, 100.0);
    const N: usize = 16;
    for i in 0..N {
        let (a, b) = (i as f32 / N as f32, ((i + 1) as f32 / N as f32).min(u));
        if b <= a { break; }
        let step = b.hypot(slack) - a.hypot(slack);
        let s = (i as f32 + 0.5) / N as f32;
        let fold = 0.55 * (TAU * s - phase + 0.9 * v).sin() + 0.3 * (TAU * 1.9 * s - 1.5 * phase - 1.3 * v).sin() + 0.15 * (TAU * 0.5 * s - 0.5 * phase + 2.0 * v).sin();
        let (sf, cf) = (law.fold_rad * smooth(-0.15, 0.7, s) * fold).sin_cos();
        p += Vec3::new(cd * cf, -sd * cf, sf) * (step * size.x);
    }
    p
}

/// Flag of level 0..=12: name and length / height (its picture: `flag_paint` in `examples/ground_sheet.rs`). Anything else gives the red range flag.
pub fn flag_of(level: u32) -> (&'static str, f32) {
    match level {
        1 => ("Austria", 1.5), // 1945 on; Werfen lay in the American zone, the country kept its flag
        2 => ("France, dark blue", 1.5),
        3 => ("Jamaica", 2.0), // since 6 August 1962
        4 => ("Monaco", 1.25),
        5 => ("GDR, hammer and compass", 5.0 / 3.0), // since 1 October 1959
        6 => ("City of Marseille", 1.5), // M2 already flies the tricolour
        7 => ("Costa Sombra, white sun", 1.5), // invented country, picture from STYLE
        8 => ("USA, 50 stars", 1.9), // since 4 July 1960
        9 => ("Hong Kong, colonial", 2.0), // flown until midnight 30 June 1997
        10 => ("Morocco", 1.5),
        11 => ("TAAF", 1.5), // since February 2007
        _ => ("red range flag", 1.5),
    }
}
// ------------------------------------------------------------------ G3: quiet zone
tunable!(SignLaw, "sign", {
    margin = 0.7, 0.2, 2.0, "letters", "wider clean border round a sign";
    fade = 0.8, 0.2, 2.0, "letters", "softer return of the tone";
    k_quiet = 1.0, 0.0, 1.0, "x", "tone is removed completely";
    small_px = 7.0, 4.0, 16.0, "px", "only larger lettering gets a clean border";
    wide_px = 48.0, 8.0, 120.0, "px", "near signs clear more of the picture";
});
/// Signed distance to a board seen on the page (four corners in order, either way round), px, negative inside.
pub fn board_dist(p: Vec2, c: &[Vec2; 4]) -> f32 {
    let (mut near, mut inside) = (f32::MAX, [true; 2]);
    for i in 0..4 {
        let (a, e) = (c[i], c[(i + 1) % 4] - c[i]);
        let v = p - a;
        near = near.min((v - e * (v.dot(e) / e.length_squared().max(1e-6)).clamp(0.0, 1.0)).length());
        inside[0] &= e.perp_dot(v) >= 0.0;
        inside[1] &= e.perp_dot(v) <= 0.0;
    }
    let area: f32 = (0..4).map(|i| c[i].perp_dot(c[(i + 1) % 4])).sum();
    if area.abs() > 1e-3 && (inside[0] || inside[1]) { -near } else { near }
}
/// Share of the tone that may be printed, 0 (clean) ..1 (as always). `d_px` from `board_dist`, `letter_px` = height of the
/// capitals on the page (1080 rows). `nearer` = this pixel lies in front of the board: a man there keeps his shading.
pub fn quiet(d_px: f32, letter_px: f32, nearer: bool, law: &SignLaw) -> f32 {
    if nearer || !d_px.is_finite() || !letter_px.is_finite() { return 1.0; }
    let worth = smooth(law.small_px, law.small_px * 1.6, letter_px) * law.k_quiet;
    let m = (law.margin * letter_px).clamp(0.0, law.wide_px);
    let f = (law.fade * letter_px).clamp(1.0, law.wide_px);
    1.0 - worth * (1.0 - smooth(m, m + f, d_px))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{audit, sweep, Tunable};

    /// Port of `HeightPatch::sample` (height and slope in degrees), to test what the game will really walk on.
    fn walk(h: &[f32], nx: usize, cell: f32, x: f32, z: f32) -> (f32, f32) {
        let (ix, iz) = ((x / cell) as usize, (z / cell) as usize);
        let (u, v) = (x / cell - ix as f32, z / cell - iz as f32);
        let g = |a: usize, b: usize| h[(iz + b) * nx + ix + a];
        let (a, b, c, d) = (g(0, 0), g(1, 0), g(0, 1), g(1, 1));
        let (y, dx, dz) = if u + v <= 1.0 { (a + (b - a) * u + (c - a) * v, b - a, c - a) } else { (d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v), d - c, d - b) };
        (y, (dx.hypot(dz) / cell).atan().to_degrees())
    }
    /// A path along x = 20 that keeps its ground 1.5 m to each side.
    fn free(x: f32, _: f32) -> f32 { ((x - 20.0).abs() - 1.5).max(0.0) }

    #[test]
    fn relief_is_low_walkable_and_leaves_paths_alone() {
        sweep::<GroundLaw>(|law, who| for level in 0..13 {
            let at = place_of(level);
            let h = relief_grid(&at, [0.0; 2], 1.0, [41, 41], free, law);
            for i in 0..1600 {
                let (x, z) = ((i % 40) as f32, (i / 40) as f32);
                for o in [0.25, 0.75] {
                    let (y, deg) = walk(&h, 41, 1.0, x + o, z + o);
                    assert!((0.0..=RELIEF_MAX_M).contains(&y) && deg <= law.slope_deg + 0.01, "{who} level {level}: {y} m, {deg} deg");
                    assert!((x + o - 20.0).abs() > 0.49 || y == 0.0, "{who} level {level}: the path rose to {y}");
                }
            }
        });
        // a 1 m grid hides a small cliff at the edge of a path: walk away from it in steps of 1 cm
        let (snow, law) = (place_of(1), GroundLaw::default());
        for i in 0..8000 {
            let (d, z) = ((i % 400) as f32 * 0.01, (i / 400) as f32 * 2.3);
            let step = relief(&snow, d + 0.01, z, d + 0.01, &law) - relief(&snow, d, z, d, &law);
            assert!(step.abs() <= 0.01 * law.slope_deg.to_radians().tan() + 1e-5, "a cliff of {step} m beside the path");
        }
        for level in 0..13 {
            let at = place_of(level);
            let h = relief_grid(&at, [0.0; 2], 1.0, [41, 41], free, &GroundLaw::default());
            assert!((h.iter().any(|y| *y > 0.05)) == (at.kind.swell() > 0.0), "{:?}", at.kind);
        }
    }

    #[test]
    fn ink_is_bounded_sparse_and_quiet_far_away() {
        sweep::<GroundLaw>(|law, who| for level in 0..13 {
            let at = place_of(level);
            for i in 0..60 {
                assert!((0.0..=1.0).contains(&drawn(&at, i as f32 * 3.17 - 90.0, i as f32 * -7.71, 0.004, law)), "{who}");
            }
        });
        for level in 0..13 {
            let (at, law) = (place_of(level), GroundLaw::default());
            let mean = |px: f32| (0..14_400).map(|i| drawn(&at, (i % 120) as f32 * 0.171, (i / 120) as f32 * 0.171, px, &law)).sum::<f32>() / 14_400.0;
            let (near, far) = (mean(0.004), mean(1.0));
            println!("GROUND {:?}: ink {:.1} % near, {:.1} % far", at.kind, near * 100.0, far * 100.0);
            assert!((0.01..0.20).contains(&near) && far < 0.001, "{:?} {near} {far}", at.kind);
        }
    }

    /// Best match of a 4 m square with the same ground further along, 1..40 m, four directions. 1 = a visible repeat.
    fn repeat(f: impl Fn(f32, f32) -> f32) -> f32 {
        const N: i32 = 440; // 44 m at 10 cm
        let field: Vec<f32> = (0..N * N).map(|i| f((i % N) as f32 * 0.1, (i / N) as f32 * 0.1)).collect();
        let square = |x: i32, z: i32| -> Vec<f32> {
            let mut v: Vec<f32> = (0..1600).map(|i| field[((z + i / 40) * N + x + i % 40) as usize]).collect();
            let m = v.iter().sum::<f32>() / 1600.0;
            let l = v.iter().map(|a| (a - m) * (a - m)).sum::<f32>().sqrt().max(1e-6);
            v.iter_mut().for_each(|a| *a = (*a - m) / l);
            v
        };
        let mut best = -1.0f32;
        for (x0, z0, dx, dz) in [(0, 200, 1, 0), (200, 0, 0, 1), (0, 0, 1, 1), (0, 400, 1, -1)] {
            let base = square(x0, z0);
            for i in 10..=400 {
                best = best.max(square(x0 + dx * i, z0 + dz * i).iter().zip(&base).map(|(a, b)| a * b).sum());
            }
        }
        best
    }
    #[test]
    fn nothing_repeats_within_40_m() {
        let law = GroundLaw::default();
        for level in 0..13 {
            let at = place_of(level);
            let r = repeat(|x, z| drawn(&at, x, z, 0.03, &law));
            println!("GROUND {:?}: best match within 40 m {r:.2}", at.kind);
            assert!(r < 0.6, "{:?} repeats: {r}", at.kind);
        }
        let tiled = repeat(|x, z| drawn(&place_of(1), x.rem_euclid(8.0), z.rem_euclid(8.0), 0.03, &law));
        assert!(tiled > 0.95, "the check must catch an 8 m tile: {tiled}");
    }

    #[test]
    fn cloth_folds_but_never_tears_or_stretches() {
        sweep::<FlagLaw>(|law, who| for step in 0..40 {
            let (ph, up, size) = (step as f32 * 0.33, step as f32 / 39.0, Vec2::new(1.8, 1.2));
            for v in [0.0, 0.5, 1.0] {
                assert_eq!(cloth(size, 0.0, v, ph, up, law), Vec3::new(0.0, -v * 1.2, 0.0), "tied to the pole");
                for i in 0..12 {
                    let (a, b) = (cloth(size, i as f32 / 12.0, v, ph, up, law), cloth(size, (i + 1) as f32 / 12.0, v, ph, up, law));
                    assert!(a.distance(b) <= 1.8 / 12.0 + 1e-4, "{who}: thread {}", a.distance(b));
                    // and across: from every height of the pole to this point
                    let cut = |w: f32| Vec2::new((i + 1) as f32 * 0.15, (v - w) * 1.2).length();
                    for w in [0.0, 0.5, 1.0] { assert!(b.distance(Vec3::new(0.0, -w * 1.2, 0.0)) <= cut(w) * 1.001, "{who}: stretched across, lift {up}"); }
                }
            }
            let p = cloth(size, 1.0, 1.0, ph, up, law);
            assert!(p.distance(cloth(size, 1.0, 1.0, flag_phase(ph, 1.0 / 60.0, 22.0, 1.8, law), up, law)) < 0.45, "{who}: jump");
        });
        let law = FlagLaw::default();
        for i in 0..60 {
            let (u, ph) = ((i % 10 + 1) as f32 * 0.1, (i / 10 + 1) as f32 * PI - 0.01);
            let point = |ph| cloth(Vec2::new(1.8, 1.2), u, 0.5, ph, 1.0, &law);
            assert!(point(ph).distance(point(flag_phase(ph, 0.01, 2.0, 1.8, &law))) < 0.05, "the cloth jumps when its phase starts again");
        }
        assert!(lift(1.0, 0.0, &law) < 0.15 && lift(9.0, 0.0, &law) > 0.85 && lift(4.0, 1.0, &law) < lift(4.0, 0.0, &law) && lift(f32::NAN, f32::NAN, &law) == 0.0);
    }

    #[test]
    fn tone_stays_off_the_sign_and_on_the_man_before_it() {
        let board = [(100.0, 100.0), (300.0, 120.0), (300.0, 200.0), (100.0, 190.0)].map(|(x, y)| Vec2::new(x, y));
        sweep::<SignLaw>(|law, who| {
            let mut last = 0.0;
            for i in 0..400 {
                let q = quiet(board_dist(Vec2::new(200.0 + i as f32, 150.0), &board), 30.0, false, law);
                assert!((0.0..=1.0).contains(&q) && q >= last - 1e-6, "{who}: {q}");
                last = q;
            }
            assert_eq!(last, 1.0, "{who}: tone never came back");
        });
        let law = SignLaw::default();
        assert_eq!((quiet(-9.0, 30.0, false, &law), quiet(-9.0, 30.0, true, &law), quiet(-9.0, 5.0, false, &law)), (0.0, 1.0, 1.0));
        assert_eq!(quiet(f32::NAN, 30.0, false, &law), 1.0);
        let all = [GroundLaw::default().list(), FlagLaw::default().list(), SignLaw::default().list()].concat();
        assert!(audit(&all).is_empty(), "{:?}", audit(&all));
    }
}
