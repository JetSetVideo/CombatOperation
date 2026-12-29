//! MOTION7: thrown men, get-ups, sleepers (ANIM-5, -6). `W6_STRIPS=<dir> cargo test -p co_motion --test thrown -- --nocapture`.
mod strip;
use co_body::bodies::{soldier, Morph};
use co_body::{Joint, Pose, Proportions, Sex};
use co_core::Aabb;
use co_motion::thrown::*;
use co_motion::*;
use glam::{Quat, Vec3};
use strip::{sheet, Frame, View};

const DT: f32 = 1.0 / 60.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

fn men() -> [(&'static str, Proportions); 4] {
    [("agent", Proportions::default()), ("LEAN", soldier(Morph::Lean, Sex::Male, 1.0)), ("STOCKY", soldier(Morph::Stocky, Sex::Male, 1.0)), ("BIG", soldier(Morph::Big, Sex::Male, 1.0))]
}

/// ARMS' rule (`co_ballistics::blast::launch`): spin about the axis across the launch, legs first from a blast below the hips.
fn launch(speed: f32, lift: f32, dir: f32, low: bool) -> (Vec3, Vec3) {
    let f = Vec3::new(-dir.sin(), 0.0, -dir.cos());
    let v = (f * lift.to_radians().cos() + Vec3::Y * lift.to_radians().sin()) * speed;
    let spin = (90.0 * speed / 1.3).min(400.0).to_radians() * if low { -1.0 } else { 1.0 };
    (v, Vec3::Y.cross(f) * spin)
}

fn seen(f: &Fall, props: &Proportions) -> [Vec3; Joint::COUNT] {
    let mut p = Pose { joints: f.rag.joints(), root_offset: Vec3::ZERO };
    co_body::settle::settle(&mut p, props, 0.08, |_| 0.0);
    p.joints
}

/// One man through the whole clock; returns the fall when it is done and the largest joint step per frame of the get-up.
struct Run {
    fall: Fall,
    land_s: f32,
    turns: f32,
    bone: f32,
    hinge: f32,
    low: f32,
    pop: (f32, Joint, f32),
    trunk: f32,
    trunk_t: f32,
    fast: f32,
    feet: f32,
    frames: Vec<Pose>,
}

fn run(props: &Proportions, v: Vec3, w: Vec3, walls: &[Aabb]) -> Run {
    let sk = Skeleton::new(props);
    let start = to_world(&sk.rest_pose(), Vec3::ZERO, 0.0);
    let mut f = Fall::thrown(&start, props, v, w, 1.0);
    f.rag.colliders = walls.to_vec();
    let mut r = Run { fall: f.clone(), land_s: 0.0, turns: 0.0, bone: 0.0, hinge: 0.0, low: 9.0, pop: (0.0, Joint::Pelvis, 0.0), trunk: 0.0, trunk_t: 0.0, fast: 0.0, feet: 9.0, frames: vec![] };
    let up = |j: &[Vec3; Joint::COUNT]| (j[Joint::Neck.index()] - j[Joint::Pelvis.index()]).normalize();
    let mut last = start;
    let mut dlast = [Vec3::ZERO; Joint::COUNT];
    let mut n = 0;
    while !f.done() {
        n += 1;
        assert!(n < 900, "never stands: {:?} {:.2}", f.phase, f.t);
        f.step(DT, &sk, &flat);
        if f.ready() {
            let w = f.rag.joints();
            f.rise(&sk, &w, &flat, |p| p.with_y(0.0));
        }
        let live = sk.rest_pose();
        let now = if f.loose() { seen(&f, props) } else { to_world(&f.pose(&sk, Some(&live), &flat), f.root, f.yaw) };
        assert!(now.iter().all(|p| p.is_finite()));
        if f.phase == Phase::Fly {
            r.land_s = f.t;
            if f.touched.is_none() {
                r.turns += up(&last).angle_between(up(&now)) / std::f32::consts::TAU;
            }
        }
        if f.loose() {
            let now = f.rag.joints();
            r.bone = r.bone.max(f.rag.max_bone_error());
            let a = limits::measure(&Pose { joints: now, root_offset: Vec3::ZERO });
            for i in 0..2 {
                r.hinge = r.hinge.max(a.knee[i] - limits::KNEE[1]).max(a.elbow[i] - limits::ELBOW[1]).max(a.ankle[i] - limits::ANKLE[1]).max(limits::ANKLE[0] - a.ankle[i]);
            }
        } else {
            for j in Joint::ALL {
                let d = now[j.index()] - last[j.index()];
                // A pop = a step that the frame before did not announce.
                let jump = (d - dlast[j.index()]).length();
                if std::env::var("M7_T").is_ok() && jump > 0.05 && f.phase_t > 0.0 {
                    println!("          {j:?} {:.2} s supine {} step {:.3} was {:.3} at {:.2} {:.2} {:.2}", f.phase_t, f.supine, d * 100.0, dlast[j.index()] * 100.0, now[j.index()].x, now[j.index()].y, now[j.index()].z);
                }
                if jump > r.pop.0 && f.phase_t > 0.0 {
                    r.pop = (jump, j, f.phase_t);
                }
                r.fast = r.fast.max(d.length());
                if [Joint::Pelvis, Joint::Chest, Joint::Head, Joint::Neck].contains(&j) {
                    if d.length() > r.trunk {
                        (r.trunk, r.trunk_t) = (d.length(), f.phase_t);
                    }
                }
            }
        }
        for j in Joint::ALL {
            r.low = r.low.min(now[j.index()].y);
        }
        if n % 9 == 0 {
            r.frames.push(Pose { joints: now, root_offset: Vec3::ZERO });
        }
        dlast = std::array::from_fn(|i| now[i] - last[i]);
        last = now;
    }
    let feet = (last[Joint::BallL.index()] + last[Joint::BallR.index()] + last[Joint::HeelL.index()] + last[Joint::HeelR.index()]) * 0.25;
    r.feet = (feet - last[Joint::Pelvis.index()]).with_y(0.0).length();
    r.fall = f;
    r
}

#[test]
fn a_blast_throws_the_whole_man_as_far_as_it_says() {
    let mut fails = Vec::new();
    for (name, props) in men() {
        for speed in [2.0f32, 3.4, 5.0, 6.5] {
            let (mut trunk, mut fast) = (0.0f32, 0.0f32);
            let (mut dmin, mut dmax, mut turns, mut bone, mut hinge, mut land, mut pop, mut feet, mut sup, mut low) = (f32::MAX, 0.0f32, 0.0f32, 0.0f32, -99.0f32, 0.0f32, (0.0f32, Joint::Pelvis, 0.0f32), 0.0f32, 0, 9.0f32);
            for i in 0..8 {
                let (v, w) = launch(speed, 30.0 + 3.0 * i as f32, i as f32 * std::f32::consts::FRAC_PI_4, i % 3 != 0);
                let r = run(&props, v, w, &[]);
                // Ballistic way of the centre from hip height to a lying body, then up to 1.5 m of slide.
                let h = 0.75f32;
                let air = (v.y + (v.y * v.y + 2.0 * 9.81 * h).sqrt()) / 9.81;
                let free = v.with_y(0.0).length() * air;
                let d = r.fall.distance();
                (dmin, dmax) = (dmin.min(d - free), dmax.max(d - free));
                turns = turns.max(r.turns);
                bone = bone.max(r.bone);
                hinge = hinge.max(r.hinge);
                land = land.max(r.land_s);
                low = low.min(r.low);
                if r.pop.0 > pop.0 {
                    pop = r.pop;
                }
                if r.trunk > 0.05 {
                    println!("      trunk {:.1} cm at {:.2} s, supine {}", r.trunk * 100.0, r.trunk_t, r.fall.supine);
                }
                (trunk, fast) = (trunk.max(r.trunk), fast.max(r.fast));
                feet = feet.max(r.feet);
                sup += r.fall.supine as u32;
                if name == "agent" && speed == 6.5 && i < 4 {
                    let at = Vec3::ZERO;
                    let fr: Vec<Frame> = r.frames.iter().take(26).map(|p| Frame { pose: p.clone(), gun: None, at: at + p.get(Joint::Pelvis).with_y(0.0), ground: &flat }).collect();
                    sheet(&format!("throw_{i}_{}", if r.fall.supine { "supine" } else { "prone" }), &fr, &[View::Side, View::Front]);
                }
            }
            println!("throw {name:6} {speed:.1} m/s: way minus free flight {dmin:+.2} .. {dmax:+.2} m | {turns:.2} turns | landed after {land:.2} s | bones {:.1} % | hinge over {hinge:+.1} deg | lowest joint {:.1} cm | get-up per frame: pop {:.1} cm ({:?} at {:.2} s), trunk {:.1}, hands and feet {:.1} | feet off hips {:.1} cm | {sup}/8 on the back", bone * 100.0, low * 100.0, pop.0 * 100.0, pop.1, pop.2, trunk * 100.0, fast * 100.0, feet * 100.0);
            let mut need = |ok: bool, m: String| if !ok { fails.push(format!("{name} {speed}: {m}")) };
            need(dmin > -0.9 && dmax < 1.5, format!("distance {dmin:.2} {dmax:.2}"));
            need(turns <= 0.9, format!("turns {turns:.2}"));
            need(land <= 2.5, format!("landed after {land:.2}"));
            need(bone <= 0.03, format!("bones {bone:.3}"));
            need(hinge <= 5.0, format!("hinge {hinge:.1}"));
            need(pop.0 <= 0.06, format!("get-up jumps {:.3} m, {:?} at {:.2}", pop.0, pop.1, pop.2));
            need(trunk <= 0.05 * props.height / 1.8 + 0.001 && fast <= 0.12, format!("get-up too fast: trunk {trunk:.3} limbs {fast:.3} m a frame"));
            need(low > -0.01, format!("under the floor {low:.3}"));
            need(feet < 0.12, format!("feet {feet:.2} m off the hips"));
        }
    }
    assert!(fails.is_empty(), "{} failures: {:#?}", fails.len(), &fails[..fails.len().min(24)]);
}

#[test]
fn a_wall_stops_every_man() {
    let mut worst = f32::MIN;
    for (_, props) in men() {
        for speed in [3.0f32, 5.0, 6.5] {
            for k in 0..8 {
                let a = (k as f32 - 3.5) * 0.12;
                let (v, w) = launch(speed, 32.0, a, k % 2 == 0);
                // 0.2 m thick, 1.5 m ahead (-z).
                let wall = Aabb::new(Vec3::new(-6.0, 0.0, -1.7), Vec3::new(6.0, 4.0, -1.5));
                let r = run(&props, v, w, &[wall]);
                for p in r.fall.rag.pos {
                    worst = worst.max(-1.5 - p.z);
                }
            }
        }
    }
    println!("wall: deepest joint {:.1} cm past its face, 96 throws", worst * 100.0);
    assert!(worst < 0.0, "a joint went {worst} m into the wall");
}

#[test]
fn a_sleeper_goes_down_softly_and_lies_on_his_side() {
    let mut fails = Vec::new();
    for (name, props) in men() {
        let sk = Skeleton::new(&props);
        for tip in [(1.0f32, 0.0f32), (-1.0, 0.0), (1.0, 1.2), (-1.0, -1.9)] {
            let mut f = Fall::asleep(&sk, &sk.rest_pose(), Vec3::ZERO, 0.0, tip);
            let (mut last, mut frames) = (sk.rest_pose(), vec![sk.rest_pose()]);
            let end = {
                f.phase_t = COLLAPSE_S;
                let mut c = Vec::new();
                co_body::hitboxes_into(&f.pose(&sk, None, &flat), &props, &mut c);
                f.phase_t = 0.0;
                c.iter().filter(|c| c.0 == co_core::BodyPart::Head).map(|c| c.1.a.y.min(c.1.b.y) - c.1.radius).fold(9.0, f32::min)
            };
            let (mut skull_v, mut down_s, mut pop, mut hinge, mut vmax) = (0.0f32, None, (0.0f32, Joint::Pelvis, 0.0f32), -99.0f32, 0.0f32);
            for n in 1..200 {
                f.step(DT, &sk, &flat);
                let p = f.pose(&sk, None, &flat);
                let mut c = Vec::new();
                co_body::hitboxes_into(&p, &props, &mut c);
                let skull = c.iter().filter(|c| c.0 == co_core::BodyPart::Head).map(|c| c.1.a.y.min(c.1.b.y) - c.1.radius).fold(9.0, f32::min);
                let v = (p.get(Joint::Head) - last.get(Joint::Head)).length() / DT;
                vmax = vmax.max(v);
                // The arm is under the head: contact = within 4 cm of where it comes to rest.
                if skull < end + 0.04 && down_s.is_none() {
                    (down_s, skull_v) = (Some(f.t), v);
                }
                for j in Joint::ALL {
                    let d = (p.get(j) - last.get(j)).length();
                    if d > pop.0 {
                        pop = (d, j, f.t);
                    }
                }
                let a = limits::measure(&p);
                for i in 0..2 {
                    hinge = hinge.max(a.knee[i] - 138.0).max(a.elbow[i] - 145.0).max(a.ankle[i] - 25.0).max(-50.0 - a.ankle[i]);
                }
                if n % 9 == 0 && frames.len() < 13 {
                    frames.push(p.clone());
                }
                last = p;
            }
            let ext = co_motion::fold::extent(&last, &props);
            let s = |a: Joint, b: Joint| (last.get(a) - last.get(b)).normalize();
            let side = s(Joint::ShoulderR, Joint::ShoulderL).y * tip.0;
            println!("sleep {name:6} tip {:+.0} turn {:+.1}: head down at {:.2} s with {skull_v:.1} m/s (fastest {vmax:.1}) | lies {:.2} m high, shoulder line {:+.2} | hinge over {hinge:+.1} | step {:.1} cm ({:?} {:.2} s)", tip.0, tip.1, down_s.unwrap_or(9.9), ext.1, side, pop.0 * 100.0, pop.1, pop.2);
            println!("      skull {:.0} cm up at the end", { let mut c = Vec::new(); co_body::hitboxes_into(&last, &props, &mut c); c.iter().filter(|c| c.0 == co_core::BodyPart::Head).map(|c| c.1.a.y.min(c.1.b.y) - c.1.radius).fold(9.0, f32::min) * 100.0 });
            let mut need = |ok: bool, m: String| if !ok { fails.push(format!("{name} {tip:?}: {m}")) };
            need(down_s.is_some_and(|t| (0.9..1.6).contains(&t)), format!("head down at {down_s:?}"));
            need(skull_v < 2.0, format!("skull hits with {skull_v:.1}"));
            need(side < -0.8, format!("not on his side {side:.2}"));
            need(ext.1 < 0.75 && ext.0 > -0.01, format!("extent {ext:?}"));
            need(hinge < 5.0, format!("hinge {hinge:.1}"));
            need(pop.0 < 0.11, format!("jump {:.3} {:?} at {:.2}", pop.0, pop.1, pop.2));
            if name == "agent" && tip.1 == 0.0 {
                let fr: Vec<Frame> = frames.iter().map(|p| Frame { pose: p.clone(), gun: None, at: Vec3::ZERO, ground: &flat }).collect();
                sheet(&format!("sleep_{}", if tip.0 > 0.0 { "right" } else { "left" }), &fr, &[View::Side, View::Front, View::Top]);
            }
            // Woken: he gets up from there.
            let w = to_world(&last, f.root, f.yaw);
            f.rise(&sk, &w, &flat, |p| p.with_y(0.0));
            let (mut prev, mut step) = (w, (0.0f32, Joint::Pelvis, 0.0f32));
            let live = sk.rest_pose();
            let mut up = vec![];
            while !f.done() {
                f.step(DT, &sk, &flat);
                let now = to_world(&f.pose(&sk, Some(&live), &flat), f.root, f.yaw);
                for j in Joint::ALL {
                    let d = (now[j.index()] - prev[j.index()]).length();
                    if d > step.0 {
                        step = (d, j, f.phase_t);
                    }
                }
                up.push(f.pose(&sk, Some(&live), &flat));
                prev = now;
            }
            println!("      wakes: supine {} | step {:.1} cm ({:?} {:.2} s)", f.supine, step.0 * 100.0, step.1, step.2);
            let mut need = |ok: bool, m: String| if !ok { fails.push(format!("{name} {tip:?}: {m}")) };
            need(step.0 < 0.07, format!("wakes with a jump of {:.3} {:?} at {:.2}", step.0, step.1, step.2));
        }
    }
    assert!(fails.is_empty(), "{} failures: {:#?}", fails.len(), &fails[..fails.len().min(24)]);
}

#[test]
fn a_bed_is_chosen_clear_of_the_wall() {
    let wall = Aabb::new(Vec3::new(0.35, 0.0, -5.0), Vec3::new(0.6, 3.0, 5.0));
    let (tip, turn) = choose_bed(Vec3::ZERO, 0.0, &[wall], &flat);
    let sk = Skeleton::new(&Proportions::default());
    let mut f = Fall::asleep(&sk, &sk.rest_pose(), Vec3::ZERO, 0.0, (tip, turn));
    f.step(3.0, &sk, &flat);
    let far = f.pose(&sk, None, &flat).joints.iter().map(|p| p.x).fold(f32::MIN, f32::max);
    println!("bed beside a wall at x 0.35: tip {tip}, turn {turn:.1}, nearest joint x {far:.2}");
    assert!(far < 0.30);
}

/// The player: from the blast through the air into the roll, no joint jumps where one hands over to the other.
#[test]
fn a_thrown_player_flies_into_his_roll() {
    let sk = Skeleton::new(&Proportions::default());
    let air = 0.62f32;
    let (mut frames, mut prev, mut worst) = (vec![], None::<Pose>, (0.0f32, Joint::Pelvis, 0.0f32));
    for n in 0..((air + roll::TOTAL_S - TOUCH_ROLL_S) / (DT * 0.5)) as i32 {
        let t = n as f32 * DT * 0.5;
        let p = if t < air { player_flight(&sk, t, air - t) } else { roll::pose(&sk, TOUCH_ROLL_S + t - air) };
        if let Some(q) = &prev {
            for j in Joint::ALL {
                let v = (p.get(j) - q.get(j)).length() / (DT * 0.5);
                if v > worst.0 {
                    worst = (v, j, t);
                }
            }
        }
        if n % 11 == 0 {
            frames.push(p.clone());
        }
        prev = Some(p);
    }
    println!("thrown player: fastest joint {:.1} m/s ({:?} at {:.2} s)", worst.0, worst.1, worst.2);
    let q = Quat::IDENTITY;
    let fr: Vec<Frame> = frames.iter().map(|p| Frame { pose: Pose { joints: p.joints.map(|j| q * j), root_offset: Vec3::ZERO }, gun: None, at: Vec3::ZERO, ground: &flat }).collect();
    sheet("throw_player", &fr, &[View::Side, View::Front]);
    assert!(worst.0 < 20.0);
}
