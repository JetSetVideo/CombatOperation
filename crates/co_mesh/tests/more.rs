//! Second and third delivery: bevel, deforms, loft_open, tube_tree, bridge, blend, shell, borrow_normals.
mod common;
use co_mesh::*;
use common::*;
use glam::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

#[test]
fn bevel_a_crate_one_and_two_steps() {
    for (steps, tris, faces) in [(1, 12 + 12 * 2 + 8, 26), (2, 12 + 24 * 2 + 8 * 3 * 2, 6 + 24 + 24)] {
        let mut m = slab(Vec3::ONE, [0; 3]);
        let s = m.bevel(ALL_TAGS, 0.05, steps);
        assert_eq!((m.check().tris, m.faces.len(), s.0.len()), (tris, faces, faces - 6));
        assert!(m.check().volume < 1.0 && m.check().volume > 0.97);
        m.soften(CREASE);
        good("crate", &m);
        // Corner patches stand 35 deg off the strips, so by the law nothing here may be split; the sides stay flat.
        assert_eq!(m.check().split_edges, 0);
        let b = m.bake();
        let top = b.pos.iter().zip(&b.nrm).filter(|(p, _)| p[1] == 0.5).map(|(_, n)| n[1]).fold(1.0, f32::min);
        assert!(top > 0.9999, "{top}");
    }
}

#[test]
fn bevel_by_tag_with_open_ends_and_on_a_well() {
    // Only the lid: its four edges meet unbevelled upright edges at each corner.
    for steps in [1, 2] {
        let mut m = slab(Vec3::new(1.0, 0.6, 0.8), [2, 1, 0]);
        m.bevel(TAG_SLAB[3], 0.04, steps);
        m.soften(CREASE);
        good("lid", &m);
    }
    // A single edge that ends in the open.
    let mut m = slab(Vec3::ONE, [2, 2, 2]);
    let one = m.select(|c, n, _| n.y > 0.9 && c.z < -0.3 && c.x.abs() < 0.1);
    m.set_tag(&one, 77);
    m.bevel(77, 0.05, 2);
    good("edge", &m);
    // Convex edges only: the inner corners of a well stay sharp.
    let mut m = slab(Vec3::ONE, [0; 3]);
    let s = m.tagged(TAG_SLAB[3]);
    m.inset(&s, 0.2, 0.0);
    m.extrude(&s, Vec3::Y * -0.3, 1.0);
    m.bevel(ALL_TAGS, 0.02, 1);
    m.soften(CREASE);
    good("well", &m);
    // Rims of a drum, and a width larger than the faces allow.
    let mut m = drum();
    m.bevel(ALL_TAGS, 0.012, 2);
    m.soften(CREASE);
    good("drum", &m);
    let mut m = slab(Vec3::new(0.1, 1.0, 0.1), [0; 3]);
    m.bevel(ALL_TAGS, 5.0, 1);
    good("too wide", &m);
}

fn tall(n: usize) -> PMesh {
    let r: Vec<Ring> = (0..=n).map(|i| Ring::round(Vec3::Y * i as f32 / n as f32, 0.05)).collect();
    loft(&r, 16, Caps::FLAT)
}

#[test]
fn bend_turns_the_end_and_keeps_length_and_volume() {
    let mut m = tall(40);
    let v = m.check().volume;
    let at = Ring::round(Vec3::Y * 0.3, 1.0);
    m.bend(at, FRAC_PI_2, 0.4);
    m.soften(CREASE);
    good("bent", &m);
    close(m.check().volume, v, v * 0.01);
    // Arc of 0.4 m over 90 deg: radius 0.2546, then 0.3 m straight on to +Z.
    let r = 0.4 / FRAC_PI_2;
    let cap = m.tagged(TAG_CAP1).0.iter().flat_map(|f| m.faces[*f as usize].v).map(|v| m.pos[v as usize]).fold((Vec3::MAX, Vec3::MIN), |b, p| (b.0.min(p), b.1.max(p)));
    let c = (cap.0 + cap.1) * 0.5;
    assert!(c.distance(Vec3::new(0.0, 0.3 + r, r + 0.3)) < 1e-3, "{c}");
    // Below the start nothing moves, not even by rounding.
    let still = tall(40);
    assert!(still.pos.iter().zip(&m.pos).filter(|p| p.0.y <= 0.3).all(|p| p.0 == p.1));
}

