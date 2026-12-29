//! `cargo run --offline --example style_sheet`: one swatch page per level (`L00.svg` .. `L12.svg`) and `radars.svg` (all discs side by side,
//! no text) into `artifacts/wave7/style/`. Fonts are embedded from the game's own assets.
use co_law::style::*;
use std::fmt::Write;

const W: f32 = 1200.0;
const H: f32 = 760.0;

fn hex(c: Rgb) -> String {
    let b = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{:02x}{:02x}{:02x}", b[0], b[1], b[2])
}
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;") }
fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 { s.push(if k <= c.len() { T[(n >> (18 - 6 * k)) as usize & 63] as char } else { '=' }) }
    }
    s
}
fn font(name: &str, file: &str) -> String {
    let p = format!("{}/../../crates/co_game/assets/fonts/{file}", env!("CARGO_MANIFEST_DIR"));
    let b = std::fs::read(&p).expect(&p);
    format!("@font-face{{font-family:'{name}';src:url(data:font/ttf;base64,{})}}", base64(&b))
}
fn line(o: &mut String, a: [f32; 2], b: [f32; 2], w: f32, c: &str) {
    let _ = write!(o, "<path d='M{:.1} {:.1}L{:.1} {:.1}' stroke='{c}' stroke-width='{w}' fill='none'/>", a[0], a[1], b[0], b[1]);
}
fn circle(o: &mut String, p: [f32; 2], r: f32, fill: &str, stroke: &str, w: f32) {
    let _ = write!(o, "<circle cx='{:.1}' cy='{:.1}' r='{r:.1}' fill='{fill}' stroke='{stroke}' stroke-width='{w}'/>", p[0], p[1]);
}
fn poly(o: &mut String, pts: &[[f32; 2]], fill: &str, stroke: &str, w: f32) {
    let s: String = pts.iter().map(|p| format!("{:.1},{:.1} ", p[0], p[1])).collect();
    let _ = write!(o, "<polygon points='{s}' fill='{fill}' stroke='{stroke}' stroke-width='{w}'/>");
}
fn at(c: [f32; 2], r: f32, deg: f32) -> [f32; 2] {
    let a = (deg - 90.0).to_radians();
    [c[0] + r * a.cos(), c[1] + r * a.sin()]
}
fn arc(o: &mut String, c: [f32; 2], r: f32, a: f32, b: f32, w: f32, col: &str) {
    let (p, q) = (at(c, r, a), at(c, r, b));
    let _ = write!(o, "<path d='M{:.1} {:.1}A{r} {r} 0 {} 1 {:.1} {:.1}' stroke='{col}' stroke-width='{w}' fill='none'/>", p[0], p[1], ((b - a) > 180.0) as u8, q[0], q[1]);
}

fn tone(id: &str, t: &Tone, ink: &str) -> String {
    use co_law::ink::Ink::*;
    let p = t.px * 1.6;
    let body = match t.ink {
        Dots => format!("<circle cx='{0}' cy='{0}' r='{1}' fill='{ink}'/>", p / 2.0, p * 0.24),
        Engraving => format!("<path d='M0 {0}H{p}' stroke='{ink}' stroke-width='{1}'/>", p / 2.0, p * 0.2),
        Brush => format!("<path d='M0 {0}h{1}M{2} {0}h{3}' stroke='{ink}' stroke-width='{4}' stroke-linecap='round'/>", p / 2.0, p * 0.5, p * 0.8, p * 0.1, p * 0.34),
        Wash => format!("<rect width='{p}' height='{p}' fill='{ink}' opacity='.35'/><rect width='{p}' height='{0}' fill='{ink}' opacity='.35'/>", p * 0.5),
    };
    format!("<pattern id='{id}' width='{p}' height='{p}' patternUnits='userSpaceOnUse' patternTransform='rotate({})'>{body}</pattern>", t.deg)
}

