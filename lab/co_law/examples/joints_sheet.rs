//! Draws the joint laws: `cargo run --offline --example joints_sheet` -> artifacts/wave7/joints/joints.svg
use co_law::joints::{Dof::*, *};
use co_law::alert::{GuardLaw, Rank, Role};
use co_law::param::rand01;
use glam::{Mat3, Quat, Vec3};
use std::fmt::Write;

const INK: &str = "#1b1a18";
const RED: &str = "#c8321f";
const GREY: &str = "#b9b1a2";

struct Sheet(String);

impl Sheet {
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: &str) {
        let _ = writeln!(self.0, "<line x1='{:.1}' y1='{:.1}' x2='{:.1}' y2='{:.1}' stroke='{c}' stroke-width='{w}' stroke-linecap='round'/>", a.0, a.1, b.0, b.1);
    }
    fn path(&mut self, p: &[(f32, f32)], w: f32, c: &str, fill: &str) {
        let pts: String = p.iter().map(|q| format!("{:.1},{:.1} ", q.0, q.1)).collect();
        let tag = if fill == "none" { "polyline" } else { "polygon" };
        let _ = writeln!(self.0, "<{tag} points='{pts}' stroke='{c}' stroke-width='{w}' fill='{fill}' stroke-linejoin='round'/>");
    }
    fn dot(&mut self, p: (f32, f32), r: f32, c: &str) {
        let _ = writeln!(self.0, "<circle cx='{:.1}' cy='{:.1}' r='{r}' fill='{c}'/>", p.0, p.1);
    }
    fn text(&mut self, p: (f32, f32), size: f32, t: &str) {
        let _ = writeln!(self.0, "<text x='{:.1}' y='{:.1}' font-size='{size}' font-family='Helvetica' fill='{INK}'>{t}</text>", p.0, p.1);
    }
}

/// What the shipped code draws, and the angle between that head and the head hit box (which has no `head_look`).
struct Old { c: HeadChain, roll: f32, neck_tilt: f32, box_off: f32 }

/// PORT of the shipped pose, long gun, 1.8 m body: `co_motion::locomotion::step` (qh, protract, WELD_SHIFT, shrug, ShoulderL protraction)
/// then `co_body::face::{head_rot, head_look}`. Read 28 Dec 2026. `ads` 0..1, `pa` = aim pitch rad, `crouch` 0..1. Origin = base of the neck.
fn shipped(ads: f32, pa: f32, crouch: f32) -> Old {
    let (cheek, blade) = (0.26 * ads, -0.55f32);
    let lean = 0.35 * crouch * (1.0 - 0.5 * ads);
    let chest = Quat::from_rotation_y(blade) * Quat::from_rotation_x(-lean + 0.2 * pa);
    let (rc, fc) = (chest * Vec3::X, chest * Vec3::NEG_Z);
    let qs = chest * Quat::from_rotation_x(0.25 * pa);
    let (rs, us) = (qs * Vec3::X, qs * Vec3::Y);
    let qh = Quat::from_rotation_z(-cheek - 0.25 * ads) * Quat::from_rotation_x(-lean * 0.3 + pa * 0.55 - 1.7 * cheek);
    let skull = qh * Vec3::Y * NECK_M + fc * 0.05 * ads * (1.0 - 0.6 * crouch) + rc * 0.06 * ads;
    let shoulder = [rs * -0.212 - us * 0.0396 + fc * 0.09 + rc * 0.03, rs * 0.212 + us * (0.05 * ads - 0.0396)];
    // head_rot: up = skull axis, right = the chest's right (shoulder to shoulder, made square to the chest axis) made square to the skull.
    let square = |v: Vec3, up: Vec3| (v - up * v.dot(up)).normalize();
    let up = qh * Vec3::Y;
    let right = square(square(shoulder[1] - shoulder[0], chest * Vec3::Y), up);
    let head = Quat::from_mat3(&Mat3::from_cols(right, up, -up.cross(right)));
    // head_look toward the aim: a yaw about the vertical, then a pitch about the skull's own right.
    let f = head * Vec3::NEG_Z;
    let h1 = Quat::from_rotation_y(-(-f.x).atan2(-f.z)) * head;
    let q = Quat::from_axis_angle(h1 * Vec3::X, (pa - (h1 * Vec3::NEG_Z).y.asin()).clamp(-0.52, 0.52)) * h1;
    let c = HeadChain { shoulder, skull, crown: skull + q * Vec3::Y * SKULL_M, eye: [-1.0f32, 1.0].map(|x| skull + q * Vec3::new(x * 0.032, 0.124, -0.09)) };
    Old { c, roll: -((q * Vec3::X).y.asin()).to_degrees(), neck_tilt: skull.angle_between(Vec3::Y).to_degrees(), box_off: q.angle_between(head).to_degrees() }
}

