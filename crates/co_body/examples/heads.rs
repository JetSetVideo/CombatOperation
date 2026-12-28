//! Sheet of heads: `cargo run -p co_body --example heads -- <out dir>`. Rows: LEAN, STOCKY, BIG from the front (six moods),
//! then turned by 40 degrees, then from the side.
#[path = "../../co_mesh/examples/raster/mod.rs"]
mod raster;
use co_body::heads::{face, head, HeadLook, Mood};
use glam::Vec2;

fn main() {
    let dir = std::env::args().nth(1).expect("output folder");
    let mut p = raster::Page::new(1800, 1500);
    for row in 0..5usize {
        for (i, mood) in Mood::ALL.into_iter().enumerate() {
            let (skull, seed, yaw) = if row < 3 { (row, i as u32 * 4, 0.0) } else { (i % 3, i as u32 * 7, if row == 3 { 40.0 } else { 90.0 }) };
            let l = HeadLook::new(skull, seed);
            let mut m = head(l);
            let all = m.all();
            m.paint(&all, [214, 164, 130]);
            let (mut ink, mut white) = face(l, if row < 3 { mood } else { Mood::ALL[i] });
            let (a, b) = (ink.all(), white.all());
            ink.paint(&a, [20, 18, 24]);
            white.paint(&b, [240, 238, 230]);
            m.append(ink);
            m.append(white);
            p.draw(&m, Vec2::new(150.0 + 300.0 * i as f32, 280.0 + 295.0 * row as f32), 1150.0, yaw, 0.0, false);
        }
    }
    p.save(&format!("{dir}/heads.ppm"));
}
