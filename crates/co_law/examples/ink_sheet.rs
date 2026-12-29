//! `cargo run -p co_law --example ink_sheet`: three SVG sheets in artifacts/wave7/ink/ and the numbers of the night-sky fault.
use co_law::ink::*;
use glam::{Vec2, Vec3};

const OUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/ink/");

fn b64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}
/// 16 greys, `f(x, y)` = 0 black .. 1 white, as a BMP inside the SVG.
fn picture(x0: f32, y0: f32, w: usize, h: usize, label: &str, dark: [u8; 3], light: [u8; 3], f: impl Fn(f32, f32) -> f32) -> String {
    let row = w.div_ceil(8) * 4;
    let mut b = vec![];
    b.extend(b"BM");
    for v in [(118 + row * h) as u32, 0, 118, 40, w as u32, h as u32, 1 | 4 << 16, 0, (row * h) as u32, 2835, 2835, 16, 0] {
        b.extend(v.to_le_bytes());
    }
    for i in 0..16 {
        let m = |k: usize| (dark[k] as f32 + (light[k] as f32 - dark[k] as f32) * i as f32 / 15.0) as u8;
        b.extend([m(2), m(1), m(0), 0]);
    }
    for y in (0..h).rev() {
        let mut line = vec![0u8; row];
        for x in 0..w {
            let v = (f(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0) * 15.0 + 0.5) as u8;
            line[x / 2] |= v << (4 * (1 - x % 2));
        }
        b.extend(line);
    }
    format!("<image x='{x0}' y='{y0}' width='{w}' height='{h}' href='data:image/bmp;base64,{}'/>\n<text x='{x0}' y='{}'>{label}</text>\n", b64(&b), y0 - 6.0)
}
fn save(name: &str, w: f32, h: f32, body: &str) {
    let m = w.max(h); // square, or qlmanage cuts it
    let s = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{m}' height='{m}' viewBox='0 0 {m} {m}' font-family='Helvetica' font-size='15'><rect width='{w}' height='{h}' fill='#f4ecd8'/>\n{body}</svg>");
    std::fs::create_dir_all(OUT).unwrap();
    std::fs::write(format!("{OUT}{name}.svg"), &s).unwrap();
    println!("{name}.svg {} kB", s.len() / 1024);
}
const NIGHT: ([u8; 3], [u8; 3]) = ([14, 22, 52], [255, 250, 230]);
const PAGE: ([u8; 3], [u8; 3]) = ([22, 20, 26], [244, 236, 216]);

/// How the shipped grid lies on the page at `dir`: (lean in degrees, long / short axis of a star).
fn shape_of_old_star(dir: Vec3) -> (f32, f32) {
    let l = Lens::look(dir, 52.0, 1800.0);
    let q = |x: f32, y: f32| old_star_coords(l.ray(Vec2::new(x, y)), l.focal(), 1.0) * 26.0;
    let (c, e) = (q(0.0, 0.0), 4.0);
    let (a, b) = ((q(e, 0.0) - c) / e, (q(0.0, e) - c) / e);
    // singular values of the 2 x 2 step matrix: a disc in the grid is an ellipse on the page
    let (s, d) = ((a.length_squared() + b.length_squared()) * 0.5, (a.x * b.y - a.y * b.x).abs());
    let r = (s * s - d * d).max(0.0).sqrt();
    ((-b.x).atan2(1.0).to_degrees(), ((s + r) / (s - r).max(1e-9)).sqrt())
}

