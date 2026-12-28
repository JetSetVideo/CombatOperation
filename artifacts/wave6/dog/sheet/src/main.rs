//! Pictures of the dog without the game: `cargo run -- <rest> <out dir>`.
#[path = "../../../../../crates/co_mesh/examples/raster/mod.rs"]
mod raster;
use co_body::dog::mesh::{dog_mesh, posed, DogLod};
use co_body::dog::{rest_pose, DogPose, Leg};
use co_mesh::{loft, slab, Caps, PMesh, Ring};
use co_motion::quad::*;
use glam::{Quat, Vec2, Vec3};
use raster::Page;

const DT: f32 = 1.0 / 120.0;

fn flat(_: f32, _: f32) -> f32 {
    0.0
}

/// A dog that can be told what to do; the world point of the root moves with it.
struct Dog {
    s: QuadState,
    pos: Vec3,
    t: f32,
    act: Act,
    bite: Option<Vec3>,
    sore: Option<Leg>,
}

impl Dog {
    fn new() -> Self {
        Self { s: QuadState::new(), pos: Vec3::ZERO, t: 0.0, act: Act::Move, bite: None, sore: None }
    }
    fn run(&mut self, act: Act, seconds: f32, v: Vec3) -> DogPose {
        if act != self.act {
            (self.act, self.t) = (act, 0.0);
        }
        let mut p = rest_pose();
        for _ in 0..(seconds / DT).round().max(1.0) as usize {
            self.pos += v * DT;
            self.t += DT;
            p = step(&mut self.s, &QuadInput { pos: self.pos, yaw: 0.0, vel: v, act, t: self.t, look: None, bite: self.bite, sore: self.sore, ground: &flat }, DT);
        }
        p
    }
}

fn floor_line(w: f32) -> PMesh {
    slab(Vec3::new(0.5, 0.004, w), [0; 3]).moved(Vec3::NEG_Y * 0.004)
}

/// A stick for scale: the forearm the dog holds.
fn arm(at: Vec3) -> PMesh {
    let r = |x: f32, k: f32| Ring::round(at + Vec3::X * x, k).turned(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2));
    loft(&[r(-0.15, 0.04), r(0.15, 0.045)], 8, Caps::FLAT)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = &a[2];
    match a[1].as_str() {
        "rest" => {
            let mut p = Page::new(2000, 1400);
            let m = posed(&dog_mesh(DogLod::Near), &rest_pose());
            println!("{:?}", m.check());
            for (i, (yaw, pitch)) in [(90.0, 0.0), (0.0, 0.0), (35.0, 15.0), (215.0, 20.0)].into_iter().enumerate() {
                p.draw(&m, Vec2::new(560.0 + 950.0 * (i % 2) as f32, 640.0 + 700.0 * (i / 2) as f32), 700.0, yaw, pitch, false);
            }
            p.save(&format!("{dir}/rest.ppm"));
            let mut p = Page::new(1500, 420);
            for (i, l) in [DogLod::Near, DogLod::Mid, DogLod::Far].into_iter().enumerate() {
                let m = dog_mesh(l);
                println!("{l:?} {:?}", m.check());
                p.draw(&m, Vec2::new(200.0 + 480.0 * i as f32, 390.0), 380.0, 90.0, 0.0, i == 9);
            }
            p.save(&format!("{dir}/lods.ppm"));
        }
        // Eight pictures of one stride from the side.
        "gaits" => {
            let mesh = dog_mesh(DogLod::Near);
            for (name, v) in [("walk", 1.0), ("trot", 2.8), ("gallop", 5.2), ("run", 8.0)] {
                let mut d = Dog::new();
                d.run(Act::Move, 5.0, Vec3::NEG_Z * v);
                let period = stride_m(v) / v;
                while d.s.phase > 0.02 {
                    d.run(Act::Move, DT, Vec3::NEG_Z * v);
                }
                let mut p = Page::new(2000, 760);
                for i in 0..8 {
                    let pose = d.run(Act::Move, if i == 0 { DT } else { period / 8.0 }, Vec3::NEG_Z * v);
                    let mut m = posed(&mesh, &pose);
                    m.append(floor_line(1.5));
                    p.draw(&m, Vec2::new(290.0 + 500.0 * (i % 4) as f32, 340.0 + 370.0 * (i / 4) as f32), 330.0, 90.0, 0.0, false);
                }
                p.save(&format!("{dir}/{name}.ppm"));
            }
        }
        "acts" => {
            let mesh = dog_mesh(DogLod::Near);
            let mut p = Page::new(2400, 1900);
            let mut n = 0;
            let mut show = |pose: DogPose, more: Option<PMesh>, up: f32, yaw: f32| {
                let mut m = posed(&mesh, &pose);
                m.append(floor_line(1.5).moved(Vec3::NEG_Y * up));
                more.into_iter().for_each(|o| m.append(o));
                p.draw(&m, Vec2::new(340.0 + 600.0 * (n % 4) as f32, 420.0 + 470.0 * (n / 4) as f32), 400.0, yaw, 0.0, false);
                n += 1;
            };
            let v = Vec3::NEG_Z;
            for (act, t, yaw) in [(Act::Alert, 0.8, 90.0), (Act::Sit, 1.5, 90.0), (Act::LieDown, 2.0, 90.0), (Act::Strain, 0.8, 90.0), (Act::Bark, 0.12, 90.0), (Act::Yelp, 0.2, 90.0), (Act::Sleep, 4.0, 60.0), (Act::ShakeCoat, 0.36, 40.0)] {
                let mut d = Dog::new();
                d.run(Act::Move, 1.0, Vec3::ZERO);
                show(d.run(act, t, Vec3::ZERO), None, 0.0, yaw);
            }
            let mut d = Dog::new();
            d.run(Act::Move, 4.0, v * 8.0);
            show(d.run(Act::Gather, 0.25, v * 7.4), None, 0.0, 90.0);
            show(d.run(Act::Gather, 0.24, v * 6.4), None, 0.0, 90.0);
            for t in [0.10, 0.17, 0.20] {
                let pose = d.run(Act::Leap, t, v * 6.0 + Vec3::Y * (2.6 - 9.81 * (if d.act == Act::Leap { d.t } else { 0.0 } + t * 0.5)));
                show(pose, None, d.pos.y, 90.0);
            }
            d.pos.y = 0.0;
            show(d.run(Act::Miss, 0.25, v * 3.0), None, 0.0, 90.0);
            for y in [1.0, 1.3] {
                let mut d = Dog::new();
                d.run(Act::Move, 1.0, Vec3::ZERO);
                d.bite = Some(Vec3::new(0.0, y, -0.75));
                show(d.run(Act::Latched, 0.75, Vec3::ZERO), Some(arm(d.bite.unwrap())), 0.0, 90.0);
            }
            p.save(&format!("{dir}/acts.ppm"));
        }
        _ => panic!("what?"),
    }
}
