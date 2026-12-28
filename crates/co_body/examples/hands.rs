//! Sheet of the eight hands: `cargo run -p co_body --example hands -- <out dir>`. Rows: palm side, back, thumb side.
#[path = "../../co_mesh/examples/raster/mod.rs"]
mod raster;
use co_body::hands::{hand, HandPose};
use glam::{Vec2, Vec3};

fn main() {
    let dir = std::env::args().nth(1).expect("output folder");
    let mut p = raster::Page::new(2000, 1000);
    for (i, pose) in HandPose::ALL.into_iter().enumerate() {
        let mut m = hand(pose);
        let all = m.all();
        m.paint(&all, [214, 164, 130]);
        // The thing it holds, in blue: a pistol grip across the palm, a handguard at 45 deg, a knife handle, a rope.
        let thing = match pose {
            HandPose::Pistol | HandPose::Cup => Some((Vec3::new(0.034, 0.046, 0.095), 0.28)),
            HandPose::Handguard | HandPose::Pump => Some((Vec3::new(0.044, 0.048, 0.2), 0.75)),
            HandPose::Knife => Some((Vec3::new(0.026, 0.030, 0.13), 0.1)),
            HandPose::Fist => Some((Vec3::new(0.016, 0.016, 0.16), 0.0)),
            _ => None,
        };
        if let Some((size, lean)) = thing {
            let mut b = co_body::co_mesh::slab(size, [0; 3]);
            let all = b.all();
            b.paint(&all, [70, 90, 130]);
            b.transform(glam::Affine3A::from_rotation_translation(glam::Quat::from_rotation_x(-lean), Vec3::new(0.0, 0.061, 0.0)));
            m.append(b);
        }
        for (r, yaw) in [270.0, 90.0, 180.0].into_iter().enumerate() {
            p.draw(&m, Vec2::new(125.0 + 250.0 * i as f32, 290.0 + 330.0 * r as f32), 1150.0, yaw, 0.0, false);
        }
    }
    p.save(&format!("{dir}/hands.ppm"));
}
