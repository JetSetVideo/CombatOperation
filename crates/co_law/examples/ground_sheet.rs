//! Pictures of the GROUND laws: `cargo run -p co_law --example ground_sheet [raw-dir]` -> artifacts/wave7/ground/*.svg.
//! With `raw-dir` it also writes 44 x 44 m of each pattern as bytes (880 x 880, 5 cm) for the full two-way repeat search.
use co_law::ground::*;
use glam::{Vec2, Vec3};
use std::{f32::consts::{PI, TAU}, fmt::Write};

fn b64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { s.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }); }
    }
    s
}
/// 8-bit BMP from values 0..1, painted from ink through the ground colour to white.
fn bmp(w: usize, h: usize, px: impl Fn(usize, usize) -> f32, ground: [f32; 3]) -> String {
    let row = w.div_ceil(4) * 4;
    let mut d = vec![0u8; 1078 + row * h];
    d[..2].copy_from_slice(b"BM");
    let mut put = |at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    for (at, v) in [(2, (1078 + row * h) as u32), (10, 1078), (14, 40), (18, w as u32), (22, h as u32), (26, 1 | 8 << 16), (34, (row * h) as u32), (46, 256)] { put(at, v); }
    for i in 0..256 {
        let t = i as f32 / 255.0;
        for c in 0..3 {
            let v = if t < 0.7 { 0.07 + (ground[c] - 0.07) * t / 0.7 } else { ground[c] + (1.0 - ground[c]) * (t - 0.7) / 0.3 };
            d[54 + i * 4 + 2 - c] = (v * 255.0) as u8;
        }
    }
    for y in 0..h { for x in 0..w { d[1078 + (h - 1 - y) * row + x] = (px(x, y).clamp(0.0, 1.0) * 255.0) as u8; } }
    b64(&d)
}

const NAME: [&str; 13] = ["0 Proving", "1 Werfen 1954", "2 Cap Ferrat 1959", "3 Kingfisher Cay 1963", "4 Monaco 1968", "5 Berlin 1972", "6 Marseille 1977", "7 Costa Sombra 1985", "8 Los Angeles 1988", "9 Hong Kong 1997", "10 Tangier 2010", "11 Kerguelen 2014", "12 Range"];
/// Ground colours of `maps/l*.rs`, sRGB; 1, 4 and 7 lifted a little so the drawing can be judged.
const COL: [[f32; 3]; 13] = [[0.62, 0.58, 0.42], [0.86, 0.89, 0.94], [0.78, 0.72, 0.58], [0.85, 0.76, 0.52], [0.62, 0.50, 0.36], [0.45, 0.42, 0.40], [0.58, 0.56, 0.52], [0.50, 0.36, 0.25], [0.50, 0.50, 0.54], [0.48, 0.48, 0.50], [0.78, 0.72, 0.62], [0.42, 0.44, 0.34], [0.60, 0.60, 0.40]];

