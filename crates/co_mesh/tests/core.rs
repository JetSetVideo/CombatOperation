//! First delivery: loft, lathe, sweep, slab, extrude, inset, soften, check, bake, append, mirror_x.
mod common;
use co_mesh::*;
use common::*;
use glam::Vec3;
use std::f32::consts::TAU;

#[test]
fn makers_are_solid_outward_and_lawful() {
    for (name, m, tris) in [
        ("limb", limb(), 5 * 12 * 2 + 2 * 10),
        ("domed", loft(&limb_rings(), 12, Caps::dome(0.03, 2)), 5 * 24 + 2 * (2 * 24 + 12)),
        ("drum", drum(), 2 * 64 + 2 * 32),
        ("hook", hook(), 9 * 12 * 2 + 2 * 10),
        ("brim", brim(), 24 * 4 * 2),
        ("crate", slab(Vec3::ONE, [2, 0, 1]), 2 * (2 * 6 + 2 * 3 + 2 * 2)),
        ("egg", ellipsoid(Vec3::Y, Vec3::new(0.1, 0.2, 0.15), 12, 8), 12 * 14),
    ] {
        good(name, &m);
        assert_eq!(m.check().tris, tris, "{name}");
    }
}

#[test]
fn a_loft_faces_outward_whichever_way_the_rings_run() {
    let mut r = limb_rings();
    let up = loft(&r, 12, Caps::FLAT).check().volume;
    r.reverse();
    let m = loft(&r, 12, Caps::FLAT);
    good("top-down", &m);
    assert!((m.check().volume - up).abs() < 1e-6);
}

#[test]
fn known_volumes() {
    close(slab(Vec3::new(1.0, 2.0, 3.0), [3, 1, 0]).check().volume, 6.0, 1e-4);
    let n = 32.0f32;
    let round = 0.5 * n * (TAU / n).sin();
    close(drum().check().volume, round * 0.29 * 0.29 * 0.88, 1e-3);
}

#[test]
fn extrude_keeps_it_closed_and_adds_the_prism() {
    let mut m = slab(Vec3::ONE, [2, 2, 2]);
    let top = m.select(|c, n, _| n.y > 0.9 && c.x.abs() < 0.2 && c.z.abs() < 0.2);
    assert_eq!(top.0.len(), 1);
    let moved = m.extrude(&top, Vec3::Y * 0.5, 1.0);
    m.soften(CREASE);
    good("post", &m);
    close(m.check().volume, 1.0 + 0.5 / 9.0, 1e-5);
    // A second pull from the returned faces, narrower: a finger in segments.
    m.extrude(&moved, Vec3::Y * 0.5, 0.5);
    m.soften(CREASE);
    good("post 2", &m);
    // Two separate parts at once keep their own middle.
    let mut m = slab(Vec3::ONE, [2, 0, 2]);
    let ends = m.select(|c, n, _| n.y > 0.9 && c.x.abs() > 0.2);
    m.extrude(&ends, Vec3::Y * 0.3, 0.8);
    m.soften(CREASE);
    good("two posts", &m);
}

#[test]
fn diagonal_neighbours_extrude_without_a_shared_edge() {
    let mut m = slab(Vec3::ONE, [1, 0, 1]);
    let s = m.select(|c, n, _| n.y > 0.9 && c.x * c.z > 0.0);
    assert_eq!(s.0.len(), 2);
    m.extrude(&s, Vec3::Y * 0.2, 0.9);
    m.soften(CREASE);
    good("diagonal", &m);
}

#[test]
fn inset_shrinks_in_place_and_cuts_in() {
    let mut m = slab(Vec3::ONE, [3, 3, 3]);
    let front = m.tagged(TAG_SLAB[4]);
    let before = m.check().volume;
    let s = m.inset(&front, 0.1, 0.0);
    close(m.check().volume, before, 1e-5);
    let half = s.0.iter().flat_map(|f| m.faces[*f as usize].v).map(|v| m.pos[v as usize].x.abs()).fold(0.0, f32::max);
    close(half, 0.4, 1e-5);
    m.inset(&s, 0.02, -0.05);
    m.soften(CREASE);
    let v = m.check().volume;
    good("panel", &m);
    assert!(v < before - 0.05 * 0.76 * 0.76 && v > before - 0.05 * 0.8 * 0.8, "{v}");
}

