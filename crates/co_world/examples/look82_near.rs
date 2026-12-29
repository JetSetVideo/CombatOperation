//! Gate 8.2, R-LOOK: everything drawn that a lamp's light meets on its way. `cargo run -p co_world --example look82_near -- <level> lamp_x,y,z to_x,y,z`
use co_core::{Aabb, Quat, Ray, Vec3};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let p = |s: &str| Vec3::from_slice(&s.split(',').map(|x| x.parse().unwrap()).collect::<Vec<f32>>());
    let def = co_world::maps::level(a[0].parse().unwrap()).unwrap();
    let (from, to) = (p(&a[1]), p(&a[2]));
    let mut hits = vec![];
    for s in &def.solids {
        if let Some(h) = Aabb::from_center_half(s.center, s.size * 0.5).ray(&Ray { origin: from, dir: (to - from).normalize() }, from.distance(to) - 0.05) {
            hits.push((h.t_enter, format!("solid {:?} at {:.2} size {:.2}", s.material, s.center, s.size)));
        }
    }
    for q in &def.props {
        // the box round the turned shape: round things are met a little early
        let back = (Quat::from_rotation_y(q.rot.x) * Quat::from_rotation_x(q.rot.y) * Quat::from_rotation_z(q.rot.z)).inverse();
        let ray = Ray { origin: back * (from - q.center), dir: back * (to - from).normalize() };
        if let Some(h) = Aabb::new(q.size * -0.5, q.size * 0.5).ray(&ray, from.distance(to) - 0.05) {
            hits.push((h.t_enter, format!("prop {:?} {} at {:.2} size {:.2}", q.shape, q.tag, q.center, q.size)));
        }
    }
    hits.sort_by(|x, y| x.0.total_cmp(&y.0));
    hits.iter().for_each(|(t, s)| println!("{t:6.2} m  {s}"));
}
