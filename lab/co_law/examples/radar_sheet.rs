//! Draws the radar laws: `cargo run --offline --example radar_sheet` -> artifacts/wave7/radar/{radar,tab}.svg
//! Everything on the sheet comes from `co_law::radar`; only the test yard and its men are invented here.
use co_law::alert::{cone, lobe, ConeLaw, Level, Posture, Rank, Role, ENTER};
use co_law::vitals::{segment_fill, shown_hp, VitalsLaw};
use co_law::radar::*;
use glam::Vec2;
use std::fmt::Write as _;

const INK: &str = "#16121a";
const EDGE: &str = "#f3ead2";
const RED: &str = "#c8281e";
const COLOURS: [&str; 5] = ["none", "#8d8a86", "#e8bf1e", "#e8791c", "#d3221b"];
/// Walls of the yard, metres from the player (x, z).
const WALLS: [[f32; 4]; 14] = [
    [-14.0, -8.0, -14.0, -22.0], [-14.0, -22.0, 4.0, -22.0], [4.0, -22.0, 4.0, -8.0], [4.0, -8.0, -3.0, -8.0], [-7.0, -8.0, -14.0, -8.0], [-5.0, -22.0, -5.0, -14.0],
    [12.0, 6.0, 30.0, 6.0], [30.0, 6.0, 30.0, 20.0], [30.0, 20.0, 12.0, 20.0], [12.0, 20.0, 12.0, 6.0],
    [-40.0, 12.0, -10.0, 12.0], [-10.0, 12.0, -10.0, 34.0], [16.0, -36.0, 16.0, -14.0], [16.0, -14.0, 40.0, -14.0],
];

fn path(pts: &[Vec2]) -> String {
    pts.iter().enumerate().map(|(i, p)| format!("{}{:.1},{:.1} ", if i == 0 { "M" } else { "L" }, p.x, p.y)).collect()
}

fn band(a: &Arc, c: Vec2) -> String {
    let n = 24;
    let edge = |r: f32, rev: bool| (0..=n).map(move |i| polar(r, a.at(if rev { n - i } else { i } as f32 / n as f32)));
    let pts: Vec<Vec2> = edge(a.r_out, false).chain(edge(a.r_in, true)).map(|p| p + c).collect();
    path(&pts) + "Z"
}

/// Men with a history: (percept while he was noticed, seconds in view, seconds since).
fn men(law: &RadarLaw) -> Vec<Memory> {
    let p = |visible, heard, indoor, x, z, yaw| Percept { visible, alive: true, heard, indoor, at: Vec2::new(x, z), yaw };
    let quiet = Percept { alive: true, ..Default::default() };
    [
        (p(true, 0.0, false, 9.0, -4.0, 1.2), 0.0),
        (p(true, 0.0, false, -20.0, 2.0, -1.2), 2.0),
        (p(true, 0.0, false, 5.0, 24.0, 2.6), 12.0),
        (p(false, 0.35, false, 24.0, -4.0, 0.0), 1.0),
        // Indoors, loud, never seen: must not appear.
        (p(false, 0.9, true, -9.0, -16.0, 0.0), 0.5),
    ]
    .iter()
    .enumerate()
    .map(|(i, (seen, since))| {
        let mut m = Memory::default();
        (0..20).for_each(|_| m.step(0.05, seen, i as u32 + 3, law));
        (0..(since * 20.0) as u32).for_each(|_| m.step(0.05, &quiet, i as u32 + 3, law));
        m
    })
    .collect()
}

