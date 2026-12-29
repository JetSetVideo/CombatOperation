//! Draws the AMMO law: `cargo run -p co_law --example ammo_sheet` -> artifacts/wave7/vitals/ammo.svg
use co_law::ammo::*;
use glam::Vec2;
use std::fmt::Write;

const INK: &str = "#1a1712";

fn text(s: &mut String, x: f32, y: f32, px: f32, t: &str) {
    let _ = write!(s, "<text x='{x}' y='{y}' font-family='Helvetica' font-size='{px}' fill='{INK}'>{t}</text>");
}
fn round(s: &mut String, c: &Cartridge, at: Vec2, size: Vec2, st: Round) {
    let p: Vec<String> = c.outline().iter().map(|q| format!("{:.2},{:.2}", at.x + q.x * size.x, at.y + (1.0 - q.y) * size.y)).collect();
    let (fill, line) = match st { Round::Full => ("#c8952e", INK), Round::Last => ("#c4281c", INK), Round::Spent => ("none", "#a39a86") };
    let _ = write!(s, "<polygon points='{}' fill='{fill}' stroke='{line}' stroke-width='{}'/>", p.join(" "), (size.x * 0.12).clamp(0.5, 2.0));
}

fn main() {
    let law = AmmoLaw::default();
    let mut s = format!("<svg xmlns='http://www.w3.org/2000/svg' width='1200' height='1200'><rect width='1200' height='1200' fill='#f4ecd8'/>");
    text(&mut s, 30.0, 40.0, 26.0, "AMMO: one drawn cartridge per round");
    text(&mut s, 30.0, 72.0, 15.0, "The fourteen shapes, same scale (40 mm cut to size)");
    let mut x = 40.0;
    for c in &CARTRIDGES {
        let k = if c.case > 30.0 { 0.6 } else { 0.8 };
        let size = Vec2::new(c.case, c.len) * k;
        round(&mut s, c, Vec2::new(x, 230.0 - size.y), size, Round::Full);
        text(&mut s, x - 8.0, 248.0, 11.0, c.id);
        x += 82.0;
    }
    text(&mut s, 30.0, 285.0, 15.0, "Magazines in the real box, 220 x 44 px, drawn at 1.6: loaded / size. Red = last quarter, outline = spent");
    let k = 1.6;
    for (i, (id, n, left)) in [
        ("gl40", 1, 1), ("Nato762", 5, 1), ("Magnum357", 6, 4), ("Acp45", 7, 7), ("Bmg50", 10, 6), ("Para9", 15, 9), ("Nato762", 20, 13), ("Nato556", 30, 30), ("Para9", 32, 8), ("Acp45", 50, 31), ("Nato556", 75, 50), ("Para9", 100, 100),
    ].into_iter().enumerate() {
        let (ox, oy) = (40.0 + (i % 3) as f32 * 385.0, 320.0 + (i / 3) as f32 * 100.0);
        let c = cartridge(id);
        let r = row_layout(n, 220.0, 44.0, &c, &law);
        let _ = write!(s, "<rect x='{ox}' y='{oy}' width='352' height='70.4' fill='none' stroke='#d8caa6'/>");
        (0..n).for_each(|j| round(&mut s, &c, Vec2::new(ox, oy) + r.at(j) * k, r.icon * k, r.state(j, left, &law)));
        text(&mut s, ox, oy - 4.0, 12.0, &format!("{id} {left}/{n}, icon {:.0} x {:.0} px", r.icon.x, r.icon.y));
        println!("{id:12} {left:3}/{n:3}: {} rows of {}, icon {:.1} x {:.1} px", r.rows, r.per_row, r.icon.x, r.icon.y);
    }
    // Belt from above.
    text(&mut s, 30.0, 745.0, 15.0, "Belt from above, buckle at the top: 3, 2, 1, 0 rifle magazines");
    for n in 0..4u32 {
        let c = Vec2::new(130.0 + 170.0 * n as f32, 870.0);
        let _ = write!(s, "<ellipse cx='{}' cy='{}' rx='51' ry='51' fill='#ded2b4' stroke='{INK}' stroke-width='3'/><rect x='{}' y='{}' width='12' height='7' fill='{INK}'/><rect x='{}' y='{}' width='14' height='34' fill='none' stroke='{INK}' stroke-width='2'/>", c.x, c.y, c.x - 6.0, c.y - 57.0, c.x + 52.0, c.y - 15.0);
        for (p, a) in belt_slots(3 - n, 0.07, &law) {
            let q = c + Vec2::new(p.x, p.z) * 360.0;
            let _ = write!(s, "<rect x='-12.6' y='-5' width='25.2' height='10' fill='#5b5344' stroke='{INK}' stroke-width='2' transform='translate({:.1} {:.1}) rotate({:.1})'/>", q.x, q.y, -a.to_degrees());
        }
    }
    text(&mut s, 60.0, 960.0, 12.0, "outline on the right hip = holster");
    // The case.
    text(&mut s, 730.0, 745.0, 15.0, "Case from the side at 0, 25, 50, 75, 100 % of 1.6 s");
    for i in 0..5 {
        let p = case_pose(law.open_s * i as f32 * 0.25 + 1e-4 * i as f32, &law);
        let (x, y) = (735.0 + 90.0 * i as f32, 890.0);
        let _ = write!(s, "<rect x='{x}' y='{y}' width='54' height='30' fill='#6d7a4a' stroke='{INK}' stroke-width='3'/><line x1='{}' y1='{y}' x2='{}' y2='{y}' stroke='{INK}' stroke-width='7' transform='rotate({:.1} {} {y})'/>", x, x + 54.0, p.lid_deg, x + 54.0);
        let hand = Vec2::new(x - 24.0 + 24.0 * p.reach + 24.0 * p.lift, y - 38.0 + 38.0 * p.reach - 46.0 * p.lift);
        let _ = write!(s, "<circle cx='{:.1}' cy='{:.1}' r='8' fill='#e3b48c' stroke='{INK}' stroke-width='2'/>", hand.x, hand.y);
        if p.lift > 0.0 { round(&mut s, &cartridge("Nato556"), hand + Vec2::new(6.0, -26.0), Vec2::new(6.0, 26.0), Round::Full); }
        text(&mut s, x, 940.0, 12.0, &format!("lid {:.0}", p.lid_deg));
    }
    s.push_str("</svg>");
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/vitals");
    std::fs::create_dir_all(out).unwrap();
    std::fs::write(format!("{out}/ammo.svg"), s).unwrap();
}
