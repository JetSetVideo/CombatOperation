//! MOTION7 row B1: feet on slopes and stairs, landings, the jump (ANIM-2, ANIM-3). `cargo test -p co_motion --test legs -- --nocapture`.
mod strip;
use co_body::{Joint, Pose, Proportions};
use co_motion::*;
use glam::Vec3;
use strip::{sheet, Frame, View};

const DT: f32 = 1.0 / 60.0;

struct Seen {
    knee: [f32; 2],
    ankle: [f32; 2],
    /// Worst gap of a flat planted sole to the ground, deepest joint under it, worst slide of a planted ball, m.
    gap: f32,
    sunk: f32,
    slide: f32,
    lean: f32,
    kinds: [u32; 4],
    frames: Vec<Pose>,
    at: Vec<Vec3>,
}

/// Walk along -z over `g` for 4 s; the first one is not measured. The body's root is on the ground, as in the game.
fn walk(speed: f32, stance: Stance, g: &dyn Fn(f32, f32) -> f32) -> Seen {
    let mut st = MotionState::new(Proportions::default());
    let gait = if speed < 0.05 { Gait::Idle } else if speed < 1.8 { Gait::Walk } else { Gait::Run };
    let mut s = Seen { knee: [999.0, 0.0], ankle: [99.0, -99.0], gap: 0.0, sunk: 0.0, slide: 0.0, lean: 0.0, kinds: [0; 4], frames: vec![], at: vec![] };
    let mut last: Option<MotionState> = None;
    let mut n = 0.0;
    for f in 0..240 {
        let z = -speed * f as f32 * DT;
        let root = Vec3::new(0.0, g(0.0, z), z);
        let p = step(&mut st, &MotionInput { position: root, velocity: Vec3::NEG_Z * speed, grounded: true, stance, gait, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads: 0.0, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: 0.0, ground: g, extra: MotionExtra { joints: true, ..Default::default() } }, DT);
        if f >= 60 {
            let a = limits::measure(&p);
            if std::env::var("M7_T").is_ok() && (0..2).any(|i| a.knee[i] > 139.0 || a.ankle[i] > 26.0) {
                println!("      f {f}: knees {:.0?} ankles {:.0?} planted {} {} down {:.2} {:.2} prog {:.2} {:.2}", a.knee, a.ankle, st.feet[0].planted, st.feet[1].planted, st.feet[0].down_t, st.feet[1].down_t, st.feet[0].progress, st.feet[1].progress);
            }
            for i in 0..2 {
                s.knee = [s.knee[0].min(a.knee[i]), s.knee[1].max(a.knee[i])];
                s.ankle = [s.ankle[0].min(a.ankle[i]), s.ankle[1].max(a.ankle[i])];
            }
            for (i, js) in [[Joint::HeelL, Joint::BallL, Joint::ToeTipL], [Joint::HeelR, Joint::BallR, Joint::ToeTipR]].into_iter().enumerate() {
                let gaps = js.map(|j| {
                    let w = root + p.get(j);
                    w.y - g(w.x, w.z)
                });
                s.sunk = s.sunk.min(gaps[0]).min(gaps[1]).min(gaps[2]);
                let foot = &st.feet[i];
                if foot.planted && foot.heel_up.abs() < 0.02 && foot.down_t > 0.16 {
                    s.gap = s.gap.max(gaps[0]).max(gaps[1]).max(gaps[2]);
                }
                if let Some(l) = last.as_ref().filter(|l| l.feet[i].planted && foot.planted && foot.down_t >= l.feet[i].down_t) {
                    s.slide = s.slide.max((foot.ball - l.feet[i].ball).with_y(0.0).length());
                } else if foot.planted && last.is_some() {
                    s.kinds[(st.contact_kind as usize).min(3)] += 1;
                }
            }
            let t = p.get(Joint::Neck) - p.get(Joint::Pelvis);
            s.lean += (-t.z).atan2(t.y).to_degrees();
            n += 1.0;
            if f % 9 == 0 && s.frames.len() < 10 {
                s.frames.push(p.clone());
                s.at.push(root);
            }
        }
        last = Some(st.clone());
    }
    s.lean /= n;
    s
}