fn radar(o: &mut String, c: Vec2, alert: f32, hp: f32, loud: f32, aim: f32, ui: f32, id: &str, law: &RadarLaw) {
    let (level, yaw) = (Level::of(alert), 0.45f32);
    let s = size(alert, level, law);
    let d = Disc::new(s, ui, law);
    let a = arcs(&d, s, ui, law);
    let (cx, cy, r) = (c.x, c.y, d.r_px);
    // Paper.
    let _ = write!(o, "<radialGradient id='{id}' gradientUnits='userSpaceOnUse' cx='{cx}' cy='{cy}' r='{r}'>");
    for i in 0..=20 {
        let u = i as f32 / 20.0;
        let _ = write!(o, "<stop offset='{u}' stop-color='#f3ead2' stop-opacity='{:.3}'/>", disc_alpha(u, aim, law));
    }
    let _ = write!(o, "</radialGradient><circle cx='{cx}' cy='{cy}' r='{r}' fill='url(#{id})'/><clipPath id='c{id}'><circle cx='{cx}' cy='{cy}' r='{r}'/></clipPath><g clip-path='url(#c{id})'>");
    // Cones first: they are a wash, the ink of walls and men goes over them.
    for m in men(law).iter().filter(|m| m.at.length() < d.range_m) {
        let (p, shade) = (c + d.place(m.at, yaw), m.cone_alpha(law));
        let f = d.place(Vec2::new(-m.yaw.sin(), -m.yaw.cos()), yaw).normalize_or_zero();
        if shade > 0.0 {
            // ALERT's lobe: the line where a man in the light is seen at 0.35.
            let k = cone(Role::Guard, Rank::Regular, Posture::Walks, &ConeLaw::default());
            let far = |deg: f32| (0..160).map(|i| i as f32 * 0.25).take_while(|m| lobe(&k, deg, *m, 1.0) >= 0.35).last().unwrap_or(0.0);
            let pts: Vec<Vec2> = (-18..=18).map(|i| i as f32 * 5.0).map(|g| p + Vec2::from_angle(g.to_radians()).rotate(f) * far(g) * d.px_per_m()).collect();
            let _ = write!(o, "<path d='M{:.1},{:.1} {}Z' fill='#e8791c' opacity='{shade:.2}'/>", p.x, p.y, path(&pts).replace('M', "L"));
        }
    }
    // Walls.
    for (i, w) in WALLS.iter().enumerate() {
        if let Some((p, q)) = clip(Vec2::new(w[0], w[1]), Vec2::new(w[2], w[3]), d.range_m) {
            let pts: Vec<Vec2> = sketch(p, q, i as u32 * 97, law).iter().map(|v| c + d.place(*v, yaw)).collect();
            // Ink with a paper edge: the rim is clear, so black lines must survive on a dark scene.
            for (col, w) in [(EDGE, 4.0), (INK, 1.6)] {
                let _ = write!(o, "<path d='{}' fill='none' stroke='{col}' stroke-width='{w}' stroke-linecap='round'/>", path(&pts));
            }
        }
    }
    // Noise: three circles on their way, the last one standing at the true reach; dashed = behind a wall.
    let re = reach(loud);
    for age in [0.08, 0.18, law.ring_out_s] {
        let (m, al) = noise_ring(age, re.open_m, law);
        // Circles under 9 px only blacken the arrow.
        if m * d.px_per_m() < 9.0 {
            continue;
        }
        let _ = write!(o, "<circle cx='{cx}' cy='{cy}' r='{:.1}' fill='none' stroke='#1d5fa8' stroke-width='1.8' opacity='{al:.2}'/>", m * d.px_per_m());
    }
    if re.walled_m * d.px_per_m() >= 9.0 {
        let _ = write!(o, "<circle cx='{cx}' cy='{cy}' r='{:.1}' fill='none' stroke='#1d5fa8' stroke-width='1.2' stroke-dasharray='3 3'/>", re.walled_m * d.px_per_m());
    }
    // Men.
    for m in men(law).iter().filter(|m| m.at.length() < d.range_m) {
        let (p, al) = (c + d.place(m.at, yaw), m.mark_alpha(law));
        let f = d.place(Vec2::new(-m.yaw.sin(), -m.yaw.cos()), yaw).normalize_or_zero();
        let _ = match m.know {
            Know::Seen => write!(o, "<path d='{}Z' fill='{RED}' stroke='{INK}' stroke-width='1.5'/>", path(&[p + f * 8.0, p + f.perp() * 5.0 - f * 4.0, p - f.perp() * 5.0 - f * 4.0])),
            Know::LastSeen => write!(o, "<circle cx='{0:.1}' cy='{1:.1}' r='5' fill='{EDGE}' stroke='{EDGE}' stroke-width='4' opacity='{al:.2}'/><circle cx='{0:.1}' cy='{1:.1}' r='5' fill='none' stroke='{INK}' stroke-width='1.6' stroke-dasharray='3 2' opacity='{al:.2}'/>", p.x, p.y),
            Know::Heard => {
                let b = m.blur_m * d.px_per_m();
                let _ = write!(o, "<circle cx='{:.1}' cy='{:.1}' r='{b:.1}' fill='{EDGE}' opacity='{al:.2}'/>", p.x, p.y);
                // Dry brush: seven short strokes, no outline, so nobody takes it for a man.
                (0..7).try_for_each(|i| {
                    let y = (i as f32 / 3.0 - 1.0) * b * 0.85;
                    let w = (b * b - y * y).sqrt() * (0.7 + 0.1 * (i * 5 % 4) as f32);
                    write!(o, "<path d='M{:.1},{:.1} l{:.1},-2' stroke='{INK}' stroke-width='2' opacity='{al:.2}'/>", p.x - w, p.y + y, 2.0 * w)
                })
            }
            Know::Unknown => Ok(()),
        };
    }
    let _ = write!(o, "</g><path d='M{cx},{} l5,12 l-5,-3 l-5,3 Z' fill='#1d5fa8' stroke='{INK}' stroke-width='1.2'/>", cy - 7.0);
    // Heard beyond the map.
    let over = overflow(re.open_m, &d);
    if over > 0.0 {
        for i in 0..24 {
            let g = i as f32 * 15.0 + 4.0;
            let _ = write!(o, "<path d='{}' stroke='#1d5fa8' stroke-width='1.6'/>", path(&[c + polar(r - 3.0 - 12.0 * over, g), c + polar(r, g)]));
        }
    }
    // A seen man beyond the map: a tick on the rim. Here one 40 m to the right, off the map from Noticed on.
    let (t, off) = d.rim(d.place(Vec2::new(40.0, 0.0), 0.0));
    if off {
        let (t, u) = (c + t, t.normalize_or_zero());
        let _ = write!(o, "<path d='{}Z' fill='{RED}' stroke='{EDGE}' stroke-width='1.5'/>", path(&[t + u * 5.0, t + u.perp() * 6.0 - u * 4.0, t - u.perp() * 6.0 - u * 4.0]));
    }
    // N.
    let n = c + d.north(yaw);
    let _ = write!(o, "<text x='{:.1}' y='{:.1}' font-family='Impact' font-size='17' text-anchor='middle' fill='{INK}' stroke='#fffaf0' stroke-width='4' paint-order='stroke'>N</text>", n.x, n.y + 6.0);
    // Alert.
    if let Some(f) = a.alert_fill(alert, level) {
        // The way still to go: a thin line with a nick at each threshold.
        for (col, w) in [(EDGE, 4.0), (INK, 1.4)] {
            let _ = write!(o, "<path d='{}' fill='none' stroke='{col}' stroke-width='{w}'/>", path(&(0..=40).map(|i| c + polar(a.alert.r_in, a.alert.at(i as f32 / 40.0))).collect::<Vec<_>>()));
            for t in &ENTER[1..] {
                let _ = write!(o, "<path d='{}' stroke='{col}' stroke-width='{w}'/>", path(&[c + polar(a.alert.r_in, a.alert.at(*t)), c + polar(a.alert.r_in + 6.0, a.alert.at(*t))]));
            }
        }
        let _ = write!(o, "<path d='{}' fill='{}' stroke='{INK}' stroke-width='1.6'/>", band(&f, c), COLOURS[level as usize]);
        let k = teeth(level);
        for i in 0..k {
            let g = f.at((i as f32 + 0.5) / k as f32);
            let _ = write!(o, "<path d='{}Z' fill='{INK}'/>", path(&[c + polar(f.r_out, g - 2.5), c + polar(f.r_out, g + 2.5), c + polar(f.r_in + 3.0, g)]));
        }
    }
    // Health: VITALS says how full, RADAR says where.
    let (fills, n) = segment_fill(hp * 100.0, 100.0, &VitalsLaw::default());
    for (i, &fill) in fills[..n].iter().enumerate() {
        let seg = a.segment(i, n);
        let _ = write!(o, "<path d='{}' fill='#f3ead2' fill-opacity='0.55' stroke='{INK}' stroke-width='1.6'/>", band(&seg, c));
        if fill > 0.0 {
            let _ = write!(o, "<path d='{}' fill='{RED}' stroke='{INK}' stroke-width='1.2'/>", band(&Arc { to: seg.at(fill), ..seg }, c));
        }
    }
    let q = c + a.number;
    let _ = write!(o, "<text x='{:.1}' y='{:.1}' font-family='Impact' font-size='{:.1}' text-anchor='middle' fill='{RED}' stroke='#fffaf0' stroke-width='3.5' paint-order='stroke'>{}</text>", q.x, q.y + a.digit_px * 0.42, a.digit_px * 1.22, shown_hp(hp * 100.0));
}

