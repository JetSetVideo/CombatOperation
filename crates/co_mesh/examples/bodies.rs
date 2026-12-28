//! Model sheet of the three soldiers: `cargo run -p co_mesh --example bodies -- <out dir>`.
mod raster;
use co_mesh::body::ALL;
use co_mesh::figure::*;
use co_mesh::*;
use glam::Vec2;
use raster::Page;

fn main() {
    let dir = std::env::args().nth(1).expect("output folder");
    let men = |lod, out| ALL.map(|s| whole(&s, lod, out));
    // Front, right side, back, three-quarter; arms at 12 deg.
    let mut p = Page::new(2000, 1560);
    for (i, m) in men(Lod::Near, 12.0).iter().enumerate() {
        for (k, yaw) in [0.0, 180.0].into_iter().enumerate() {
            p.draw(m, Vec2::new(200.0 + 330.0 * i as f32 + 1000.0 * k as f32, 740.0), 360.0, yaw, 0.0, false);
        }
        for (k, yaw) in [90.0, 35.0].into_iter().enumerate() {
            p.draw(m, Vec2::new(200.0 + 330.0 * i as f32 + 1000.0 * k as f32, 1510.0), 360.0, yaw, 0.0, false);
        }
    }
    p.save(&format!("{dir}/bodies.ppm"));
    // Bind pose, arms at 45 deg, and the three levels of detail.
    let mut p = Page::new(2000, 1560);
    for (r, lod) in [Lod::Near, Lod::Far].into_iter().enumerate() {
        for (i, m) in men(lod, 45.0).iter().enumerate() {
            p.draw(m, Vec2::new(350.0 + 650.0 * i as f32, 740.0 + 770.0 * r as f32), 360.0, 0.0, 0.0, false);
        }
    }
    p.save(&format!("{dir}/bind.ppm"));
    // Black shapes, arms at 12 deg, and each pair laid over the other in the numbers.
    let mut p = Page::new(1100, 780);
    let k = men(Lod::Near, 12.0);
    for (i, m) in k.iter().enumerate() {
        p.draw(m, Vec2::new(200.0 + 340.0 * i as f32, 740.0), 360.0, 0.0, 0.0, true);
    }
    p.save(&format!("{dir}/black.ppm"));
    let k = k.map(|m| mask(&m, View::Front));
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        println!("front {:?}/{:?} {:.3}", ALL[a].morph, ALL[b].morph, k[a].overlap(&k[b]));
    }
    // Rigid pieces for today's rig: front, three-quarter with the spine turned 40 deg (16 + 16 + 8 at the cuts), back.
    let mut p = Page::new(2000, 780);
    for (i, s) in ALL.iter().enumerate() {
        let man = |turn: f32| {
            let mut m = blank_head(s);
            m.transform(glam::Affine3A::from_rotation_y(turn.to_radians()));
            for (piece, part) in pieces(s, 0.0) {
                let share = match piece {
                    Piece::Belly => 0.4,
                    Piece::Ribs => 0.8,
                    Piece::Chest | Piece::UpperArm | Piece::Forearm => 1.0,
                    _ => 0.0,
                };
                let mut both = part.clone();
                if !matches!(piece, Piece::Pelvis | Piece::Belly | Piece::Ribs | Piece::Chest) {
                    both.append(part.mirror_x());
                }
                both.transform(glam::Affine3A::from_rotation_y((turn * share).to_radians()));
                m.append(both);
            }
            m
        };
        p.draw(&man(0.0), Vec2::new(180.0 + 330.0 * i as f32, 740.0), 360.0, 0.0, 0.0, false);
        p.draw(&man(40.0), Vec2::new(1180.0 + 330.0 * i as f32, 740.0), 360.0, 180.0, 0.0, false);
    }
    p.save(&format!("{dir}/pieces.ppm"));
    let t = std::time::Instant::now();
    let n: usize = (0..10).flat_map(|_| ALL).map(|s| figure(&s, Lod::Near, 45.0).mesh.bake().pos.len()).sum();
    println!("one near skin, built and baked: {:.2} ms, {} vertices", t.elapsed().as_secs_f64() * 1000.0 / 30.0, n / 30);
}