#[test]
fn twist_back_and_taper() {
    let (a, mut m) = (tall(20), tall(20));
    let at = Ring::round(Vec3::Y * 0.1, 1.0).turned(Quat::from_rotation_x(0.2));
    m.twist(at, 1.3, 0.6);
    assert!(a.pos.iter().zip(&m.pos).any(|p| p.0.distance(*p.1) > 0.02));
    good("twisted", &m);
    m.twist(at, -1.3, 0.6);
    let worst = a.pos.iter().zip(&m.pos).map(|p| p.0.distance(*p.1)).fold(0.0, f32::max);
    assert!(worst < 1e-4, "{worst}");
    m.taper(Ring::round(Vec3::ZERO, 1.0), &[(0.2, 1.0), (0.6, 0.5)]);
    m.soften(CREASE);
    good("tapered", &m);
    let wide = |y: f32| m.pos.iter().filter(|p| (p.y - y).abs() < 1e-3).map(|p| p.x).fold(0.0, f32::max);
    close(wide(0.1), 0.05, 1e-4);
    close(wide(0.4), 0.0375, 1e-4);
    close(wide(0.9), 0.025, 1e-4);
}

#[test]
fn displace_dents_a_drum() {
    let mut m = drum();
    let v = m.check().volume;
    m.displace(|p, n| if n.y.abs() < 0.5 { -0.05 * (1.0 - p.distance(Vec3::new(0.0, 0.44, -0.29)) / 0.2).max(0.0) } else { 0.0 });
    good("dent", &m);
    assert!(m.check().volume < v);
}

#[test]
fn open_loft_names_its_ends_and_takes_a_deck() {
    let hull = |y: f32, k: f32| Ring::new(Vec3::Y * y, 0.9 * k, 3.2 * k, 2.2 * k).squared(1.6);
    let mut o = loft_open(&[hull(0.0, 0.5), hull(0.4, 0.8), hull(0.9, 1.0)], 24);
    assert_eq!((o.start.0.len(), o.end.0.len(), o.mesh.check().open_edges), (24, 24, 48));
    assert!(o.mesh.check().sound());
    assert!(o.end.0.iter().all(|v| (o.mesh.pos[*v as usize].y - 0.9).abs() < 1e-6));
    let deck = o.mesh.fill(&o.end);
    o.mesh.fill(&o.start);
    o.mesh.paint(&deck, [150, 110, 70]);
    o.mesh.soften(CREASE);
    good("hull", &o.mesh);
    // Frames from bow to stern: rows of free points, both ends pinched to a line, deck filled in.
    let frame = |x: f32, w: f32| (0..9).map(|i| {
        let (s, c) = (i as f32 / 8.0 * TAU / 2.0).sin_cos();
        Vec3::new(-c * w, 1.0 - s * (0.3 + w), x)
    }).collect::<Vec<_>>();
    let m = loft_rows(&[(-3.0, 0.0), (-2.0, 0.5), (0.0, 0.9), (2.0, 0.8)].map(|(x, w)| frame(x, w)), false);
    assert!(m.check().sound(), "{:?}", m.check());
    let l = m.open_loops();
    assert_eq!(l.len(), 1);
}

