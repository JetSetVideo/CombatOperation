//! Draws the HAZARD laws: fan and zones from above, tells, ripple, the way out, the leash. Writes artifacts/wave7/hazard/hazard_sheet.svg
use co_law::hazard::*;
use glam::{Vec2, Vec3};
use std::fmt::Write;

const INK: &str = "#1a1612";
const RED: &str = "#c4261d";
const BLUE: &str = "#1f5f8b";

struct Svg(String);
impl Svg {
    fn path(&mut self, p: &[Vec2], fill: &str, stroke: &str, w: f32, extra: &str) {
        let d: Vec<String> = p.iter().map(|q| format!("{:.1},{:.1}", q.x, q.y)).collect();
        let _ = writeln!(self.0, "<path d='M{}' fill='{fill}' stroke='{stroke}' stroke-width='{w}' stroke-linejoin='round' stroke-linecap='round' {extra}/>", d.join(" L"));
    }
    fn line(&mut self, a: Vec2, b: Vec2, s: &str, w: f32, extra: &str) {
        self.path(&[a, b], "none", s, w, extra);
    }
    fn dot(&mut self, c: Vec2, r: f32, fill: &str, s: &str, w: f32, extra: &str) {
        let _ = writeln!(self.0, "<circle cx='{:.1}' cy='{:.1}' r='{r:.1}' fill='{fill}' stroke='{s}' stroke-width='{w}' {extra}/>", c.x, c.y);
    }
    fn text(&mut self, x: f32, y: f32, size: f32, fill: &str, t: &str) {
        let _ = writeln!(self.0, "<text x='{x:.1}' y='{y:.1}' font-family='Helvetica' font-size='{size}' fill='{fill}'>{t}</text>");
    }
}

/// Harm of a man who reaches the wire at `v` and moves along `dir` at `v` from the CLICK to the blast.
fn escape(dir: Vec2, v: f32, law: &HazardLaw) -> f32 {
    let t = Trap { kind: Kind::Claymore, pos: Vec3::ZERO, yaw: 0.0, live: true };
    let q = Vec2::new(law.wire_ahead_m + law.step_m, 0.0) + dir * v * fuse_s(v, law);
    blast_hp(&t, Vec3::new(q.y, 0.0, -q.x), 1.0, law)
}

