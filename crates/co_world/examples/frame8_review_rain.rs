//! Lane FRAME reviews RAIN: `EnclosureLaw` at 1.5 m inside and 3 m outside of every door and window of every level.
use co_core::enclosure::{EnclosureLaw, Probe, RAYS};
use co_core::{Aabb, Ray, Vec3};
use co_world::maps::kit_f::openings;
fn main() {
    let law = EnclosureLaw::default();
    let (mut ins, mut outs, mut odd) = (vec![], vec![], 0);
    for id in co_world::maps::all_level_ids() {
        let l = co_world::maps::level(id).unwrap();
        let boxes: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
        let e = |at: Vec3| Probe::default().step(&law, at, RAYS, 0.0, |o, d, m| boxes.iter().filter_map(|b| b.ray(&Ray::new(o, d), m)).filter(|h| h.t_enter >= 0.0).map(|h| h.t_enter).min_by(f32::total_cmp));
        for o in openings(&l).iter().filter(|o| o.inside[0] != o.inside[1]) {
            let n = o.axes().1 * if o.inside[0] { 1.0 } else { -1.0 };
            let y = Vec3::Y * if o.door { 1.4 } else { 0.5 };
            let (a, b) = (o.c + n * 1.5 + y, o.c - n * 3.0 + y);
            for (at, inside) in [(a, true), (b, false)] {
                if boxes.iter().any(|x| x.contains(at)) { continue; }
                let v = e(at);
                assert!(v.is_finite() && (0.0..=1.0).contains(&v));
                if inside { ins.push(v) } else { outs.push(v) }
                if inside && v < 0.6 || !inside && v > 0.4 {
                    odd += 1;
                    println!("M{id} {} {at}: {v:.2}", if inside { "inside" } else { "outside" });
                }
            }
        }
    }
    let m = |v: &mut Vec<f32>| { v.sort_by(f32::total_cmp); (v.len(), v[0], v[v.len() / 2], v[v.len() - 1]) };
    println!("inside (n, min, median, max) {:?}; outside {:?}; odd {odd}", m(&mut ins), m(&mut outs));
}
