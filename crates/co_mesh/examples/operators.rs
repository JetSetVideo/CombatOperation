//! Sheet of all operators: `cargo run -p co_mesh --example operators -- <out.ppm>`. Prints one line of numbers per cell.
mod raster;
use co_mesh::*;
use glam::{Quat, Vec2, Vec3};
use raster::Page;
use std::f32::consts::TAU;

fn tube(n: usize, r: f32) -> PMesh {
    let rings: Vec<Ring> = (0..=n).map(|i| Ring::round(Vec3::Y * i as f32 / n as f32, r).squared(3.0)).collect();
    loft(&rings, 16, Caps::FLAT)
}

fn main() {
    let out = std::env::args().nth(1).expect("output path");
    let at = Ring::round(Vec3::Y * 0.3, 1.0);
    let v2 = |p: &[(f32, f32)]| p.iter().map(|p| Vec2::from(*p)).collect::<Vec<_>>();
    let mut cells: Vec<(&str, PMesh)> = vec![];
    cells.push(("loft", loft(&[(0.0, 0.16, 2.0), (0.1, 0.24, 2.0), (0.45, 0.2, 3.0), (0.7, 0.32, 3.5), (0.9, 0.3, 2.5), (1.0, 0.1, 2.0)].map(|(y, r, s)| Ring::new(Vec3::Y * y, r, r * 0.6, r * 0.8).squared(s)), 20, Caps::FLAT)));
    cells.push(("lathe", lathe(&v2(&[(0.0, 0.0), (0.29, 0.0), (0.31, 0.02), (0.31, 0.05), (0.29, 0.07), (0.29, 0.3), (0.31, 0.32), (0.29, 0.34), (0.29, 0.6), (0.31, 0.62), (0.29, 0.64), (0.29, 0.85), (0.31, 0.87), (0.31, 0.9), (0.27, 0.9), (0.27, 0.88), (0.0, 0.88)]), 32)));
    let path: Vec<Vec3> = (0..=24).map(|i| {
        let a = i as f32 / 24.0 * TAU * 1.25;
        Vec3::new(a.cos() * 0.3, i as f32 / 24.0, a.sin() * 0.3)
    }).collect();
    cells.push(("sweep", sweep(&v2(&[(-0.08, -0.02), (0.08, -0.02), (0.08, 0.02), (-0.08, 0.02)]), &frames(&path, Vec3::X, false), false)));
    cells.push(("slab", slab(Vec3::new(0.6, 0.9, 0.4), [1, 2, 0]).moved(Vec3::Y * 0.45)));
    let mut m = slab(Vec3::new(0.6, 0.5, 0.16), [3, 0, 0]).moved(Vec3::Y * 0.25);
    let top = m.tagged(TAG_SLAB[3]);
    for (i, f) in top.0.iter().enumerate() {
        let mut s = Sel(vec![*f]);
        for k in 0..3 {
            s = m.extrude(&s, Vec3::Y * [0.15, 0.2, 0.2, 0.14][i] * (1.0 - 0.15 * k as f32), 0.93);
        }
    }
    m.soften(CREASE);
    cells.push(("extrude", m));
    let mut m = slab(Vec3::new(0.7, 0.9, 0.3), [1, 1, 0]).moved(Vec3::Y * 0.45);
    let s = m.tagged(TAG_SLAB[4]);
    let s = m.inset(&s, 0.08, 0.0);
    let s = m.inset(&s, 0.01, -0.05);
    m.paint(&s, [150, 90, 60]);
    m.soften(CREASE);
    cells.push(("inset", m));
    for (name, steps) in [("bevel 1", 1), ("bevel 2", 2)] {
        let mut m = slab(Vec3::new(0.6, 0.8, 0.5), [0; 3]).moved(Vec3::Y * 0.4);
        m.bevel(ALL_TAGS, 0.07, steps);
        m.soften(CREASE);
        cells.push((name, m));
    }
    let mut m = tube(24, 0.12);
    m.bend(at, -1.6, 0.35);
    cells.push(("bend", m));
    let mut m = slab(Vec3::new(0.35, 1.0, 0.35), [0, 23, 0]).moved(Vec3::Y * 0.5);
    m.twist(Ring::round(Vec3::ZERO, 1.0), 1.6, 1.0);
    cells.push(("twist", m));
    let mut m = tube(20, 0.25);
    m.taper(Ring::round(Vec3::ZERO, 1.0), &[(0.0, 1.2), (0.3, 0.7), (0.6, 1.0), (1.0, 0.25)]);
    m.soften(CREASE);
    cells.push(("taper", m));
    let rings: Vec<Vec2> = (0..=16).map(|i| Vec2::new(0.29, i as f32 / 16.0 * 0.88)).collect();
    let mut m = lathe(&[&[Vec2::ZERO], &rings[..], &[Vec2::new(0.0, 0.88)]].concat(), 40);
    m.displace(|p, n| if n.y.abs() < 0.5 { -0.14 * (1.0 - p.distance(Vec3::new(0.05, 0.5, -0.29)) / 0.3).max(0.0) } else { 0.0 });
    m.soften(CREASE);
    cells.push(("displace", m));
    let mut o = loft_open(&[(0.0, 0.5), (0.12, 0.75), (0.3, 0.95), (0.45, 1.05)].map(|(y, k)| Ring::new(Vec3::Y * (y + 0.2), 0.2 * k, 0.5 * k, 0.4 * k).squared(1.6)), 28);
    let deck = o.mesh.fill(&o.end);
    o.mesh.fill(&o.start);
    o.mesh.paint(&deck, [170, 125, 80]);
    let deck = o.mesh.inset(&deck, 0.03, -0.05);
    o.mesh.paint(&deck, [170, 125, 80]);
    o.mesh.soften(CREASE);
    cells.push(("loft_open", o.mesh));
    let n = |x, y, z, r, parent: i32| Node { p: Vec3::new(x, y, z), r, parent: (parent >= 0).then_some(parent as u32) };
    cells.push(("tube_tree", tube_tree(&[n(0.0, 0.0, 0.0, 0.09, -1), n(0.02, 0.35, 0.0, 0.07, 0), n(0.28, 0.65, 0.05, 0.045, 1), n(-0.2, 0.62, 0.1, 0.045, 1), n(0.0, 0.7, -0.2, 0.035, 1), n(0.35, 0.98, 0.0, 0.02, 2), n(0.45, 0.72, 0.15, 0.02, 2), n(-0.35, 0.95, 0.0, 0.02, 3), n(-0.1, 0.95, 0.2, 0.02, 3), n(0.0, 1.0, -0.25, 0.015, 4)], 10)));
    let mut m = tube(6, 0.2);
    m.pos.iter_mut().for_each(|p| p.y *= 0.4);
    let mut arm = tube(6, 0.12);
    arm.transform(glam::Affine3A::from_scale_rotation_translation(Vec3::new(1.0, 0.4, 1.0), Quat::from_rotation_z(-1.0), Vec3::new(0.12, 0.72, 0.0)));
    let (a, b) = (m.tagged(TAG_CAP1), arm.tagged(TAG_CAP0));
    m.remove(&a);
    arm.remove(&b);
    m.append(arm);
    let l = m.open_loops();
    let s = m.bridge(&l[0], &l[1], 2);
    m.paint(&s, [200, 120, 60]);
    m.soften(CREASE);
    cells.push(("bridge", m));
    let a = tube(12, 0.12);
    let mut b = a.clone();
    b.taper(Ring::round(Vec3::ZERO, 1.0), &[(0.0, 0.6), (0.5, 2.6), (1.0, 0.8)]);
    let mut m = a.blend(&b, 0.5).unwrap();
    m.append(a.moved(Vec3::X * 0.4));
    m.append(b.moved(Vec3::X * -0.4));
    cells.push(("blend", m));
    let arm = tube(12, 0.13);
    let s = arm.select(|c, _, t| t == 0 && c.y > 0.35 && c.y < 0.9);
    let mut g = arm.shell(&s, 0.05);
    g.paint(&g.all(), [90, 120, 90]);
    g.append(arm);
    g.soften(CREASE);
    cells.push(("shell", g));
    let skull = ellipsoid(Vec3::Y * 0.5, Vec3::new(0.28, 0.42, 0.33), 28, 18);
    let ear = slab(Vec3::new(0.12, 0.22, 0.1), [4, 5, 3]);
    let mut m = skull.clone();
    m.append(ear.clone().moved(Vec3::new(-0.27, 0.5, -0.05)));
    let mut lent = ear.moved(Vec3::new(0.27, 0.5, -0.05));
    lent.borrow_normals(&skull, 0.12);
    m.append(lent);
    cells.push(("borrow (page left) / plain", m));

    let (cols, size) = (6, 320);
    let mut page = Page::new(cols * size, cells.len().div_ceil(cols) * size);
    for (i, (name, m)) in cells.iter().enumerate() {
        let r = m.check();
        println!("{:>2} {name:<26} tris {:>5} split {:>4} solid {} lawful {} band {}", i + 1, r.tris, r.split_edges, r.solid(), r.lawful(), r.band_edges);
        let at = Vec2::new((i % cols) as f32 + 0.5, (i / cols) as f32 + 0.86) * size as f32;
        page.draw(m, at, 235.0, if i == cells.len() - 1 { 0.0 } else { 30.0 }, 18.0, false);
    }
    page.save(&out);
}
