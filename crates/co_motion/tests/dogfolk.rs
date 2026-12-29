//! MOTION7 row E7: handler and bitten agent (ANIM-9). `W6_STRIPS=<dir> cargo test -p co_motion --test dogfolk -- --nocapture`.
mod strip;
use co_body::bodies::{soldier, Morph};
use co_body::{Joint, Pose, Proportions, Sex};
use co_motion::dogfolk::*;
use co_motion::*;
use glam::Vec3;
use strip::{sheet, Frame, View};

const DT: f32 = 1.0 / 60.0;

fn men() -> [(&'static str, Proportions); 4] {
    [("agent", Proportions::default()), ("LEAN", soldier(Morph::Lean, Sex::Male, 1.0)), ("STOCKY", soldier(Morph::Stocky, Sex::Male, 1.0)), ("BIG", soldier(Morph::Big, Sex::Male, 1.0))]
}

fn elbow(p: &Pose) -> f32 {
    limits::measure(p).elbow[0]
}

/// Play one act over the standing pose: fastest joint, m/s, and the frames.
fn play(props: &Proportions, s: f32, f: &dyn Fn(f32) -> (Hold, Vec3, f32)) -> (f32, Vec<Pose>) {
    let sk = Skeleton::new(props);
    let (mut fast, mut out, mut prev) = (0.0f32, vec![], None::<Pose>);
    for n in 0..(s / DT) as i32 {
        let mut p = sk.rest_pose();
        let (h, dog, w) = f(n as f32 * DT);
        apply(&sk, &mut p, h, dog, w);
        let v = limits::measure(&p).violations(2.0);
        assert!(v.is_empty(), "{h:?}: {v:?}");
        if let Some(q) = &prev {
            fast = fast.max(Joint::ALL.iter().map(|j| (p.get(*j) - q.get(*j)).length() / DT).fold(0.0, f32::max));
        }
        prev = Some(p.clone());
        out.push(p);
    }
    (fast, out)
}

fn show(name: &str, f: &[Pose], every: usize) {
    let fr: Vec<Frame> = f.iter().step_by(every).map(|p| Frame { pose: p.clone(), gun: None, at: Vec3::ZERO, ground: &|_, _| 0.0 }).collect();
    sheet(name, &fr, &[View::Side, View::Front]);
}

#[test]
fn the_handler_holds_leans_and_lets_go() {
    // At heel: the collar beside his left knee. Straining: at the end of the line.
    let (heel, far) = (Vec3::new(-0.42, 0.55, -0.10), Vec3::new(-0.35, 0.60, -1.45));
    for (name, props) in men() {
        let (fast, f) = play(&props, 2.0, &|t| (Hold::Line { strain: ((t - 0.8) / 0.4).clamp(0.0, 1.0) }, heel.lerp(far, ((t - 0.8) / 0.4).clamp(0.0, 1.0)), t / 0.3));
        let (a, b) = (&f[45], &f[f.len() - 1]);
        let lean = |p: &Pose| {
            let v = p.get(Joint::Neck) - p.get(Joint::Pelvis);
            v.z.atan2(v.y).to_degrees()
        };
        println!("{name:6} line: elbow {:.0} deg at heel, {:.0} straining; leans back {:+.0} deg; fastest {fast:.1} m/s", elbow(a), elbow(b), lean(b) - lean(a));
        assert!((elbow(b) - 20.0).abs() < 4.0 && lean(b) - lean(a) > 5.0 && fast < 6.0);
        let (fast, r) = play(&props, RELEASE_S, &|t| (Hold::Release { t }, heel, 1.0));
        let palm = |p: &Pose| p.get(Joint::WristL).lerp(p.get(Joint::FingerTipL), 0.42);
        let miss = palm(&r[32]).distance(heel);
        let arm = (palm(&r[50]) - r[50].get(Joint::ShoulderL)).normalize();
        println!("{name:6} release: palm {:.1} cm from the clip at 0.53 s, points {:.0} deg off straight ahead at 0.83 s, fastest {fast:.1} m/s", miss * 100.0, arm.angle_between(Vec3::NEG_Z).to_degrees());
        assert!(miss < 0.06 && arm.z < -0.9 && fast < 14.0);
        if name == "agent" {
            show("dog_line", &f, 12);
            show("dog_release", &r, 9);
        }
    }
}

#[test]
fn the_bitten_agent_guards_his_throat_and_shakes_it_off() {
    for dog in [Vec3::new(-0.2, 0.9, -0.7), Vec3::new(0.3, 0.9, -0.7)] {
        let (fast, f) = play(&Proportions::default(), 1.6, &|t| (Hold::Bitten { t, shake: (t > 0.9).then_some(t - 0.9) }, dog, if t < 1.5 { 1.0 } else { (1.6 - t) / 0.1 }));
        let g = &f[30];
        let jaw = g.get(Joint::ElbowL).lerp(g.get(Joint::WristL), 0.55);
        let v = g.get(Joint::Neck) - g.get(Joint::Pelvis);
        let from = Vec3::Y.angle_between(v).to_degrees();
        println!("bitten, dog at {dog}: jaws {:.2} m high, {:.2} m before the chest, elbow {:.0} deg, trunk {from:.0} deg over, fastest {fast:.1} m/s", jaw.y, g.get(Joint::Chest).z - jaw.z, elbow(g));
        assert!((1.0..=1.3).contains(&jaw.y) && jaw.z < g.get(Joint::Chest).z - 0.15);
        assert!((elbow(g) - 80.0).abs() < 25.0 && v.dot(dog.with_y(0.0)) < 0.0);
        assert!(elbow(&f[54 + 25]) < 25.0, "arm straight at the release: {:.0}", elbow(&f[54 + 25]));
        show(if dog.x < 0.0 { "dog_bitten_l" } else { "dog_bitten_r" }, &f, 8);
    }
}
