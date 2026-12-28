//! tube_tree: closed at every fork, for any number of branches.
mod common;
use co_mesh::*;
use common::*;
use glam::Vec3;

fn node(p: [f32; 3], r: f32, parent: i32) -> Node {
    Node { p: p.into(), r, parent: (parent >= 0).then_some(parent as u32) }
}

pub fn oak() -> Vec<Node> {
    vec![
        node([0.0, 0.0, 0.0], 0.16, -1),
        node([0.05, 1.0, 0.0], 0.13, 0),
        node([0.0, 2.0, 0.1], 0.11, 1),
        node([0.7, 2.9, 0.1], 0.07, 2),
        node([-0.6, 3.0, 0.4], 0.07, 2),
        node([0.0, 3.1, -0.6], 0.06, 2),
        node([1.4, 3.3, 0.0], 0.03, 3),
        node([0.9, 3.8, 0.4], 0.03, 3),
        node([-1.2, 3.6, 0.9], 0.02, 4),
        node([0.0, 3.9, -1.2], 0.02, 5),
    ]
}

#[test]
fn a_path_is_a_tube() {
    let m = tube_tree(&oak()[..3], 8);
    good("path", &m);
    assert_eq!(m.check().tris, 2 * 16 + 2 * 6);
}

#[test]
fn forks_are_closed_and_draw_no_line() {
    for seg in [5, 6, 8, 12] {
        let m = tube_tree(&oak(), seg);
        let r = m.check();
        assert!(r.solid(), "seg {seg}: {r:?}");
        outward("oak", &m);
        // Lines only around the root and the four tips.
        assert_eq!(r.split_edges, 5 * seg as usize, "seg {seg}");
        // Hull of a fork: 2(v - 1) - 2 triangles less the ring lids.
        let n = seg as usize;
        let hull = |arms: usize| 2 * (arms * n) - 4 - arms * (n - 2);
        assert_eq!(r.tris, hull(4) + hull(3) + 9 * 2 * n + 5 * (n - 2), "seg {seg}");
    }
}

#[test]
fn a_root_that_forks_and_branches_that_crowd() {
    let mut star: Vec<Node> = vec![node([0.0; 3], 0.05, -1)];
    for i in 0..7 {
        let a = i as f32 * 0.9;
        star.push(node([a.cos(), 0.3 + 0.1 * i as f32, a.sin()], 0.04, 0));
    }
    let m = tube_tree(&star, 6);
    assert!(m.check().solid(), "{:?}", m.check());
    outward("star", &m);
    let v = tube_tree(&[node([0.0; 3], 0.1, -1), node([0.0, 1.0, 0.0], 0.1, 0), node([0.1, 2.0, 0.0], 0.1, 1), node([-0.1, 2.0, 0.0], 0.1, 1)], 8);
    assert!(v.check().solid(), "{:?}", v.check());
}

#[test]
fn many_random_trees_stay_closed() {
    // Small fixed generator: the shapes are the same in every run.
    let mut s = 12345u32;
    let mut rnd = || {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        (s >> 8) as f32 / (1u32 << 24) as f32
    };
    for t in 0..200 {
        let mut n = vec![node([0.0; 3], 0.1, -1), node([0.0, 0.8, 0.0], 0.09, 0)];
        for i in 2..14u32 {
            let up = 1 + (rnd() * (i - 1) as f32) as usize;
            let d = Vec3::new(rnd() - 0.5, rnd() * 0.9 + 0.1, rnd() - 0.5).normalize();
            let p = n[up];
            n.push(Node { p: p.p + d * (0.4 + rnd() * 0.5), r: p.r * (0.5 + 0.4 * rnd()), parent: Some(up as u32) });
        }
        let r = tube_tree(&n, 6).check();
        assert!(r.open_edges + r.bad_edges + r.inside_out == 0, "tree {t}: {r:?}");
    }
}