fn label(o: &mut String, x: f32, y: f32, s: &str) {
    let _ = write!(o, "<text x='{x}' y='{y}' font-family='Helvetica' font-size='13' text-anchor='middle' fill='#111'>{s}</text>");
}

fn main() {
    let law = RadarLaw::default();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/radar");
    std::fs::create_dir_all(dir).unwrap();
    let mut o = String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1300 1300' width='1300' height='1300'><rect width='1300' height='1300' fill='#fff'/>");
    // A busy scene behind: bright wall and night side, so that the rim can be judged.
    for (y, h) in [(30.0, 260.0), (440.0, 260.0)] {
        for i in 0..52 {
            let f = ["#d9a45c", "#6f8fa6", "#3a4250", "#b9c4a0"][(i * 7 / 3) % 4];
            let _ = write!(o, "<rect x='{}' y='{y}' width='25' height='{h}' fill='{f}'/>", i * 25);
        }
    }
    for (i, a) in [0.0, 0.2, 0.5, 0.78, 1.0].into_iter().enumerate() {
        let (x, l) = (130.0 + 260.0 * i as f32, Level::of(a));
        radar(&mut o, Vec2::new(x, 160.0), a, [1.0, 0.86, 0.6, 0.34, 0.07][i], 0.30, 0.0, 1.0, &format!("a{i}"), &law);
        let s = size(a, l, &law);
        let d = Disc::new(s, 1.0, &law);
        label(&mut o, x, 312.0, &format!("{l:?} {a}: r {:.0} px, {:.0} m", d.r_px, d.range_m));
        println!("SHEET {l:?} alert {a} size {s:.3} r {:.1} px range {:.1} m box {:.0} px digits {:.1} px", d.r_px, d.range_m, 2.0 * arcs(&d, s, 1.0, &law).half_px, arcs(&d, s, 1.0, &law).digit_px);
    }
    label(&mut o, 650.0, 345.0, "Running. Triangle = seen, dashed ring = last seen (cone fades), smudge = heard. A 5th man, in the left house, was never seen: not drawn. Red rim tick = seen, beyond the map.");
    for (i, (name, l, aim)) in [("sneak 0.04", 0.04, 0.0), ("walk 0.15", 0.15, 0.0), ("run 0.30", 0.30, 0.0), ("sprint 0.42, aiming", 0.42, 1.0), ("rifle shot 1.0", 1.0, 0.0)].into_iter().enumerate() {
        let x = 130.0 + 260.0 * i as f32;
        radar(&mut o, Vec2::new(x, 570.0), 0.0, 1.0, l, aim, 1.0, &format!("b{i}"), &law);
        let r = reach(l);
        label(&mut o, x, 722.0, &format!("{name}: {:.1} m, walled {:.1} m", r.open_m, r.walled_m));
    }
    std::fs::write(format!("{dir}/radar.svg"), o + "</svg>").unwrap();

    let mut o = String::from("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1180 1180' width='1180' height='1180'><rect width='1180' height='1180' fill='#777'/>");
    for (w, h, x, y) in [(1280.0, 720.0, 10.0, 10.0), (1600.0, 900.0, 532.0, 10.0), (1920.0, 1080.0, 10.0, 390.0)] {
        let k = 0.4;
        let _ = write!(o, "<g transform='translate({x} {y}) scale({k})'><rect width='{w}' height='{h}' fill='#39404c'/>");
        for (n, r) in tab_layout(w, h, &law) {
            let s = r.size();
            println!("TAB {w}x{h} {n}: {:.0},{:.0} {:.0}x{:.0}", r.min.x, r.min.y, s.x, s.y);
            if n == "radar" {
                radar(&mut o, r.min + s * 0.5, 0.5, 0.6, 0.15, 0.0, ui_scale(h), &format!("t{w}"), &law);
                continue;
            }
            let _ = write!(o, "<rect x='{}' y='{}' width='{}' height='{}' fill='#f3ead2' stroke='{INK}' stroke-width='3'/><text x='{}' y='{}' font-family='Impact' font-size='30' fill='{INK}'>{} {:.0}x{:.0}</text>", r.min.x, r.min.y, s.x, s.y, r.min.x + 12.0, r.min.y + 38.0, n.to_uppercase(), s.x, s.y);
        }
        o += "</g>";
    }
    std::fs::write(format!("{dir}/tab.svg"), o + "</svg>").unwrap();
}