fn ok(v: f32) -> f32 { if v.is_finite() { v } else { 0.0 } }
/// Printed colour (sRGB 0..1) of a flag at `u` pole..free edge, `v` top..bottom.
fn flag_paint(level: u32, u: f32, v: f32) -> [f32; 3] {
    let r = flag_of(level).1;
    let p = Vec2::new(ok(u).clamp(0.0, 1.0) * r, ok(v).clamp(0.0, 1.0));
    let (white, red, blue, gold, black) = ([0.96, 0.95, 0.91], [0.80, 0.10, 0.14], [0.08, 0.14, 0.38], [0.95, 0.75, 0.15], [0.08, 0.08, 0.09]);
    let green = [0.05, 0.45, 0.25];
    let star = |c: Vec2, size: f32| {
        let d = p - c;
        let a = (d.x.atan2(-d.y) + TAU).rem_euclid(TAU / 5.0) - PI / 5.0;
        d.length() * (PI / 5.0 - a.abs() - PI * 0.3).cos().abs().max(0.2) < size * 0.32
    };
    let bands = |t: f32, c: [[f32; 3]; 3]| c[((t * 3.0) as usize).min(2)];
    let union = |q: Vec2, r: f32| {
        let (c, m) = ((q - Vec2::new(r * 0.5, 0.5)).abs(), (1.0 + r * r).sqrt());
        let diag = (c.y * r - c.x).abs() / m;
        if c.min_element() < 0.1 { red } else if c.min_element() < 0.167 { white } else if diag < 0.034 { red } else if diag < 0.1 { white } else { blue }
    };
    match level {
        1 => bands(p.y, [red, white, red]),
        2 => bands(p.x / r, [blue, white, red]),
        3 => {
            let c = p - Vec2::new(r * 0.5, 0.5);
            let d = c.y.abs() * r - c.x.abs();
            if d.abs() < 0.16 * r { gold } else if d > 0.0 { green } else { black }
        }
        4 => if p.y < 0.5 { red } else { white },
        5 => {
            let (d, c) = (p - Vec2::new(r * 0.5, 0.5), bands(p.y, [black, red, gold]));
            let l = d.length();
            let tool = (d.x.abs() - 0.35 * (d.y + 0.13)).abs() < 0.018 && d.y.abs() < 0.13 || d.x.abs() < 0.018 && d.y > -0.10 && d.y < 0.14 || d.x.abs() < 0.07 && (d.y + 0.10).abs() < 0.025;
            if l < 0.21 && l > 0.165 || l < 0.165 && tool { gold } else if l < 0.165 { red } else { c }
        }
        6 => if (p.x - r * 0.5).abs().min((p.y - 0.5).abs()) < 0.11 { [0.10, 0.45, 0.75] } else { white },
        7 => if (p.distance(Vec2::new(r * 0.5, 0.5)) - 0.12).abs() < 0.02 { gold } else { bands(p.y, [[0.10, 0.45, 0.60], white, green]) },
        8 => {
            let (w, h) = (0.76, 7.0 / 13.0);
            if p.x > w || p.y > h { return if (p.y * 13.0) as u32 % 2 == 0 { red } else { white }; }
            let (i, j) = ((p.x / w * 12.0).round(), (p.y / h * 10.0).round());
            let on = i > 0.0 && i < 12.0 && j > 0.0 && j < 10.0 && (i + j) as u32 % 2 == 0;
            if on && star(Vec2::new(i * w / 12.0, j * h / 10.0), 0.031) { white } else { blue }
        }
        9 => {
            let d = p.distance(Vec2::new(1.5, 0.5));
            if p.x < 1.0 && p.y < 0.5 { union(p * 2.0, 2.0) } else if d < 0.13 { gold } else if d < 0.22 { white } else { [0.06, 0.12, 0.36] }
        }
        10 => {
            let (c, mut on) = (Vec2::new(r * 0.5, 0.5), false);
            for i in 0..5 {
                let at = |k: i32| c + Vec2::from_angle(-PI * 0.5 + TAU * k as f32 / 5.0) * 0.27;
                let (a, e) = (at(i), at(i + 2) - at(i));
                on |= (p - a - e * ((p - a).dot(e) / e.length_squared()).clamp(0.0, 1.0)).length() < 0.022;
            }
            if on { [0.0, 0.36, 0.20] } else { red }
        }
        11 => {
// two stars above, three below, the letters T A A F drawn as an anchor (here only its outline)
            let stars = [(0.92, 0.36), (1.28, 0.36), (0.90, 0.80), (1.10, 0.90), (1.30, 0.80)].iter().any(|c| star(Vec2::new(c.0, c.1), 0.06));
            let d = p - Vec2::new(1.10, 0.58);
            let stars = stars || d.x.abs() < 0.018 && d.y.abs() < 0.17 || d.x.abs() < 0.08 && (d.y + 0.11).abs() < 0.018 || (d.length() - 0.16).abs() < 0.02 && d.y > 0.07;
            if p.x < 0.63 && p.y < 0.43 { if p.x > 0.6 || p.y > 0.4 { white } else { bands(p.x / 0.6, [[0.13, 0.25, 0.60], white, red]) } } else if stars { white } else { blue }
        }
        _ => red,
    }
}

