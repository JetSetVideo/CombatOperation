//! ANIM-8's acceptance, measured on the drawn pose (world paws, joint angles), not on the gait clock.
use co_body::dog::{dims, DogJoint as J, DogPose, Leg, W};
use co_motion::quad::*;
use glam::{Quat, Vec3};

const DT: f32 = 1.0 / 120.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

struct Dog {
    s: QuadState,
    pos: Vec3,
    yaw: f32,
}

impl Dog {
    fn new() -> Self {
        Self { s: QuadState::new(), pos: Vec3::ZERO, yaw: 0.0 }
    }
    fn go(&mut self, speed: f32, turn: f32, dt: f32) -> DogPose {
        self.yaw += turn * dt;
        let vel = Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z * speed;
        self.pos += vel * dt;
        step(&mut self.s, &QuadInput { pos: self.pos, yaw: self.yaw, vel, act: Act::Move, t: 0.0, look: None, bite: None, sore: None, ground: &flat }, dt)
    }
    fn world(&self, p: Vec3) -> Vec3 {
        self.pos + Quat::from_rotation_y(self.yaw) * p
    }
}

fn paw(p: &DogPose, l: Leg) -> Vec3 {
    p.get(l.joints()[3])
}

/// Lengths kept, hock behind the knee (in the gaits; not in an act, whose name carries a colon), angles inside the goniometer table (Labradors, ANIM-8). Returns the worst excess, degrees.
fn joints_ok(p: &DogPose, what: &str) -> f32 {
    let d = dims();
    let mut worst = 0.0f32;
    for l in Leg::ALL {
        let j = l.joints().map(|k| p.get(k));
        let want: Vec<f32> = if l.fore() { d.fore[1..].to_vec() } else { d.hind.to_vec() };
        for k in 0..3 {
            let len = j[k].distance(j[k + 1]);
            assert!((len - want[k]).abs() < 0.004, "{what} {l:?} bone {k}: {len} for {}", want[k]);
        }
        let a = angles(p, l);
        let lim: [(f32, f32); 3] = if l.fore() { [(57.0, 165.0), (36.0, 165.0), (32.0, 212.0)] } else { [(50.0, 162.0), (42.0, 162.0), (39.0, 164.0)] };
        for k in 0..3 {
            let over = (lim[k].0 - a[k]).max(a[k] - lim[k].1);
            worst = worst.max(over);
        }
        if !l.fore() && !what.contains(':') {
            assert!(j[2].z > j[1].z, "{what} {l:?}: hock in front of the knee: {j:?} {a:?}");
        }
    }
    worst
}