#[test]
fn feet_lie_on_slopes() {
    let mut fails = Vec::new();
    let sole = Proportions::default().height * 0.0 + 0.05; // joints ride up to a sole's thickness over the ground
    for (name, along, cross) in [("flat", 0.0f32, 0.0f32), ("up 15", 15.0, 0.0), ("up 25", 25.0, 0.0), ("up 32", 32.0, 0.0), ("down 15", -15.0, 0.0), ("down 25", -25.0, 0.0), ("down 32", -32.0, 0.0), ("cross 8", 0.0, 8.0), ("cross 15", 0.0, 15.0), ("both", 18.0, 10.0)] {
        let (a, c) = (along.to_radians().tan(), cross.to_radians().tan());
        let g = move |x: f32, z: f32| -z * a + x * c;
        for (gait, v, stance) in [("stand", 0.0f32, Stance::Stand), ("walk", 1.4, Stance::Stand), ("run", 3.4, Stance::Stand), ("crouch", 1.0, Stance::Crouch)] {
            let s = walk(v, stance, &g);
            println!("{name:8} {gait:6}: knee {:3.0}..{:3.0} | ankle {:+3.0}..{:+3.0} | sole gap {:.1} cm, sunk {:.1} | slide {:.2} | trunk {:+.0} | heel {} flat {} ball {}", s.knee[0], s.knee[1], s.ankle[0], s.ankle[1], s.gap * 100.0, s.sunk * 100.0, s.slide * 100.0, s.lean, s.kinds[1], s.kinds[2], s.kinds[3]);
            let mut need = |ok: bool, m: String| if !ok { fails.push(format!("{name} {gait}: {m}")) };
            need(s.gap < sole, format!("gap {:.3}", s.gap));
            need(s.sunk > -0.01, format!("sunk {:.3}", s.sunk));
            need(s.slide < 0.01, format!("slide {:.3}", s.slide));
            need(s.knee[1] < 139.0 && s.ankle[1] < 26.0 && s.ankle[0] > -51.0, format!("knee {:.0} ankle {:.0} {:.0}", s.knee[1], s.ankle[0], s.ankle[1]));
            if gait == "walk" {
                // The strip helper draws round the root: the floor as he sees it from there.
                let floors: Vec<_> = s.at.iter().map(|at| { let at = *at; move |x: f32, z: f32| g(x + at.x, z + at.z) - at.y }).collect();
                let fr: Vec<Frame> = s.frames.iter().zip(&floors).map(|(p, f)| Frame { pose: p.clone(), gun: None, at: Vec3::ZERO, ground: f }).collect();
                sheet(&format!("slope_{}", name.replace(' ', "_")), &fr, &[View::Side, View::Front]);
            }
        }
    }
    assert!(fails.is_empty(), "{} failures: {fails:#?}", fails.len());
}

#[test]
fn landings_tell_the_weight() {
    let mut fails = Vec::new();
    for (v, knee, t, back) in [(2.0f32, 45.0f32, 0.10f32, 0.20f32), (3.4, 75.0, 0.14, 0.30), (4.6, 95.0, 0.18, 0.40), (6.0, 115.0, 0.22, 0.65)] {
        let mut st = MotionState::new(Proportions::default());
        let (mut peak, mut at, mut up, mut low, mut skull) = (0.0f32, 0.0f32, 0.0f32, 9.0f32, 9.0f32);
        let air = 0.3f32;
        let mut frames = Vec::new();
        let mut ks = Vec::new();
        for f in 0..190 {
            let t = f as f32 / 120.0 - air;
            let y = if t < 0.0 { (-t) * v - 0.5 * 9.81 * t * t } else { 0.0 };
            let vy = if t < 0.0 { -(v + 9.81 * t) } else { 0.0 };
            let p = step(&mut st, &MotionInput { position: Vec3::Y * y.max(0.0), velocity: Vec3::Y * vy, grounded: t >= 0.0, stance: Stance::Stand, gait: Gait::Idle, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads: 0.0, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: if t >= 0.0 { v } else { 0.0 }, ground: &|_, _| 0.0, extra: MotionExtra { joints: true, ..Default::default() } }, 1.0 / 120.0);
            if t >= 0.0 {
                let a = limits::measure(&p);
                let k = a.knee[0].max(a.knee[1]);
                if k > peak {
                    (peak, at) = (k, t);
                }
                ks.push((t, k));
                low = low.min(p.joints.iter().map(|j| j.y).fold(9.0, f32::min));
                skull = skull.min(p.get(Joint::Head).y - p.get(Joint::KneeL).y.max(p.get(Joint::KneeR).y));
            }
            if f % 8 == 0 && frames.len() < 14 {
                frames.push((p.clone(), Vec3::Y * y.max(0.0)));
            }
        }
        let rest = ks[ks.len() - 1].1;
        for (t, k) in &ks {
            if *k > rest + 0.1 * (peak - rest) {
                up = *t;
            }
        }
        println!("landing {v:.1} m/s: knee {peak:.0} deg (table {knee:.0}) after {at:.2} s ({t:.2}), up again after {up:.2} s ({:.2}) | lowest joint {:.1} cm, skull {:.0} cm over the knees", t + back, low * 100.0, skull * 100.0);
        if (peak - knee).abs() > 8.0 || (at - t).abs() > 0.04 {
            fails.push(format!("{v}: knee {peak:.0} for {knee}, at {at:.2} for {t}"));
        }
        if low < -0.005 || skull < 0.0 {
            fails.push(format!("{v}: low {low:.3} skull {skull:.2}"));
        }
        let fr: Vec<Frame> = frames.iter().map(|(p, at)| Frame { pose: p.clone(), gun: None, at: *at, ground: &|_, _| 0.0 }).collect();
        sheet(&format!("land_{v:.0}"), &fr, &[View::Side, View::Front]);
    }
    assert!(fails.is_empty(), "{fails:#?}");
}