fn main() {
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/ground");
    std::fs::create_dir_all(out).unwrap();
    let law = GroundLaw::default();
    let (w, h) = (400usize, 250usize);
    let mut s = String::from("<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' viewBox='0 0 1640 1160' font-family='Helvetica' font-size='15'><rect width='1640' height='1160' fill='#f4efe2'/>");
    for l in 0..13 {
        let at = place_of(l);
        const N: usize = 61;
        // 60 x 60 m of land, a path straight ahead that keeps its ground 1.5 m to each side
        let grid = relief_grid(&at, [-30.0, -4.0], 1.0, [N, N], |x, _| (x.abs() - 1.5).max(0.0), &law);
        let height = |x: f32, z: f32| {
            let (gx, gz) = ((x + 30.0).clamp(0.0, 59.99), (z + 4.0).clamp(0.0, 59.99));
            let (i, j, u, v) = (gx as usize, gz as usize, gx.fract(), gz.fract());
            let g = |a: usize, b: usize| grid[(j + b) * N + i + a];
            if u + v <= 1.0 { g(0, 0) + (g(1, 0) - g(0, 0)) * u + (g(0, 1) - g(0, 0)) * v } else { g(1, 1) + (g(0, 1) - g(1, 1)) * (1.0 - u) + (g(1, 0) - g(1, 1)) * (1.0 - v) }
        };
        let top = grid.iter().copied().fold(0.0, f32::max);
        let foc = h as f32 * 0.5 / 26f32.to_radians().tan();
        // each printed point is the mean of 3 x 3 looks, so the drawing is judged at 750 rows
        let look = |x: f32, y: f32| {
            let d = Vec3::new(x - 200.0, 125.0 - y - 0.25 * foc, foc).normalize();
            // a man 1.75 m tall, 9 m ahead, for scale
            let (mx, my) = ((d.x / d.z) * 9.0 - 1.9, 1.7 + d.y / d.z * 9.0);
            if mx.abs() < 0.23 && (0.0..1.5).contains(&my) || Vec2::new(mx, my - 1.63).length() < 0.13 { return 0.0; }
            let mut t = 0.6;
            let over = |t: f32| 1.7 + d.y * t - height(d.x * t, d.z * t);
            if top > 0.0 { while t < 50.0 && over(t) > 0.0 { t += (0.6 * over(t)).max(0.03 + 0.004 * t); } } else { t = if d.y < 0.0 { -1.7 / d.y } else { 50.0 }; }
            if top > 0.0 && t < 50.0 { let (mut a, mut b) = (t - 0.1 - 0.02 * t, t); for _ in 0..8 { let m = 0.5 * (a + b); if over(m) > 0.0 { a = m } else { b = m } } t = b; }
            if t >= 50.0 { return 0.93; }
            let (px, pz) = (d.x * t, d.z * t);
            let n = Vec3::new(height(px - 0.3, pz) - height(px + 0.3, pz), 0.6, height(px, pz - 0.3) - height(px, pz + 0.3)).normalize();
            let shade = 0.70 + 0.9 * (n.dot(Vec3::new(0.80, 0.45, 0.35).normalize()) - 0.456);
            shade * (1.0 - 0.9 * drawn(&at, px, pz, 0.33 * t / foc / (-d.y).max(0.25), &law))
        };
        let image = bmp(w, h, |x, y| (0..9).map(|k| look(x as f32 + (k % 3) as f32 / 3.0, y as f32 + (k / 3) as f32 / 3.0)).sum::<f32>() / 9.0, COL[l as usize]);
        let (x, y) = (10 + (l as usize % 4) * 407, 24 + (l as usize / 4) * 285);
        write!(s, "<text x='{x}' y='{}'>{}: {:?}, {}</text><image x='{x}' y='{y}' width='400' height='250' xlink:href='data:image/bmp;base64,{image}'/>", y - 5, NAME[l as usize], at.kind, if top > 0.0 { format!("real swell {:.0} cm", top * 100.0) } else { "flat, drawn only".into() }).unwrap();
    }
    s.push_str("</svg>");
    std::fs::write(format!("{out}/patterns.svg"), &s).unwrap();
    println!("patterns.svg {} KB", s.len() / 1024);

    // flags at 5 m/s, then one flag in five winds, then the sign
    let (fl, sl) = (FlagLaw::default(), SignLaw::default());
    let mut s = String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1640 1160' font-family='Helvetica' font-size='15'><rect width='1640' height='1160' fill='#f4efe2'/>");
    let mut flag = |level: u32, x: f32, y: f32, k: f32, up: f32, phase: f32, note: &str| {
        let size = Vec2::new(flag_of(level).1, 1.0);
        let at = |u: f32, v: f32| { let p = cloth(size, u, v, phase, up, &fl); Vec2::new(x + (p.x + 0.35 * p.z) * k, y - (p.y - 0.12 * p.z) * k) };
        write!(s, "<path d='M{x} {}V{}' stroke='#222' stroke-width='5'/><text x='{x}' y='{}'>{note}</text>", y - 8.0, y + 1.75 * k, y - 14.0).unwrap();
        let (nu, nv) = (45, 26);
        for j in 0..nv { for i in 0..nu {
            let (u, v, du, dv) = (i as f32 / nu as f32, j as f32 / nv as f32, 1.0 / nu as f32, 1.0 / nv as f32);
            let (a, b, c, d) = (at(u, v), at(u + du, v), at(u + du, v + dv), at(u, v + dv));
            let turn = cloth(size, u + du, v, phase, up, &fl) - cloth(size, u, v, phase, up, &fl);
            let shade = if turn.z < -0.28 * turn.length() { 0.72 } else { 1.0 };
            let c3 = flag_paint(level, u + du * 0.5, v + dv * 0.5).map(|v| (v * shade * 255.0) as u8);
            let f = format!("#{:02x}{:02x}{:02x}", c3[0], c3[1], c3[2]);
            write!(s, "<path d='M{:.0} {:.0}L{:.0} {:.0} {:.0} {:.0} {:.0} {:.0}z' fill='{f}' stroke='{f}' stroke-width='.6'/>", a.x, a.y, b.x, b.y, c.x, c.y, d.x, d.y).unwrap();
        } }
    };
    let print = |l: u32| -> Vec<[f32; 3]> { (0..600).map(|i| flag_paint(l, (i % 30) as f32 / 29.0, (i / 30) as f32 / 19.0)).collect() };
    for a in 1..12 { for b in a + 1..13 { assert_ne!(print(a), print(b), "levels {a} and {b} fly the same flag"); } }
    for l in 0..13u32 { flag(l, 20.0 + (l % 5) as f32 * 325.0, 40.0 + (l / 5) as f32 * 215.0, 110.0, 0.93, l as f32, &format!("{l} {}", flag_of(l).0)); }
    for (i, (v, wet)) in [(0.5, 0.0), (2.0, 0.0), (4.0, 0.0), (4.0, 1.0), (9.0, 0.0)].into_iter().enumerate() {
        flag(8, 20.0 + i as f32 * 325.0, 690.0, 110.0, lift(v, wet, &fl), 1.3, &format!("{v} m/s{}", if wet > 0.0 { ", rain" } else { "" }));
    }
    for (k, on) in [false, true].into_iter().enumerate() {
        let x0 = 20.0 + k as f32 * 800.0;
        let board = [Vec2::new(230.0, 70.0), Vec2::new(520.0, 50.0), Vec2::new(520.0, 150.0), Vec2::new(230.0, 160.0)];
        write!(s, "<text x='{x0}' y='915'>{}</text>", if on { "quiet zone on" } else { "as today: tone runs into the sign" }).unwrap();
        for j in 0..29 { for i in 0..95 {
            let p = Vec2::new(i as f32 * 8.0 + 4.0 * (j % 2) as f32, j as f32 * 8.0);
            let man = (p.x - 270.0).abs() < 26.0 && p.y > 90.0;
            let q = if on { quiet(board_dist(p, &board), 34.0, man, &sl) } else { 1.0 };
            let inside = board_dist(p, &board) < 0.0 && !man;
            if q > 0.02 && !(inside && on) { write!(s, "<circle cx='{:.0}' cy='{:.0}' r='{:.1}' fill='#333'/>", x0 + p.x, 925.0 + p.y, 3.0 * q.sqrt()).unwrap(); }
        } }
        write!(s, "<path d='M{} 995L{} 975V1075L{} 1085z' fill='{}' fill-opacity='{}' stroke='#111' stroke-width='4'/><text x='{}' y='1042' font-size='44' font-weight='bold' transform='rotate(-3 {} 1030)'>HAFEN 7</text><rect x='{}' y='1015' width='52' height='140' fill='#666' fill-opacity='.6' stroke='#111' stroke-width='4'/>", x0 + 230.0, x0 + 520.0, x0 + 230.0, "#fffbe8", if on { 1.0 } else { 0.55 }, x0 + 305.0, x0 + 380.0, x0 + 244.0).unwrap();
    }
    s.push_str("</svg>");
    std::fs::write(format!("{out}/flags_signs.svg"), &s).unwrap();
    println!("flags_signs.svg {} KB", s.len() / 1024);

    if let Some(dir) = std::env::args().nth(1) {
        for l in 0..13 {
            let at = place_of(l);
            let raw: Vec<u8> = (0..880 * 880).map(|i| (drawn(&at, (i % 880) as f32 * 0.05, (i / 880) as f32 * 0.05, 0.03, &law) * 255.0) as u8).collect();
            std::fs::write(format!("{dir}/{l}.raw"), raw).unwrap();
        }
    }
}
