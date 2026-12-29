//! Sheet of the FIRE laws: `cargo run -p co_law --example fire_sheet` -> artifacts/wave7/fire/fire_sheet.svg
use co_law::fire::*;
use glam::Vec2;
use std::fmt::Write;

const INK: &str = "#1a1613";
struct Sheet(String);

impl Sheet {
    fn text(&mut self, x: f32, y: f32, size: f32, s: &str) {
        let _ = write!(self.0, "<text x='{x:.0}' y='{y:.0}' font-size='{size}' font-family='Helvetica' fill='{INK}'>{s}</text>");
    }
    fn circle(&mut self, c: Vec2, r: f32, style: &str) {
        let _ = write!(self.0, "<circle cx='{:.1}' cy='{:.1}' r='{:.2}' {style}/>", c.x, c.y, r.max(0.0));
    }
    fn line(&mut self, a: Vec2, b: Vec2, w: f32, col: &str) {
        let _ = write!(self.0, "<line x1='{:.1}' y1='{:.1}' x2='{:.1}' y2='{:.1}' stroke='{col}' stroke-width='{w:.2}' stroke-linecap='round'/>", a.x, a.y, b.x, b.y);
    }
    fn poly(&mut self, pts: &[Vec2], style: &str) {
        let p: String = pts.iter().map(|p| format!("{:.1},{:.1} ", p.x, p.y)).collect();
        let _ = write!(self.0, "<polygon points='{p}' {style}/>");
    }
    /// Pool seen from above, centre at `o`, `k` px per metre. `shade` gives a tone for a place on the oil.
    fn pool(&mut self, q: &Pool, o: Vec2, k: f32, shade: impl Fn(Vec2) -> &'static str) {
        let (lo, hi) = q.bounds();
        let px = 2.0;
        let (nx, ny) = (((hi.x - lo.x) * k / px) as i32, ((hi.y - lo.y) * k / px) as i32);
        for j in 0..ny {
            let (mut from, mut tone) = (0, "");
            for i in 0..=nx {
                let p = lo + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * px / k;
                let d = q.sdf(p);
                let t = if i == nx || d > 0.0 { "" } else if d > -2.2 / k { "#000" } else { shade(p) };
                if t != tone {
                    if !tone.is_empty() {
                        let a = o + lo * k + Vec2::new(from as f32, j as f32) * px;
                        let _ = write!(self.0, "<rect x='{:.1}' y='{:.1}' width='{:.1}' height='{:.1}' fill='{tone}'/>", a.x, a.y, (i - from) as f32 * px, px + 0.3);
                    }
                    (from, tone) = (i, t);
                }
            }
        }
    }
    /// Fire seen from the side: x right, height up; `o` = the ground under (0, 0).
    #[allow(clippy::too_many_arguments)]
    fn fire(&mut self, b: &Blaze, area: f32, t: f32, wind: Vec2, air_c: f32, o: Vec2, k: f32) -> f32 {
        let (law, air) = (FlameLaw::default(), AirLaw::default());
        let at = |x: f32, y: f32| o + Vec2::new(x, -y) * k;
        let mut ts = b.tongues(Blaze::spacing(area, &law), t, wind, &law);
        ts.sort_by(|a, b| a.root.y.total_cmp(&b.root.y));
        let life = Plume::Fire.start().3 * amount(air_c, &air);
        for (n, f) in ts.iter().enumerate().filter(|(n, f)| n % 3 == 0 && f.height > 0.6) {
            let mut age = (t + f.seed) % 0.7;
            while age < life {
                let q = f.spine(1.0, t, &law) + plume_at(Plume::Fire, air_c, wind, age, f.seed, &air);
                let r = puff_radius(Plume::Fire, q.y - f.height, &air) * 0.6;
                let _ = n;
                self.circle(at(q.x, q.y), r * k, &format!("fill='#241f22' fill-opacity='{:.2}'", 0.5 * smoke_dark(Plume::Fire, air_c, age, &air)));
                age += 0.7;
            }
        }
        for (scale, col) in [(1.0, "#e2571e"), (0.55, "#ffd23e")] {
            for f in &ts {
                let side = |sign: f32| (0..=14).map(move |i| i as f32 / 14.0).map(move |s| {
                    let p = f.spine(s, t, &FlameLaw::default());
                    at(p.x + sign * scale * f.half_width(s), p.y * if scale < 1.0 { 0.7 } else { 1.0 })
                });
                let mut pts: Vec<Vec2> = side(-1.0).collect();
                pts.extend(side(1.0).rev());
                self.poly(&pts, &format!("fill='{col}' stroke='{INK}' stroke-width='{}'", if scale < 1.0 { 0.0 } else { 1.2 }));
            }
        }
        // Without the flicker, on a fine grid: the law, not the luck of the moment.
        (0..8000).map(|i| b.height(Vec2::new((i % 200) as f32 * 0.05 - 5.0, (i / 200) as f32 * 0.1 - 2.0), &law)).fold(0.0, f32::max)
    }
}

