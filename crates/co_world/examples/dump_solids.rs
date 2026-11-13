//! Debug: list solids of a level inside a box. `cargo run -p co_world --example dump_solids -- <id> x0 x1 y0 y1 z0 z1`
fn main() {
    let a: Vec<f32> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let lvl = co_world::maps::level(a[0] as u32).expect("level");
    let (x0, x1, y0, y1, z0, z1) = (a[1], a[2], a[3], a[4], a[5], a[6]);
    for (i, s) in lvl.solids.iter().enumerate() {
        let lo = s.center - s.size * 0.5;
        let hi = s.center + s.size * 0.5;
        if hi.x >= x0 && lo.x <= x1 && hi.y >= y0 && lo.y <= y1 && hi.z >= z0 && lo.z <= z1 {
            println!("#{i} {:?} {} lo=({:.2},{:.2},{:.2}) hi=({:.2},{:.2},{:.2})", s.material, s.tag, lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
        }
    }
    for it in &lvl.interactives {
        let lo = it.center - it.size * 0.5;
        let hi = it.center + it.size * 0.5;
        if hi.x >= x0 && lo.x <= x1 && hi.y >= y0 && lo.y <= y1 && hi.z >= z0 && lo.z <= z1 {
            println!("INTERACTIVE {:?} id={} lo=({:.2},{:.2},{:.2}) hi=({:.2},{:.2},{:.2})", it.kind, it.id, lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
        }
    }
    for o in &lvl.objectives {
        println!("OBJ {} {:?} pos={:?} r={}", o.id, o.kind, o.pos, o.radius);
    }
}