#[test]
fn inset_on_a_curved_side_and_on_a_cap() {
    let mut m = limb();
    let patch = m.select(|c, n, t| t == 0 && n.z < -0.5 && c.y > 0.1 && c.y < 0.3);
    let before = m.check().volume;
    m.inset(&patch, 0.008, -0.01);
    m.soften(CREASE);
    good("pocket", &m);
    assert!(m.check().volume < before);
    let cap = m.tagged(TAG_CAP1);
    m.inset(&cap, 0.01, 0.01);
    m.soften(CREASE);
    good("cap", &m);
}

#[test]
fn normals_split_at_drawn_edges_only() {
    let b = drum().bake();
    // Side normals stay level: the flat lids do not bend them.
    let mut level = 0;
    for n in &b.nrm {
        assert!(n[1].abs() < 0.01 || n[1].abs() > 0.99, "{n:?}");
        level += (n[1].abs() < 0.01) as usize;
    }
    assert_eq!(level, 3 * 33);
    // 30 deg facets on a sleeve are form, not lines.
    let r = limb().check();
    assert_eq!(r.split_edges, 2 * 12);
    // An edge of 30 deg is never split, whatever is asked for: that is the forbidden band.
    let mut m = loft(&limb_rings(), 12, Caps::FLAT);
    m.soften(10.0);
    assert_eq!(m.check().band_edges, 0);
    // A forgotten soften is reported.
    let mut m = slab(Vec3::ONE, [0; 3]);
    m.hard.clear();
    assert!(!m.check().lawful());
}

#[test]
fn groups_force_a_line_and_the_check_judges_it() {
    let mut m = limb();
    let low = m.select(|c, _, _| c.y < 0.15);
    m.set_group(&low, 1);
    m.soften(CREASE);
    let r = m.check();
    assert!(r.split_edges > 24 && r.solid());
}

#[test]
fn check_finds_each_kind_of_damage() {
    let mut m = limb();
    m.faces.pop();
    assert!(m.check().open_edges > 0 && m.check().sound());
    let mut m = limb();
    m.faces[3].v.reverse();
    assert!(m.check().bad_edges > 0);
    let mut m = limb().mirror_x();
    m.pos.iter_mut().for_each(|p| p.x = -p.x);
    assert_eq!(m.check().inside_out, 1);
    let mut m = slab(Vec3::ONE, [0; 3]);
    m.pos.iter_mut().for_each(|p| p.y = 0.0);
    assert!(m.check().flat_faces > 0);
}

#[test]
fn append_and_mirror() {
    let mut m = limb().moved(Vec3::X * 0.3);
    let v = m.check().volume;
    m.append(m.mirror_x());
    good("pair", &m);
    close(m.check().volume, 2.0 * v, 1e-6);
    let (lo, hi) = m.bounds();
    close(lo.x, -hi.x, 1e-6);
    let mut a = limb();
    a.skin = vec![[(3, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]; a.pos.len()];
    a.append(limb());
    assert_eq!(a.skin.len(), a.pos.len());
    assert_eq!(a.bake().joints.len(), a.bake().pos.len());
}

#[test]
fn bake_wraps_uv_and_lists_corners() {
    let m = limb();
    let b = m.bake();
    assert_eq!(b.idx.len(), m.check().tris * 3);
    for t in b.idx.chunks(3) {
        let u: Vec<f32> = t.iter().map(|i| b.uv[*i as usize][0]).collect();
        let side = b.nrm[t[0] as usize][1].abs() < 0.9;
        assert!(!side || u.iter().fold(0.0, |a: f32, x| a.max((x - u[0]).abs())) < 0.1, "{u:?}");
    }
    let mut c = slab(Vec3::ONE, [2, 2, 2]);
    assert_eq!(c.bake().corners.len(), 8);
    assert!(drum().bake().corners.is_empty());
    c.quiet();
    assert!(c.bake().corners.is_empty());
    let mut hole = slab(Vec3::ONE, [0; 3]);
    let s = hole.tagged(TAG_SLAB[3]);
    hole.inset(&s, 0.2, 0.0);
    hole.extrude(&s, Vec3::Y * -0.3, 1.0);
    hole.soften(CREASE);
    good("well", &hole);
    assert_eq!(hole.bake().corners.len(), 8 + 4);
}

#[test]
fn same_numbers_same_bytes() {
    let build = || {
        let mut m = limb();
        let s = m.select(|c, n, t| t == 0 && n.z < -0.5 && c.y > 0.1);
        m.inset(&s, 0.006, -0.004);
        m.append(brim());
        m.append(hook().mirror_x());
        m.weld(1e-5);
        m.soften(CREASE);
        (format!("{:?}", m), format!("{:?}", m.bake()))
    };
    let first = build();
    for _ in 0..4 {
        assert!(std::thread::spawn(build).join().unwrap() == first);
    }
}
