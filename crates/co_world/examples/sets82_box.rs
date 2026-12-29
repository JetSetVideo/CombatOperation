//! R-SETS: solids and interactives within r of a point. `cargo run -p co_world --example sets82_box -- <id> x y z r`
use co_core::Vec3;
fn main() {
    let a: Vec<f32> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let l = co_world::maps::level(a[0] as u32).unwrap();
    let (p, r) = (Vec3::new(a[1], a[2], a[3]), a[4]);
    let near = |c: Vec3, s: Vec3| (p - c).abs().cmple(s.abs() * 0.5 + r).all();
    for (i, s) in l.solids.iter().enumerate().filter(|s| near(s.1.center, s.1.size)) {
        println!("solid {i} {} {:?} min {:.2} max {:.2}", s.tag, s.material, s.center - s.size * 0.5, s.center + s.size * 0.5);
    }
    for s in l.interactives.iter().filter(|s| near(s.center, s.size)) {
        println!("inter {} {:?} {:.2} {:.2}", s.id, s.kind, s.center, s.size);
    }
    for s in l.props.iter().filter(|s| near(s.center, s.size) && s.size.max_element() < 20.0) {
        println!("prop {} {:?} {:.2} {:.2} rot {:.2}", s.tag, s.shape, s.center, s.size, s.rot);
    }
    for s in l.phys_props.iter().filter(|s| near(s.pos, Vec3::ZERO)) {
        println!("phys {:?}", s);
    }
}
