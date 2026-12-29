//! ASCII plan of one floor: `cargo run -p co_world --example secret_map -- <id> x0 x1 z0 z1 y [open|shut|none]`
//! `#` blocked, `.` walkable from the spawn, `,` walkable but cut off, `R` scripted route, `P` patrol, `D` door, `S` inside the secret.
use co_core::{Aabb, Vec3};
use co_world::analysis::WalkGrid;
fn legs(id: u32) -> Vec<(Vec3, Vec3)> {
    let Ok(t) = std::fs::read_to_string(format!("crates/co_game/scenarios/mission_{id}_run.json")) else { return vec![] };
    let j: serde_json::Value = serde_json::from_str(&t).unwrap();
    let p: Vec<Vec3> = j["keys"].as_array().unwrap().iter().filter_map(|k| k.get("goto")?.as_array().map(|g| Vec3::new(g[0].as_f64().unwrap() as f32, g[1].as_f64().unwrap() as f32, g[2].as_f64().unwrap() as f32))).collect();
    p.windows(2).map(|w| (w[0], w[1])).collect()
}
fn near(p: Vec3, l: &[(Vec3, Vec3)]) -> bool {
    l.iter().any(|(a, b)| (0..=200).any(|i| { let q = a.lerp(*b, i as f32 / 200.0); (q - p).with_y(0.0).length() < 0.36 && (q.y - p.y).abs() < 1.2 }))
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let f: Vec<f32> = a.iter().take(6).map(|s| s.parse().unwrap()).collect();
    let id = f[0] as u32;
    let l = co_world::maps::level(id).unwrap();
    let g = WalkGrid::build(&l);
    let r = g.flood(g.nearest(l.player_spawn).unwrap());
    let route = legs(id);
    let pat: Vec<(Vec3, Vec3)> = l.bots.iter().flat_map(|b| { let mut p = vec![b.pos]; p.extend(&b.patrol); p.push(b.patrol.first().copied().unwrap_or(b.pos)); p.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>() }).collect();
    let (x0, x1, z0, z1, y) = (f[1], f[2], f[3], f[4], f[5]);
    print!("      ");
    let nx = ((x1 - x0) / 0.5) as i32;
    for i in 0..nx { let x = x0 + i as f32 * 0.5; print!("{}", if i % 10 == 0 { format!("{:<10}", x) } else { String::new() }); }
    println!();
    for k in 0..((z1 - z0) / 0.5) as i32 {
        let z = z0 + k as f32 * 0.5 + 0.25;
        print!("{:6.1}", z - 0.25);
        for i in 0..nx {
            let p = Vec3::new(x0 + i as f32 * 0.5 + 0.25, y, z);
            let n = (0..1).flat_map(|_| { let cx = ((p.x - g.x0) / 0.5) as usize; let cz = ((p.z - g.z0) / 0.5) as usize; g.cell_nodes.get(cz * g.nx + cx).cloned().unwrap_or_default() }).find(|n| (g.pos(*n).y - y).abs() < 0.6);
            let door = l.interactives.iter().any(|d| d.kind == co_world::InteractiveKind::Door && Aabb::from_center_half(d.center, d.size * 0.5 + Vec3::splat(0.2)).contains(p.with_y(d.center.y)) && (d.center.y - y - 1.1).abs() < 0.8);
            let wall = l.solids.iter().any(|s| Aabb::from_center_half(s.center, s.size * 0.5 + Vec3::new(0.2, 0.0, 0.2)).contains(p + Vec3::Y * 1.2));
            let low = l.solids.iter().any(|s| Aabb::from_center_half(s.center, s.size * 0.5 + Vec3::new(0.1, 0.0, 0.1)).contains(p + Vec3::Y * 0.5));
            let c = if near(p, &route) { 'R' } else if door { 'D' } else if near(p, &pat) { 'P' } else if n.is_some_and(|n| r[n as usize]) { '.' } else if n.is_some() { ',' } else if wall { '#' } else if low { 'o' } else { '-' };
            print!("{c}");
        }
        println!();
    }
    let (lo, hi) = (Vec3::new(x0, y - 0.5, z0), Vec3::new(x1, y + 3.5, z1));
    let inb = |c: Vec3| c.cmpge(lo).all() && c.cmple(hi).all();
    for s in l.solids.iter().filter(|s| { let (a, b) = (s.center - s.size * 0.5, s.center + s.size * 0.5); a.cmple(hi).all() && b.cmpge(lo).all() }) { println!("solid {:?} {} {:.2} .. {:.2} {:.2?}", s.material, s.tag, s.center - s.size * 0.5, s.center + s.size * 0.5, s.color); }
    for i in l.interactives.iter().filter(|i| inb(i.center)) { println!("inter {:?} {} {:.2} size {:.2}", i.kind, i.id, i.center, i.size); }
    for i in l.lights.iter().filter(|i| inb(i.pos)) { println!("light {:.2} {} r{}", i.pos, i.intensity, i.range); }
    for i in l.objectives.iter().filter(|i| inb(i.pos)) { println!("obj {} {:.2} r{} {}", i.id, i.pos, i.radius, i.label); }
    for i in l.phys_props.iter().filter(|i| inb(i.pos)) { println!("phys {:?} {:.2}", i.kind, i.pos); }
    for b in l.bots.iter().filter(|b| inb(b.pos)) { println!("bot {} {:.2} {:?}", b.role, b.pos, b.patrol.len()); }
    for e in l.entrances.iter().chain(&co_world::missions::entrances_for(&l)).filter(|e| inb(e.pos)) { println!("entrance {:?} {:.2}", e.kind, e.pos); }
    if a.get(6).is_some() { for p in l.props.iter().filter(|p| inb(p.center) && !p.tag.contains("sign:")) { println!("prop {} {:.2} size {:.2}", p.tag, p.center, p.size); } }
}