fn numbers(law: &SkyLaw) {
    println!("OLD FORMULA, straight north (-Z), 1 px left and right of the plane x = 0, lens 52 deg, 1800 rows");
    println!("  elevation  cell left / right    lean left / right   star length : width");
    for el in [5.0f32, 15.0, 25.0, 35.0, 50.0] {
        let (s, c) = el.to_radians().sin_cos();
        let l = Lens::look(Vec3::new(0.0, s, -c), 52.0, 1800.0);
        let at = |x| l.ray(Vec2::new(x, 0.0));
        let q = |x| old_star_coords(at(x), l.focal(), 1.0);
        let (a, b) = (shape_of_old_star(at(-6.0)), shape_of_old_star(at(6.0)));
        println!("  {el:>4} deg   {:>7.1} / {:>6.1}   {:>6.1} / {:>5.1} deg   {:.2} : 1", q(-1.0).x, q(1.0).x, a.0, b.0, a.1);
    }
    println!("ZOOM: of the stars seen at the hip (52 deg), share still lit at the same place in the sky");
    let hip: Vec<Vec3> = (0..200_000).filter_map(|i| {
        let (y, a) = (0.1 + 0.8 * (i as f32 + 0.5) / 200_000.0, i as f32 * 2.399963);
        let d = Vec3::new(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt());
        Some(d).filter(|d| old_star(*d, &Lens::look(*d, 52.0, 1800.0), law) > 0.99)
    }).collect();
    let new: Vec<Vec3> = (0..6 * 9216).filter_map(|i| star_of(((i / 9216) % 6, i / 96 % 96, i % 96), law, |_| 1.0)).map(|s| s.dir).collect();
    for fov in [51.5f32, 51.0, 50.0, 44.0, 37.0, 16.0] {
        let share = |v: &Vec<Vec3>, f: &dyn Fn(Vec3, &Lens) -> f32| 100.0 * v.iter().filter(|d| f(**d, &Lens::look(**d, fov, 1800.0)) > 0.5).count() as f32 / v.len() as f32;
        println!("  {fov:>4} deg   shipped {:>5.1} %   new {:>5.1} %", share(&hip, &|d, l| old_star(d, l, law)), share(&new, &|d, l| star_light(d, l, law, |_| 1.0)));
    }
    // CPU time of both ports: a hint of the order of cost, NOT a GPU number
    let lens = Lens::look(Vec3::new(0.0, 0.4, -1.0), 52.0, 1800.0);
    let time = |f: &dyn Fn(Vec3) -> f32| {
        (0..5).map(|_| { let t = std::time::Instant::now(); let mut s = 0.0; for i in 0..400_000 { s += f(lens.ray(Vec2::new((i % 1600) as f32 - 800.0, (i / 1600) as f32 * 4.0))); } std::hint::black_box(s); t.elapsed().as_secs_f64() * 1e9 / 4e5 }).fold(f64::MAX, f64::min)
    };
    // the WGSL leaves after the hash for most pixels; the port does not, so the same test stands in front of it here
    let early = |d: Vec3| { let (f, x, y) = star_cell(d); if (pcg3(x, y, f)[0] & 0xffff) as f32 / 65536.0 > law.density * 1.34 { 0.0 } else { star_light(d, &lens, law, |_| 1.0) } };
    println!("CPU ns per pixel (this build, best of 5): shipped {:.0}, new {:.0}, new with the early exit {:.0}", time(&|d| old_star(d, &lens, law)), time(&|d| star_light(d, &lens, law, |_| 1.0)), time(&early));
}

fn sky_fault(law: &SkyLaw) {
    let mut s = String::new();
    let north = Vec3::new(0.0, 0.5, -0.866);
    for (i, (fov, new)) in [(52.0, false), (52.0, true), (37.0, false), (37.0, true)].into_iter().enumerate() {
        let l = Lens::look(north, fov, 1080.0);
        let label = format!("{}, straight north, lens {fov} deg, middle of a 1080 page, stars drawn x2", if new { "NEW" } else { "SHIPPED" });
        let big = SkyLaw { star_px: if new { 2.3 } else { 3.6 }, ..law.clone() };
        s += &picture(20.0 + 700.0 * (i % 2) as f32, 40.0 + 420.0 * (i / 2) as f32, 680, 380, &label, NIGHT.0, NIGHT.1, |x, y| {
            let d = l.ray(Vec2::new(x - 340.0, 190.0 - y));
            if new { star_light(d, &l, &big, |_| 1.0) } else { old_star(d, &l, &big) }
        });
    }
    save("ink_sky_fault", 1420.0, 850.0, &s);
}

