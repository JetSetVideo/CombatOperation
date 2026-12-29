//! MOTION7 (wave 6): joint limits in degrees for every pose, with side and front strips.
//! `W6_STRIPS=<dir> cargo test -p co_motion --test motion7 -- --nocapture` prints the numbers and writes the pictures.
mod strip;
use co_body::gear::{gun_spec, GunFamily, GunSpec};
use co_body::{Joint, Pose, Proportions};
use co_core::Rank;
use co_motion::limits::{measure, Angles};
use co_motion::*;
use glam::{Quat, Vec3};
use strip::{sheet, Frame, View};

const DT: f32 = 1.0 / 60.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

fn guns() -> [(&'static str, GunSpec); 3] {
    [("rifle", gun_spec(GunFamily::ClassicAssault, 0.88, false, 1955)), ("smg", gun_spec(GunFamily::TubeSmg, 0.62, false, 1950)), ("pistol", gun_spec(GunFamily::Pistol, 0.20, false, 1980))]
}

fn grip_of(s: &GunSpec) -> GripInput {
    GripInput { held: true, two_handed: s.two_handed, length_m: s.length, grip_from_butt: s.grip_from_butt, foregrip_from_butt: s.foregrip_from_butt }
}

fn actor(gun: &GunSpec) -> MotionState {
    let mut st = MotionState::new(Proportions::default());
    st.set_gun(Some(gun));
    st
}

fn input<'a>(gun: &GunSpec, ground: &'a dyn Fn(f32, f32) -> f32) -> MotionInput<'a> {
    MotionInput {
        position: Vec3::ZERO,
        velocity: Vec3::ZERO,
        grounded: true,
        stance: Stance::Stand,
        gait: Gait::Idle,
        body_yaw: 0.0,
        aim_yaw: 0.0,
        aim_pitch: 0.0,
        ads: 0.0,
        lean: 0.0,
        jump_charge: 0.0,
        loadout_mass: 8.0,
        loadout_bulk: 0.2,
        landing_speed: 0.0,
        ground,
        extra: MotionExtra { grip: Some(grip_of(gun)), ..Default::default() },
    }
}

fn bore(p: &Pose) -> Vec3 {
    (p.get(Joint::FingerTipR) - p.get(Joint::WristR)).normalize()
}

fn dir(yaw: f32, pitch: f32) -> Vec3 {
    Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
}