fn main() {
    let (law, ll) = (HazardLaw::default(), LeashLaw::default());
    let mut s = Svg(String::new());
    s.0.push_str("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 -135 1400 1400' width='1400' height='1400'><rect y='-135' width='1400' height='1400' fill='#f3ead6'/>");

    // 1. From above. Ahead = up.
    s.text(30.0, 36.0, 21.0, INK, "1. Claymore from above: harm, wire, safe side, guards' circle");
    let (o, k) = (Vec2::new(300.0, 480.0), 44.0);
    let at = |ahead: f32, side: f32| o + Vec2::new(side, -ahead) * k;
    let t = Trap { kind: Kind::Claymore, pos: Vec3::ZERO, yaw: 0.0, live: true };
    let cell = 0.25;
    for i in -8..38 {
        for j in -24..24 {
            let (a, b) = (i as f32 * cell, j as f32 * cell);
            let p = Vec3::new(b, 0.0, -a);
            if guard_keep_out(&t, p, &law) {
                let c = at(a, b) - Vec2::splat(cell * k * 0.5);
                let _ = writeln!(s.0, "<rect x='{:.1}' y='{:.1}' width='11' height='11' fill='#e2c46a' opacity='.55'/>", c.x, c.y);
            }
            let hp = blast_hp(&t, p, 1.0, &law);
            if hp > 0.5 {
                s.dot(at(a, b), 0.7 + 4.6 * (hp / law.fan_hp).sqrt(), RED, "none", 0.0, "opacity='.8'");
            }
        }
    }
    for share in [0.9, 0.5, 0.1] {
        let mut p: Vec<Vec2> = fan_outline(share, 61, &law).iter().map(|q| at(q.x, q.y)).collect();
        let far = p[30];
        p.insert(0, o);
        p.push(o);
        s.path(&p, "none", INK, 2.0, "");
        s.text(far.x + 6.0, far.y - 5.0, 15.0, INK, &format!("{:.0} hp", share * law.fan_hp));
    }
    let mut z: Vec<Vec2> = vec![o];
    z.extend((0..=24).map(|i| (law.zone_deg * (i as f32 / 24.0 - 0.5)).to_radians()).map(|a| at(-a.cos() * law.cut_m, a.sin() * law.cut_m)));
    s.path(&z, "#7fb08a", INK, 2.0, "opacity='.9'");
    s.text(o.x - 62.0, o.y + 74.0, 15.0, INK, "cut from here, crouched");
    s.line(at(law.wire_ahead_m, -law.wire_half_m), at(law.wire_ahead_m, law.wire_half_m), BLUE, 4.0, "");
    s.text(o.x + 92.0, o.y - 84.0, 15.0, BLUE, "wire");
    s.path(&[at(-0.05, -0.3), at(0.1, -0.33), at(0.16, 0.0), at(0.1, 0.33), at(-0.05, 0.3)], INK, INK, 3.0, "");

    // 2. Tells.
    s.text(640.0, 36.0, 21.0, INK, "2. How clearly the tell reads (day, night) and what a sprinter gets");
    let g = |d: f32, v: f32| Vec2::new(660.0 + d * 26.0, 210.0 - v * 140.0);
    s.path(&[g(0.0, 1.05), g(0.0, 0.0), g(13.0, 0.0)], "none", INK, 2.0, "");
    s.line(g(0.0, TELL_READS), g(13.0, TELL_READS), INK, 1.0, "stroke-dasharray='5 5'");
    for (light, c) in [(1.0, RED), (0.0, BLUE)] {
        let p: Vec<Vec2> = (0..=130).map(|i| i as f32 * 0.1).map(|d| g(d, tell(d, light, &law))).collect();
        s.path(&p, "none", c, 3.5, "");
        let r = (0..130).map(|i| i as f32 * 0.1).filter(|d| tell(*d, light, &law) > TELL_READS).last().unwrap();
        s.text(g(r, 0.0).x - 14.0, 228.0, 15.0, c, &format!("{r:.1} m"));
        println!("tell light {light}: reads to {r:.1} m, sprint 6.8 m/s gets {:.2} s, notice {} s", (r - law.step_m) / 6.8, law.notice_s);
        s.text(1015.0, if light > 0.5 { 90.0 } else { 115.0 }, 16.0, c, &format!("{}: {:.2} s at a sprint, needs {:.2}", if light > 0.5 { "day" } else { "night" }, (r - law.step_m) / 6.8, law.notice_s));
    }
    s.text(1015.0, 140.0, 16.0, INK, "never visible: CLICK only, no wound");

    // The drawn signs, as proposals.
    let c = Vec2::new(720.0, 320.0);
    s.dot(c, 46.0, "#ffffff", INK, 1.5, "stroke-dasharray='14 6'");
    s.path(&[c + Vec2::new(-24.0, 6.0), c + Vec2::new(-8.0, 16.0), c + Vec2::new(14.0, 14.0), c + Vec2::new(27.0, 2.0)], "none", INK, 4.0, "");
    s.text(c.x - 72.0, 392.0, 15.0, INK, "1954: sunk ring in snow");
    let c = Vec2::new(930.0, 320.0);
    for i in 0..9 {
        let x = i as f32 * 12.0 - 48.0;
        s.line(c + Vec2::new(x - 60.0, 40.0), c + Vec2::new(x - 20.0, -40.0), "#7d6a4a", 2.0, "");
    }
    s.dot(c, 30.0, "#b99a63", INK, 2.5, "");
    for i in 0..5 {
        s.line(c + Vec2::new(-18.0 + i as f32 * 9.0, -20.0), c + Vec2::new(-18.0 + i as f32 * 9.0, 20.0), INK, 2.5, "");
    }
    s.text(c.x - 78.0, 392.0, 15.0, INK, "1985: mud hatched across");
    let c = Vec2::new(1160.0, 318.0);
    s.path(&[c + Vec2::new(-46.0, -18.0), c + Vec2::new(0.0, -28.0), c + Vec2::new(46.0, -18.0), c + Vec2::new(44.0, 16.0), c + Vec2::new(0.0, 8.0), c + Vec2::new(-44.0, 16.0)], "#5e6b45", INK, 4.0, "");
    s.line(c + Vec2::new(-26.0, 14.0), c + Vec2::new(-34.0, 40.0), INK, 5.0, "");
    s.line(c + Vec2::new(26.0, 14.0), c + Vec2::new(34.0, 40.0), INK, 5.0, "");
    s.line(c + Vec2::new(46.0, 2.0), c + Vec2::new(170.0, 30.0), INK, 2.0, "");
    s.line(c + Vec2::new(96.0, 13.0), c + Vec2::new(122.0, 19.0), "#ffffff", 5.0, "");
    s.text(c.x - 70.0, 392.0, 15.0, INK, "claymore: glint runs along the wire");

    // 3. The way out.
    s.text(640.0, 436.0, 21.0, INK, "3. After the CLICK: harm straight on / turned aside, by speed");
    for (i, (name, v)) in [("sneaks 1.5 m/s", 1.5), ("walks 2.6", 2.6), ("runs 4.6", 4.6), ("sprints 6.8", 6.8)].iter().enumerate() {
        // A runner has to brake first: he gets aside at walking speed at best.
        let (on, y) = (escape(-Vec2::X, *v, &law), 466.0 + i as f32 * 30.0);
        let aside = escape(Vec2::Y * (2.6 / v).min(1.0), *v, &law);
        for (hp, dy, c) in [(on, -13.0, RED), (aside, -2.0, BLUE)] {
            let _ = writeln!(s.0, "<rect x='800' y='{}' width='{:.1}' height='9' fill='{c}'/>", y + dy, hp * 4.0 + 1.0);
        }
        s.text(645.0, y, 15.0, INK, name);
        s.text(1112.0, y, 15.0, INK, &format!("{:.2} s: {on:.0} hp / {aside:.0} hp", fuse_s(*v, &law)));
        println!("click {name}: {:.2} s, on {on:.1}, aside {aside:.1}", fuse_s(*v, &law));
    }

    // 4. Ripple.
    s.text(30.0, 632.0, 21.0, INK, "4. A field of 9 mines, one shot: the ripple stops by rule");
    let field: Vec<Trap> = (0..9).map(|i| Trap { kind: Kind::Mine, pos: Vec3::new((i % 5) as f32 * 1.9 + (i / 5) as f32, 0.0, (i / 5) as f32 * 1.8), yaw: 0.0, live: true }).collect();
    let r = chain(&field, 1, &law);
    println!("chain {r:?}");
    for (i, m) in field.iter().enumerate() {
        let c = Vec2::new(70.0 + m.pos.x * 48.0, 710.0 + m.pos.z * 48.0);
        match r.iter().find(|x| x.0 == i) {
            Some(x) => {
                s.dot(c, 26.0, "#eeb04c", RED, 3.0, "");
                s.text(c.x - 18.0, c.y + 5.0, 14.0, INK, &format!("{:.2} s", x.1));
            }
            None => s.dot(c, 12.0, "none", INK, 2.0, "stroke-dasharray='4 4'"),
        }
    }

    // 5. Leash: four instants, handler left, dog right.
    s.text(30.0, 856.0, 21.0, INK, "5. Leash: heel, scent, found (leaning back), the clip opens");
    let mut l = Leash::default();
    let (mut curve, mut opened, mut shots, mut t) = (vec![], None, vec![], 0.0f32);
    let dist_at = |t: f32| 0.55 + 0.47 * ((t - 1.0) / 1.5).clamp(0.0, 1.0);
    while t < 6.0 && opened.is_none() {
        let (scent, found, may) = ((t > 1.0) as u8 as f32, (t > 3.0) as u8 as f32, t > 3.0);
        if l.step(1.0 / 60.0, scent, found, may, &ll) {
            opened = Some(t);
        }
        let ten = l.tension(dist_at(t), &ll);
        curve.push((t, l.pull, ten));
        for want in [0.8, 2.6, 4.2] {
            if (t - want).abs() < 1.0 / 120.0 {
                shots.push((t, dist_at(t), ten));
            }
        }
        t += 1.0 / 60.0;
    }
    println!("leash: clip opens {:?} s after start (found at 3.0)", opened);
    for (i, (t, d, ten)) in shots.iter().enumerate() {
        let (k, foot) = (105.0, Vec2::new(110.0 + i as f32 * 300.0, 1100.0));
        let lean = lean_deg(*ten, &ll);
        let up = Vec2::from_angle(-(90.0 + lean).to_radians());
        let hip = foot + up * 0.92 * k;
        let neck = foot + up * 1.5 * k;
        s.line(hip, foot + Vec2::new(-14.0, 0.0), INK, 9.0, "");
        s.line(hip, foot + Vec2::new(18.0, 0.0), INK, 9.0, "");
        s.line(hip, neck, INK, 15.0, "");
        s.dot(neck + up * 15.0, 12.0, INK, INK, 1.0, "");
        let hand = neck + Vec2::new(30.0 + 14.0 * ten, 42.0 - 8.0 * ten);
        s.line(neck + up * -4.0, hand, INK, 7.0, "");
        let ring = Vec2::new(hand.x + (d * d - 0.2).max(0.05).sqrt() * k, 1100.0 - 0.55 * k);
        let gap = hand.distance(ring) / k;
        let paid = paid_out(gap, *ten, &ll);
        let sag = (0.375 * gap * (paid - gap)).max(0.0).sqrt();
        let line: Vec<Vec2> = (0..=24).map(|i| i as f32 / 24.0).map(|u| hand.lerp(ring, u) + Vec2::Y * 4.0 * u * (1.0 - u) * sag * k).collect();
        s.path(&line, "none", RED, 3.5, "");
        // Dog: rears up as the pull grows.
        let rise = 26.0 * ten;
        let chest = ring + Vec2::new(4.0, 6.0 - rise * 0.2);
        let rear = chest + Vec2::new(-6.0, 0.0) + Vec2::new(-58.0, rise * 0.8);
        s.line(chest, rear, INK, 17.0, "opacity='.92'");
        s.line(chest, chest + Vec2::new(24.0, -20.0), INK, 12.0, "");
        s.line(rear, Vec2::new(rear.x - 4.0, 1100.0), INK, 7.0, "");
        s.line(chest, Vec2::new(chest.x + 6.0 + rise, 1100.0 - rise), INK, 7.0, "");
        s.text(foot.x - 60.0, 884.0, 15.0, INK, &format!("t {t:.1} s  tension {ten:.2}  lean {lean:.0} deg  sag {:.0} cm", sag * 100.0));
        println!("leash t {t:.1}: gap {gap:.2} m paid {paid:.2} tension {ten:.2} lean {lean:.1} sag {sag:.2}");
    }
    let g = |t: f32, v: f32| Vec2::new(970.0 + t * 62.0, 1085.0 - v * 160.0);
    s.path(&[g(0.0, 1.05), g(0.0, 0.0), g(6.0, 0.0)], "none", INK, 2.0, "");
    s.line(g(0.0, ll.release_at * ll.found_pull), g(6.0, ll.release_at * ll.found_pull), INK, 1.0, "stroke-dasharray='5 5'");
    s.path(&curve.iter().map(|c| g(c.0, c.1)).collect::<Vec<_>>(), "none", BLUE, 3.0, "");
    s.path(&curve.iter().map(|c| g(c.0, c.2)).collect::<Vec<_>>(), "none", RED, 3.0, "");
    if let Some(t) = opened {
        s.line(g(t, 0.0), g(t, 1.05), RED, 2.0, "stroke-dasharray='3 5'");
        s.text(g(t, 0.0).x - 30.0, 1105.0, 15.0, RED, &format!("clip {t:.1} s"));
    }
    s.text(985.0, 912.0, 15.0, BLUE, "will of the dog");
    s.text(1120.0, 912.0, 15.0, RED, "tension of the line");

    // 6. Sites.
    s.text(560.0, 632.0, 21.0, INK, "6. Where: shortcuts of three levels only");
    for (i, (m, name)) in [(1, "M1 castle"), (7, "M7 jungle"), (11, "M11 lair")].iter().enumerate() {
        let of = |k: Kind| SITES.iter().filter(|s| s.mission == *m && s.kind == k).count();
        let year = SITES.iter().find(|s| s.mission == *m).unwrap().year;
        s.text(565.0, 664.0 + i as f32 * 26.0, 17.0, INK, &format!("{name} {year}: {} claymores, {} mines", of(Kind::Claymore), of(Kind::Mine)));
    }
    s.0.push_str("</svg>");
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/hazard");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/hazard_sheet.svg"), &s.0).unwrap();
}