fn skies() {
    let mut s = String::new();
    let list = [
        (SkyStyle::Constellations, 47.5, 4.0, "Constellations: 47.5 N, winter night, looking south"),
        (SkyStyle::Milky, 43.7, 19.0, "Milky: 43.7 N, summer night, looking south"),
        (SkyStyle::Brush, 52.5, 22.0, "Brush"),
        (SkyStyle::Engraving, 34.0, 19.0, "Engraving"),
        (SkyStyle::Trails, -49.4, 14.0, "Trails: 49.4 S, looking south to the pole"),
        (SkyStyle::Wash, 43.7, 21.0, "Wash"),
        (SkyStyle::Constellations, 47.5, 4.0, "Constellations, same hour, looking north"),
        (SkyStyle::Dots, 47.5, 4.0, "Dots: today's sky with the fault removed"),
    ];
    for (i, (style, lat, lst, label)) in list.into_iter().enumerate() {
        let z = if i == 6 || i == 7 { -1.0 } else { 1.0 };
        let l = Lens::look(Vec3::new(0.0, 0.62, z), 60.0, 900.0);
        let law = SkyLaw { star_px: 2.3, line_px: 3.0, ..SkyLaw::default() };
        let sky = Sky { style, lat_deg: lat, lst_h: lst };
        s += &picture(20.0 + 660.0 * (i % 2) as f32, 40.0 + 400.0 * (i / 2) as f32, 640, 360, label, NIGHT.0, NIGHT.1, |x, y| {
            let mut v = 0.0;
            for k in 0..4 {
                let p = Vec2::new((x - 320.0) * 2.5 + (k % 2) as f32 - 0.5, (180.0 - y) * 2.5 + (k / 2) as f32 - 0.5);
                let d = l.ray(p);
                let (light, ink) = sky_ink(&sky, d, &l, &law);
                v += 0.25 * ((0.30 - 0.16 * d.y) * (1.0 - ink) + light);
            }
            v
        });
    }
    save("ink_skies", 1340.0, 1640.0, &s);
}

fn circle(p: Vec2, c: Vec2, r: f32) -> f32 {
    (p - c).length() - r
}
fn boxy(p: Vec2, c: Vec2, h: Vec2) -> f32 {
    let q = (p - c).abs() - h;
    q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
}
fn man(p: Vec2, c: Vec2) -> f32 {
    circle(p, c - Vec2::new(0.0, 38.0), 9.0).min(boxy(p, c - Vec2::new(0.0, 12.0), Vec2::new(10.0, 12.0)) - 3.0)
        .min(boxy(p, c + Vec2::new(-6.0, 22.0), Vec2::new(3.0, 20.0))).min(boxy(p, c + Vec2::new(7.0, 22.0), Vec2::new(3.0, 20.0)))
}

fn shapes() {
    let law = InkLaw::default();
    let mut s = String::new();
    // 1 operators
    for (i, op) in [Op::Or, Op::And, Op::Not, Op::Xor, Op::Nor].into_iter().enumerate() {
        for (j, k) in [0.0, 24.0].into_iter().enumerate() {
            s += &picture(20.0 + 250.0 * i as f32, 40.0 + 150.0 * j as f32, 235, 120, &format!("{op:?}, smooth {k}"), PAGE.0, PAGE.1, |x, y| {
                let p = Vec2::new(x, y);
                1.0 - fill(combine(op, circle(p, Vec2::new(90.0, 60.0), 45.0), boxy(p, Vec2::new(145.0, 62.0), Vec2::new(45.0, 30.0)), k))
            });
        }
    }
    // 2 material x ink
    for (i, surf) in Surface::ALL.into_iter().enumerate() {
        for (j, ink) in Ink::ALL.into_iter().enumerate() {
            s += &picture(20.0 + 208.0 * i as f32, 350.0 + 205.0 * j as f32, 200, 175, &format!("{surf:?} / {ink:?}"), PAGE.0, PAGE.1, |x, y| {
                let p = Vec2::new(x, y);
                // cast shadow of a post from the left, form shadow of a ball, highlight, mirrored post, a man in front
                let ball = circle(p, Vec2::new(62.0, 72.0), 44.0);
                let q = Shapes {
                    cast: boxy(p - Vec2::new(0.0, 0.35 * x), Vec2::new(90.0, 40.0), Vec2::new(110.0, 13.0)),
                    form: combine(Op::Not, ball, circle(p, Vec2::new(46.0, 58.0), 42.0), 0.0),
                    light: circle(p, Vec2::new(52.0, 60.0), 13.0).min(boxy(p, Vec2::new(105.0, 78.0), Vec2::new(5.0, 26.0))),
                    refl: reflection(boxy(p, Vec2::new(112.0, 130.0), Vec2::new(13.0, 45.0)), y - 90.0, &law),
                };
                let page = ink_at(surf, ink, &q, p, x * 0.02, 5.0, 1.0, &law);
                let page = page.max(fill(ball.abs() - 0.7));
                let d = man(p, Vec2::new(162.0, 118.0));
                let (ts, bs) = print_shapes(surf, ink, &q, &law);
                // mean ink behind him, never the pattern
                let behind = if fill(bs) > 0.5 { 1.0 } else if surf == Surface::Glass { 0.18 } else if fill(ts) > 0.5 { 0.45 } else { 0.1 };
                let inside = 0.85;
                1.0 - outline_guard(if d < 0.0 { inside } else { page }, inside, behind, d, &law)
            });
        }
    }
    // 3 border along the throw, 4 pools on the ground and on a wall
    let big = InkLaw { line_px: 6.0, ..law };
    s += &picture(20.0, 1190.0, 620, 120, "Border: 0 m to 6 m from the caster, dry 0.7 (line x2.3)", PAGE.0, PAGE.1, |x, y| {
        let (w, dry) = border_width_px(x / 100.0, 3.0, &big);
        1.0 - dry_brush(y - 60.0 - 14.0 * (x / 90.0).sin(), x, w, dry).max(if y > 60.0 + 14.0 * (x / 90.0).sin() { tone(Ink::Engraving, Vec2::new(x, y), 0.4, &big) } else { 0.0 })
    });
    let ll = LampLaw::default();
    let rings = |v: f32| [0.12, 0.55, 0.8, 1.0][(v * 3.99) as usize];
    for (i, shade) in [Shade::Dish, Shade::Box, Shade::Lantern].into_iter().enumerate() {
        let lamp = Lamp { shade, mast: Vec2::new(-0.9, 0.0), mast_r: 0.09 };
        let x0 = 20.0 + 420.0 * i as f32;
        s += &picture(x0, 1350.0, 200, 220, &format!("{shade:?}, from above, 5 m"), PAGE.0, [255, 205, 110], |x, y| rings(lamp_pool(Vec3::new((x - 100.0) / 10.0, -5.0, (y - 110.0) / 10.0), &lamp, &ll)));
        s += &picture(x0 + 205.0, 1350.0, 200, 220, "wall 2 m behind", PAGE.0, [255, 205, 110], |x, y| rings(lamp_pool(Vec3::new((x - 100.0) / 20.0, (40.0 - y) / 30.0, 2.0), &lamp, &ll)));
        s += &format!("<circle cx='{}' cy='1390' r='4' fill='red'/>\n", x0 + 305.0);
    }
    save("ink_shapes", 1280.0, 1590.0, &s);
}

