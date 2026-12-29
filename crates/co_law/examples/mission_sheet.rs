//! `cargo run -p co_law --example mission_sheet` -> artifacts/wave7/mission/{hostage,map}.svg and the table of all levels as text.
//! Curves, strokes and clocks come from `co_law::mission`; only the three little stories and the walk are invented here.
use co_law::alert::Level;
use co_law::mission::*;
use std::fmt::Write as _;

const INK: &str = "#16121a";
const RED: &str = "#c8281e";
const PAPER: &str = "#ece2c6";
const LEVEL: [&str; 5] = ["none", "#8d8a86", "#e8bf1e", "#e8791c", "#d3221b"];

fn text(o: &mut String, x: f32, y: f32, size: f32, col: &str, s: &str) {
    let _ = write!(o, "<text x='{x:.1}' y='{y:.1}' font-family='Courier New' font-weight='bold' font-size='{size}' fill='{col}'>{s}</text>");
}
fn page(w: f32, h: f32, body: &str) -> String {
    format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {w} {h}' width='{w}' height='{h}'><rect width='{w}' height='{h}' fill='{PAPER}'/>{body}</svg>")
}

/// (title, alert over time, shots at, captor down at, freed at)
type Story = (&'static str, fn(f32) -> f32, &'static [f32], f32, f32);
const STORIES: [Story; 3] = [
    ("A  Quiet rescue: seen once, hides, frees him at 100 s", |t| if (30.0..42.0).contains(&t) { 0.72 } else { 0.2 }, &[], 1e9, 100.0),
    ("B  Alarm at 20 s, the player hides at 45 s, comes back unseen", |t| if (20.0..45.0).contains(&t) { 0.95 } else { 0.25 }, &[], 1e9, 105.0),
    ("C  Alarm, shots beside the hut, nobody comes", |t| if t > 20.0 { 1.0 } else { 0.2 }, &[24.0, 26.0, 28.0], 1e9, 1e9),
];

