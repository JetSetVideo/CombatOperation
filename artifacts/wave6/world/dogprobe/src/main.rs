use co_motion::quad::{step, Act, QuadInput, QuadState};
use glam::{Quat, Vec3};
fn run(name: &str, ground: &dyn Fn(f32, f32) -> f32, start: Vec3, yaw: f32, speed: f32, turn: f32) {
    let mut s = QuadState::new();
    let (mut pos, mut yaw, mut v) = (start, yaw, 0.0f32);
    let mut rng = 7u32;
    let (mut slide, mut off, mut sunk, mut pop, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0);
    let (mut last, mut prev): (Option<[co_motion::quad::Paw; 4]>, Option<Vec<Vec3>>) = (None, None);
    let (mut planted_t, mut touch) = ([0.0f32; 4], [0u32; 4]);
    let mut t = 0.0; let mut deep = [0u32; 28]; let mut worst = (0usize, 0.0f32, None);
    while t < 8.0 {
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let dt = 0.008 + 0.025 * ((rng >> 16) as f32 / 65536.0);
        t += dt;
        v = (v + 3.5 * dt).min(speed);
        yaw += turn * dt;
        let vel = Vec3::new(-yaw.sin(), 0.0, -yaw.cos()) * v;
        pos += vel * dt;
        pos.y = ground(pos.x, pos.z);
        let p = step(&mut s, &QuadInput { pos, yaw, vel, act: Act::Move, t, look: None, bite: None, sore: None, ground }, dt);
        let q = Quat::from_rotation_y(yaw);
        let w: Vec<Vec3> = p.j.iter().map(|j| pos + q * *j).collect();
        assert!(w.iter().all(|j| j.is_finite()));
        for (k, j) in w.iter().enumerate() { let d = ground(j.x, j.z) - j.y; if d > 0.03 { deep[k] += 1; } if d > sunk { sunk = d; worst = (k, t, planted_of(&s, k)); } }
        if let (Some(l), true) = (&last, t > 2.5) {
            for k in 0..4 {
                if s.paws[k].planted { off = off.max((s.paws[k].pos.y - ground(s.paws[k].pos.x, s.paws[k].pos.z)).abs()); planted_t[k] += dt; }
                if s.paws[k].planted && l[k].planted { slide = slide.max(s.paws[k].pos.distance(l[k].pos)); }
                if s.paws[k].planted && !l[k].planted { touch[k] += 1; }
            }
            if let Some(pr) = &prev { for (a, b) in w.iter().zip(pr) { pop = pop.max((a.distance(*b) / dt) - v); } }
            n += 1;
        }
        last = Some(s.paws); prev = Some(w);
    }
    let mut d: Vec<(u32, String)> = deep.iter().enumerate().filter(|x| *x.1 > 0).map(|(k, c)| (*c, format!("{:?}", co_body_joint(k)))).collect(); d.sort(); d.reverse();
    if sunk > 0.03 { println!("    deepest: {} at {:.2} s, paw planted {:?}; frames over 3 cm: {:?}", co_body_joint(worst.0), worst.1, worst.2, d); }
    println!("{name:<26} {speed:>4.1} m/s {:?}: slide {:>5.1} mm, paw off ground {:>5.1} mm, deepest joint {:>5.1} cm, fastest joint +{pop:.1} m/s, duty {:?} touches {touch:?} ({n} frames)", s.gait, slide * 1e3, off * 1e3, sunk * 1e2, planted_t.map(|x| (x / 5.5 * 100.0).round() / 100.0));
}
fn co_body_joint(k: usize) -> &'static str { ["Withers","MidBack","Loin","TailRoot","TailMid","TailTip","NeckBase","Skull","Nose","Jaw","EarL","EarR","ShoulderL","ElbowL","WristL","PawL","ShoulderR","ElbowR","WristR","PawR","HipL","StifleL","HockL","HindPawL","HipR","StifleR","HockR","HindPawR"][k] }
// paws are LH LF RH RF
fn planted_of(s: &QuadState, k: usize) -> Option<bool> { match k { 23 => Some(s.paws[0].planted), 15 => Some(s.paws[1].planted), 27 => Some(s.paws[2].planted), 19 => Some(s.paws[3].planted), _ => None } }
fn main() {
    let flat = |_: f32, _: f32| 0.0f32;
    for v in [0.3f32, 0.8, 1.2, 2.0, 3.5, 4.5, 6.0, 7.0, 9.0] { run("flat", &flat, Vec3::ZERO, 0.4, v, 0.0); }
    for v in [1.1f32, 3.0, 8.0] { run("flat, turning", &flat, Vec3::ZERO, 0.0, v, 0.9); }
    let l = co_world::maps::level(7).unwrap();
    let t = l.terrain();
    let g = |x: f32, z: f32| t.base(x, z);
    for v in [0.8f32, 2.5, 5.0, 8.0] {
        run("M7 clay bank, along", &g, Vec3::new(-19.0 , 0.0, -9.0), -1.57, v, 0.0);
        run("M7 clay bank, circling", &g, Vec3::new(-9.0, 0.0, -9.0), 0.0, v, (v / 6.0).max(0.25));
    }
}