#[test]
fn gaits_have_the_measured_footfalls() {
    for (v, gait) in [(0.5, DogGait::Walk), (1.0, DogGait::Walk), (2.5, DogGait::Trot), (5.0, DogGait::Gallop), (8.0, DogGait::Run)] {
        let mut d = Dog::new();
        for k in 0..600 {
            d.go(v * (k as f32 / 300.0).min(1.0), 0.0, DT);
        }
        assert_eq!(d.s.gait, gait);
        let period = stride_m(v) / v;
        // Contact = the drawn paw is on the floor and does not move.
        let mut prev: Option<[Vec3; 4]> = None;
        let (mut down, mut last) = ([None::<f32>; 4], [false; 4]);
        let (mut on, mut total, mut slide, mut worst) = ([0.0f32; 4], 0.0f32, 0.0f32, 0.0f32);
        let (mut anchor, mut air, mut both_air) = ([Vec3::ZERO; 4], 0, 0);
        let n = (6.0 * period / DT).round() as usize;
        for k in 0..n {
            let p = d.go(v, 0.0, DT);
            worst = worst.max(joints_ok(&p, &format!("{v} m/s")));
            let w = Leg::ALL.map(|l| d.world(paw(&p, l)));
            if let Some(q) = prev {
                let c: [bool; 4] = std::array::from_fn(|i| w[i].y < 0.004 && w[i].distance(q[i]) < 0.0015);
                for i in 0..4 {
                    if c[i] {
                        on[i] += DT;
                        if !last[i] {
                            anchor[i] = w[i];
                            if total > 0.0 {
                                down[i].get_or_insert(k as f32 * DT);
                            }
                        }
                        slide = slide.max(w[i].distance(anchor[i]));
                    }
                }
                let flying = c.iter().all(|x| !x);
                air += flying as u32;
                both_air += (flying && last.iter().any(|x| *x)) as u32;
                total += DT;
                last = c;
            }
            prev = Some(w);
        }
        let (ph, duty) = table(gait);
        let t0 = down[0].unwrap();
        for i in 0..4 {
            let got = ((down[i].unwrap() - t0) / period).rem_euclid(1.0);
            let err = (got - ph[i] + 0.5).rem_euclid(1.0) - 0.5;
            let share = on[i] / total;
            let want = duty[Leg::ALL[i].fore() as usize];
            println!("{v} m/s {:?}: phase {got:.3} ({:.2}), duty {share:.3} ({want:.2})", Leg::ALL[i], ph[i]);
            assert!(err.abs() <= 0.03, "phase {err}");
            assert!((share - want).abs() <= 0.03, "duty {share} {want}");
        }
        println!("{v} m/s: slide {:.2} mm, joints over the limit by {worst:.1} deg, {both_air} floats in 6 strides, {:.0} % in the air", slide * 1000.0, 100.0 * air as f32 * DT / total);
        assert!(slide <= 0.01);
        assert!(worst <= 0.0, "joint limit passed by {worst} deg");
        let floats = both_air as f32 / 6.0;
        match gait {
            DogGait::Walk => assert_eq!(air, 0),
            // The slow gallop's own phases leave a second, 4 % gap (RH up at 0.44, RF down at 0.48).
            DogGait::Trot | DogGait::Run | DogGait::Gallop => assert!((1.0..=2.2).contains(&floats), "{floats} floats a stride"),
            DogGait::Stand => unreachable!(),
        }
    }
}

#[test]
fn a_ramp_changes_gait_six_times_and_never_pops() {
    let mut d = Dog::new();
    let mut prev: Option<(DogPose, [Vec3; 28])> = None;
    let mut worst = (0.0f32, 0, 0.0);
    let mut over = 0.0f32;
    let n = (16.0 / DT) as usize;
    for k in 0..n {
        let t = k as f32 * DT;
        let v = if t < 7.0 { t / 7.0 * 8.0 } else if t < 8.0 { 8.0 } else { (15.0 - t).max(0.0) / 7.0 * 8.0 };
        let p = d.go(v, 0.0, DT);
        over = over.max(joints_ok(&p, &format!("ramp {v:.1}")));
        if let Some((_, q)) = prev {
            for j in 0..28 {
                // Speed of a joint against the body. A paw in the run swings at 1.6 times the speed of the dog and more.
                let s = p.j[j].distance(q[j]) / DT;
                if s > worst.0 {
                    worst = (s, j, v);
                }
            }
        }
        prev = Some((p, p.j));
    }
    println!("changes {}, fastest joint {:.1} m/s (joint {}, at {:.1} m/s), joints over by {over:.1}", d.s.changes, worst.0, worst.1, worst.2);
    assert_eq!(d.s.changes, 6);
    assert_eq!(d.s.gait, DogGait::Stand);
    assert!(worst.0 < 18.0, "a joint jumps");
    assert!(over <= 0.0, "{over}");
}