fn border(o: &mut String, d: &Identity, x: f32, y: f32, w: f32, h: f32) {
    let (ink, paper, b) = (hex(d.ink), hex(d.paper), d.border);
    let shape = |i: f32| {
        let (x, y, w, h, c) = (x + i, y + i, w - 2.0 * i, h - 2.0 * i, b.corner);
        if c < 0.0 {
            let c = -c * 1.6;
            format!("<polygon points='{},{y} {},{y} {},{} {},{} {},{} {},{} {x},{} {x},{}'", x + c, x + w - c, x + w, y + c, x + w, y + h - c, x + w - c, y + h, x + c, y + h, y + h - c, y + c)
        } else { format!("<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{c}'") }
    };
    let _ = write!(o, "{} fill='none' stroke='{ink}' stroke-width='{}'/>", shape(0.0), b.outer * 1.6);
    if b.inner > 0.0 { let _ = write!(o, "{} fill='none' stroke='{ink}' stroke-width='{}'/>", shape(1.6 * (b.outer + b.gap)), b.inner * 1.6); }
    let mid = 1.6 * (b.outer + b.gap) * 0.5;
    // walk the four sides
    let sides = [([x, y], [1.0, 0.0], w), ([x + w, y], [0.0, 1.0], h), ([x + w, y + h], [-1.0, 0.0], w), ([x, y + h], [0.0, -1.0], h)];
    for (s, v, len) in sides {
        let q = |t: f32, i: f32| [s[0] + v[0] * t - v[1] * i, s[1] + v[1] * t + v[0] * i];
        let step = match b.motif { Motif::Rope => 12.0, Motif::Rivets => 60.0, Motif::Rail | Motif::Ticks => 14.0, Motif::Holes => 70.0, _ => 26.0 };
        let mut t = step;
        let mut k = 0;
        while t < len - step * 0.5 {
            match b.motif {
                Motif::Plain => {}
                Motif::Dash => line(o, q(t, 0.0), q(t + 9.0, 0.0), b.outer * 1.8, &paper),
                Motif::Teeth => poly(o, &[q(t, 0.0), q(t + 13.0, 14.0), q(t + 26.0, 0.0)], &ink, "none", 0.0),
                Motif::Rope => line(o, q(t, 3.0), q(t + 8.0, 1.6 * (b.outer + b.gap)), 2.4, &ink),
                Motif::Rivets => circle(o, q(t, 12.0), 5.0, &paper, &ink, 2.5),
                Motif::Scallop => { let _ = write!(o, "<path d='M{:.1} {:.1}Q{:.1} {:.1} {:.1} {:.1}' fill='{paper}' stroke='{ink}' stroke-width='2'/>", q(t, 0.0)[0], q(t, 0.0)[1], q(t + 13.0, 20.0)[0], q(t + 13.0, 20.0)[1], q(t + 26.0, 0.0)[0], q(t + 26.0, 0.0)[1]); }
                Motif::Ticks => line(o, q(t, 0.0), q(t, if k % 5 == 0 { 16.0 } else { 8.0 }), 1.6, &ink),
                Motif::Brush => line(o, q(t, 0.0), q(t + 22.0, 0.0), 2.0 + 7.0 * (0.5 + 0.5 * (k as f32 * 0.55).sin()), &ink),
                Motif::Holes => circle(o, q(t, 13.0), 6.0, "#fff", &ink, 2.0),
                Motif::Tiles => { let c = q(t, mid); poly(o, &[[c[0] - 7.0, c[1]], [c[0], c[1] - 7.0], [c[0] + 7.0, c[1]], [c[0], c[1] + 7.0]], &hex(d.accents[2 * (k % 2)]), "none", 0.0) }
                Motif::Slash => if k % 3 != 0 { line(o, q(t, 0.0), q(t + 10.0, 14.0), 3.0, &ink) },
                Motif::Torn => poly(o, &[q(t - 2.0, -6.0), q(t + 6.0, 5.0 + (k * 7 % 5) as f32), q(t + 15.0, -6.0)], "#fff", "none", 0.0),
                Motif::Rail => line(o, q(t, -1.0), q(t, 15.0), 5.0, &ink),
            }
            t += step;
            k += 1;
        }
    }
}