/// `ink_sheet dump`: directions and the new star's value, to compare the WGSL text with this port.
fn dump(law: &SkyLaw) {
    let l = Lens::look(Vec3::new(0.3, 0.7, -1.0), 52.0, 1800.0);
    for i in 0..60_000u32 {
        let p = Vec2::new((i.wrapping_mul(2654435761) >> 16) as f32 % 3200.0 - 1600.0, (i.wrapping_mul(40503) % 65536) as f32 * 1800.0 / 65536.0 - 900.0);
        // half of the samples on stars, or nearly all values would be 0
        let p = if i % 2 == 0 { p } else { star_of(star_cell(l.ray(p)), law, |_| 1.0).and_then(|s| l.px(s.dir)).map_or(p, |c| c + Vec2::new((i % 7) as f32 - 3.0, (i % 5) as f32 - 2.0) * 0.6) };
        println!("{} {} {}", p.x, p.y, star_light(l.ray(p), &l, law, |_| 1.0));
    }
}

/// `ink_sheet fire`: INK's review of FIRE, attempts to break its bounds.
fn review_fire() {
    use co_law::{fire::*, param::sweep};
    let area = |q: &Pool| { let (lo, hi) = q.bounds(); let s = (hi - lo + 0.4) / 301.0; (0..301 * 301).filter(|i| q.sdf(lo - 0.2 + s * Vec2::new((i % 301) as f32, (i / 301) as f32)) < 0.0).count() as f32 * s.x * s.y };
    let sp = |x: f32, y: f32, l: f32, age: f32, seed| Spill { at: Vec2::new(x, y), litres: l, age, seed };
    let sets: [(&str, Vec<Spill>); 5] = [
        ("chain of 6", (0..6).map(|i| sp(i as f32 * 3.5, 0.0, 120.0, 4.0, i)).collect()),
        ("two holes, one place", vec![sp(0.0, 0.0, 100.0, 3.0, 1), sp(0.0, 0.0, 100.0, 3.0, 1)]),
        ("huge beside tiny", vec![sp(0.0, 0.0, 5000.0, 3.0, 1), sp(14.0, 0.0, 0.5, 3.0, 2)]),
        ("ring of 8", (0..8).map(|i| { let a = Vec2::from_angle(i as f32 * 0.785) * 5.0; sp(a.x, a.y, 90.0, 5.0, i) }).collect()),
        ("far from origin", vec![sp(900.0, -900.0, 200.0, 5.0, 3)]),
    ];
    for (name, set) in &sets {
        let mut worst = (0.0f32, String::new());
        sweep::<OilLaw>(|law, who| for q in pools(set, law) { let e = (area(&q) / q.area - 1.0).abs(); if e > worst.0 { worst = (e, who.to_string()); } });
        println!("FIRE area error, {name}: worst {:.1} % at {}", worst.0 * 100.0, worst.1);
    }
    for fill_m in [0.02, 0.05, 0.10, 0.30] { let law = OilLaw { fill_m, ..OilLaw::default() }; for (n, set) in [("two holes, one seed", &sets[1].1), ("two holes, two seeds", &vec![sp(0.0, 0.0, 100.0, 3.0, 1), sp(0.0, 0.0, 100.0, 3.0, 2)]), ("one hole", &vec![sp(0.0, 0.0, 200.0, 3.0, 1)])] { let q = &pools(set, &law)[0]; let big = { let (lo, hi) = q.bounds(); let s = (hi - lo + 0.4) / 1201.0; (0..1201 * 1201).filter(|i| q.sdf(lo - 0.2 + s * Vec2::new((i % 1201) as f32, (i / 1201) as f32)) < 0.0).count() as f32 * s.x * s.y }; println!("FIRE {n}, fill_m {fill_m}: wants {:.2} m2, covers {:.2} (grid 301), {:.2} (grid 1201), level {:.3}, bounds {:?}", q.area, area(q), big, q.level, q.bounds()); } }
    let law = OilLaw::default();
    // rim along 72 rays, 60 frames a second while a drum pours: does it shiver?
    let leak = Leak::new(0.7, 9.0, &law);
    let rim = |t: f32| -> Vec<f32> { let q = pools(&[sp(0.0, 0.0, leak.spilled(t), t, 1)], &law); (0..72).map(|i| { let d = Vec2::from_angle(i as f32 * 0.0873); let (mut a, mut b) = (0.0, 6.0); for _ in 0..26 { let m = 0.5 * (a + b); if q.is_empty() || q[0].sdf(d * m) > 0.0 { b = m } else { a = m } } a }).collect() };
    let (mut back, mut step) = (0.0f32, 0.0f32);
    for f in 60..600 { let (p, a, n) = (rim((f - 1) as f32 / 60.0), rim(f as f32 / 60.0), rim((f + 1) as f32 / 60.0)); for i in 0..72 { back = back.max((n[i] - 2.0 * a[i] + p[i]).abs()); step = step.max((a[i] - p[i]).abs()); } }
    println!("FIRE rim, 1 s to 10 s: largest step {:.2} mm a frame, largest jerk {:.2} mm", step * 1e3, back * 1e3);
    let late = rim(leak.dry_s * 0.5); let later = rim(leak.dry_s * 0.5 + 1.0 / 60.0);
    println!("FIRE rim half way (t = {:.0} s): step {:.2} mm", leak.dry_s * 0.5, late.iter().zip(&later).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max) * 1e3);
    // order of the spills, tongues on a wide field, cost
    let (mut a, set) = (sets[3].1.clone(), &sets[3].1); a.reverse();
    let (p, q) = (pools(set, &law), pools(&a, &law));
    println!("FIRE order of spills: {} / {} pools, rim differs by {:.4} m", p.len(), q.len(), (0..200).map(|i| Vec2::from_angle(i as f32) * 5.0 * (i as f32 / 100.0)).map(|v| (p[0].sdf(v) - q[0].sdf(v)).abs()).fold(0.0, f32::max));
    let fl = FlameLaw::default();
    for (name, set) in &sets { let t0 = std::time::Instant::now(); let p = pools(set, &law); let us = t0.elapsed().as_micros(); let all: f32 = p.iter().map(|q| q.area).sum(); let n = Blaze { pools: &p, fronts: &[(set[0].at, 100.0)] }.tongues(Blaze::spacing(all, &fl), 1.0, Vec2::ZERO, &fl); println!("FIRE {name}: {} pools, {} tongues (MAX_TONGUES {MAX_TONGUES}), outline {us} us in this debug build", p.len(), n.len()); }
    let mut hi = 0.0f32;
    sweep::<OilLaw>(|law, _| for i in 0..4000 { let f = |k: i32| (i * k % 97) as f32 / 40.0; hi = hi.max(ripple(f(7), f(13), f(29), f(31), law).abs()); });
    println!("FIRE ripple, largest over the sweep: {hi:.3}");
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("fire") {
        return review_fire();
    }
    if std::env::args().nth(1).as_deref() == Some("dump") {
        return dump(&SkyLaw::default());
    }
    let law = SkyLaw::default();
    numbers(&law);
    sky_fault(&law);
    skies();
    shapes();
}
