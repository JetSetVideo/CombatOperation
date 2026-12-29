//! Lane FRAME: trim and props within r of a point. `cargo run -p co_world --example frame8_near -- <id> x y z r`
use co_core::Vec3;
use co_world::maps::kit_f::{trim, ALL_ROWS};
fn main() {
    let a: Vec<f32> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let l = co_world::maps::level(a[0] as u32).unwrap();
    let (p, r) = (Vec3::new(a[1], a[2], a[3]), a[4]);
    let near = |c: Vec3, s: Vec3| (p - c).abs().cmple(s.abs() * 0.5 + r).all();
    for q in trim(&l, ALL_ROWS).iter().map(|x| &x.prop).filter(|q| near(q.center, q.size)) {
        println!("trim {} {} {}", q.tag, q.center, q.size);
    }
    for q in l.props.iter().filter(|q| near(q.center, q.size)) {
        println!("PROP {} {} {} rot {}", q.tag, q.center, q.size, q.rot);
    }
}