fn disc(o: &mut String, d: &Identity, c: [f32; 2], r: f32) {
    let (mut fg, mut bg) = (hex(d.ink), hex(d.paper));
    if d.radar.negative { std::mem::swap(&mut fg, &mut bg) }
    circle(o, c, r, &bg, &fg, 2.0);
    let _ = write!(o, "<clipPath id='c{0}'><circle cx='{1}' cy='{2}' r='{r}'/></clipPath><g clip-path='url(#c{0})'>", d.id, c[0], c[1]);
    let g = &hex(grid_colour(d, &StyleLaw::default()));
    match d.radar.grid {
        Grid::Target => { for k in 1..5 { circle(o, c, r * k as f32 / 5.0, "none", g, 1.6) } }
        Grid::Compass => for k in 0..8 { let a = k as f32 * 45.0; let l = if k % 2 == 0 { 0.75 } else { 0.45 }; poly(o, &[at(c, r * l, a), at(c, r * 0.13, a + 45.0), c], g, g, 1.0); poly(o, &[at(c, r * l, a), at(c, r * 0.13, a - 45.0), c], "none", g, 1.2) },
        Grid::Sundial => { for k in 0..13 { line(o, at(c, r * 0.35, k as f32 * 15.0 - 90.0), at(c, r * 0.85, k as f32 * 15.0 - 90.0), 1.6, g) } circle(o, c, r * 0.35, "none", g, 1.6) }
        Grid::Sweep => { for k in 1..4 { circle(o, c, r * k as f32 / 4.0, "none", g, 1.0) } for k in 0..14 { let _ = write!(o, "<g opacity='{:.2}'>", 0.05 * k as f32); poly(o, &[c, at(c, r, k as f32 * 4.0), at(c, r, k as f32 * 4.0 + 4.0)], g, "none", 0.0); o.push_str("</g>") } line(o, [c[0] - r, c[1]], [c[0] + r, c[1]], 1.0, g); line(o, [c[0], c[1] - r], [c[0], c[1] + r], 1.0, g) }
        Grid::Rhumbs => for a in 0..4 { for b in 0..8 { let p = at(c, r, a as f32 * 90.0 + 20.0); line(o, p, at(c, r, b as f32 * 45.0 + 42.0), 0.9, g) } },
        Grid::Tracks => for k in -2..3 { let x = c[0] + k as f32 * r * 0.36; line(o, [x, c[1] - r], [x, c[1] + r], 4.0, g); line(o, [x, c[1] + k as f32 * 20.0], [x + r * 0.36, c[1] + k as f32 * 20.0 - r * 0.5], 4.0, g) },
        Grid::Plan => { for k in -6..7 { let t = k as f32 * r / 5.0; line(o, [c[0] + t, c[1] - r], [c[0] + t, c[1] + r], 1.0, g); line(o, [c[0] - r, c[1] + t], [c[0] + r, c[1] + t], 1.0, g) } circle(o, [c[0] + 0.35 * r, c[1] + 0.4 * r], r * 0.42, "none", g, 7.0) }
        Grid::Contours => for k in 1..7 { let _ = write!(o, "<ellipse cx='{}' cy='{}' rx='{}' ry='{}' transform='rotate(-28 {} {})' fill='none' stroke='{g}' stroke-width='{}'/>", c[0] + r * 0.2, c[1] - r * 0.1, r * 0.22 * k as f32, r * 0.14 * k as f32, c[0], c[1], if k % 3 == 0 { 3.0 } else { 1.3 }); },
        Grid::Pixels => for i in -9..10 { for j in -9..10 { if (i * i + j * j) < 90 { let _ = write!(o, "<rect x='{:.1}' y='{:.1}' width='{:.1}' height='{:.1}' fill='{}'/>", c[0] + (i as f32 - 0.4) * r / 10.0, c[1] + (j as f32 - 0.4) * r / 10.0, r / 12.5, r / 12.5, g); } } },
        Grid::Lattice => for k in -3..4 { let t = k as f32 * r * 0.3; for s in [1.0, -1.0] { line(o, [c[0] + t - r, c[1] - s * r], [c[0] + t + r, c[1] + s * r], 3.0, g) } },
        Grid::Star => { for q in [0.92, 0.55] { for turn in [0.0, 45.0] { let v: Vec<_> = (0..4).map(|k| at(c, r * q, k as f32 * 90.0 + turn)).collect(); poly(o, &v, "none", g, 3.0) } } }
        Grid::Orbits => { circle(o, c, r * 0.25, "none", g, 2.0); for k in 0..4 { let _ = write!(o, "<ellipse cx='{0}' cy='{1}' rx='{2}' ry='{3}' transform='rotate({4} {0} {1})' fill='none' stroke='{g}' stroke-width='1.3'/>", c[0], c[1], r * 0.92, r * 0.34, k * 45); } }
        Grid::Clock => { for k in 0..12 { line(o, at(c, r * 0.72, k as f32 * 30.0), at(c, r * 0.95, k as f32 * 30.0), 4.0, g) } circle(o, [c[0], c[1] + r * 0.4], r * 0.18, "none", g, 1.5) }
    }
    o.push_str("</g>");
    // sample of what the grid must not hide: two walls and a man, in full ink
    for (a, b) in [([-0.5, 0.45], [0.1, 0.45]), ([0.1, 0.45], [0.1, 0.1])] { line(o, [c[0] + a[0] * r, c[1] + a[1] * r], [c[0] + b[0] * r, c[1] + b[1] * r], 3.5, &fg) }
    circle(o, [c[0] - 0.35 * r, c[1] - 0.2 * r], r * 0.06, &fg, "none", 0.0);
    for k in 0..d.radar.ticks { let a = k as f32 * 360.0 / d.radar.ticks as f32; line(o, at(c, r * 0.93, a), at(c, r, a), 1.5, g) }
    // north stays sharp
    circle(o, at(c, r * 0.82, 0.0), r * 0.12, &bg, "none", 0.0);
    let n = at(c, r * 0.82, 0.0);
    let _ = write!(o, "<text x='{}' y='{}' font-family='F' font-size='{}' text-anchor='middle' fill='{fg}'>N</text>", n[0], n[1] + r * 0.08, r * 0.24);
}

