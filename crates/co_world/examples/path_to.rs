//! Shortest walkable path between two points of a level: `cargo run -p co_world --example path_to -- 8 x,y,z x,y,z`
use co_core::Vec3;
use co_world::analysis::WalkGrid;
use std::collections::VecDeque;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let p = |s: &str| { let v: Vec<f32> = s.split(',').map(|x| x.parse().unwrap()).collect(); Vec3::new(v[0], v[1], v[2]) };
    let l = co_world::maps::level(a[0].parse().unwrap()).unwrap();
    let g = WalkGrid::build(&l);
    let at = |i: u32| g.pos(i);
    let near = |q: Vec3| (0..g.nodes.len() as u32).min_by(|&i, &j| (at(i) - q).length_squared().total_cmp(&(at(j) - q).length_squared())).unwrap();
    let (s, e) = (near(p(&a[1])), near(p(&a[2])));
    println!("from {:?} to {:?}", at(s), at(e));
    let mut prev = vec![u32::MAX; g.nodes.len()];
    let (mut q, mut nb) = (VecDeque::from([s]), Vec::new());
    prev[s as usize] = s;
    while let Some(i) = q.pop_front() {
        if i == e { break; }
        g.neighbours(i, &mut nb);
        for &(m, _) in &nb { if prev[m as usize] == u32::MAX { prev[m as usize] = i; q.push_back(m); } }
    }
    if prev[e as usize] == u32::MAX { println!("NO PATH"); return; }
    let mut path = vec![e];
    while *path.last().unwrap() != s { path.push(prev[*path.last().unwrap() as usize]); }
    path.reverse();
    let mut last = Vec3::ZERO;
    for w in path.windows(3) { let d = at(w[2]) - at(w[1]); let e = at(w[1]) - at(w[0]); if (d - e).length() > 0.1 && (at(w[1]) - last).length() > 1.0 { last = at(w[1]); println!("[{:.2}, {:.2}, {:.2}]", last.x, last.y, last.z); } }
    println!("steps {}", path.len());
}