fn deg(a: Vec3, b: Vec3) -> f32 {
    a.normalize().dot(b.normalize()).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Largest |value| of each angle over a set of poses, for the printed report.
#[derive(Default)]
struct Worst {
    girdle: f32,
    line: f32,
    knee: f32,
    ankle_up: f32,
    ankle_down: f32,
    hip_yaw: f32,
    hip: f32,
}

impl Worst {
    fn add(&mut self, a: &Angles) {
        self.girdle = self.girdle.max(a.girdle.abs());
        self.line = self.line.max(a.shoulder_line.abs());
        for i in 0..2 {
            self.knee = self.knee.max(a.knee[i]);
            self.ankle_up = self.ankle_up.max(a.ankle[i]);
            self.ankle_down = self.ankle_down.max(-a.ankle[i]);
            self.hip_yaw = self.hip_yaw.max(a.hip_yaw[i].abs());
            self.hip = self.hip.max(a.hip_flex[i]);
        }
    }
    fn show(&self) -> String {
        format!("girdle {:.1} shoulder line {:.1} | knee {:.1} | ankle +{:.1} -{:.1} | hip yaw {:.1} flex {:.1}", self.girdle, self.line, self.knee, self.ankle_up, self.ankle_down, self.hip_yaw, self.hip)
    }
}

/// Travel toward `travel` with the aim on yaw 0, body yaw by the controller's rule. Returns the poses of the last 0.6 s.
fn strafe(gun: &GunSpec, travel: f32, speed: f32, ads: f32, pitch: f32, old: bool) -> (MotionState, Vec<(Pose, f32)>) {
    let mut st = actor(gun);
    let g = grip_of(gun);
    let blade = if g.long_gun() { turn::BLADE_LONG } else { 0.0 };
    let (mut pos, mut yaw, mut out) = (Vec3::ZERO, 0.0f32, Vec::new());
    let vel = dir(travel, 0.0) * speed;
    for f in 0..96 {
        pos += vel * DT;
        let want = if old { if ads > 0.1 || travel.cos() < -0.2 { 0.0 } else { travel } } else { turn::body_yaw(travel, 0.0, Some(blade), false, ads > 0.1) };
        yaw += ang_diff(want, yaw) * (DT * 12.0).min(1.0);
        let mut inp = input(gun, &flat);
        (inp.position, inp.velocity, inp.body_yaw, inp.ads, inp.aim_pitch) = (pos, vel, yaw, ads, pitch);
        inp.gait = if speed > 3.0 { Gait::Run } else { Gait::Walk };
        inp.extra.old_twist = old;
        let p = step(&mut st, &inp, DT);
        if f >= 60 {
            out.push((p, yaw));
        }
    }
    (st, out)
}

#[test]
fn twist_budget() {
    let mut fails = Vec::new();
    for (gn, gun) in &guns() {
        for (mode, speed, ads) in [("walk", 1.6f32, 0.0f32), ("run", 3.6, 0.0), ("ads", 1.8, 1.0)] {
            let (mut w, mut bore_err, mut gap) = (Worst::default(), 0.0f32, 0.0f32);
            for i in 0..16 {
                let travel = i as f32 * std::f32::consts::TAU / 16.0;
                for pitch in [-40f32, 0.0, 40.0] {
                    let (_, poses) = strafe(gun, travel, speed, ads, pitch.to_radians(), false);
                    for (p, yaw) in &poses {
                        let a = measure(p);
                        w.add(&a);
                        if a.girdle.abs() > limits_deg() + 1.0 || a.shoulder_line.abs() > co_motion::limits::SHOULDER_LINE_MAX_DEG + 1.0 {
                            fails.push(format!("{gn} {mode} travel {:.0} pitch {pitch}: girdle {:.1} line {:.1}", travel.to_degrees(), a.girdle, a.shoulder_line));
                        }
                        let f = fit::gun_fit(p, &Proportions::default(), gun);
                        gap = gap.max(f.hg_gap);
                        if ads > 0.5 {
                            bore_err = bore_err.max(deg(Quat::from_rotation_y(*yaw) * bore(p), dir(0.0, pitch.to_radians())));
                        }
                    }
                }
            }
            println!("{gn:6} {mode:4}: {} | bore off aim {bore_err:.2} deg | support hand gap {:.1} cm", w.show(), gap * 100.0);
            if bore_err > 1.0 {
                fails.push(format!("{gn} {mode}: bore {bore_err:.2} deg off the aim"));
            }
            if gap > 0.04 {
                fails.push(format!("{gn} {mode}: support hand {:.1} cm off the gun", gap * 100.0));
            }
        }
    }
    fails.dedup();
    assert!(fails.is_empty(), "{} failures, first: {:#?}", fails.len(), &fails[..fails.len().min(8)]);
}

fn limits_deg() -> f32 {
    turn::GIRDLE_MAX_DEG
}

#[test]
fn strafe_before_and_after() {
    let (_, gun) = &guns()[0];
    let left = std::f32::consts::FRAC_PI_2;
    let mut frames = Vec::new();
    for (name, travel, old) in [("left, wave 5", left, true), ("left, now", left, false), ("right, wave 5", -left, true), ("right, now", -left, false)] {
        let (_, poses) = strafe(gun, travel, 3.6, 0.0, 0.0, old);
        let worst = poses.iter().map(|(p, _)| measure(p).girdle.abs()).fold(0.0, f32::max);
        println!("strafe {name}: girdle against pelvis {worst:.1} deg");
        if old && travel > 0.0 {
            assert!(worst > 90.0, "the defect is still measurable with the switch off ({worst})");
        }
        if !old {
            assert!(worst <= 41.0);
        }
        let (p, yaw) = &poses[20];
        // Turned so that the aim (yaw 0) is the forward of the picture.
        let q = Quat::from_rotation_y(*yaw);
        frames.push(Frame { pose: Pose { joints: p.joints.map(|j| q * j), root_offset: Vec3::ZERO }, gun: Some(gun), at: Vec3::ZERO, ground: &flat });
    }
    sheet("strafe_rifle_oldL_newL_oldR_newR", &frames, &[View::Side, View::Front, View::Top]);
}

/// A 180 deg flick of the aim: the limits hold on every frame while the feet catch up.
#[test]
fn flick_keeps_the_limits() {
    for (gn, gun) in &guns() {
        let mut st = actor(gun);
        let (mut yaw, mut drawn, mut clip, mut w) = (0.0f32, 0.0f32, 0.0f32, Worst::default());
        for f in 0..150 {
            let aim = if f < 40 { 0.0f32 } else { 3.1 };
            drawn = track(drawn, aim, turn::GIRDLE_DEG_S, DT);
            yaw += ang_diff(drawn, yaw) * (DT * 12.0).min(1.0);
            let mut inp = input(gun, &flat);
            (inp.body_yaw, inp.aim_yaw) = (yaw, drawn);
            inp.extra.joints = true;
            let p = step(&mut st, &inp, DT);
            let a = measure(&p);
            assert!(a.violations(2.0).is_empty(), "{gn} frame {f}: {:?}", a.violations(2.0));
            clip = clip.max(fit::gun_fit(&p, &Proportions::default(), gun).clip);
            w.add(&a);
        }
        println!("flick 180 {gn}: {} | clip {:.1} cm", w.show(), clip * 100.0);
        assert!(clip < 0.02, "{gn}: gun {clip:.3} m in the body during a flick");
    }
}

#[test]
fn raise_and_hold() {
    let mut fails = Vec::new();
    for (gn, gun) in &guns() {
        for rank in [Rank::Recruit, Rank::Regular, Rank::Elite] {
            let mut st = actor(gun);
            let mut ads = 0.0f32;
            let mut w = Worst::default();
            let (mut prev, mut vmax, mut clip, mut gap) = (None::<Pose>, 0.0f32, 0.0f32, 0.0f32);
            let (mut mid, mut on_target_s, mut t, mut trem) = (None, None, 0.0f32, (f32::MAX, f32::MIN));
            let mut frames: Vec<Pose> = Vec::new();
            let raise_n = (raise::raise_s(rank) / DT).ceil() as usize;
            for f in 0..(90 + raise_n + 84 + 30) {
                let up = (90..90 + raise_n + 84).contains(&f);
                ads = raise::ramp(ads, up, rank, DT);
                let mut inp = input(gun, &flat);
                inp.ads = ads;
                (inp.extra.npc, inp.extra.rank) = (true, rank);
                let p = step(&mut st, &inp, DT);
                if f < 90 {
                    if f == 89 {
                        frames.push(p.clone());
                    }
                    prev = Some(p);
                    continue;
                }
                let k = f - 90;
                let a = measure(&p);
                w.add(&a);
                for v in a.violations(1.0) {
                    fails.push(format!("{gn} {rank:?} t {:.2}: {v}", k as f32 * DT));
                }
                let q = prev.as_ref().unwrap();
                vmax = vmax.max((p.get(Joint::WristR) - q.get(Joint::WristR)).length() / DT);
                let ft = fit::gun_fit(&p, &Proportions::default(), gun);
                clip = clip.max(ft.clip);
                gap = gap.max(ft.hg_gap);
                if ads >= 0.5 && mid.is_none() {
                    mid = Some((bore(&p).y.asin().to_degrees(), p.get(Joint::WristL).y - p.get(Joint::Head).y));
                }
                if up {
                    t += DT;
                    if on_target_s.is_none() && deg(bore(&p), Vec3::NEG_Z) < 2.5 {
                        on_target_s = Some(t);
                    }
                }
                if k > raise_n + 20 && up {
                    let e = (-bore(&p).x).asin().to_degrees();
                    trem = (trem.0.min(e), trem.1.max(e));
                }
                if [raise_n / 4, raise_n / 2, raise_n * 3 / 4, raise_n, raise_n + 60].contains(&k) || f == 90 + raise_n + 84 + 29 {
                    frames.push(p.clone());
                }
                prev = Some(p);
            }
            let hold = &frames[5];
            let foot = hold.get(Joint::BallR).z - hold.get(Joint::BallL).z;
            let (el, chin) = mid.unwrap();
            let amp = (trem.1 - trem.0) * 0.5;
            println!("raise {gn:6} {rank:?}: half way bore {el:+.0} deg up, support wrist {:+.0} cm from the chin | on target at {:.2} s | front foot {:.2} m | hold tremor {amp:.2} deg | hand speed {vmax:.1} m/s | clip {:.1} gap {:.1} cm | {}", chin * 100.0, on_target_s.unwrap_or(9.9), foot, clip * 100.0, gap * 100.0, w.show());
            let mut need = |ok: bool, m: String| if !ok { fails.push(format!("{gn} {rank:?}: {m}")) };
            need(on_target_s.is_some_and(|t| t <= raise::raise_s(rank) + 0.05), format!("on target at {on_target_s:?}"));
            need((foot - raise::FRONT_FOOT).abs() < 0.06, format!("front foot {foot:.2} m"));
            need(clip < 0.02 && gap < 0.04, format!("gun clip {clip:.3} gap {gap:.3}"));
            need(vmax < 7.0, format!("hand {vmax:.1} m/s"));
            need(if rank == Rank::Recruit { (1.0..2.0).contains(&amp) } else { amp < 0.3 }, format!("tremor {amp:.2} deg"));
            match rank {
                Rank::Elite => need(el < 5.0, format!("veteran goes straight up from low ready, bore {el:.0}")),
                _ if *gn == "pistol" => need((50.0..66.0).contains(&el), format!("pistol half way {el:.0} deg")),
                _ => need((38.0..50.0).contains(&el) && chin.abs() < 0.12, format!("port arms {el:.0} deg, chin {chin:.2}")),
            }
            let fr: Vec<Frame> = frames.iter().map(|p| Frame { pose: p.clone(), gun: Some(gun), at: Vec3::ZERO, ground: &flat }).collect();
            sheet(&format!("raise_{gn}_{rank:?}"), &fr, &[View::Side, View::Front]);
        }
    }
    assert!(fails.is_empty(), "{} failures: {:#?}", fails.len(), &fails[..fails.len().min(14)]);
}

#[derive(Clone, Copy)]
struct Go {
    name: &'static str,
    gait: Gait,
    stance: Stance,
    speed: f32,
    /// Travel against the body, deg.
    travel: f32,
}

const GAITS: [Go; 10] = [
    Go { name: "idle", gait: Gait::Idle, stance: Stance::Stand, speed: 0.0, travel: 0.0 },
    Go { name: "sneak", gait: Gait::Sneak, stance: Stance::Stand, speed: 1.2, travel: 0.0 },
    Go { name: "walk", gait: Gait::Walk, stance: Stance::Stand, speed: 1.6, travel: 0.0 },
    Go { name: "run", gait: Gait::Run, stance: Stance::Stand, speed: 3.9, travel: 0.0 },
    Go { name: "sprint", gait: Gait::Sprint, stance: Stance::Stand, speed: 6.2, travel: 0.0 },
    Go { name: "crouch", gait: Gait::Idle, stance: Stance::Crouch, speed: 0.0, travel: 0.0 },
    Go { name: "crouch walk", gait: Gait::Sneak, stance: Stance::Crouch, speed: 1.2, travel: 0.0 },
    Go { name: "side left", gait: Gait::Run, stance: Stance::Stand, speed: 2.6, travel: 81.5 },
    Go { name: "side right", gait: Gait::Run, stance: Stance::Stand, speed: 2.6, travel: -50.0 },
    Go { name: "back", gait: Gait::Walk, stance: Stance::Stand, speed: 1.8, travel: 180.0 },
];

/// 2 s to settle, then one second of poses with the state after each.
fn go(gun: &GunSpec, g: Go, ground: &dyn Fn(f32, f32) -> f32, joints: bool) -> Vec<(Pose, MotionState, Vec3)> {
    let mut st = actor(gun);
    let mut pos = Vec3::ZERO;
    let vel = dir(g.travel.to_radians(), 0.0) * g.speed;
    let mut out = Vec::new();
    for f in 0..240 {
        pos += vel * DT * 0.5;
        pos.y = ground(pos.x, pos.z);
        let mut inp = input(gun, ground);
        (inp.position, inp.velocity, inp.gait, inp.stance) = (pos, vel, g.gait, g.stance);
        inp.extra.joints = joints;
        let p = step(&mut st, &inp, DT * 0.5);
        if f >= 120 {
            out.push((p, st.clone(), pos));
        }
    }
    out
}

#[test]
fn legs_stay_inside_their_limits_in_every_gait() {
    let (_, gun) = &guns()[0];
    let mut fails = Vec::new();
    for g in GAITS {
        let mut txt = Vec::new();
        for joints in [false, true] {
            let run = go(gun, g, &flat, joints);
            let (mut w, mut slide, mut sunk) = (Worst::default(), 0.0f32, 0.0f32);
            let mut last: Option<&MotionState> = None;
            for (p, st, _) in &run {
                let a = measure(p);
                w.add(&a);
                if joints {
                    fails.extend(a.violations(1.5).into_iter().map(|v| format!("{}: {v} (planted {} {})", g.name, st.feet[0].planted, st.feet[1].planted)));
                }
                if let Some(l) = last {
                    for i in 0..2 {
                        if l.feet[i].planted && st.feet[i].planted && st.feet[i].down_t >= l.feet[i].down_t {
                            slide = slide.max((st.feet[i].ball - l.feet[i].ball).with_y(0.0).length());
                        }
                    }
                }
                sunk = sunk.min(st.ground_clearance_min);
                last = Some(st);
            }
            txt.push(w.show());
            if joints {
                println!("gait {:12} now   : {} | planted slide {:.2} cm, sunk {:.1} cm", g.name, txt[1], slide * 100.0, sunk * 100.0);
                if slide > 0.01 || sunk < -0.005 {
                    fails.push(format!("{}: slide {slide:.3} sunk {sunk:.3}", g.name));
                }
                let n = run.len();
                let fr: Vec<Frame> = (0..7).map(|i| &run[(i * 11).min(n - 1)]).map(|(p, _, _)| Frame { pose: p.clone(), gun: Some(gun), at: Vec3::ZERO, ground: &flat }).collect();
                sheet(&format!("gait_{}", g.name.replace(' ', "_")), &fr, &[View::Side, View::Front]);
            } else {
                println!("gait {:12} wave 5: {}", g.name, txt[0]);
            }
        }
    }
    fails.dedup();
    assert!(fails.is_empty(), "{} failures: {:#?}", fails.len(), &fails[..fails.len().min(24)]);
}

/// Flat walk: the heel lands first with the toes 10 to 20 deg up; running it is flat.
#[test]
fn heel_strikes_at_a_walk() {
    let (_, gun) = &guns()[0];
    for (g, lo, hi) in [(GAITS[2], 10.0f32, 20.0f32), (GAITS[3], -10.0, 8.0)] {
        let run = go(gun, g, &flat, true);
        let mut seen = 0;
        for w in run.windows(2) {
            for (i, (h, b)) in [(Joint::HeelL, Joint::BallL), (Joint::HeelR, Joint::BallR)].into_iter().enumerate() {
                if !w[0].1.feet[i].planted && w[1].1.feet[i].planted {
                    let (h, b) = (w[1].0.get(h), w[1].0.get(b));
                    let up = (b.y - h.y).atan2((b - h).with_y(0.0).length()).to_degrees();
                    println!("contact {}: foot {i} toes {up:.1} deg up, heel {:.1} cm ball {:.1} cm", g.name, h.y * 100.0, b.y * 100.0);
                    assert!((lo..=hi).contains(&up), "{up}");
                    seen += 1;
                }
            }
        }
        assert!(seen >= 1);
    }
}

/// The whole roll as the controller drives it: from a sprint, 3.2 m, up into a crouch.
#[test]
fn dodge_roll() {
    let props = Proportions::default();
    let mut fails = Vec::new();
    for (gn, gun) in &guns() {
        for entry in [4.6f32, 5.6, 6.8] {
            let mut st = actor(gun);
            let dt = 1.0 / 120.0;
            let mut pos = Vec3::ZERO;
            let (mut frames, mut prev, mut vmax) = (Vec::new(), None::<Pose>, 0.0f32);
            let (mut top, mut skull, mut clip, mut bone, mut turn0, mut start, mut hop, mut edge, mut gun_low) = (0.0f32, 9.0f32, 0.0f32, 0.0f32, 0.0f32, Vec3::ZERO, 0.0f32, 0.0f32, 9.0f32);
            let lengths: Vec<f32> = BONES.iter().map(|(a, b)| (st.skel.rest_pose().get(*b) - st.skel.rest_pose().get(*a)).length()).collect();
            let n = (roll::TOTAL_S / dt).round() as i32;
            for f in -120..(n + 40) {
                let t = f as f32 * dt;
                let rolling = (0..=n).contains(&f);
                let v = if rolling { roll::speed(t, entry) } else if f < 0 { entry } else { 1.5 };
                pos += Vec3::NEG_Z * v * dt;
                let mut inp = input(gun, &flat);
                (inp.position, inp.velocity) = (pos, Vec3::NEG_Z * v);
                (inp.gait, inp.stance) = if f < 0 { (Gait::Sprint, Stance::Stand) } else { (Gait::Walk, Stance::Crouch) };
                inp.extra.joints = true;
                inp.extra.roll = rolling.then_some(t);
                let p = step(&mut st, &inp, dt);
                if f == 0 {
                    start = pos;
                }
                if rolling {
                    let deg = roll::turn_deg(t);
                    assert!(deg >= turn0, "the turn never goes back");
                    turn0 = deg;
                    let mut c = Vec::new();
                    co_body::hitboxes_into(&p, &props, &mut c);
                    let hi = c.iter().map(|(_, c)| c.a.y.max(c.b.y) + c.radius).fold(0.0, f32::max);
                    let lo = c.iter().map(|(_, c)| c.a.y.min(c.b.y) - c.radius).fold(9.0, f32::min);
                    let sk = c.iter().filter(|c| c.0 == co_core::BodyPart::Head).map(|(_, c)| c.a.y.min(c.b.y) - c.radius).fold(9.0, f32::min);
                    if t >= roll::LOW_S[0] - 1e-4 && t <= roll::LOW_S[1] + 1e-4 {
                        top = top.max(hi);
                        hop = hop.max(lo);
                    }
                    skull = skull.min(sk);
                    let fit = fit::gun_fit(&p, &props, gun);
                    if std::env::var("M7_V").is_ok() && entry == 5.6 {
                        println!("roll   {gn} t {t:.3} clip {:.1} {:?} hi {hi:.2} v {:?}", fit.clip * 100.0, fit.pen_part, prev.as_ref().map(|q| [Joint::Pelvis, Joint::Head, Joint::KneeL].map(|j| ((p.get(j) - q.get(j)).length() / dt) as i32)));
                    }
                    if (roll::LOW_S[0]..=roll::LOW_S[1]).contains(&t) {
                        clip = clip.max(fit.clip);
                    }
                    edge = edge.max(fit.clip);
                    let (o, q) = fit::held_place(&p, gun);
                    if (roll::LOW_S[0]..=roll::LOW_S[1]).contains(&t) {
                        gun_low = gun_low.min(o.y).min((o + q * Vec3::new(0.0, 0.0, -gun.length)).y);
                    }
                    for (l, (a, b)) in lengths.iter().zip(BONES) {
                        // Shoulders glide on the ribs in the live pose; every other bone keeps its length.
                        if !matches!(b, Joint::ShoulderL | Joint::ShoulderR | Joint::ClavicleL | Joint::ClavicleR | Joint::Head | Joint::Neck) {
                            bone = bone.max(((p.get(b) - p.get(a)).length() - l).abs() / l);
                        }
                    }
                    fails.extend(measure(&p).hinge_violations(2.0).into_iter().map(|v| format!("{gn} {entry} t {t:.3}: {v}")));
                    if let Some(q) = &prev {
                        for j in [Joint::Pelvis, Joint::Head, Joint::KneeL, Joint::KneeR] {
                            let v = (p.get(j) - q.get(j)).length() / dt;
                            if v > 20.0 {
                                println!("roll   {gn} jump t {t:.3} {j:?} {v:.0} m/s");
                            }
                            vmax = vmax.max(v);
                        }
                    }
                    if f % 11 == 0 {
                        frames.push(p.clone());
                    }
                }
                prev = Some(p);
            }
            let dist = {
                let mut d = 0.0;
                for f in 1..=n {
                    d += roll::speed(f as f32 * dt, entry) * dt;
                }
                d
            };
            let _ = start;
            let skid = (dist - std::f32::consts::TAU * roll::RADIUS_M) / dist;
            println!("roll {gn:6} entry {entry}: {dist:.2} m | capsule top {top:.2} m in the low window, lowest point {:.1} cm | skull {:.0} cm up | gun clip {:.1} cm on the ground, {:.1} while folding, its ends {:.0} cm up | bone error {:.1} % | skid {:.0} % | joint speed {vmax:.1} m/s", hop * 100.0, skull * 100.0, clip * 100.0, edge * 100.0, gun_low * 100.0, bone * 100.0, skid * 100.0);
            let mut need = |ok: bool, m: String| if !ok { fails.push(format!("{gn} {entry}: {m}")) };
            need((dist - roll::LENGTH_M).abs() < 0.32, format!("length {dist:.2}"));
            need(top <= roll::TOP_M, format!("top {top:.3}"));
            need(skull >= 0.03, format!("skull {skull:.3}"));
            need(clip < 0.005 && edge < 0.05, format!("gun clip {clip:.3} {edge:.3}"));
            need(gun_low > -0.03, format!("gun {gun_low:.2} m in the ground"));
            need(vmax < 20.0, format!("a joint jumps, {vmax:.0} m/s"));
            need(skid < 0.15, format!("skid {skid:.2}"));
            need(bone < 0.03, format!("bones {bone:.3}"));
            need(hop < 0.02, format!("floats {hop:.3}"));
            if entry == 5.6 {
                let fr: Vec<Frame> = frames.iter().map(|p| Frame { pose: p.clone(), gun: Some(gun), at: Vec3::ZERO, ground: &flat }).collect();
                sheet(&format!("roll_{gn}"), &fr, &[View::Side, View::Front]);
            }
        }
    }
    fails.dedup();
    assert!(fails.is_empty(), "{} failures: {:#?}", fails.len(), &fails[..fails.len().min(16)]);
}

/// Stunned for 2.5 s (guard) and 1.2 s (player): the sway keeps his weight over his feet, the limits hold, the hand finds the
/// forehead and he ends at the low ready.
#[test]
fn stun_sway() {
    let mut fails = Vec::new();
    for (gn, gun) in &guns() {
        for (who, total, gain, npc) in [("guard", 2.5f32, 1.0f32, true), ("player", 1.2, 0.4, false)] {
            let mut st = actor(gun);
            let (mut w, mut com, mut head, mut brow, mut steps, mut vmax) = (Worst::default(), 0.0f32, 0.0f32, 9.0f32, 0, 0.0f32);
            let (mut frames, mut prev, mut low) = (Vec::new(), None::<Pose>, 0.0f32);
            let mut lifted = false;
            let mut com4 = 0.0f32;
            for f in -90..((total / DT) as i32 + 40) {
                let t = f as f32 * DT;
                let mut inp = input(gun, &flat);
                inp.extra.npc = npc;
                inp.extra.joints = true;
                inp.extra.stun = (t >= 0.0 && t < total).then_some(stun::StunIn { t, left: total - t, gain, away: Vec3::Z });
                let p = step(&mut st, &inp, DT);
                if f >= 0 {
                    let a = measure(&p);
                    w.add(&a);
                    fails.extend(a.violations(1.5).into_iter().map(|v| format!("{gn} {who} t {t:.2}: {v}")));
                    let feet = (st.feet[0].ball + st.feet[1].ball) * 0.5;
                    let c = (p.get(Joint::Pelvis) + p.get(Joint::Chest)) * 0.5;
                    com = com.max((c.x - feet.x).abs().max((c.z - feet.z - 0.06).abs()));
                    // Beside the old measure, not instead of it: the middle of the soles that carry him (heels and balls of the
                    // planted feet). It is the truer zero: at ease he stands 2.8 cm behind it, and 6.2 behind the old one.
                    use Joint::{BallL, BallR, HeelL, HeelR};
                    let on: Vec<Vec3> = [(0, HeelL, BallL), (1, HeelR, BallR)].into_iter().filter(|x| st.feet[x.0].planted || !st.feet[1 - x.0].planted).flat_map(|x| [p.get(x.1), p.get(x.2)]).collect();
                    if on.len() == 4 {
                        let m = on.iter().sum::<Vec3>() / 4.0;
                        com4 = com4.max((c.x - m.x).abs().max((c.z - m.z).abs()));
                    }
                    let hv = p.get(Joint::HeadTop) - p.get(Joint::Head);
                    head = head.max(deg(hv, Vec3::Y));
                    if t < total {
                        low = low.min(bore(&p).y.asin().to_degrees());
                    }
                    let palm = p.get(Joint::WristL).lerp(p.get(Joint::FingerTipL), 0.42);
                    brow = brow.min((palm - st.eye).length());
                    if st.catch_t > 0.0 && !lifted {
                        steps += 1;
                    }
                    lifted = st.catch_t > 0.0;
                    let q = prev.as_ref().unwrap();
                    for j in [Joint::Head, Joint::WristL, Joint::WristR, Joint::Pelvis] {
                        vmax = vmax.max((p.get(j) - q.get(j)).length() / DT);
                    }
                }
                let n = (total / DT) as i32;
                if [-1, 6, n / 4, n / 2, 3 * n / 4, n - 18, n - 10, n + 30].contains(&f) {
                    frames.push(p.clone());
                }
                prev = Some(p);
            }
            println!("stun {gn:6} {who:6}: weight off the feet {:.1} cm (soles {:.1}) | head tilt {head:.0} deg | bore down to {low:.0} deg | palm to eye {:.0} cm | catch steps {steps} | speed {vmax:.1} m/s | {}", com * 100.0, com4 * 100.0, brow * 100.0, w.show());
            let mut need = |ok: bool, m: String| if !ok { fails.push(format!("{gn} {who}: {m}")) };
            need(com < 0.10, format!("weight {com:.2} m off the feet"));
            need(com4 < 0.10, format!("weight {com4:.2} m off the soles"));
            need(low < -38.0, format!("gun only {low:.0} deg down"));
            need(brow < 0.13, format!("palm {brow:.2} m from the eye"));
            need(vmax < 6.0, format!("speed {vmax:.1}"));
            need(!npc || steps >= 1, "no catch step".into());
            let fr: Vec<Frame> = frames.iter().map(|p| Frame { pose: p.clone(), gun: Some(gun), at: Vec3::ZERO, ground: &flat }).collect();
            sheet(&format!("stun_{gn}_{who}"), &fr, &[View::Side, View::Front]);
        }
    }
    fails.dedup();
    assert!(fails.is_empty(), "{} failures: {:#?}", fails.len(), &fails[..fails.len().min(16)]);
}
