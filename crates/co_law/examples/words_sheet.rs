//! Sheet of WORDS: `cargo run -p co_law --example words_sheet` -> artifacts/wave7/words/words_sheet.svg.
//! Letters are a stroke font made here (the game uses its own atlas): every stroke is projected through the real camera.
use co_law::fire::{fireball_heat, fireball_lift, fireball_radius, FlameLaw};
use co_law::words::*;
use glam::{Vec2, Vec3};
use std::fmt::Write;

const W: f32 = 480.0;
const H: f32 = 270.0;
const ASPECT: f32 = W / H;

/// Strokes of a letter in a 0.62 x 1 box: polylines.
fn strokes(c: char) -> Vec<Vec<(f32, f32)>> {
    let o = |x0: f32, x1: f32, y0: f32, y1: f32, a: f32, b: f32| -> Vec<(f32, f32)> {
        (0..=14).map(|i| (a + (b - a) * i as f32 / 14.0).to_radians()).map(|t| ((x0 + x1) * 0.5 + (x1 - x0) * 0.5 * t.cos(), (y0 + y1) * 0.5 + (y1 - y0) * 0.5 * t.sin())).collect()
    };
    let l = vec![(0.0, 0.0), (0.0, 1.0)];
    match c {
        'A' => vec![vec![(0.0, 0.0), (0.3, 1.0), (0.6, 0.0)], vec![(0.1, 0.33), (0.5, 0.33)]],
        'B' => vec![l, vec![(0.0, 1.0), (0.4, 1.0), (0.52, 0.88), (0.52, 0.65), (0.4, 0.53), (0.0, 0.53)], vec![(0.4, 0.53), (0.6, 0.4), (0.6, 0.14), (0.45, 0.0), (0.0, 0.0)]],
        'C' => vec![o(0.0, 0.62, 0.0, 1.0, 50.0, 310.0)],
        'D' => vec![vec![(0.0, 0.0), (0.0, 1.0), (0.35, 1.0), (0.6, 0.75), (0.6, 0.25), (0.35, 0.0), (0.0, 0.0)]],
        'F' => vec![vec![(0.0, 0.0), (0.0, 1.0), (0.55, 1.0)], vec![(0.0, 0.53), (0.42, 0.53)]],
        'G' => vec![o(0.0, 0.62, 0.0, 1.0, 50.0, 330.0), vec![(0.35, 0.42), (0.6, 0.42), (0.6, 0.1)]],
        'I' => vec![vec![(0.3, 0.0), (0.3, 1.0)]],
        'K' => vec![l, vec![(0.58, 1.0), (0.0, 0.42)], vec![(0.2, 0.6), (0.6, 0.0)]],
        'L' => vec![vec![(0.0, 1.0), (0.0, 0.0), (0.52, 0.0)]],
        'M' => vec![vec![(0.0, 0.0), (0.05, 1.0), (0.32, 0.35), (0.6, 1.0), (0.65, 0.0)]],
        'N' => vec![vec![(0.0, 0.0), (0.0, 1.0), (0.58, 0.0), (0.58, 1.0)]],
        'P' => vec![l, vec![(0.0, 1.0), (0.42, 1.0), (0.58, 0.85), (0.58, 0.6), (0.42, 0.45), (0.0, 0.45)]],
        'R' => vec![l, vec![(0.0, 1.0), (0.42, 1.0), (0.58, 0.85), (0.58, 0.6), (0.42, 0.48), (0.0, 0.48)], vec![(0.3, 0.48), (0.6, 0.0)]],
        'S' => vec![vec![(0.58, 0.88), (0.4, 1.0), (0.12, 1.0), (0.0, 0.85), (0.0, 0.65), (0.58, 0.38), (0.58, 0.15), (0.45, 0.0), (0.15, 0.0), (0.0, 0.12)]],
        'T' => vec![vec![(0.0, 1.0), (0.62, 1.0)], vec![(0.31, 1.0), (0.31, 0.0)]],
        'U' => vec![vec![(0.0, 1.0), (0.0, 0.2), (0.15, 0.0), (0.45, 0.0), (0.6, 0.2), (0.6, 1.0)]],
        'W' => vec![vec![(0.0, 1.0), (0.12, 0.0), (0.32, 0.7), (0.52, 0.0), (0.65, 1.0)]],
        'Z' => vec![vec![(0.0, 1.0), (0.6, 1.0), (0.0, 0.0), (0.6, 0.0)]],
        'H' => vec![l, vec![(0.6, 0.0), (0.6, 1.0)], vec![(0.0, 0.5), (0.6, 0.5)]],
        _ => vec![o(0.0, 0.62, 0.0, 1.0, 0.0, 360.0)],
    }
}