fn hostage() -> String {
    let (law, clock_law, dt) = (HostageLaw::default(), ClockLaw::default(), 1.0 / 30.0);
    let (x0, w, h, end) = (60.0, 1060.0, 270.0, 120.0);
    let px = |t: f32| x0 + t / end * w;
    let mut o = String::new();
    text(&mut o, 60.0, 34.0, 22.0, INK, "HOSTAGE: danger over time, clock of 120 s, default numbers");
    for (k, (title, alert, shots, down, freed)) in STORIES.iter().enumerate() {
        let y1 = 400.0 + k as f32 * 400.0;
        let py = |d: f32| y1 - d * h;
        text(&mut o, x0, y1 - h - 34.0, 16.0, INK, title);
        let (mut m, mut c, mut line) = (Hostage::default(), Clock::new(end), String::new());
        let mut marks = String::new();
        let mut last = None;
        for i in 0..(end / dt) as usize {
            let t = i as f32 * dt;
            c.step(dt, true, false);
            let l = Level::of(alert(t)) as usize;
            if i % 15 == 0 && l > 0 {
                let _ = write!(o, "<rect x='{:.1}' y='{:.1}' width='{:.1}' height='9' fill='{}'/>", px(t), y1 + 4.0, w / end * 0.5 + 0.3, LEVEL[l]);
            }
            let n = shots.iter().filter(|s| (**s - t).abs() < dt * 0.5).count() as u32;
            if n > 0 { text(&mut marks, px(t) - 5.0, y1 - 4.0, 18.0, RED, "*") }
            let s = Scene { alert: alert(t), clock01: c.used01(), shocks: n, captor: t < *down, freed: t >= *freed };
            let ev = m.step(dt, &s, &law);
            let _ = write!(line, "{}{:.1},{:.1} ", if i == 0 { "M" } else { "L" }, px(t), py(m.danger));
            if let Some(e) = ev {
                let (x, y) = (px(t), py(m.danger));
                let up = last.is_none_or(|p| e > p);
                let name = match (e, up) { (Stage::Warn1, true) => "1 ON YOUR KNEES", (Stage::Warn2, true) => "2 KLIK", (Stage::Warn3, true) => "3 ... ZWEI ... EINS", (Stage::Executed, _) => "SHOT", (Stage::Freed, _) => "FREED", _ => "eases" };
                let dy = if up { -8.0 } else { 18.0 };
                let _ = write!(marks, "<circle cx='{x:.1}' cy='{y:.1}' r='5' fill='{}' stroke='{INK}' stroke-width='2'/>", if e == Stage::Freed { PAPER } else { RED });
                text(&mut marks, x + 14.0, y + dy, 13.0, if up { RED } else { INK }, &format!("{name} {t:.1}s"));
                println!("{} {t:6.1} s  {e:?}  danger {:.2}", &title[..1], m.danger);
                last = Some(e);
                if e >= Stage::Executed { break }
            }
        }
        for (i, wv) in WARN.iter().enumerate() {
            let _ = write!(o, "<line x1='{x0}' x2='{:.1}' y1='{:.1}' y2='{:.1}' stroke='{INK}' stroke-width='1' stroke-dasharray='{} 5'/>", x0 + w, py(*wv), py(*wv), 3 + 4 * i);
            text(&mut o, 14.0, py(*wv) + 4.0, 12.0, INK, &format!("{wv:.2}"));
        }
        let _ = write!(o, "<path d='M{x0},{:.1} V{y1} H{:.1}' fill='none' stroke='{INK}' stroke-width='3'/><path d='{line}' fill='none' stroke='{INK}' stroke-width='4'/>{marks}", y1 - h, x0 + w);
        for t in (0..=120).step_by(20) { text(&mut o, px(t as f32) - 8.0, y1 + 28.0, 12.0, INK, &format!("{t}")) }
    }
    // The drawn clock at its five beats.
    for (i, left) in [120.0, 58.0, 29.0, 9.0, 0.0].into_iter().enumerate() {
        let c = Clock { total_s: 120.0, left_s: left, state: if left > 0.0 { ClockState::Running } else { ClockState::Missed } };
        let (x, y, r, a) = (1210.0, 170.0 + i as f32 * 220.0, 40.0, c.left01() * std::f32::consts::TAU);
        let b = c.beat(&clock_law);
        let _ = write!(o, "<circle cx='{x}' cy='{y}' r='{r}' fill='{}' stroke='{INK}' stroke-width='{}'/>", if b == 4 { RED } else { INK }, 3 + b);
        if a > 6.28 {
            let _ = write!(o, "<circle cx='{x}' cy='{y}' r='{}' fill='{PAPER}'/>", r - 3.0);
        } else if a > 0.0 {
            let _ = write!(o, "<path d='M{x},{y} L{x},{:.1} A{r},{r} 0 {} 0 {:.1},{:.1} Z' fill='{PAPER}'/>", y - r, i32::from(a > 3.1416), x - r * a.sin(), y - r * a.cos());
        }
        text(&mut o, x - 45.0, y + 62.0, 13.0, INK, &format!("{left:.0} s  beat {b}"));
    }
    page(1300.0, 1300.0, &o)
}

/// La Joliette (M6), from `l06_docks.rs`: x0, z0, x1, z1.
const HOUSES: [([f32; 4], &str); 5] = [([-40.0, -50.0, -10.0, -20.0], "14"), ([-75.0, -50.0, -50.0, -20.0], "12"), ([10.0, 30.0, 26.0, 42.0], "OFFICE"), ([55.0, -40.0, 72.0, 20.0], "FREIGHTER"), ([39.5, -60.5, 48.5, -49.5], "CRANE")];
/// Through the gap between the containers, the south door of 14, back, and in by the north door of the office.
const WALK: [[f32; 2]; 10] = [[-20.0, 75.0], [-13.0, 40.0], [-13.0, -8.0], [-25.0, -17.0], [-25.0, -24.0], [-25.0, -17.0], [-13.0, -8.0], [-13.0, 20.0], [18.0, 27.0], [18.0, 37.0]];

