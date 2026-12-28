//! Wave 6: who can see a hand-drawn route? `cargo run -p co_world --example exposure -- <mission> x,y,z x,y,z ...`
//! Prints every metre which bots (index:distance, `s` = sniper) see a standing chest from their post or a patrol point,
//! and every drop higher than a step. Bots that chase are not in here.
use co_core::Vec3;
use co_world::analysis::{WalkGrid, EYE};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let l = co_world::maps::level(a[0].parse().unwrap()).unwrap();
    let g = WalkGrid::build(&l);
    let pts: Vec<Vec3> = a[1..].iter().map(|s| s.split(',').map(|x| x.parse().unwrap()).collect::<Vec<f32>>()).map(|v| Vec3::new(v[0], v[1], v[2])).collect();
    let (mut last, mut total, mut hidden) = (String::new(), 0.0f32, 0.0f32);
    for w in pts.windows(2) {
        let n = w[0].distance(w[1]).ceil().max(1.0) as usize;
        for i in 0..n {
            let p = w[0].lerp(w[1], i as f32 / n as f32);
            let floor = g.nearest(p).map(|q| g.pos(q)).unwrap_or(p);
            let mut see = String::new();
            for (b, d) in l.bots.iter().enumerate() {
                let best = std::iter::once(d.pos).chain(d.patrol.iter().copied()).filter(|q| g.visible(p + Vec3::Y * 1.2, *q + Vec3::Y * EYE)).map(|q| q.distance(p)).fold(f32::MAX, f32::min);
                if best < 70.0 {
                    see += &format!(" {b}{}:{best:.0}", if d.role == "sniper" { "s" } else { "" });
                }
            }
            total += 1.0;
            hidden += see.is_empty() as u8 as f32;
            let off = floor.distance(p);
            let line = format!("{see}{}", if off > 0.8 { format!("   OFF GRID {off:.1} m") } else { String::new() });
            if line != last {
                println!("({:.1}, {:.1}, {:.1}){line}", p.x, p.y, p.z);
                last = line;
            }
        }
    }
    println!("{total:.0} m, unseen {hidden:.0} m");
}
