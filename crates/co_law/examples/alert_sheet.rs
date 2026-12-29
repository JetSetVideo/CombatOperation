//! Draws the ALERT laws: `cargo run -p co_law --example alert_sheet` -> artifacts/wave7/alert/alert_sheet.svg
use co_law::alert::*;
use std::fmt::Write;

const INK: [&str; 5] = ["#f4ecd8", "#9a9a94", "#e8c21a", "#e8791a", "#d0201a"];

fn text(o: &mut String, x: f32, y: f32, size: u32, s: &str) {
    let _ = writeln!(o, "<text x='{x:.0}' y='{y:.0}' font-size='{size}' font-family='Helvetica' fill='#1a1613'>{s}</text>");
}

/// The scene: a noise, a guard who half sees, one who tells, a fight, then the player hides.
fn story(o: &mut String, x0: f32, y0: f32) {
    let (w, h, total) = (1100.0, 230.0, 150.0);
    let (law, pl) = (AlertLaw::default(), PressureLaw::default());
    let (mut s, mut l) = (SceneAlert::default(), Latch::default());
    let (mut line, mut prs) = (String::new(), String::new());
    let mut from = 0.0;
    let px = |t: f32| x0 + t / total * w;
    let bar = |o: &mut String, a: f32, b: f32, l: Level| {
        let _ = writeln!(o, "<rect x='{:.1}' y='{y0}' width='{:.1}' height='{h}' fill='{}' opacity='0.45'/>", px(a), px(b) - px(a), INK[l as usize]);
    };
    for i in 0..(total * 20.0) as usize {
        let t = i as f32 / 20.0;
        let man = |own, combat, since: f32| Report { own, combat, age_s: 0.0, told_s: t - since };
        let mut r = vec![];
        if (4.0..6.0).contains(&t) { r.push(man(0.3, false, 4.0)) }
        if (14.0..20.0).contains(&t) { r.extend([man(0.45, false, 14.0), man(0.4, false, 15.0), man(0.4, false, 15.0)]) }
        if (24.0..30.0).contains(&t) { r.push(man(0.9, false, 24.0)) }
        if (30.0..38.0).contains(&t) { r.push(man(1.0, true, 24.0)) }
        let p = pressure(&r, &pl);
        s.step(0.05, p, &law);
        if let Some((a, b)) = l.step(s.a, 0.05, &law) {
            bar(o, from, t, a);
            println!("{t:6.2} s  {a:?} -> {b:?}  a = {:.3}", s.a);
            from = t;
        }
        if i % 4 == 0 {
            let _ = write!(line, "{:.1},{:.1} ", px(t), y0 + h * (1.0 - s.a));
            let _ = write!(prs, "{:.1},{:.1} ", px(t), y0 + h * (1.0 - p));
        }
    }
    bar(o, from, total, l.level);
    for e in &ENTER[1..] {
        let y = y0 + h * (1.0 - e);
        let _ = writeln!(o, "<line x1='{x0}' x2='{}' y1='{y}' y2='{y}' stroke='#1a1613' stroke-dasharray='3 5'/>", x0 + w);
    }
    let _ = writeln!(o, "<polyline points='{prs}' fill='none' stroke='#2b5f8a' stroke-width='2'/><polyline points='{line}' fill='none' stroke='#1a1613' stroke-width='4'/>");
    for t in (0..=150).step_by(10) {
        text(o, px(t as f32) - 6.0, y0 + h + 16.0, 12, &t.to_string());
    }
    text(o, x0, y0 - 8.0, 17, "Scene alert over 150 s (black), what the guards report (blue), latched level (colour)");
}

fn fan(o: &mut String, cx: f32, cy: f32, c: &Cone, light: f32, name: &str) {
    let px = 1.7;
    let fill = if light < 0.5 { "#23304f" } else { "#d0201a" };
    for i in -24..24 {
        for j in 0..34 {
            let (a, r) = (i as f32 * 5.0, j as f32 * 2.5);
            let v = lobe(c, a + 2.5, r + 1.25, light);
            if v < 0.02 { continue }
            let at = |a: f32, r: f32| (cx + a.to_radians().sin() * r * px, cy - a.to_radians().cos() * r * px);
            let (p, q, s, t) = (at(a, r), at(a + 5.0, r), at(a + 5.0, r + 2.5), at(a, r + 2.5));
            // Square root: the eye should find the border at the score floor (0.04).
            let _ = writeln!(o, "<path d='M{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}Z' fill='{fill}' opacity='{:.2}'/>", p.0, p.1, q.0, q.1, s.0, s.1, t.0, t.1, v.sqrt());
        }
    }
    let _ = writeln!(o, "<circle cx='{cx}' cy='{cy}' r='4' fill='#1a1613'/>");
    text(o, cx - 45.0, cy + 36.0, 14, name);
}