fn segment(o: &mut String, s: Segment, c: [f32; 2], r: f32, a: f32, fill: &str, ink: &str) {
    let (m, w) = (a + 7.0, 13.0);
    let p = at(c, r, m);
    match s {
        Segment::Pearl => circle(o, p, w * 0.62, fill, ink, 2.0),
        Segment::Rivet => { circle(o, p, w * 0.62, fill, ink, 2.0); line(o, at(c, r - 4.0, m - 2.0), at(c, r + 4.0, m + 2.0), 2.0, ink) }
        Segment::Lamp => { circle(o, p, w * 0.7, ink, ink, 1.0); circle(o, p, w * 0.42, fill, "none", 0.0) }
        Segment::Lantern => { let _ = write!(o, "<ellipse cx='{0}' cy='{1}' rx='10' ry='7.5' transform='rotate({m} {0} {1})' fill='{fill}' stroke='{ink}' stroke-width='2'/>", p[0], p[1]); line(o, at(c, r - 11.0, m), at(c, r + 11.0, m), 2.0, ink) }
        Segment::Icicle => poly(o, &[at(c, r + 8.0, m - 5.5), at(c, r + 8.0, m + 5.5), at(c, r - 12.0, m)], fill, ink, 1.8),
        Segment::Leaf => poly(o, &[at(c, r, m - 7.0), at(c, r + 9.0, m), at(c, r, m + 7.0), at(c, r - 9.0, m)], fill, ink, 1.8),
        Segment::Tile => for t in [0.0, 45.0] { let v: Vec<_> = (0..4).map(|k| at(p, 10.0, t + m + k as f32 * 90.0)).collect(); poly(o, &v, fill, ink, 1.4) },
        Segment::Pixel => for q in [-3.6, 0.0, 3.6] { for s in [-5.0, 1.5] { poly(o, &[at(c, r + s, m + q - 1.4), at(c, r + s, m + q + 1.4), at(c, r + s + 5.0, m + q + 1.4), at(c, r + s + 5.0, m + q - 1.4)], fill, "none", 0.0) } },
        Segment::Cartridge => poly(o, &[at(c, r - 9.0, m - 2.8), at(c, r - 9.0, m + 2.8), at(c, r + 4.0, m + 2.8), at(c, r + 11.0, m), at(c, r + 4.0, m - 2.8)], fill, ink, 1.6),
        Segment::Sleeper => { arc(o, c, r, m - 2.6, m + 2.6, 22.0, ink); arc(o, c, r, m - 1.6, m + 1.6, 18.0, fill) }
        Segment::Float => { arc(o, c, r, m - 6.0, m + 6.0, 15.0, ink); arc(o, c, r, m - 5.3, m + 5.3, 12.0, fill); arc(o, c, r, m - 1.2, m + 1.2, 12.0, "#fff") }
        Segment::Gauge => { arc(o, c, r, m - 6.4, m + 6.4, 16.0, ink); arc(o, c, r, m - 5.4, m + 5.4, 8.0, fill) }
        Segment::Dash => { arc(o, c, r, m - 5.8, m + 5.8, 13.0, ink); arc(o, c, r, m - 5.0, m + 5.0, 9.5, fill) }
    }
}