/// WORLD's review: on the banks of M1, M3, M5 and M7 (up to 32 deg) a loose dog drove its hocks 10 to 18 cm into the clay. Every joint
/// against the ground at its own place, up, down, across and round a bank with an edge.
#[test]
fn no_joint_goes_into_a_slope() {
    let slope = |deg: f32, dir: Vec3| move |x: f32, z: f32| (x * dir.x + z * dir.z) * deg.to_radians().tan();
    let bank = |x: f32, z: f32| {
        let u = ((z + 6.0).abs() - 1.5).max(0.0) * 32f32.to_radians().tan();
        (1.3 - u).clamp(0.0, 1.3) + 0.0 * x
    };
    let mut report = vec![];
    let mut run = |name: String, ground: &dyn Fn(f32, f32) -> f32, speed: f32, turn: f32| {
        let (mut s, mut pos, mut yaw, mut v) = (QuadState::new(), Vec3::ZERO, 0.0f32, 0.0f32);
        let (mut deep, mut who, mut slide, mut fast) = (0.0f32, String::new(), 0.0f32, 0.0f32);
        let mut stretch = (0.0f32, String::new());
        let mut last: Option<([Paw; 4], Vec<Vec3>)> = None;
        for k in 0..900 {
            // Frames of 8 to 33 ms, as in play.
            let dt = 0.008 + 0.025 * ((k * 7919 % 97) as f32 / 97.0);
            v = (v + 3.5 * dt).min(speed);
            yaw += turn * dt;
            let vel = Quat::from_rotation_y(yaw) * Vec3::NEG_Z * v;
            pos += vel * dt;
            pos.y = ground(pos.x, pos.z);
            let p = step(&mut s, &QuadInput { pos, yaw, vel, act: Act::Move, t: 0.0, look: None, bite: None, sore: None, ground }, dt);
            let w: Vec<Vec3> = p.j.iter().map(|j| pos + Quat::from_rotation_y(yaw) * *j).collect();
            for (n, j) in w.iter().enumerate() {
                let d = ground(j.x, j.z) - j.y;
                if d > deep {
                    (deep, who) = (d, format!("joint {n} at step {k}"));
                }
            }
            let d = dims();
            for l in Leg::ALL {
                let j = l.joints().map(|n| p.get(n));
                let want: Vec<f32> = if l.fore() { d.fore[1..].to_vec() } else { d.hind.to_vec() };
                for b in 0..3 {
                    let e = (j[b].distance(j[b + 1]) - want[b]).abs();
                    if e > stretch.0 {
                        stretch = (e, format!("{l:?} bone {b} step {k} planted {} hip-paw {:.3}", s.paws[l as usize].planted, j[0].distance(j[3])));
                    }
                }
            }
            if let Some((paws, prev)) = &last {
                for l in 0..4 {
                    if s.paws[l].planted && paws[l].planted {
                        slide = slide.max(s.paws[l].pos.distance(paws[l].pos));
                    }
                }
                fast = w.iter().zip(prev).map(|(a, b)| a.distance(*b) / dt - v).fold(fast, f32::max);
            }
            last = Some((s.paws, w));
        }
        report.push((name, speed, deep, who, slide, fast, stretch));
    };
    for speed in [0.8f32, 2.5, 5.0, 8.0] {
        for (name, dir) in [("up", Vec3::NEG_Z), ("down", Vec3::Z), ("across", Vec3::X)] {
            for deg in [18.0, 32.0] {
                run(format!("{name} {deg}"), &slope(deg, dir), speed, 0.0);
            }
        }
        run("bank, over".into(), &bank, speed, 0.0);
        run("bank, round".into(), &bank, speed, (speed / 6.0).max(0.25));
    }
    for (name, speed, deep, who, slide, fast, st) in &report {
        println!("{name:<12} {speed:>3.1} m/s: deepest {:>4.1} cm ({who}), slide {:.1} mm, fastest +{fast:.1} m/s, bones {:.1} mm {}", deep * 100.0, slide * 1e3, st.0 * 1e3, if st.0 > 0.004 { &st.1 } else { "" });
    }
    for (name, speed, deep, who, slide, _, st) in &report {
        assert!(*deep <= 0.02 && *slide < 1e-4, "{name} {speed}: {deep} ({who}), slide {slide}");
        assert!(st.0 < 0.004, "{name} {speed}: a bone is off by {} m, {}", st.0, st.1);
    }
}