fn main() {
    let mut o = String::from("<svg xmlns='http://www.w3.org/2000/svg' width='1500' height='1500' viewBox='0 0 1240 1500'><rect x='-130' width='1500' height='1500' fill='#f4ecd8'/>\n");
    story(&mut o, 60.0, 50.0);

    text(&mut o, 60.0, 345.0, 17, "Vision by role, Regular, walking, full light (same scale; tip of the guard's far lobe = 55 m)");
    let law = ConeLaw::default();
    for (i, r) in Role::ALL.into_iter().enumerate() {
        fan(&mut o, 130.0 + 165.0 * i as f32, 505.0, &cone(r, Rank::Regular, Posture::Walks, &law), 1.0, &format!("{r:?}"));
    }
    text(&mut o, 60.0, 570.0, 17, "One guard: ranks, postures, night");
    let g = |r, p| cone(Role::Guard, r, p, &law);
    let row = [
        (g(Rank::Recruit, Posture::Walks), 1.0, "Recruit"),
        (g(Rank::Elite, Posture::Walks), 1.0, "Elite"),
        (g(Rank::Regular, Posture::Sits), 1.0, "sits"),
        (g(Rank::Regular, Posture::Smokes), 1.0, "smokes"),
        (g(Rank::Regular, Posture::Searches), 1.0, "searches"),
        (g(Rank::Regular, Posture::Aims), 1.0, "aims"),
        (g(Rank::Regular, Posture::Walks), 0.1, "night 0.1"),
    ];
    for (i, (c, light, name)) in row.iter().enumerate() {
        fan(&mut o, 130.0 + 165.0 * i as f32, 730.0, c, *light, name);
    }

    text(&mut o, 60.0, 800.0, 17, "Behaviour table (Regular; R / E = different for Recruit / Elite). Red frame = shoots on sight");
    for (i, l) in Level::ALL.into_iter().enumerate() {
        let x = 160.0 + 205.0 * i as f32;
        let _ = writeln!(o, "<rect x='{x}' y='812' width='200' height='24' fill='{}' stroke='#1a1613'/>", INK[i]);
        text(&mut o, x + 6.0, 829.0, 14, &format!("{l:?}"));
        for (j, r) in Role::ALL.into_iter().enumerate() {
            let y = 838.0 + 40.0 * j as f32;
            let q = order(l, Rank::Regular, r);
            let hot = q.fire == Fire::OnSight;
            let _ = writeln!(o, "<rect x='{x}' y='{y}' width='200' height='37' fill='none' stroke='{}' stroke-width='{}'/>", if hot { INK[4] } else { "#1a1613" }, if hot { 3 } else { 1 });
            text(&mut o, x + 6.0, y + 16.0, 13, &format!("{:?}, gun {:?}, x{}", q.duty, q.gun, q.group));
            let mut diff = String::new();
            for (k, n) in [(Rank::Recruit, "R"), (Rank::Elite, "E")] {
                let d = order(l, k, r);
                if d != q { let _ = write!(diff, "{n}: {:?} {:?} x{} ", d.duty, d.gun, d.group); }
            }
            text(&mut o, x + 6.0, y + 31.0, 10, &diff);
            if i == 0 { text(&mut o, 60.0, y + 22.0, 14, &format!("{r:?}")); }
        }
    }

    // What he takes over from an ally, over time.
    let (x0, y0, w, h) = (60.0, 1180.0, 520.0, 250.0);
    text(&mut o, x0, y0 - 8.0, 17, "Contagion: what a Regular takes over from one ally he sees (45 s)");
    for (k, act) in Act::ALL[1..].iter().enumerate() {
        let mut pts = String::new();
        for i in 0..=180 {
            let t = i as f32 / 4.0;
            let v = contagion(Rank::Regular, &Seen { act: *act, by: Rank::Regular, clarity: 0.6, seen_s: t }, &ContagionLaw::default());
            let _ = write!(pts, "{:.1},{:.1} ", x0 + t / 45.0 * w, y0 + h * (1.0 - v));
        }
        let col = ["#9a9a94", "#b59a10", "#2b5f8a", "#e8791a", "#5a2a6a", "#d0201a"][k];
        let _ = writeln!(o, "<polyline points='{pts}' fill='none' stroke='{col}' stroke-width='3'/>");
        text(&mut o, x0 + 60.0, y0 + h * (1.0 - act.worth() * 0.85) + if *act == Act::Aims { 14.0 } else { -5.0 }, 13, &format!("{act:?}"));
    }
    // Tempo and panic.
    let x0 = 680.0;
    text(&mut o, x0, y0 - 8.0, 17, "Tempo of idle and rounds against scene alert (full height = 1.3)");
    for (r, role, col) in [(Rank::Recruit, Role::Guard, "#9a9a94"), (Rank::Regular, Role::Guard, "#1a1613"), (Rank::Elite, Role::Guard, "#d0201a"), (Rank::Regular, Role::Dog, "#2b5f8a")] {
        let mut pts = String::new();
        for i in 0..=100 {
            let a = i as f32 / 100.0;
            let _ = write!(pts, "{:.1},{:.1} ", x0 + a * w, y0 + h * (1.0 - tempo(a, r, role, &GuardLaw::default()) / 1.3));
        }
        let _ = writeln!(o, "<polyline points='{pts}' fill='none' stroke='{col}' stroke-width='3'/>");
        println!("tempo {r:?} {role:?}: calm {:.2}, hunt {:.2}, red {:.2}", tempo(0.0, r, role, &GuardLaw::default()), tempo(0.65, r, role, &GuardLaw::default()), tempo(1.0, r, role, &GuardLaw::default()));
    }
    for x in [60.0, x0] {
        let _ = writeln!(o, "<path d='M{x} {y0}V{}H{}' fill='none' stroke='#1a1613'/>", y0 + h, x + w);
    }
    for r in Rank::ALL {
        println!("panic at red, nobody down / 3 down and alone, {r:?}: {:.2} {:.2}", panic01(Level::OpenFire, r, Role::Guard, 0, false, &GuardLaw::default()), panic01(Level::OpenFire, r, Role::Guard, 3, true, &GuardLaw::default()));
    }
    text(&mut o, x0, y0 + h + 18.0, 13, "grey Recruit, black Regular, red Elite, blue Dog");
    text(&mut o, 60.0, y0 + h + 18.0, 13, "clarity 0.6; full height = 1.0 in scene units");
    o.push_str("</svg>\n");
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/alert");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/alert_sheet.svg"), o).unwrap();
}