/// Disc + health arc (left, 6 of 8 segments) + the alert arc at red (right). Geometry is RADAR's; this only shows the skins together.
fn radar(o: &mut String, d: &Identity, c: [f32; 2], r: f32) {
    disc(o, d, c, r);
    let (ink, paper) = (hex(d.ink), hex(d.paper));
    for k in 0..8 { segment(o, d.health, c, r + 17.0, 200.0 + k as f32 * 18.0, &if k < 6 { hex(HEALTH) } else { paper.clone() }, &ink) }
    arc(o, c, r + 17.0, 20.0, 165.0, 19.0, &paper);
    arc(o, c, r + 17.0, 20.0, 165.0, 15.0, &ink);
    arc(o, c, r + 17.0, 21.0, 130.0, 11.0, &hex(ALERT[3]));
}

/// A word with the level's cut. The bracket is drawn once, doubled.
fn word(o: &mut String, d: &Identity, s: &str, x: f32, y: f32, px: f32, fill: Rgb) {
    let fill = word_fill(d, fill, px, &StyleLaw::default());
    let (ink, paper, f) = (hex(d.ink), hex(d.paper), hex(fill));
    let mut t = String::new();
    let mut inside = false;
    for ch in s.chars() { match ch { '(' => inside = true, ')' => inside = false, c => { t.push(c); if inside { t.push(c) } } } }
    let t = esc(&t);
    let w = d.letters;
    let _ = write!(o, "<g transform='translate({x} {y}) skewX({}) scale({} 1)' font-family='F' font-size='{px}' stroke-linejoin='round' paint-order='stroke'>", w.slant_deg, w.wide);
    let mut put = |dx: f32, dy: f32, fill: &str, stroke: &str, sw: f32| { let _ = write!(o, "<text x='{dx}' y='{dy}' fill='{fill}' stroke='{stroke}' stroke-width='{sw}'>{t}</text>"); };
    let k = px / 60.0;
    let cut = cut_at(&w, px, &StyleLaw::default());
    match cut {
        Cut::Shadow => { put(6.0 * k, 6.0 * k, &ink, &ink, 5.0 * k); put(0.0, 0.0, &f, &ink, 5.0 * k) }
        Cut::Hollow => { put(0.0, 0.0, &paper, &ink, 9.0 * k); put(0.0, 0.0, &paper, &f, 4.0 * k) }
        Cut::Halo => { put(0.0, 0.0, &ink, &ink, 9.0 * k); put(0.0, 0.0, &ink, "#fff", 5.0 * k) }
        Cut::Speed => { for i in 1..5 { put(-9.0 * k * i as f32, 0.0, "none", &f, 1.6 * k) } put(0.0, 0.0, &f, &ink, 5.0 * k) }
        Cut::Solid | Cut::Worn => put(0.0, 0.0, &f, "none", 0.0),
        Cut::DryBrush => put(0.0, 0.0, &f, &paper, 2.0 * k),
        _ => put(0.0, 0.0, &f, &ink, 5.0 * k),
    }
    let len = t.len() as f32 * px * 0.56;
    match cut {
        Cut::Stencil => for i in 0..(len / (13.0 * k)) as i32 { if i % 2 == 0 { let _ = write!(o, "<rect x='{:.1}' y='{:.1}' width='{:.1}' height='{:.1}' fill='{paper}'/>", i as f32 * 13.0 * k, -0.40 * px, 14.0 * k, 3.4 * k); } },
        Cut::SnowCap => { let _ = write!(o, "<text x='0' y='0' fill='#fff' stroke='{ink}' stroke-width='{:.1}' style='clip-path:inset(0 0 72% 0)'>{t}</text>", 2.0 * k); }
        Cut::Frost => for i in 0..(len / (9.0 * k)) as i32 { line(o, [i as f32 * 9.0 * k, -(8.0 + (i * 7 % 5) as f32 * 3.0) * k], [i as f32 * 9.0 * k + 5.0 * k, 3.0 * k], 1.8 * k, &paper) },
        Cut::Drip => for i in 0..(len / (22.0 * k)) as i32 { let x = (8.0 + i as f32 * 22.0) * k; line(o, [x, -2.0], [x, (8.0 + (i * 5 % 4) as f32 * 5.0) * k], 5.0 * k, &ink) },
        Cut::Worn | Cut::DryBrush => for i in 0..(len / (7.0 * k)) as i32 { circle(o, [(i as f32 * 7.0 + 3.0) * k, -((i * 17 % 40) as f32) * k], (0.9 + (i % 3) as f32 * 0.6) * k, &paper, "none", 0.0) },
        _ => {}
    }
    o.push_str("</g>");
}

