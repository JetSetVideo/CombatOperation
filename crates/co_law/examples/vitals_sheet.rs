//! Draws the VITALS law: `cargo run -p co_law --example vitals_sheet` -> artifacts/wave7/vitals/vitals.svg
use co_law::vitals::*;
use glam::{Quat, Vec3};
use std::fmt::Write;

const INK: &str = "#1a1712";
const RED: &str = "#c4281c";

fn text(s: &mut String, x: f32, y: f32, px: f32, t: &str) {
    let _ = write!(s, "<text x='{x}' y='{y}' font-family='Helvetica' font-size='{px}' fill='{INK}'>{t}</text>");
}
fn line(s: &mut String, p: &[(f32, f32)], col: &str, w: f32, dash: &str) {
    let d: Vec<String> = p.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
    let _ = write!(s, "<polyline points='{}' fill='none' stroke='{col}' stroke-width='{w}' stroke-dasharray='{dash}'/>", d.join(" "));
}
/// Ring piece, degrees clockwise from the top.
fn ring(s: &mut String, c: (f32, f32), r: f32, w: f32, a: f32, b: f32, col: &str) {
    let p: Vec<_> = (0..=16).map(|i| (a + (b - a) * i as f32 / 16.0).to_radians()).map(|t| (c.0 + r * t.sin(), c.1 - r * t.cos())).collect();
    line(s, &p, col, w, "");
}