struct Panel<'a> {
    cam: Cam,
    o: Vec2,
    svg: &'a mut String,
}

impl Panel<'_> {
    fn px(&self, p: Vec3) -> Vec2 {
        let q = self.cam.page(p).unwrap_or(Vec2::splat(9.0));
        self.o + Vec2::new(W * 0.5 + q.x * H, H * 0.5 - q.y * H)
    }
    fn poly(&mut self, pts: &[Vec3], fill: &str, stroke: &str, w: f32) {
        let d: Vec<String> = pts.iter().map(|p| self.px(*p)).map(|p| format!("{:.1},{:.1}", p.x, p.y)).collect();
        let _ = write!(self.svg, "<polygon points='{}' fill='{fill}' stroke='{stroke}' stroke-width='{w}'/>", d.join(" "));
    }
    fn line(&mut self, a: Vec3, b: Vec3, c: &str) {
        self.poly(&[a, b], "none", c, 0.8);
    }
    /// A letter through a map from the letter box to the world; thickness is in the letter's own plane.
    fn glyph(&mut self, c: char, at: &dyn Fn(f32, f32) -> Vec3, fill: &dyn Fn(f32) -> String, ink: &str) {
        for (thick, inked) in [(0.150, true), (0.088, false)] {
            for s in strokes(c) {
                for w in s.windows(2) {
                    let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
                    let d = (b - a).normalize_or(Vec2::X);
                    let n = d.perp() * thick;
                    let (a, b) = (a - d * thick * 0.7, b + d * thick * 0.7);
                    let q = [a - n, b - n, b + n, a + n].map(|p| at(p.x / 0.62, p.y));
                    let f = if inked { ink.to_string() } else { fill((a.y + b.y) * 0.5) };
                    let c = if inked { ink } else { &f };
                    self.poly(&q, &f, c, 0.4);
                }
            }
        }
    }
    fn word(&mut self, text: &str, src: Vec3, lie: Lie, cap: f32, st: Stand, fill: &str) -> Option<Laid> {
        let text = bare_keep(text);
        let n = text.chars().count();
        let wide = n as f32 * 0.86;
        let Some(l) = lay(src, lie, cap, wide, &self.cam, &WordsLaw::default()) else { return None };
        for (i, c) in text.chars().enumerate() {
            let (y, turn, k) = letter(st, i, n, 11);
            let (s, co) = turn.to_radians().sin_cos();
            let mid = (i as f32 + 0.5) * 0.86;
            self.glyph(c, &|x, v| {
                let p = Vec2::new((x - 0.5) * 0.62, v - 0.5) * k;
                let p = Vec2::new(p.x * co - p.y * s + mid, p.x * s + p.y * co + 0.5 + y);
                l.point(p.x / wide, p.y)
            }, &|_| fill.to_string(), "#15121c");
        }
        let p = self.px(src);
        let _ = write!(self.svg, "<circle cx='{:.1}' cy='{:.1}' r='2.4' fill='#e3202c'/>", p.x, p.y);
        Some(l)
    }
    fn ground(&mut self) {
        for k in -8..=8 {
            self.line(Vec3::new(k as f32 * 2.0, 0.0, -2.6), Vec3::new(k as f32 * 2.0, 0.0, -40.0), "#b9ae98");
            if k > 0 {
                let z = -1.5 - (k * k) as f32 * 0.6;
                self.line(Vec3::new(-30.0, 0.0, z), Vec3::new(30.0, 0.0, z), "#b9ae98");
            }
        }
    }
}