fn text(o: &mut String, x: f32, y: f32, px: f32, fill: &str, s: &str) {
    let _ = write!(o, "<text x='{x}' y='{y}' font-family='T' font-size='{px}' fill='{fill}'>{}</text>", esc(s));
}

fn page(d: &Identity, small: &str) -> String {
    let (ink, paper) = (hex(d.ink), hex(d.paper));
    let law = StyleLaw::default();
    let mut o = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{W}' height='{W}' viewBox='0 -220 {W} {W}'><defs><style>{}{small}</style>{}</defs>", font("F", d.letters.face.file()), tone("t", &d.tone, &ink));
    let _ = write!(o, "<rect y='-220' width='{W}' height='{W}' fill='#fff'/><rect x='14' y='14' width='{}' height='{}' fill='{paper}'/>", W - 28.0, H - 28.0);
    border(&mut o, d, 14.0, 14.0, W - 28.0, H - 28.0);
    text(&mut o, 50.0, 66.0, 21.0, &ink, &format!("{}  {}  {}  |  {}  |  ground {:?}  |  stars {}", d.id, d.year, d.place, d.sky, d.ground(), d.stars.map_or("none".into(), |s| format!("{s:?}"))));
    let fit = |s: &str, w: f32| (w / ((s.len() as f32 - 1.0) * if d.letters.face == Face::PermanentMarker { 0.8 } else { 0.70 } * d.letters.wide)).min(88.0);
    word(&mut o, d, d.voice[0], 66.0, 158.0, fit(d.voice[0], 320.0), d.accents[0]);
    word(&mut o, d, d.voice[3], 420.0, 158.0, fit(d.voice[3], 295.0), d.accents[1]);
    for (i, k) in [1, 2, 4, 5, 6, 7].into_iter().enumerate() { word(&mut o, d, d.voice[k], 66.0 + (i % 3) as f32 * 235.0, 222.0 + (i / 3) as f32 * 54.0, 36.0, if i % 2 == 0 { d.accents[2] } else { d.accents[0] }) }
    radar(&mut o, d, [945.0, 210.0], 130.0);
    text(&mut o, 800.0, 395.0, 17.0, &ink, d.radar.what);
    // colours, tone, alert
    for (i, c) in d.accents.iter().chain([&d.ink]).enumerate() { let _ = write!(o, "<rect x='{}' y='310' width='74' height='58' fill='{}' stroke='{ink}' stroke-width='2'/>", 52 + i * 84, hex(*c)); }
    let _ = write!(o, "<rect x='400' y='310' width='200' height='58' fill='url(#t)' stroke='{ink}' stroke-width='2'/>");
    for (i, c) in d.accents.iter().enumerate() { text(&mut o, 52.0 + i as f32 * 84.0, 390.0, 17.0, &hex(legible(*c, d.paper, &law)), "text") }
    for (i, c) in ALERT.iter().chain([&HEALTH]).enumerate() {
        let p = [640.0, 306.0 + i as f32 * 17.0];
        line(&mut o, p, [p[0] + 110.0, p[1]], 14.0, &ink);
        line(&mut o, [p[0] + 2.0, p[1]], [p[0] + 108.0, p[1]], 9.0, &hex(*c));
        if i < 4 { let n = co_law::radar::teeth(co_law::alert::Level::ALL[i + 1]); for k in 0..n { let x = p[0] + 108.0 * (k as f32 + 0.5) / n as f32; line(&mut o, [x, p[1] - 6.0], [x + 3.0, p[1] + 6.0], 2.4, &ink) } }
    }
    // things, men, flags
    let mut y = 440.0;
    for p in d.props { text(&mut o, 52.0, y, 20.0, &ink, &format!("{}{}: {}", if p.new { "+ " } else { "" }, p.what, p.kinds.join(" / "))); y += 30.0 }
    y += 8.0;
    text(&mut o, 52.0, y, 20.0, &ink, &format!("Guard: {}", d.man.outline));
    text(&mut o, 52.0, y + 30.0, 20.0, &ink, &format!("Habit: {}.  Mark: {}", d.man.habit, d.man.mark));
    text(&mut o, 52.0, y + 60.0, 20.0, &ink, &format!("Weapons: {}", d.arms.join("  ")));
    for (i, fl) in d.flags.iter().enumerate() {
        let (x, y) = (760.0 + i as f32 * 205.0, 440.0);
        for (k, c) in fl.bands.iter().enumerate() {
            let (k, n) = (k as f32, fl.bands.len() as f32);
            let (bx, by, bw, bh) = if fl.upright { (x + k * 132.0 / n, y, 132.0 / n, 84.0) } else { (x, y + k * 84.0 / n, 132.0, 84.0 / n) };
            let _ = write!(o, "<rect x='{bx}' y='{by}' width='{bw}' height='{bh}' fill='{}'/>", hex(*c));
        }
        let _ = write!(o, "<rect x='{x}' y='{y}' width='132' height='84' fill='none' stroke='{ink}' stroke-width='3'/>");
        text(&mut o, x, y + 106.0, 11.5, &ink, &format!("{}{}", if fl.new { "+ " } else { "" }, fl.what.split(',').next().unwrap()));
    }
    text(&mut o, 52.0, H - 46.0, 15.0, &ink, &format!("letters {:?} {:?}  |  tone {:?} {} px {} deg  |  border {:?}  |  health segment {:?}  |  + = new thing", d.letters.face, d.letters.cut, d.tone.ink, d.tone.px, d.tone.deg, d.border.motif, d.health));
    o.push_str("</svg>");
    o
}