/// Seen from the front: his right is on the left of the picture.
fn bust(s: &mut Sheet, o: (f32, f32), c: &HeadChain, gun: Option<f32>, title: &str, note: &str) {
    let at = |v: Vec3| (o.0 - v.x * 460.0, o.1 - v.y * 460.0);
    let chest = at(Vec3::new(0.0, -0.22, 0.0));
    s.path(&[at(c.shoulder[1]), at(Vec3::new(0.0, -0.035, 0.0)), at(c.shoulder[0])], 9.0, INK, "none");
    s.line(at(Vec3::ZERO), chest, 9.0, INK);
    s.line(at(Vec3::ZERO), at(c.skull), 12.0, RED);
    // A skull egg along skull -> crown.
    let (a, b) = (at(c.skull), at(c.crown));
    let (ux, uy) = ((b.0 - a.0) * 0.5, (b.1 - a.1) * 0.5);
    let egg: Vec<_> = (0..40).map(|i| {
        let t = i as f32 / 40.0 * std::f32::consts::TAU;
        (a.0 + ux + ux * t.cos() - uy * 0.72 * t.sin(), a.1 + uy + uy * t.cos() + ux * 0.72 * t.sin())
    }).collect();
    s.path(&egg, 3.0, INK, "#f7f2e6");
    c.eye.iter().for_each(|e| s.dot(at(*e), 5.0, INK));
    let (l, r) = (at(c.eye[0]), at(c.eye[1]));
    let (dx, dy) = (l.0 - r.0, l.1 - r.1);
    s.line((r.0 - dx * 1.4, r.1 - dy * 1.4), (l.0 + dx * 1.4, l.1 + dy * 1.4), 2.0, RED);
    s.line((o.0 - 85.0, (l.1 + r.1) * 0.5), (o.0 + 85.0, (l.1 + r.1) * 0.5), 1.0, GREY);
    if let Some(x) = gun {
        let e = c.eye[usize::from(x > 0.0)];
        let g = at(Vec3::new(e.x, e.y - 0.055, 0.0));
        let _ = writeln!(s.0, "<circle cx='{:.1}' cy='{:.1}' r='11' fill='none' stroke='{INK}' stroke-width='4'/>", g.0, g.1);
    }
    c.shoulder.iter().for_each(|p| s.dot(at(*p), 10.0, INK));
    s.text((o.0 - 120.0, o.1 + 128.0), 15.0, title);
    s.text((o.0 - 120.0, o.1 + 147.0), 12.0, note);
}

