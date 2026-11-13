//! usage: solids <mission> <x0> <x1> <z0> <z1> [y0 y1] — list solids overlapping a box (debug stuck spots)
fn main() {
    let a: Vec<f32> = std::env::args().skip(1).map(|s| s.parse().unwrap()).collect();
    let l = co_world::maps::level(a[0] as u32).unwrap();
    let (y0, y1) = if a.len() > 6 { (a[5], a[6]) } else { (-1.0, 100.0) };
    for (i, s) in l.solids.iter().enumerate() {
        let h = s.size * 0.5;
        let (mn, mx) = (s.center - h, s.center + h);
        if mx.x >= a[1] && mn.x <= a[2] && mx.z >= a[3] && mn.z <= a[4] && mx.y >= y0 && mn.y <= y1 {
            println!("#{i} {:?} tag={} min=({:.2},{:.2},{:.2}) max=({:.2},{:.2},{:.2})", s.material, s.tag, mn.x, mn.y, mn.z, mx.x, mx.y, mx.z);
        }
    }
}