fn map() -> String {
    let (law, s) = (IntelLaw::default(), &STAKES[5]);
    let mut m = Mark::new(s.lie.drawn, s.lie.real, LIE_TRUST);
    let mut o = String::new();
    text(&mut o, 30.0, 34.0, 22.0, INK, "M6 LA JOLIETTE: the briefing says \"the case is in warehouse 14\"");
    let (mut at, mut leg, mut path) = (WALK[0], 1, format!("M{},{} ", WALK[0][0], WALK[0][1]));
    let mut shots: Vec<(String, Mark, [f32; 2], String)> = vec![("1 BRIEFING: pencil, question mark".into(), m, at, path.clone())];
    let (dt, mut t, mut stage) = (0.05f32, 0.0f32, 0);
    while leg < WALK.len() || m.ink < 1.0 {
        if leg < WALK.len() {
            let (dx, dz) = (WALK[leg][0] - at[0], WALK[leg][1] - at[1]);
            let d = dx.hypot(dz);
            let go = (4.6 * dt).min(d);
            if d < 0.01 { leg += 1 } else { at = [at[0] + dx / d * go, at[1] + dz / d * go] }
            let _ = write!(path, "L{:.1},{:.1} ", at[0], at[1]);
        }
        t += dt;
        let far = |p: [f32; 3]| (p[0] - at[0]).hypot(p[2] - at[1]);
        let inside = |b: [f32; 4]| at[0] > b[0] && at[0] < b[2] && at[1] > b[1] && at[1] < b[3];
        m.step(dt, (far(m.drawn), inside(HOUSES[0].0)), (far(m.real), inside(HOUSES[2].0)), false, &law);
        let want = [m.strike > 0.4, m.strike >= 1.0 && leg >= 8, m.ink > 0.5, m.ink >= 1.0];
        if stage < 4 && want[stage] {
            let name = ["2 INSIDE 14: empty, the pen strikes it out", "3 ON THE WAY: search circle, never its centre", "4 OFFICE, 3RD STOREY: ink half drawn", "5 CORRECTED: full ink"][stage];
            println!("map {t:6.1} s  strike {:.2} ink {:.2} certainty {:.2}  {:?}", m.strike, m.ink, m.certainty(), m.shown(&law));
            shots.push((name.into(), m, at, path.clone()));
            stage += 1;
        }
        assert!(t < 300.0, "the walk never corrects the map");
    }
    for (i, (name, m, at, path)) in shots.iter().enumerate() {
        let (cx, cy, k) = (225.0 + (i % 3) as f32 * 430.0, 290.0 + (i / 3) as f32 * 430.0, 2.2);
        let q = |p: [f32; 3]| (cx + p[0] * k, cy + p[2] * k);
        text(&mut o, cx - 180.0, cy - 185.0, 14.0, INK, name);
        let _ = write!(o, "<rect x='{:.1}' y='{:.1}' width='352' height='352' fill='#f6efdb' stroke='{INK}' stroke-width='4'/>", cx - 176.0, cy - 176.0);
        for (b, label) in HOUSES {
            let _ = write!(o, "<rect x='{:.1}' y='{:.1}' width='{:.1}' height='{:.1}' fill='none' stroke='#6d675c' stroke-width='2'/>", cx + b[0] * k, cy + b[1] * k, (b[2] - b[0]) * k, (b[3] - b[1]) * k);
            text(&mut o, cx + b[0] * k, cy + b[1] * k - 4.0, 11.0, "#6d675c", label);
        }
        for z in [0.0, 12.0] {
            for x in [-40.0, -32.0, -24.0, -8.0, 0.0, 8.0, 24.0, 32.0] {
                let _ = write!(o, "<rect x='{:.1}' y='{:.1}' width='13.2' height='5.7' fill='#cfc4a4'/>", cx + x * k, cy + z * k);
            }
        }
        let _ = write!(o, "<g transform='translate({cx} {cy}) scale({k})'><path d='{path}' fill='none' stroke='#3f6fb0' stroke-width='0.8' stroke-dasharray='2 1.5'/></g><circle cx='{:.1}' cy='{:.1}' r='5' fill='#3f6fb0'/>", cx + at[0] * k, cy + at[1] * k);
        let (x, y) = q(m.drawn);
        let (shake, gaps, ask) = Mark { found: 0.0, ..*m }.pencil(&law);
        let ring: String = (0..=40).map(|j| {
            let a = j as f32 / 40.0 * std::f32::consts::TAU;
            let r = 17.0 + shake * (a * 5.0).sin() * 0.6;
            format!("{}{:.1},{:.1} ", if j == 0 { "M" } else { "L" }, x + r * a.cos(), y + r * a.sin())
        }).collect();
        let _ = write!(o, "<path d='{ring}' fill='none' stroke='{INK}' stroke-width='2' opacity='0.75' stroke-dasharray='{:.1} {:.1}'/>", 12.0 * (1.0 - gaps), 12.0 * gaps);
        text(&mut o, x - 6.0, y + 7.0, 20.0, INK, if ask { "2?" } else { "2" });
        let run = |a: f32, b: f32| ((m.strike - a) / (b - a)).clamp(0.0, 1.0) * 44.0;
        let _ = write!(o, "<path d='M{:.1},{:.1} l{:.1},{:.1}' stroke='{RED}' stroke-width='5'/><path d='M{:.1},{:.1} l-{:.1},{:.1}' stroke='{RED}' stroke-width='5'/>", x - 22.0, y - 22.0, run(0.0, 0.5), run(0.0, 0.5), x + 22.0, y - 22.0, run(0.5, 1.0), run(0.5, 1.0));
        if let Shown::Circle(c, r) = m.shown(&law) {
            let (x, y) = q(c);
            let _ = write!(o, "<circle cx='{x:.1}' cy='{y:.1}' r='{:.1}' fill='{RED}' fill-opacity='0.10' stroke='{RED}' stroke-width='2' stroke-dasharray='6 5'/>", r * k);
            text(&mut o, x - 5.0, y + 7.0, 20.0, RED, "?");
        }
        if s.lie.hinted && m.checked < 1.0 {
            // The fairness rule: a costly lie has a second, faint question mark from the start. A circle, never the place itself.
            let (at, r) = m.search(&law);
            let (x, y) = q(at);
            let _ = write!(o, "<circle cx='{x:.1}' cy='{y:.1}' r='{:.1}' fill='none' stroke='{INK}' stroke-width='1.5' stroke-dasharray='3 5'/>", r * k);
            text(&mut o, x - 5.0, y + 6.0, 17.0, INK, "?");
        }
        if m.ink > 0.0 {
            let (x, y) = q(m.real);
            let len = std::f32::consts::TAU * 17.0;
            let _ = write!(o, "<circle cx='{x:.1}' cy='{y:.1}' r='17' fill='none' stroke='{INK}' stroke-width='5' stroke-dasharray='{:.1} {len:.1}'/>", m.ink * len);
            if m.ink >= 1.0 { text(&mut o, x - 6.0, y + 7.0, 20.0, INK, "2") }
        }
    }
    text(&mut o, 905.0, 640.0, 14.0, INK, "blue = the player's walk");
    text(&mut o, 905.0, 665.0, 14.0, INK, "shaking pencil = the source is not sure");
    text(&mut o, 905.0, 690.0, 14.0, INK, "red cross = he looked, it is not there");
    text(&mut o, 905.0, 715.0, 14.0, INK, "thick ink = seen with his own eyes");
    page(1310.0, 1310.0, &o)
}

fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");
    let dir = format!("{root}artifacts/wave7/mission");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(format!("{dir}/hostage.svg"), hostage()).unwrap();
    std::fs::write(format!("{dir}/map.svg"), map()).unwrap();
    // The proposal against today's map code: every quoted text must still be there.
    let (mut found, mut lost, mut table) = (0, 0, String::new());
    for s in &STAKES {
        let prefix = format!("l{:02}_", s.level);
        let file = std::fs::read_dir(format!("{root}crates/co_world/src/maps")).unwrap().map(|f| f.unwrap().path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with(&prefix)).unwrap();
        let src = std::fs::read_to_string(file).unwrap();
        let mut look = |a: &str| if src.contains(a) { found += 1 } else { lost += 1; println!("LOST M{}: {a}", s.level) };
        s.secrets.iter().for_each(|p| look(p.anchor));
        look(s.lie.anchor);
        for c in [Some(s.timed.miss), s.captive.map(|c| c.dies)].into_iter().flatten() {
            if let Change::Moves { to: p, .. } | Change::Adds { at: p, .. } = c { look(p.anchor) }
        }
        let _ = writeln!(table, "M{:<2} {:>3.0} s for {:>4}, {:>3.0} m{}  | {}\n      missed: {:?}\n      lie: {} | {:?}\n      secrets: {}", s.level, s.total_s(&ClockLaw::default()), s.timed.objective, s.timed.way_m, if s.timed.hurry { " running" } else { "" }, s.timed.starts, s.timed.miss, s.lie.says, s.lie.real, s.secrets.iter().map(|p| format!("{} {:?}", p.name, p.at)).collect::<Vec<_>>().join("; "));
    }
    std::fs::write(format!("{dir}/stakes.txt"), &table).unwrap();
    println!("map anchors found {found}, lost {lost}");
    for l in table.lines().step_by(4) { println!("{l}") }
}