fn main() {
    let law = VitalsLaw::default();
    let mut s = format!("<svg xmlns='http://www.w3.org/2000/svg' width='1200' height='1200'><rect width='1200' height='1200' fill='#f4ecd8'/>");
    text(&mut s, 30.0, 40.0, 26.0, "VITALS: what stays, what returns, what it costs");

    // 1. The arc.
    text(&mut s, 30.0, 75.0, 16.0, "Health arc, 5 parts. Pale = the sting that may still return, never past the part it is in.");
    for (k, (hits, label)) in [
        (vec![], "whole"), (vec![(Part::Arm(Side::L), 14.0)], "light arm hit"), (vec![(Part::Gut, 14.0)], "same damage, gut"),
        (vec![(Part::Torso, 28.0), (Part::Leg(Side::R), 11.0)], "chest, then leg"), (vec![(Part::Torso, 81.0)], "last part"), (vec![(Part::Torso, 99.0)], "1 hp"),
    ].into_iter().enumerate() {
        let c = (110.0 + 195.0 * k as f32, 175.0);
        let mut b = Body::default();
        hits.iter().for_each(|(p, d)| { b.hit(*p, *d, &law); });
        let (now, n) = segment_fill(b.hp, b.max, &law);
        let (back, _) = segment_fill(b.returns_to(&law), b.max, &law);
        for i in 0..n {
            let at = |f: f32| -130.0 + (i as f32 + f * 0.94) * 260.0 / n as f32;
            ring(&mut s, c, 62.0, 18.0, at(-0.02), at(1.02), INK);
            ring(&mut s, c, 62.0, 14.0, at(0.0), at(1.0), "#f4ecd8");
            if back[i] > 0.0 { ring(&mut s, c, 62.0, 14.0, at(0.0), at(back[i]), "#eba79a"); }
            if now[i] > 0.0 { ring(&mut s, c, 62.0, 14.0, at(0.0), at(now[i]), RED); }
        }
        let hp = shown_hp(b.hp).to_string();
        text(&mut s, c.0 - 9.0 * hp.len() as f32, c.1 + 12.0, 32.0, &hp);
        text(&mut s, c.0 - 50.0, c.1 + 82.0, 14.0, label);
    }

    // 2. One minute of life: old rule against new.
    let (x0, y0) = (60.0, 520.0);
    text(&mut s, 30.0, 300.0, 16.0, "60 s: leg 12 at 3 s, gut 25 at 25 s, arm 10 at 40 s. Black = new. Grey = today's rule.");
    let xy = |t: f32, hp: f32| (x0 + t * 8.6, y0 - (hp - 40.0) * 3.2);
    for i in 0..=3 {
        let hp = 40.0 + 20.0 * i as f32;
        line(&mut s, &[xy(0.0, hp), xy(60.0, hp)], "#b9ad92", 1.0, "4 4");
        text(&mut s, 30.0, xy(0.0, hp).1 + 5.0, 13.0, &format!("{hp}"));
    }
    let (mut b, mut old, mut cap, mut quiet) = (Body::default(), 100.0f32, 100.0f32, 99.0f32);
    let (mut a, mut o) = (vec![], vec![]);
    for i in 0..1200 {
        let t = i as f32 * 0.05;
        for (at, p, d) in [(3.0, Part::Leg(Side::L), 12.0), (25.0, Part::Gut, 25.0), (40.0, Part::Arm(Side::R), 10.0)] {
            if (t - at as f32).abs() < 0.02 {
                b.hit(p, d, &law);
                (old, quiet) = (old - d, 0.0);
            }
        }
        b.step(0.05, &law);
        quiet += 0.05;
        if quiet >= 5.0 && old < cap {
            old = (old + 0.5).min(cap);
            if old >= cap { cap -= 6.0; }
        }
        a.push(xy(t, b.hp));
        o.push(xy(t, old));
    }
    line(&mut s, &o, "#a39a86", 3.0, "");
    line(&mut s, &a, INK, 4.0, "");

    // 3. Effects by hp.
    let (x0, y0) = (680.0, 520.0);
    text(&mut s, 650.0, 300.0, 16.0, "Effects from 100 hp (left) to 1 hp (right), limbs whole");
    line(&mut s, &[(x0, y0), (x0 + 480.0, y0)], "#b9ad92", 1.0, "");
    let of = |f: &dyn Fn(Effects) -> f32| -> Vec<(f32, f32)> {
        (1..=100).rev().map(|hp| (x0 + (100 - hp) as f32 * 4.8, y0 - 180.0 * f(effects(&Body { hp: hp as f32, ..Body::default() }, &law)))).collect()
    };
    for (k, (name, col, p)) in [
        ("sway x1 to x1.6", INK, of(&|e| e.sway - 1.0)), ("breath x1 to x1.8", "#2b5f8a", of(&|e| e.breath - 1.0)),
        ("trigger pause, s", "#b06a00", of(&|e| e.pause_s)), ("page red", RED, of(&|e| e.page - 0.01)), ("speed lost", "#3c7a3c", of(&|e| 1.0 - e.speed)),
    ].into_iter().enumerate() {
        line(&mut s, &p, col, 3.0, "");
        line(&mut s, &[(x0, 330.0 + 18.0 * k as f32), (x0 + 24.0, 330.0 + 18.0 * k as f32)], col, 4.0, "");
        text(&mut s, x0 + 32.0, 335.0 + 18.0 * k as f32, 13.0, name);
    }

    // 4. Marks on a body that bends its left knee and raises an arm.
    text(&mut s, 30.0, 575.0, 16.0, "Marks move with the limb. Left: fresh. Right: 60 s later, arm up, knee bent.");
    let hits = [(0usize, 0.30, 0.3f32, MarkKind::Blood, 1.0), (0, 0.75, -0.5, MarkKind::Dust, 0.9), (2, 0.6, 0.2, MarkKind::Blood, 0.8), (3, 0.5, -0.2, MarkKind::Tear, 0.9), (4, 0.55, 0.1, MarkKind::Graze, 0.7), (5, 0.4, 0.3, MarkKind::Blood, 0.7)];
    for pose in 0..2 {
        let m = pose as f32;
        let (ox, oy) = (150.0 + 260.0 * m, 1080.0);
        let v = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let knee = v(0.13, 0.5 + 0.06 * m, -0.22 * m);
        let elbow = v(-0.33 - 0.12 * m, 1.12 + 0.33 * m, 0.0);
        let shape = |knee: Vec3, elbow: Vec3, m: f32| [
            (v(0.0, 1.0, 0.0), v(0.0, 1.45, 0.0), 0.16), (v(0.0, 1.62, 0.0), v(0.0, 1.68, 0.0), 0.10), (v(-0.22, 1.42, 0.0), elbow, 0.055),
            (elbow, elbow + v(-0.03, -0.27 + 0.54 * m, 0.0), 0.045), (v(0.1, 0.92, 0.0), knee, 0.08), (knee, knee + v(0.01, -0.42, 0.18 * m), 0.06),
            (v(-0.1, 0.92, 0.0), v(-0.12, 0.5, 0.0), 0.08), (v(-0.12, 0.5, 0.0), v(-0.12, 0.08, 0.0), 0.06), (v(0.22, 1.42, 0.0), v(0.33, 1.12, 0.0), 0.055), (v(0.33, 1.12, 0.0), v(0.35, 0.85, 0.0), 0.045),
        ];
        // Hit while standing, then carried into the second pose.
        let (caps, rest) = (shape(knee, elbow, m), shape(v(0.13, 0.5, 0.0), v(-0.33, 1.12, 0.0), 0.0));
        // Seen from the front: his right hand is on the left of the picture.
        let px = |p: Vec3| (ox + p.x * 270.0, oy - p.y * 270.0);
        for (wide, col) in [(7.0, INK), (0.0, "#ded2b4")] {
            for (a, b, r) in caps {
                let (p, q) = (px(a), px(b));
                let _ = write!(s, "<line x1='{:.1}' y1='{:.1}' x2='{:.1}' y2='{:.1}' stroke='{col}' stroke-width='{:.1}' stroke-linecap='round'/>", p.0, p.1, q.0, q.1, r * 540.0 + wide);
            }
        }
        for (part, u, angle, kind, size) in hits {
            let (a, b, r) = caps[part];
            let p = px(to_world(a, b, Quat::IDENTITY, r, u, to_local(rest[part].0, rest[part].1, Quat::IDENTITY, (rest[part].0 + rest[part].1) * 0.5 + Vec3::new(angle.sin(), 0.0, -angle.cos()) * r).1));
            let r = Mark { part: part as u8, u, angle, kind, size, age: 60.0 * m }.radius(&law) * 270.0;
            let _ = match kind {
                MarkKind::Blood => write!(s, "<circle cx='{:.1}' cy='{:.1}' r='{r:.1}' fill='{RED}'/><circle cx='{0:.1}' cy='{1:.1}' r='2.5' fill='{INK}'/>", p.0, p.1),
                MarkKind::Dust => write!(s, "<circle cx='{:.1}' cy='{:.1}' r='{r:.1}' fill='none' stroke='#8c8064' stroke-width='3' stroke-dasharray='2 3'/>", p.0, p.1),
                MarkKind::Tear => write!(s, "<path d='M{:.1} {:.1} l5 -8 l3 9 l6 -4 l-4 9 l-9 1 z' fill='{INK}'/>", p.0 - 5.0, p.1),
                MarkKind::Graze => write!(s, "<path d='M{:.1} {:.1} l14 -5 m-13 9 l14 -5' stroke='{RED}' stroke-width='2.5'/>", p.0 - 7.0, p.1),
            };
        }
    }

    // 5. A guard's arm.
    let (x0, y0) = (680.0, 850.0);
    text(&mut s, 650.0, 575.0, 16.0, "Guard's arm: 9 mm at 1 s (18 hp), .22 at 9 s (8 hp)");
    let xy = |t: f32, v: f32| (x0 + t * 24.0, y0 - v * 220.0);
    line(&mut s, &[xy(0.0, USELESS), xy(20.0, USELESS)], RED, 1.5, "6 4");
    text(&mut s, x0 + 330.0, xy(0.0, USELESS).1 - 6.0, 13.0, "above: cannot hold a rifle");
    let (mut g, mut p) = (GuardLimbs::default(), vec![]);
    for i in 0..=400 {
        let t = i as f32 * 0.05;
        for (at, d) in [(20, 18.0), (180, 8.0)] {
            if i == at {
                let act = g.hit(Part::Arm(Side::L), d, Some(true), &law);
                text(&mut s, xy(t, 0.0).0 + 6.0, 640.0, 14.0, &format!("{act:?}"));
            }
        }
        g.step(0.05, &law);
        p.push(xy(t, g.limbs[0].bad(&law)));
    }
    line(&mut s, &[xy(0.0, 0.0), xy(20.0, 0.0)], "#b9ad92", 1.0, "");
    line(&mut s, &p, INK, 4.0, "");
    text(&mut s, x0, y0 + 22.0, 13.0, "0 s");
    text(&mut s, x0 + 232.0, y0 + 22.0, 13.0, "10 s");
    text(&mut s, x0 + 465.0, y0 + 22.0, 13.0, "20 s");
    s.push_str("</svg>");
    let out = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/vitals");
    std::fs::create_dir_all(out).unwrap();
    std::fs::write(format!("{out}/vitals.svg"), s).unwrap();
}