#[test]
fn turning_leans_and_keeps_the_paws() {
    for (v, turn) in [(1.0, 1.0), (2.5, 1.2), (4.5, 1.1), (8.0, 0.57)] {
        let mut d = Dog::new();
        let (mut slide, mut anchor) = (0.0f32, [Vec3::ZERO; 4]);
        let mut p = d.go(0.0, 0.0, DT);
        for k in 0..900 {
            let was = d.s.paws.map(|q| q.planted);
            p = d.go(v * (k as f32 / 240.0).min(1.0), turn, DT);
            for l in Leg::ALL {
                let i = l as usize;
                if d.s.paws[i].planted {
                    let w = d.world(paw(&p, l));
                    if !was[i] {
                        anchor[i] = w;
                    } else if anchor[i] != Vec3::ZERO {
                        slide = slide.max(w.distance(anchor[i]));
                    }
                }
            }
        }
        joints_ok(&p, "turn");
        let lean = (p.chest * Vec3::Y).x.atan2((p.chest * Vec3::Y).y).to_degrees();
        println!("{v} m/s, {turn} rad/s: lean {lean:.1} deg, slide {:.2} mm", slide * 1000.0);
        // Left turn (+ yaw) leans to the left (-X).
        assert!(lean < -2.0 && lean > -26.0);
        assert!(slide <= 0.01);
    }
}

#[test]
fn frame_rate_does_not_matter_much() {
    for dt in [1.0 / 240.0, 1.0 / 60.0, 1.0 / 30.0, 0.05] {
        let mut d = Dog::new();
        for _ in 0..(6.0 / dt) as usize {
            let p = d.go(2.5, 0.0, dt);
            assert!(p.j.iter().all(|q| q.is_finite() && q.length() < 2.0));
            joints_ok(&p, &format!("dt {dt}"));
        }
        assert_eq!(d.s.gait, DogGait::Trot);
    }
}

#[test]
fn size_is_the_council_dog() {
    let p = co_body::dog::rest_pose();
    let len = (0.25 + 0.88) * W;
    assert!((1.10..=1.17).contains(&(len / W)));
    assert!((p.get(J::Withers).y - W).abs() < 1e-6);
}

struct Actor {
    s: QuadState,
    pos: Vec3,
}

impl Actor {
    fn go(&mut self, act: Act, t: f32, vel: Vec3, bite: Option<Vec3>) -> DogPose {
        self.pos += vel * DT;
        step(&mut self.s, &QuadInput { pos: self.pos, yaw: 0.0, vel, act, t, look: None, bite, sore: None, ground: &flat }, DT)
    }
}

#[test]
fn every_act_keeps_bones_floor_and_flow() {
    use Act::*;
    for act in [Move, Sit, Alert, Strain, Unclip, Yelp, LieDown, Sleep, ShakeCoat, Bark, Shaken, Miss] {
        let mut a = Actor { s: QuadState::new(), pos: Vec3::ZERO };
        let mut prev = a.go(Move, 0.0, Vec3::ZERO, None);
        let (mut low, mut fast) = (0.0f32, (0.0f32, 0));
        for k in 0..(5.0 / DT) as usize {
            let (now, t) = if k < 60 { (Move, 0.0) } else { (act, (k - 60) as f32 * DT) };
            let p = a.go(now, t, Vec3::ZERO, None);
            joints_ok(&p, &format!("{act:?}: {t:.2}"));
            for j in 0..28 {
                low = low.min(p.j[j].y);
                let s = p.j[j].distance(prev.j[j]) / DT;
                if s > fast.0 {
                    fast = (s, j);
                }
            }
            prev = p;
        }
        println!("{act:?}: lowest joint {:.1} cm, fastest {:.1} m/s (joint {})", low * 100.0, fast.0, fast.1);
        assert!(low > -0.015, "{act:?}: {low}");
        assert!(fast.0 < 16.0, "{act:?}: {fast:?}");
    }
}