fn main() {
    let (oil, flame, air) = (OilLaw::default(), FlameLaw::default(), AirLaw::default());
    let mut s = Sheet(format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1600 1960'><rect width='1600' height='1960' fill='#f3ead6'/>"));
    // 1. The leak from the side.
    let leak = Leak::new(0.7, 12.0, &oil);
    s.text(20.0, 30.0, 20.0, &format!("F1 LEAK: 12 mm hole, {:.0} L above it, first flow {:.2} L/s, dry after {:.0} s. Side view, 1 m = 110 px", leak.litres, leak.q0, leak.dry_s));
    for (i, share) in [0.0f32, 0.25, 0.5, 0.75, 0.93, 0.99].into_iter().enumerate() {
        let (t, k, x) = (share * leak.dry_s, 110.0, 40.0 + 260.0 * i as f32);
        let (floor, fall) = (215.0, 1.0);
        s.0 += &format!("<rect x='{x}' y='{}' width='64' height='94' fill='#c8862a' stroke='{INK}' stroke-width='3'/>", floor - fall * k - 74.0);
        let full = 1.0 - leak.spilled(t) / leak.litres;
        s.0 += &format!("<rect x='{x}' y='{}' width='64' height='{}' fill='#3b2a22'/>", floor - fall * k - 66.0 * full, 66.0 * full);
        let at = |tau: f32, down0: f32| { let a = leak.arc(t, tau); Vec2::new(x + 64.0 + a.x * k, floor - fall * k + (a.y + down0) * k) };
        let thread = leak.thread_len(t, &oil).min(fall);
        let mut last = at(0.0, 0.0);
        for n in 1..=16 {
            let down = thread * n as f32 / 16.0;
            let p = at((2.0 * down / 9.81).sqrt(), 0.0);
            s.line(last, p, (12.0 * 0.11 * leak.thin(t, down)).max(1.0), INK);
            last = p;
        }
        // Drops in the air now: every drop that let go less than one fall ago.
        let now = leak.drops(t, &oil) as u32;
        for n in now.saturating_sub(8)..now {
            let Some(t0) = leak.drop_time(n, &oil) else { continue };
            let tau = (2.0 * thread / 9.81).sqrt() + (t - t0).max(0.0);
            if leak.arc(t, tau).y < fall { s.circle(at(tau, 0.0), leak.drop_radius(t, &oil) * k, &format!("fill='{INK}'")); }
        }
        s.line(Vec2::new(x - 20.0, floor), Vec2::new(x + 220.0, floor), 2.0, INK);
        s.text(x, floor + 20.0, 14.0, &format!("{t:.0} s: {:.2} L/s, thread {:.2} m", leak.flow(t), leak.thread_len(t, &oil)));
    }
    // 2. Two leaks run together, from above.
    s.text(20.0, 275.0, 20.0, "F2 F3 POOL: two leaks 3.6 m apart run together. Black = oil, white rings = ripples of three drops, orange = the hidden circles. 1 m = 42 px");
    let drops = [(Vec2::new(-1.8, 0.0), 0.0f32), (Vec2::new(1.8, 0.0), 0.35), (Vec2::new(-1.2, 0.9), 0.7)];
    for (i, l) in [6.0f32, 40.0, 90.0, 140.0, 200.0].into_iter().enumerate() {
        let spills = [Spill { at: Vec2::new(-1.8, 0.0), litres: l, age: l / 8.0, seed: 4 }, Spill { at: Vec2::new(1.8, 0.0), litres: 0.7 * l, age: l / 8.0, seed: 9 }];
        let o = Vec2::new(165.0 + 315.0 * i as f32, 415.0);
        let ps = pools(&spills, &oil);
        for q in &ps {
            s.pool(q, o, 42.0, |p| {
                let h: f32 = drops.iter().map(|d| ripple(p.distance(d.0), 0.25 + d.1, q.depth(d.0), q.depth(p), &oil)).sum();
                if h > 0.10 { "#d9d2c0" } else if h < -0.10 { "#000" } else { "#33261f" }
            });
            for c in &q.circles {
                s.circle(o + c.at * 42.0, c.r * 42.0, "fill='none' stroke='#f08a24' stroke-width='1' stroke-dasharray='3 3'");
            }
        }
        s.text(o.x - 130.0, 555.0, 14.0, &format!("{l:.0} + {:.0} L: {} outline(s), {:.1} m2", 0.7 * l, ps.len(), ps.iter().map(|q| q.area).sum::<f32>()));
    }
    // 3. Fire over time on one 200 L pool, lit at its left rim.
    s.text(20.0, 600.0, 20.0, "F4 F5 FLAMES: 200 L pool lit at its left rim, no wind, 13 C. The front runs, then the oil is used up. 1 m = 38 px");
    let one = |litres: f32, x: f32, seed: i32| Spill { at: Vec2::new(x, 0.0), litres, age: 30.0, seed };
    for (i, t) in [0.6f32, 2.5, 7.0, 12.0, 18.0, 19.8].into_iter().enumerate() {
        let ps = pools(&[one(200.0 * burn_share(t, &flame), 0.0, 4)], &oil);
        let fronts = [(Vec2::new(-2.3, 0.0), (2.0 * t / std::f32::consts::PI).sqrt() * 1.6)];
        let o = Vec2::new(130.0 + 262.0 * i as f32, 960.0);
        let h = s.fire(&Blaze { pools: &ps, fronts: &fronts }, 19.6, t, Vec2::ZERO, 13.0, o, 38.0);
        s.line(o - Vec2::X * 115.0, o + Vec2::X * 115.0, 2.0, INK);
        s.text(o.x - 110.0, 982.0, 14.0, &format!("{t:.1} s: tallest {h:.1} m"));
    }
    // 4. Merging and wind.
    s.text(20.0, 1025.0, 20.0, "F4 MERGING AND WIND: one 90 L fire; two 6 m apart; the same two 3 m apart; the last in a 6 m/s wind. 1 m = 34 px");
    for (i, (gap, wind)) in [(0.0f32, 0.0f32), (6.0, 0.0), (3.0, 0.0), (3.0, 6.0)].into_iter().enumerate() {
        let list = if gap == 0.0 { vec![one(90.0, 0.0, 4)] } else { vec![one(90.0, -gap / 2.0, 4), one(90.0, gap / 2.0, 9)] };
        let ps = pools(&list, &oil);
        let o = Vec2::new([130.0, 470.0, 800.0, 1090.0][i], 1330.0);
        let h = s.fire(&Blaze { pools: &ps, fronts: &[(Vec2::ZERO, 50.0)] }, 18.0, 7.0, Vec2::X * wind, 13.0, o, 34.0);
        s.line(o - Vec2::X * 125.0, o + Vec2::X * 150.0, 2.0, INK);
        s.text(o.x - 110.0, 1352.0, 14.0, &format!("{} outline(s): tallest {h:.1} m", ps.len()));
    }
    // 5. Air.
    s.text(20.0, 1395.0, 20.0, "F6 AIR: fire smoke (13 px/m, whole life), gun smoke and breath (130 px/m, 1 s). Wind 1.5 m/s for the fire, 0.4 for the others");
    for (i, (name, c)) in [("Werfen", -9.0f32), ("East Berlin", 4.0), ("Marseille", 13.0), ("Costa Sombra", 27.0)].into_iter().enumerate() {
        let x = 60.0 + 390.0 * i as f32;
        for (what, dx, k, hidden) in [(Plume::Fire, 0.0, 13.0, 1.0), (Plume::Gun, 170.0, 130.0, 1.0), (Plume::Breath, 270.0, 130.0, breath_visible(c, 0.0, &air))] {
            let until = if what == Plume::Fire { what.start().3 * amount(c, &air) } else { 1.0 };
            for n in 0..=16 {
                let age = until * n as f32 / 16.0;
                let q = plume_at(what, c, Vec2::X * 1.5 * if what == Plume::Fire { 1.0 } else { 0.25 }, age, 0.2, &air);
                let ink = if what == Plume::Breath { 0.8 * hidden } else { 0.15 + 0.8 * smoke_dark(what, c, age, &air) };
                let fill = if what == Plume::Breath { "#ffffff" } else { "#4a4348" };
                let r = puff_radius(what, q.y, &air) * k * 0.8;
                s.circle(Vec2::new(x + dx + q.x * k, 1640.0 - q.y * k), r, &format!("fill='{fill}' fill-opacity='{:.2}' stroke='{INK}' stroke-opacity='{:.2}' stroke-width='1'", ink * 0.8, ink * 0.6));
            }
        }
        s.text(x - 40.0, 1665.0, 11.5, &format!("{name} {c:.0} C: fire {:.1}, gun {:.2}, breath {:.2} m/s, breath seen {:.2}", rise_speed(Plume::Fire, c, 0.0, &air), rise_speed(Plume::Gun, c, 0.0, &air), rise_speed(Plume::Breath, c, 0.0, &air), breath_visible(c, 0.0, &air)));
    }
    // 6. The ball for BOOM.
    s.text(20.0, 1705.0, 20.0, "D6 FIREBALL: blast radius 6 m (dashed), ball radius, climb and heat (colour) over time. 1 m = 15 px");
    for (i, t) in [0.03f32, 0.08, 0.16, 0.35, 0.7, 1.1, 1.5].into_iter().enumerate() {
        let o = Vec2::new(115.0 + 225.0 * i as f32, 1850.0);
        let (r, h) = (fireball_radius(t, 6.0, &flame), fireball_heat(t, &flame));
        s.circle(o, 90.0, &format!("fill='none' stroke='{INK}' stroke-dasharray='5 5'"));
        let up = Vec2::Y * fireball_lift(t, 6.0, &flame) * 15.0;
        s.circle(o - up, r * 15.0, &format!("fill='rgb({:.0},{:.0},{:.0})' stroke='{INK}' stroke-width='2'", 60.0 + 190.0 * h, 50.0 + 90.0 * h, 50.0 - 20.0 * h));
        s.text(o.x - 85.0, 1955.0, 14.0, &format!("{t:.2} s: {r:.2} m, heat {h:.2}"));
    }
    s.0 += "</svg>";
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/fire");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/fire_sheet.svg"), &s.0).unwrap();
    println!("{dir}/fire_sheet.svg {} kB", s.0.len() / 1024);
    // Cost of the outline: three 200 L spills in one pool, built 20 times, in this (slow) build.
    let three: Vec<Spill> = (0..3).map(|i| one(200.0, 3.0 * i as f32, i)).collect();
    let t0 = std::time::Instant::now();
    (0..20).for_each(|_| { std::hint::black_box(pools(&three, &oil)); });
    println!("three spills, one outline: {:.1} ms unoptimised", t0.elapsed().as_secs_f64() * 50.0);
}