/// Which pairs of two neighbours are allowed: grey dots = asked and refused, black = allowed, red = where a refused one lands.
#[allow(clippy::too_many_arguments)]
fn region(s: &mut Sheet, o: (f32, f32), rows: &[Row], x: (Dof, f32, f32, &str), y: (Dof, f32, f32, &str), title: &str) {
    let w = 210.0;
    let at = |a: f32, b: f32| (o.0 + (a - x.1) / (x.2 - x.1) * w, o.1 - (b - y.1) / (y.2 - y.1) * w);
    s.path(&[(o.0, o.1), (o.0 + w, o.1), (o.0 + w, o.1 - w), (o.0, o.1 - w)], 1.0, GREY, "#f7f2e6");
    for i in 0..=20 {
        for j in 0..=20 {
            let (a, b) = (x.1 + (x.2 - x.1) * i as f32 / 20.0, y.1 + (y.2 - y.1) * j as f32 / 20.0);
            let mut q = Angles::default();
            q.set(y.0, b);
            let share = if x.0 == NeckYaw { q.set(HeadYaw, a * 0.5); 0.5 } else { 1.0 };
            q.set(x.0, a * share);
            let p = project(&q, rows);
            if p == q {
                s.dot(at(a, b), 3.2, INK);
            } else {
                s.dot(at(a, b), 1.2, GREY);
                s.dot(at(p.get(x.0) / share, p.get(y.0)), 2.0, RED);
            }
        }
    }
    s.text((o.0, o.1 - w - 10.0), 14.0, title);
    s.text((o.0, o.1 + 16.0), 12.0, &format!("{}  {:.0}..{:.0}", x.3, x.1, x.2));
    s.text((o.0, o.1 + 31.0), 12.0, &format!("up: {}  {:.0}..{:.0}", y.3, y.1, y.2));
}

/// Side view, walking to the right.
fn foot(s: &mut Sheet, o: (f32, f32), f: &FootRoll, slope: f32, label: &str) {
    let k = 330.0;
    let dir = |deg: f32, l: f32| (deg.to_radians().cos() * l * k, -deg.to_radians().sin() * l * k);
    let g = dir(slope, 0.16);
    s.line((o.0 - g.0, o.1 - g.1), (o.0 + g.0, o.1 + g.1), 1.5, GREY);
    // Heel up turns the sole down toward the ball. The ball touches, unless the toes point up (then the heel does).
    let sole = slope - f.sole;
    let back = dir(sole, 0.189);
    let lift = if f.planted { 0.0 } else { 26.0 };
    let ball = if f.sole < 0.0 { let h = (o.0 - dir(slope, 0.189).0, o.1 - dir(slope, 0.189).1 - lift); (h.0 + back.0, h.1 + back.1) } else { (o.0, o.1 - lift) };
    let heel = (ball.0 - back.0, ball.1 - back.1);
    let up = dir(sole + 90.0, 0.07);
    let ankle = (heel.0 + back.0 * 0.28 + up.0, heel.1 + back.1 * 0.28 + up.1);
    let mid = dir(sole + f.ball, 0.036);
    let tip = dir(sole + f.ball - f.toe, 0.036);
    s.path(&[heel, ankle, ball, heel], 5.0, INK, "#f7f2e6");
    s.path(&[ball, (ball.0 + mid.0, ball.1 + mid.1), (ball.0 + mid.0 + tip.0, ball.1 + mid.1 + tip.1)], 7.0, RED, "none");
    s.text((o.0 - 50.0, o.1 + 56.0), 11.0, label);
}

/// A leg from the hip, side view, facing right.
fn leg(s: &mut Sheet, o: (f32, f32), a: &Angles, c: &str) {
    let dir = |p: (f32, f32), deg: f32, l: f32| (p.0 + deg.to_radians().sin() * l, p.1 + deg.to_radians().cos() * l);
    let g = |d| a.get(d);
    let knee = dir(o, g(Dof::HipFlexL), 72.0);
    let shin = g(Dof::HipFlexL) - g(Dof::KneeL);
    let ankle = dir(knee, shin, 66.0);
    let ball = dir(ankle, shin + 90.0 + g(Dof::AnkleL), 26.0);
    let toe = dir(ball, shin + 90.0 + g(Dof::AnkleL) + g(Dof::BallL), 12.0);
    s.path(&[(o.0, o.1 - 60.0), o, knee, ankle, ball], 7.0, c, "none");
    s.line(ball, toe, 6.0, RED);
}