#[test]
fn bridge_equal_unequal_and_through_a_wall() {
    for seg in [12, 20] {
        let mut m = limb();
        let hole = m.tagged(TAG_CAP1);
        let a = m.remove(&hole);
        let mut o = loft(&limb_rings().iter().map(|r| Ring { c: Vec3::new(0.3, 0.7, 0.0) + Quat::from_rotation_z(-1.2) * r.c, q: Quat::from_rotation_z(-1.2), ..*r }).collect::<Vec<_>>(), seg, Caps::FLAT);
        let cap = o.tagged(TAG_CAP0);
        o.remove(&cap);
        m.append(o);
        let l = m.open_loops();
        assert_eq!((a.len(), l.len()), (1, 2));
        m.bridge(&l[0], &l[1], 3);
        m.soften(CREASE);
        good("elbow", &m);
        assert_eq!(m.check().tris, 5 * 24 + 10 + 5 * 2 * seg as usize + seg as usize - 2 + 3 * 24 + 12 + seg as usize);
    }
    // A pipe hole through a slab: both openings belong to one mesh.
    let mut m = slab(Vec3::new(1.0, 1.0, 0.3), [2, 2, 0]);
    let s = m.select(|c, n, _| n.z.abs() > 0.9 && c.x.abs() < 0.1 && c.y.abs() < 0.1);
    let l = m.remove(&s);
    m.bridge(&l[0], &l[1], 1);
    m.soften(CREASE);
    good("window", &m);
    close(m.check().volume, 0.3 * (1.0 - 1.0 / 9.0), 1e-4);
}

#[test]
fn blend_ends_and_middle() {
    let a = limb();
    let mut b = limb();
    b.taper(Ring::round(Vec3::ZERO, 1.0), &[(0.0, 2.0)]);
    assert_eq!(a.blend(&b, 0.0).unwrap(), a);
    let m = a.blend(&b, 0.5).unwrap();
    good("half", &m);
    close(m.bounds().1.x, 0.09, 1e-5);
    assert_eq!(a.blend(&drum(), 0.5), Err(Mismatch));
}

#[test]
fn shell_is_a_closed_garment() {
    let m = limb();
    let s = m.select(|c, _, t| t == 0 && c.y < 0.25);
    let mut g = m.shell(&s, 0.01);
    g.soften(CREASE);
    good("sleeve", &g);
    let out = g.vertex_normals().len();
    assert_eq!(out, 2 * 3 * 12);
    // Outer and inner copy of a corner lie side by side: 1 cm apart, a little more on the ridges.
    for p in g.pos.chunks(2) {
        let d = p[0].distance(p[1]);
        assert!(d > 0.0099 && d < 0.0115, "{d}");
    }
    let lining = g.tagged(TAG_LINING);
    assert_eq!(lining.0.len(), 24);
    g.remove(&lining);
    assert!(g.check().sound() && g.check().open_edges == 24);
    let glove = m.shell(&m.all(), 0.002);
    assert!(glove.check().solid() && glove.check().volume > m.check().volume);
}

#[test]
fn borrowed_normals_hide_a_crease() {
    // An ear on a skull: near the skull the ear answers with the skull's normal.
    let skull = ellipsoid(Vec3::ZERO, Vec3::new(0.075, 0.12, 0.095), 24, 16);
    let mut ear = slab(Vec3::new(0.02, 0.06, 0.03), [4, 4, 2]).moved(Vec3::X * 0.08);
    let sharp = ear.bake();
    ear.borrow_normals(&skull, 0.02);
    let b = ear.bake();
    let mut near = 0;
    for (p, n) in b.pos.iter().zip(&b.nrm) {
        let (p, n) = (Vec3::from(*p), Vec3::from(*n));
        if (p / Vec3::new(0.075, 0.12, 0.095)).length() < 1.05 {
            near += 1;
            let want = (p / Vec3::new(0.075, 0.12, 0.095).powf(2.0)).normalize();
            assert!(n.angle_between(want).to_degrees() < 8.0, "{p} {n} {want}");
        }
    }
    assert!(near > 10 && sharp.nrm != b.nrm);
    // Leaves: every card of a clump takes the normal of one egg.
    let mut leaf = slab(Vec3::new(0.1, 0.004, 0.2), [0; 3]).moved(Vec3::new(0.3, 0.2, 0.0));
    leaf.borrow_normals(&skull, f32::INFINITY);
    let b = leaf.bake();
    for (p, n) in b.pos.iter().zip(&b.nrm) {
        assert!(b.pos.iter().zip(&b.nrm).all(|(q, k)| p != q || Vec3::from(*n).distance(Vec3::from(*k)) < 1e-6));
    }
}