/// Stairs as they are drawn: treads of 0.20 x 0.28 m under a root that climbs a smooth line (the client's `foot_height`).
/// Ignored: nothing draws half treads yet, so the game has no `foot_height` to give; run it with `--ignored` when it does.
#[test]
#[ignore = "no level draws 0.20 m treads yet"]
fn stairs_forefoot_first_and_no_toe_through_a_riser() {
    let mut fails = Vec::new();
    for (name, dir) in [("up", 1.0f32), ("down", -1.0)] {
        let tread = 0.28f32;
        let g = move |_x: f32, z: f32| (dir * -z / tread).floor().clamp(-60.0, 60.0) * 0.20;
        let mut st = MotionState::new(Proportions::default());
        let (mut knee, mut bob, mut inside, mut kinds, mut last) = (0.0f32, (9.0f32, -9.0f32), 0.0f32, [0u32; 4], None::<MotionState>);
        let mut fr = Vec::new();
        for f in 0..260 {
            let z = -0.9 * f as f32 * DT;
            let line = dir * -z / tread * 0.20 - 0.10;
            let root = Vec3::new(0.0, line, z);
            let p = step(&mut st, &MotionInput { position: root, velocity: Vec3::NEG_Z * 0.9, grounded: true, stance: Stance::Stand, gait: Gait::Walk, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads: 0.0, lean: 0.0, jump_charge: 0.0, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: 0.0, ground: &g, extra: MotionExtra { joints: true, ..Default::default() } }, DT);
            if f > 80 {
                let a = limits::measure(&p);
                knee = knee.max(a.knee[0]).max(a.knee[1]);
                let y = p.get(Joint::Pelvis).y;
                bob = (bob.0.min(y), bob.1.max(y));
                for j in [Joint::HeelL, Joint::BallL, Joint::ToeTipL, Joint::HeelR, Joint::BallR, Joint::ToeTipR] {
                    let w = root + p.get(j);
                    inside = inside.max(g(w.x, w.z) - w.y);
                }
                for i in 0..2 {
                    if last.as_ref().is_some_and(|l| !l.feet[i].planted) && st.feet[i].planted {
                        kinds[(st.contact_kind as usize).min(3)] += 1;
                    }
                }
                if f % 10 == 0 && fr.len() < 12 {
                    fr.push((p.clone(), root));
                }
            }
            last = Some(st.clone());
        }
        println!("stairs {name}: knee {knee:.0} | pelvis bob {:.1} cm | a joint {:.1} cm inside a step | heel {} flat {} forefoot {}", (bob.1 - bob.0) * 100.0, inside * 100.0, kinds[1], kinds[2], kinds[3]);
        let fr: Vec<Frame> = fr.iter().map(|(p, at)| Frame { pose: p.clone(), gun: None, at: *at, ground: &g }).collect();
        sheet(&format!("stairs_{name}"), &fr, &[View::Side]);
        let mut need = |ok: bool, m: String| if !ok { fails.push(format!("{name}: {m}")) };
        need((70.0..=130.0).contains(&knee), format!("knee {knee:.0}"));
        need(inside < 0.01, format!("inside {inside:.3}"));
        need(kinds[1] == 0 && kinds[2] == 0 && kinds[3] > 2, format!("{kinds:?}"));
        need(bob.1 - bob.0 < 0.08, format!("bob {:.3}", bob.1 - bob.0));
    }
    assert!(fails.is_empty(), "{fails:#?}");
}