fn graph(s: &mut Sheet, o: (f32, f32), title: &str, x: &str, curves: &[(&str, &dyn Fn(f32) -> f32)]) {
    let (w, h) = (250.0, 120.0);
    s.path(&[(o.0, o.1), (o.0 + w, o.1), (o.0 + w, o.1 - h), (o.0, o.1 - h)], 1.0, GREY, "#f7f2e6");
    for (c, f) in curves {
        let p: Vec<_> = (0..=120).map(|i| { let u = i as f32 / 120.0; (o.0 + u * w, o.1 - f(u).clamp(0.0, 1.0) * h) }).collect();
        s.path(&p, 3.0, c, "none");
    }
    s.text((o.0, o.1 - h - 10.0), 14.0, title);
    s.text((o.0, o.1 + 16.0), 12.0, x);
}

fn main() {
    let law = JointLaw::default();
    let rows = limits(&law, &Wound::default());
    let mut s = Sheet("<svg xmlns='http://www.w3.org/2000/svg' width='1560' height='1560' viewBox='0 0 1560 1560'><rect width='1560' height='1560' fill='#e9e1cf'/>\n".into());
    s.text((30.0, 34.0), 22.0, "JOINTS. Cheek weld from the front (his right hand is on the left)");
    let Old { c: old, roll, .. } = shipped(1.0, 0.0, 0.0);
    let weld = |side| { let w = cheek_weld(side, 1.0, 0.0, &law); (head_chain(&w.angles), w.eye_roll) };
    let ((right, r), (left, l)) = (weld(Side::Right), weld(Side::Left));
    let gap = |c: &HeadChain| (c.shoulder[1].y - c.shoulder[0].y) * 100.0;
    bust(&mut s, (190.0, 250.0), &head_chain(&Angles::default()), None, "At rest", "eyes level");
    bust(&mut s, (550.0, 250.0), &old, Some(1.0), "SHIPPED, any shoulder", &format!("eyes {roll:.0} deg, neck {:.1} of 8.1 cm, shoulders {:+.1} cm", old.skull.length() * 100.0, gap(&old)));
    bust(&mut s, (930.0, 250.0), &right, Some(1.0), "NEW, right shoulder", &format!("eyes {r:.1} deg, neck {:.1} cm, shoulders {:+.1} cm", right.skull.length() * 100.0, gap(&right)));
    bust(&mut s, (1300.0, 250.0), &left, Some(-1.0), "NEW, left shoulder", &format!("eyes {l:.1} deg, neck {:.1} cm, shoulders {:+.1} cm", left.skull.length() * 100.0, gap(&left)));
    println!("shipped: eye roll {roll:.1} deg, neck bone {:.1} cm (true 8.1), right eye x {:.1} cm, shoulders {:+.1} cm", old.skull.length() * 100.0, old.eye[1].x * 100.0, gap(&old));
    println!("new:     eye roll {r:.1} deg, neck bone {:.1} cm, right eye x {:.1} cm, shoulders {:+.1} cm", right.skull.length() * 100.0, right.eye[1].x * 100.0, gap(&right));
    println!("shipped by aim, pitch, crouch: eye roll / neck from the vertical / neck length / drawn head against its hit box");
    for (ads, crouch) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (1.0, 1.0)] {
        for pitch in [-30.0f32, 0.0, 30.0] {
            let o = shipped(ads, pitch.to_radians(), crouch);
            print!("  aim {ads} crouch {crouch} pitch {pitch:+}: {:+.1} deg / {:.0} deg / {:.1} cm / {:.0} deg;", o.roll, o.neck_tilt, o.c.skull.length() * 100.0, o.box_off);
        }
        println!();
    }
    let n = head_chain(&cheek_weld(Side::Right, 1.0, 0.0, &law).angles).skull;
    println!("new neck from the vertical {:.0} deg", n.angle_between(Vec3::Y).to_degrees());
    // How far the gun must come to the eye: `pocket` of `grip_targets` against a bore 5.5 cm under the eye.
    let chest = Quat::from_rotation_y(-31.5f32.to_radians());
    for (n, c) in [("shipped", &old), ("new", &right)] {
        let pocket = c.shoulder[1] + chest * Vec3::new(-0.04, 0.03, -0.07);
        println!("{n}: butt pocket x {:.1} y {:.1} cm, bore wanted x {:.1} y {:.1} cm", pocket.x * 100.0, pocket.y * 100.0, c.eye[1].x * 100.0, c.eye[1].y * 100.0 - 5.5);
    }

    // `grip_targets` lets the butt slide at most 3 cm sideways (WELD_IN). What is left between the eye and the sights:
    let sideways = |l: &JointLaw| {
        let w = cheek_weld(Side::Right, 1.0, 0.0, l);
        let c = head_chain(&w.angles);
        let pocket = c.shoulder[1] + Quat::from_rotation_y(w.angles.get(SpineYaw).to_radians()) * Vec3::new(-0.04, 0.03, -0.07);
        ((pocket.x - c.eye[1].x) * 100.0, w.eye_roll)
    };
    let more = JointLaw { weld_neck_deg: 25.0, head_side_deg: 15.0, weld_chest_deg: 0.0, weld_blade_deg: 38.0, ..law.clone() };
    println!("butt to eye, sideways: shipped {:.1} cm, new {:.1} cm, new with every number at its most {:.1} cm (eyes {:.1} deg)", {
        let pocket = old.shoulder[1] + chest * Vec3::new(-0.04, 0.03, -0.07);
        (pocket.x - old.eye[1].x) * 100.0
    }, sideways(&law).0, sideways(&more).0, sideways(&more).1);
    for up in [-60.0, -30.0, 30.0, 60.0] {
        let w = cheek_weld(Side::Right, 1.0, up, &law);
        println!("new at pitch {up:+}: eyes {:.2} deg, eyeballs do {:.1} deg", w.eye_roll, w.eye_pitch_left);
    }

    s.text((30.0, 450.0), 20.0, "Neighbours: black = allowed, red = where a refused pose (small grey) lands");
    region(&mut s, (40.0, 720.0), &rows, (NeckYaw, -80.0, 80.0, "neck + skull turn"), (NeckSide, -50.0, 50.0, "neck tilt"), "Neck");
    region(&mut s, (330.0, 720.0), &rows, (KneeL, 0.0, 150.0, "knee"), (HipFlexL, -30.0, 140.0, "hip flex"), "Knee and hip");
    region(&mut s, (620.0, 720.0), &rows, (KneeL, 0.0, 60.0, "knee"), (AnkleL, -60.0, 40.0, "ankle"), "Knee and ankle");
    region(&mut s, (910.0, 720.0), &rows, (ArmR, 0.0, 200.0, "arm"), (ClavUpR, -20.0, 50.0, "shoulder up"), "Arm and shoulder");
    region(&mut s, (1200.0, 720.0), &rows, (AnkleL, -60.0, 40.0, "ankle"), (BallL, -30.0, 80.0, "ball"), "Ankle and ball");

    s.text((30.0, 800.0), 20.0, "Legs at their limits");
    let numb = limits(&law, &Wound { arm: [0.0; 2], leg: [1.0, 0.0] });
    for (i, (ask, rows, name)) in [
        (vec![(HipFlexL, 140.0)], &rows, "kick, straight knee"), (vec![(HipFlexL, 140.0), (KneeL, 150.0)], &rows, "knee to chest"),
        (vec![(HipFlexL, -60.0)], &rows, "leg behind"), (vec![(HipFlexL, -60.0), (KneeL, 150.0)], &rows, "leg behind, heel up"),
        (vec![(KneeL, 70.0), (HipFlexL, 60.0), (AnkleL, 40.0), (BallL, 80.0)], &rows, "crouch on the toes"), (vec![(HipFlexL, 140.0), (KneeL, 150.0)], &numb, "same as 2, leg wounded"),
    ].into_iter().enumerate() {
        let mut a = Angles::default();
        ask.iter().for_each(|&(d, v)| a.set(d, v));
        let p = project(&a, rows);
        let o = (120.0 + 240.0 * i as f32, 885.0);
        leg(&mut s, o, &p, INK);
        s.text((o.0 - 60.0, 1068.0), 12.0, &format!("{name}: {:.0}/{:.0}/{:.0}/{:.0}", p.get(HipFlexL), p.get(KneeL), p.get(AnkleL), p.get(BallL)));
    }

    for (row, (v, slope, name)) in [(1.4, 0.0, "Walk 1.4 m/s, flat"), (1.4, 20.0, "Walk 1.4 m/s, 20 deg uphill: toes claw")].into_iter().enumerate() {
        let y = 1150.0 + 125.0 * row as f32;
        s.text((30.0, y - 48.0), 15.0, name);
        let on = stance_share(v);
        for i in 0..10 {
            let p = if i < 8 { on * [0.0, 0.1, 0.3, 0.55, 0.7, 0.82, 0.92, 0.999][i] } else { on + (1.0 - on) * [0.3, 0.8][i - 8] };
            let f = foot_roll(p, v, slope, &law);
            foot(&mut s, (110.0 + 142.0 * i as f32, y), &f, slope, &format!("{:.0}%: {:.0}/{:.0}/{:.0}", p * 100.0, f.sole, f.ball, f.toe));
        }
    }

    graph(&mut s, (40.0, 1530.0), "Tone: dead (black), head hit (grey), stun (red)", "0..2 s; stun lasts 1.6 s", &[
        (INK, &|u| tone(Cause::Dead, u * 2.0, &law)), (GREY, &|u| tone(Cause::DeadHead, u * 2.0, &law)), (RED, &|u| tone(Cause::Stun { left: 1.6 - u * 2.0 }, u * 2.0, &law)),
    ]);
    let idle = |u: f32| idle_tempo(u, 1.0, Rank::Regular, Role::Guard, &GuardLaw::default(), &law);
    graph(&mut s, (360.0, 1530.0), "Guard: rate (black), pause / 5 s (red)", "scene alert 0..1, at a post", &[
        (INK, &|u| idle(u).rate / 1.3), (RED, &|u| idle(u).pause_s / 5.0),
    ]);
    // A thrown neck: tone 1 and tone 0 against the same limit.
    let swing = |tone: f32| {
        let (mut x, mut v, hold) = (Angles::default(), Angles::default(), Angles::default());
        v.set(NeckSide, 600.0);
        (0..=120).map(|_| { soft_step(&mut x, &mut v, &hold, &rows, tone, 1.0 / 120.0, &law); x.get(NeckSide) }).collect::<Vec<_>>()
    };
    let (stiff, limp) = (swing(1.0), swing(0.0));
    println!("neck thrown at 600 deg/s, limit 35: peak with tone {:.1}, without {:.1} deg", stiff.iter().cloned().fold(0.0, f32::max), limp.iter().cloned().fold(0.0, f32::max));
    let at = |v: &[f32], u: f32| v[((u * 120.0) as usize).min(120)] / 60.0;
    graph(&mut s, (680.0, 1530.0), "Neck thrown sideways: tone 1 black, 0 red", "0..1 s, 0..60 deg; grey = limit 35", &[(GREY, &|_| 35.0 / 60.0), (INK, &|u| at(&stiff, u)), (RED, &|u| at(&limp, u))]);

    // Cost: poses a few degrees past their limits, as an animation would ask.
    let (mut seed, mut sweeps, n) = (1u64, vec![], 2000);
    let near: Vec<Angles> = (0..n).map(|_| {
        let far = Angles(std::array::from_fn(|_| (rand01(&mut seed) * 2.0 - 1.0) * 90.0));
        let p = project(&far, &rows);
        Angles(std::array::from_fn(|i| p.0[i] + (far.0[i] - p.0[i]) * 0.1))
    }).collect();
    let t = std::time::Instant::now();
    near.iter().for_each(|a| sweeps.push(project_counted(a, &rows).1));
    let us = t.elapsed().as_secs_f64() * 1e6 / n as f64;
    sweeps.sort();
    println!("cost near the limits ({} build, {} rows): {us:.0} us each, sweeps median {} p95 {} worst {}", if cfg!(debug_assertions) { "debug" } else { "release" }, rows.len(), sweeps[n / 2], sweeps[n * 95 / 100], sweeps[n - 1]);

    s.0.push_str("</svg>\n");
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../artifacts/wave7/joints");
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(format!("{dir}/joints.svg"), s.0).unwrap();
}