#[test]
fn the_leap_is_announced_a_second_ahead() {
    assert!(acts::GATHER_S + acts::AIR_S >= 1.0);
    // Readable means different from the run: head and ears are down within 0.2 s of the first sign.
    let mut a = Actor { s: QuadState::new(), pos: Vec3::ZERO };
    let v = Vec3::NEG_Z;
    for k in 0..720 {
        a.go(Act::Move, 0.0, v * (k as f32 / 240.0).min(1.0) * 8.0, None);
    }
    let (mut head, mut ear) = (0.0, 0.0);
    for k in 0..120 {
        let p = a.go(Act::Move, 0.0, v * 8.0, None);
        head += p.get(J::Skull).y / 120.0;
        ear += (p.get(J::EarL).y - p.get(J::Skull).y) / 120.0;
        let _ = k;
    }
    let mut p = a.go(Act::Gather, 0.0, v * 8.0, None);
    for k in 1..24 {
        p = a.go(Act::Gather, k as f32 * DT, v * 7.5, None);
    }
    let (h, e) = (p.get(J::Skull).y, p.get(J::EarL).y - p.get(J::Skull).y);
    println!("skull {:.1} -> {:.1} cm, ear tip over it {:.1} -> {:.1} cm", head * 100.0, h * 100.0, ear * 100.0, e * 100.0);
    assert!(head - h > 0.10 && ear - e > 0.05);
}

#[test]
fn jaws_hold_the_arm() {
    for y in [1.0f32, 1.1, 1.2, 1.3] {
        let mut a = Actor { s: QuadState::new(), pos: Vec3::ZERO };
        a.go(Act::Move, 0.0, Vec3::ZERO, None);
        let (mut worst, mut low) = (0.0f32, 1.0f32);
        for k in 0..480 {
            let t = k as f32 * DT;
            // The arm is dragged about.
            let b = Vec3::new(0.05 * (t * 5.0).sin(), y + 0.04 * (t * 7.0).sin(), -0.72);
            let p = a.go(Act::Latched, t, Vec3::ZERO, Some(b));
            joints_ok(&p, &format!("latched: {y}"));
            worst = worst.max(p.bite_point().distance(b));
            low = p.j.iter().fold(low, |l, q| l.min(q.y));
            if k == 200 {
                let back = (p.get(J::Withers) - p.hips()).normalize();
                println!("arm at {y}: back {:.0} deg from the vertical, hips {:.2} m", back.angle_between(Vec3::Y).to_degrees(), p.hips().y);
            }
        }
        assert!(worst < 0.02 && low > -0.005, "{y}: jaw {worst}, lowest {low}");
    }
}

#[test]
fn girth_survives_the_gallop() {
    use co_body::dog::mesh::{dog_mesh, posed, DogLod};
    // Sections across a leg or the trunk: rows of the loft, taken as vertices with the same two bones and shares.
    let m = dog_mesh(DogLod::Near);
    let mut rows: Vec<(usize, usize)> = vec![];
    let mut i = 0;
    while i < m.pos.len() {
        let mut j = i + 1;
        while j < m.pos.len() && m.skin[j] == m.skin[i] {
            j += 1;
        }
        // Whole rings of blended vertices only.
        if (j - i == 8 || j - i == 20) && m.skin[i][1].1 > 0.05 {
            rows.push((i, j));
        }
        i = j;
    }
    assert!(rows.len() > 30, "{}", rows.len());
    let girth = |pos: &[Vec3], r: (usize, usize)| {
        let c = pos[r.0..r.1].iter().sum::<Vec3>() / (r.1 - r.0) as f32;
        pos[r.0..r.1].iter().map(|p| p.distance(c)).sum::<f32>()
    };
    let mut d = Dog::new();
    d.go(0.0, 0.0, DT);
    let mut worst = (1.0f32, 0, 0.0);
    for v in [1.0, 2.8, 5.2, 8.0] {
        for _ in 0..240 {
            d.go(v, 0.0, DT);
        }
        for _ in 0..90 {
            let p = d.go(v, 0.0, DT);
            let now = posed(&m, &p);
            for r in &rows {
                let k = girth(&now.pos, *r) / girth(&m.pos, *r);
                if k < worst.0 {
                    worst = (k, r.0, v);
                }
            }
        }
    }
    println!("{} rings, thinnest {:.3} of its rest girth at {} m/s (bones {:?})", rows.len(), worst.0, worst.2, m.skin[worst.1]);
    assert!(worst.0 >= 0.88);
}
