//! Solids and unturned box props near a point: `cargo run -p co_world --example near -- <mission> x,y,z radius`
use co_core::Vec3;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let l = co_world::maps::level(a[0].parse().unwrap()).unwrap();
    let c: Vec<f32> = a[1].split(',').map(|x| x.parse().unwrap()).collect();
    let (p, r) = (Vec3::new(c[0], c[1], c[2]), a[2].parse::<f32>().unwrap());
    let near = |c: Vec3, s: Vec3| (p + Vec3::Y).distance((p + Vec3::Y).clamp(c - s * 0.5, c + s * 0.5)) < r;
    for s in l.solids.iter().filter(|s| near(s.center, s.size)) {
        println!("solid {:<30} {:.2} .. {:.2}", s.tag, s.center - s.size * 0.5, s.center + s.size * 0.5);
    }
    for s in l.props.iter().filter(|s| near(s.center, s.size) && !s.tag.contains("sign:")) {
        println!("prop  {:<30} {:.2} .. {:.2} {:?} {:?}", s.tag, s.center - s.size * 0.5, s.center + s.size * 0.5, s.shape, s.rot);
    }
}