fn main() {
    let dir = format!("{}/../../artifacts/wave7/style", env!("CARGO_MANIFEST_DIR"));
    std::fs::create_dir_all(&dir).unwrap();
    let small = font("T", "ComicNeue-Bold.ttf");
    let mut all = format!("<svg xmlns='http://www.w3.org/2000/svg' width='1600' height='1600' viewBox='0 -300 1600 1600'><defs><style>{}</style></defs><rect width='1600' height='1000' fill='#888'/>", small.replace("'T'", "'F'"));
    for d in &ALL {
        std::fs::write(format!("{dir}/L{:02}.svg", d.id), page(d, &small)).unwrap();
        let (i, j) = (d.id % 5, d.id / 5);
        let _ = write!(all, "<rect x='{}' y='{}' width='312' height='325' fill='{}'/>", i * 320 + 4, j * 333 + 4, hex(d.paper));
        radar(&mut all, d, [i as f32 * 320.0 + 160.0, j as f32 * 333.0 + 166.0], 110.0);
    }
    std::fs::write(format!("{dir}/radars.svg"), all + "</svg>").unwrap();
    println!("level pairs, total distance x100 (normal sight)");
    for a in &ALL {
        println!("{:>2} {}", a.id, ALL.iter().map(|b| format!("{:>4.0}", 100.0 * distance(a, b, Eye::Normal, &StyleLaw::default()).total)).collect::<String>());
    }
}
