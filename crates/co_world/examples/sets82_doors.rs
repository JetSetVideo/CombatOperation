//! R-SETS: every leaf, what stands beside it, and what a patrol path does there. `cargo run -p co_world --example sets82_doors`
use co_core::{Aabb, Vec3};
use co_world::maps::{all_level_ids, level, switches8::doors};
fn main() {
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let s: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
        for d in doors(&l) {
            let u = if d.size.x > d.size.z { Vec3::X } else { Vec3::Z };
            let w = d.size.dot(u) * 0.5;
            let gap = |k: f32| (0..400).map(|i| i as f32 * 0.02).find(|g| s.iter().any(|b| b.contains(d.center + u * (k * (w + g))))).unwrap_or(9.9);
            let up = (0..200).map(|i| i as f32 * 0.02).find(|g| s.iter().any(|b| b.contains(d.center + Vec3::Y * (d.size.y * 0.5 + g)))).unwrap_or(9.9);
            println!("M{id} {} {} w {:.1} ajar {} locked {} gap- {:.2} gap+ {:.2} above {up:.2}{}", d.id, d.center, w * 2.0, d.ajar as u8, d.locked as u8, gap(-1.0), gap(1.0), if gap(-1.0).max(gap(1.0)) > 0.15 || up > 0.3 { "   <== FREE" } else { "" });
        }
        for (i, b) in l.bots.iter().enumerate() {
            println!("   bot {i} {} {:?} {:?}", b.role, b.pos.to_array(), b.patrol.iter().map(|p| p.to_array()).collect::<Vec<_>>());
        }
    }
}
