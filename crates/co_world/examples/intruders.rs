//! Wave 6: background props that reach into a level, as it is without the far ring: `cargo run -p co_world --example intruders -- [mission] [ring]`
//! For every `layer:sky` / `layer:mid` cone and ellipsoid: how far its ground footprint reaches inside the bounds.
use co_world::PropShape;

fn main() {
    let only: Option<u32> = std::env::args().nth(1).and_then(|s| s.parse().ok());
    for id in 1..=11u32 {
        if only.is_some_and(|o| o != id) {
            continue;
        }
        let l = co_world::maps::level_with(id, true, true, true, true, std::env::args().any(|a| a == "ring")).unwrap();
        for p in l.props.iter().filter(|p| p.tag.contains("layer:") || p.tag.contains("massif") || p.tag.contains("mountain")) {
            let r = match p.shape {
                // footprint of a cone at the height of a man's eye
                PropShape::Cone => p.size.x.max(p.size.z) * 0.5 * (1.0 - (1.6 - (p.center.y - p.size.y * 0.5)) / p.size.y).clamp(0.0, 1.0),
                PropShape::Sphere => p.size.x.max(p.size.z) * 0.5,
                _ => continue,
            };
            let q = p.center.clamp(l.bounds.min, l.bounds.max);
            let inside = r - (p.center - q).with_y(0.0).length();
            if inside > 1.0 && p.size.y > 3.0 {
                println!("M{id} {:<34} at ({:.0}, {:.0}) r {r:.0} h {:.0}: {inside:.0} m inside the bounds", p.tag, p.center.x, p.center.z, p.size.y);
            }
        }
    }
}