/// A jump on the spot and one from a run: wind-up, take-off, rise, fall, landing. No joint jumps, no limit is passed.
#[test]
fn the_jump_has_its_phases() {
    let mut fails = Vec::new();
    for (name, v) in [("spot", 0.0f32), ("run", 3.4)] {
        let mut st = MotionState::new(Proportions::default());
        let dt = 1.0 / 120.0;
        let (mut y, mut vy, mut air, mut prev, mut worst, mut fr, mut rows) = (0.0f32, 0.0f32, false, None::<Pose>, (0.0f32, Joint::Pelvis, 0.0f32), vec![], vec![]);
        let mut land = 0.0;
        for f in -120..200 {
            let t = f as f32 * dt;
            let charge = if (-0.07..0.0).contains(&t) { (t + 0.07) / 0.07 } else { 0.0 };
            if f == 0 {
                (vy, air) = (4.6, true);
            }
            if air {
                vy -= 9.81 * dt;
                y += vy * dt;
                if y <= 0.0 {
                    (land, y, vy, air) = (-vy, 0.0, 0.0, false);
                }
            }
            let root = Vec3::new(0.0, y, -v * t);
            let gait = if v < 0.1 { Gait::Idle } else { Gait::Run };
            let p = step(&mut st, &MotionInput { position: root, velocity: Vec3::new(0.0, vy, -v), grounded: !air, stance: Stance::Stand, gait, body_yaw: 0.0, aim_yaw: 0.0, aim_pitch: 0.0, ads: 0.0, lean: 0.0, jump_charge: charge, loadout_mass: 8.0, loadout_bulk: 0.2, landing_speed: land, ground: &|_, _| 0.0, extra: MotionExtra { joints: true, ..Default::default() } }, dt);
            if t > -0.1 {
                let a = limits::measure(&p);
                if a.knee.iter().any(|k| *k > 139.0) || a.ankle.iter().any(|k| *k > 26.0 || *k < -51.0) {
                    fails.push(format!("{name} {t:.2}: knees {:.0?} ankles {:.0?}", a.knee, a.ankle));
                }
                if std::env::var("M7_T").is_ok() && (0.90..0.98).contains(&t) && v > 0.1 {
                    println!("  {t:.3} y {y:.3} L pl {} pr {:.2} ankle {:.2} toe {:.2} R pl {} pr {:.2} ankle {:.2} toe {:.2} heel_up {:.2} pelvis {:.2}", st.feet[0].planted, st.feet[0].progress, p.get(Joint::AnkleL), p.get(Joint::ToeTipL), st.feet[1].planted, st.feet[1].progress, p.get(Joint::AnkleR), p.get(Joint::ToeTipR), st.feet[1].heel_up, p.get(Joint::Pelvis).y);
                }
                if let Some(q) = &prev {
                    for j in Joint::ALL {
                        let d = (p.get(j) - q.get(j)).length() / dt;
                        if d > worst.0 {
                            worst = (d, j, t);
                        }
                    }
                }
                if f % 12 == 0 && fr.len() < 13 {
                    rows.push(format!("{t:.2}:{:.0}/{:.0}", a.knee[0], a.knee[1]));
                    fr.push((p.clone(), root));
                }
            }
            prev = Some(p);
        }
        println!("jump {name}: fastest joint against the body {:.1} m/s ({:?} at {:.2} s) | knees {}", worst.0, worst.1, worst.2, rows.join(" "));
        let fr: Vec<Frame> = fr.iter().map(|(p, at)| Frame { pose: p.clone(), gun: None, at: *at, ground: &|_, _| 0.0 }).collect();
        sheet(&format!("jump_{name}"), &fr, &[View::Side, View::Front]);
        if worst.0 > 14.0 {
            fails.push(format!("{name}: {:?} at {:.1} m/s", worst.1, worst.0));
        }
    }
    fails.dedup();
    assert!(fails.is_empty(), "{} {:#?}", fails.len(), &fails[..fails.len().min(12)]);
}