fn bare_keep(s: &str) -> String {
    s.chars().filter(|c| !"()".contains(*c)).collect()
}

fn main() {
    let mut svg = String::new();
    let cam = Cam::look(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 1.05, -6.0), 52.0, ASPECT);
    let cell = |i: usize| Vec2::new((i % 3) as f32 * (W + 10.0) + 10.0, (i / 3) as f32 * (H + 34.0) + 30.0);
    let titles = ["1 on two walls and the ground", "2 in the air: left, middle, right", "3 the same shot from above", "4 brass 9 mm on stone: touch 1 2 3", "5 brass .50 on metal", "6 brass 9 mm on wood", "7 BOOM 0.05 s", "8 BOOM 0.15 s", "9 BOOM 0.50 s", "10 BOOM 5 m away (page bound)", "11 BOOM from a roof", "12 far BOOM and a near click"];
    let (y, o, paper) = ("#f7c81e", "#f08a1d", "#f4ecd8");
    for (i, t) in titles.iter().enumerate() {
        let at = cell(i);
        let _ = write!(svg, "<text x='{}' y='{}' font-family='Helvetica' font-size='14' font-weight='bold'>{t}</text><svg x='0' y='0' overflow='visible'><clipPath id='c{i}'><rect x='{}' y='{}' width='{W}' height='{H}'/></clipPath><g clip-path='url(#c{i})'><rect x='{}' y='{}' width='{W}' height='{H}' fill='#e4dac3'/>", at.x, at.y - 7.0, at.x, at.y, at.x, at.y);
        let mut p = Panel { cam, o: at, svg: &mut svg };
        match i {
            0 => {
                p.ground();
                let (a, b) = (-3.2, 3.2);
                for x in [a, b] {
                    p.poly(&[Vec3::new(x, 0.0, -3.4), Vec3::new(x, 0.0, -14.0), Vec3::new(x, 3.2, -14.0), Vec3::new(x, 3.2, -3.4)], "#cfc3a8", "#6b6050", 1.0);
                }
                p.word("SHRAK", Vec3::new(a, 1.7, -5.6), Lie::On(Vec3::X), 0.13, Stand::Shake, o);
                p.word("BONG", Vec3::new(b, 1.7, -5.6), Lie::On(Vec3::NEG_X), 0.13, Stand::Arc, y);
                p.word("TOK", Vec3::new(0.0, 0.0, -4.6), Lie::On(Vec3::Y), 0.08, Stand::Level, paper);
            }
            1 | 2 => {
                if i == 2 {
                    p.cam = Cam::look(Vec3::new(0.0, 7.0, 0.0), Vec3::new(0.0, 1.0, -7.0), 52.0, ASPECT);
                }
                p.ground();
                let said = [(-3.0, "BLAM", 0.9), (0.0, "KRAK", 0.5), (3.0, "BANG", 0.7)].map(|(x, w, g)| (Vec3::new(x, 1.6, -6.5), w, g));
                let boxes = said.map(|(s, _, g)| {
                    // page box of the laid word, a little wider for the shaking letters
                    let q = lay(s, Lie::Air, 0.12, 4.0 * 0.86, &p.cam, &WordsLaw::default()).unwrap().at.map(|v| p.cam.page(v).unwrap());
                    let (lo, hi) = (q.iter().copied().reduce(Vec2::min).unwrap(), q.iter().copied().reduce(Vec2::max).unwrap());
                    ((lo + hi) * 0.5, (hi - lo) * 0.5 + 0.01, g)
                });
                for ((s, w, _), shift) in said.into_iter().zip(places(&boxes, &WordsLaw::default())) {
                    println!("panel {}: {w} slides {shift:?} of the page", i + 1);
                    let Some(d) = shift else { continue };
                    let up = p.cam.up * (d * 2.0 * p.cam.tan * p.cam.depth(s));
                    p.word(w, s + up, Lie::Air, 0.12, Stand::Shake, y);
                }
            }
            3..=5 => {
                let (case, g) = [(Case::Pistol, Ground::Stone), (Case::Heavy, Ground::Metal), (Case::Pistol, Ground::Wood)][i - 3];
                p.ground();
                let (mut last, mut at) = (None, Vec3::new(-1.3, 0.0, -4.0));
                let mut prev: Option<Laid> = None;
                for (k, t) in touches(1.4, 1.4, g, &WordsLaw::default()).iter().enumerate() {
                    let c = Cause::Casing(case, g, k as u8);
                    let Some(w) = spell(c, last, k as u32 + i as u32) else { continue };
                    println!("{case:?} on {g:?}: touch {} at {:.2} s, {:.2} m/s, {w}, size {:.2}", k + 1, t.t, t.v, t.size);
                    last = Some(w);
                    let cap = 0.06 * case.gain() * t.size;
                    if let Some(l) = &prev {
                        at = follow(l, 0.5 * bare_keep(w).len() as f32 * 0.86 * cap * 2.0 * p.cam.tan * p.cam.depth(at));
                    }
                    prev = p.word(w, at, Lie::On(Vec3::Y), cap, stand(c), y);
                }
            }
            _ => {
                let (c, age, z) = match i { 6 => (0.0, 0.05, -13.0), 7 => (0.0, 0.15, -13.0), 8 => (0.0, 0.5, -13.0), 9 => (0.5, 0.4, -5.0), 10 => (0.0, 0.4, -13.0), _ => (4.0, 0.4, -34.0) };
                if i == 10 {
                    p.cam = Cam::look(Vec3::new(0.0, 14.0, -1.0), Vec3::new(0.0, 0.5, -13.0), 52.0, ASPECT);
                }
                p.ground();
                let fl = FlameLaw::default();
                let r = fireball_radius(age, 6.0, &fl);
                let c = Vec3::new(c, 0.4 + fireball_lift(age, 6.0, &fl), z);
                let glow = fireball_heat(age, &fl);
                println!("BOOM age {age}: fireball {r:.2} m, heat {glow:.2}");
                let (m, rim) = (p.px(c), p.px(c + p.cam.up * r));
                let _ = write!(p.svg, "<circle cx='{:.1}' cy='{:.1}' r='{:.1}' fill='#f0a01d' stroke='#15121c' stroke-width='2'/><circle cx='{:.1}' cy='{:.1}' r='{:.1}' fill='#fff0a8'/>", m.x, m.y, m.distance(rim), m.x, m.y, m.distance(rim) * 0.55);
                for (k, ch) in "BOOOM".chars().enumerate() {
                    let Some(q) = boom(c, r, k, 5, &p.cam, &WordsLaw::default()) else { continue };
                    let f = |v: f32| {
                        let s = boom_red(v, glow);
                        let mix = |a: f32, b: f32| a + (b - a) * s;
                        format!("rgb({:.0},{:.0},{:.0})", mix(247.0, 226.0), mix(214.0, 32.0), mix(120.0, 34.0))
                    };
                    p.glyph(ch, &|x, v| { let x = 0.08 + 0.84 * x; (q[0] + (q[1] - q[0]) * x) * (1.0 - v) + (q[3] + (q[2] - q[3]) * x) * v }, &f, "#15121c");
                }
                if i == 11 {
                    p.word("CLIK", Vec3::new(-1.6, 0.15, -4.5), Lie::Air, 0.045, Stand::Level, paper);
                }
            }
        }
        let _ = write!(svg, "</g></svg>");
    }
    let w = 3.0 * (W + 10.0) + 10.0; // square: the preview tool cuts anything else
    let out = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{w}' viewBox='0 0 {w} {w}'><rect width='100%' height='100%' fill='white'/>{svg}</svg>");
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/words");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/words_sheet.svg"), &out).unwrap();
    println!("{} KB", out.len() / 1024);
}
