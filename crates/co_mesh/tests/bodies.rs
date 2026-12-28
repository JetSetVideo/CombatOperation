//! The three soldiers: closed, lawful, within budget, inside the table of SCULPT-replies B, and different in outline.
mod common;
use co_mesh::body::*;
use co_mesh::figure::*;
use co_mesh::*;
use common::*;

/// Shared arm angles for outlines: hanging and the bind pose, always the same for all three.
const ARMS: [f32; 2] = [12.0, 45.0];

#[test]
fn skins_are_closed_and_within_budget() {
    for s in &ALL {
        for (lod, max) in [(Lod::Near, 4000), (Lod::Mid, 1600), (Lod::Far, 600)] {
            let f = figure(s, lod, 45.0);
            let r = f.mesh.check();
            println!("{:?} {lod:?} {r:?}", s.morph);
            assert!(r.solid() && r.lawful(), "{:?} {lod:?} {r:?}", s.morph);
            assert!(r.tris <= max, "{:?} {lod:?}: {} triangles", s.morph, r.tris);
            outward(&format!("{:?} {lod:?}", s.morph), &f.mesh);
        }
        good("head", &blank_head(s));
        good("hand", &blank_hand(s, 45.0));
    }
}

#[test]
fn left_is_right() {
    for s in &ALL {
        let m = figure(s, Lod::Near, 45.0).mesh;
        for p in &m.pos {
            assert!(m.pos.iter().any(|q| q.distance(glam::Vec3::new(-p.x, p.y, p.z)) < 1e-5), "{p}");
        }
    }
}

#[test]
fn one_set_of_faces_for_all_bodies() {
    let [a, b, c] = ALL.map(|s| figure(&s, Lod::Near, 45.0));
    assert!(a.rings == b.rings && b.rings == c.rings);
    let mut m = a.mesh.blend(&b.mesh, 0.5).unwrap();
    m.soften(CREASE);
    good("between", &m);
    b.mesh.blend(&c.mesh, 0.5).unwrap();
}

#[test]
fn measures_match_the_council_table() {
    // Shoulders, chest w x d, waist w x d, neck, thigh in cm.
    for (s, want) in ALL.iter().zip([[49.0, 33.0, 22.0, 26.0, 19.0, 8.0, 15.0], [57.0, 38.0, 27.0, 36.0, 28.0, 14.0, 19.0], [67.0, 45.0, 29.0, 34.0, 25.0, 15.0, 22.0]]) {
        let m = whole(s, Lod::Near, ARMS[0]);
        let j = s.joints();
        let depth = |r: &Row| r.2 + r.3;
        let got = [
            mask(&m, View::Front).width(j.shoulder.y - 0.05, j.shoulder.y + 0.08) * 100.0,
            s.torso[7].1 * 2.0, depth(&s.torso[7]), s.torso[5].1 * 2.0, depth(&s.torso[5]), s.torso[15].1 * 2.0, s.leg[0].1 * 2.0,
        ];
        println!("{:?} {got:.1?} want {want:?}, top {:.3}", s.morph, m.bounds().1.y);
        for (g, w) in got.iter().zip(want) {
            assert!((g - w).abs() <= 1.6, "{:?}: {got:?} against {want:?}", s.morph);
        }
        close(m.bounds().1.y, s.props[0], 0.005);
        close(m.bounds().0.y, 0.0, 1e-4);
    }
}

#[test]
fn outlines_differ() {
    for (view, limit) in [(View::Front, 0.70), (View::Back, 0.75), (View::Side, 1.0)] {
        for (lod, arms) in [(Lod::Near, ARMS[0]), (Lod::Near, ARMS[1]), (Lod::Far, ARMS[0])] {
            let k = ALL.map(|s| mask(&whole(&s, lod, arms), view));
            for (a, b) in [(0, 1), (0, 2), (1, 2)] {
                let (o, who) = (k[a].overlap(&k[b]), (ALL[a].morph, ALL[b].morph));
                println!("{view:?} {lod:?} arms {arms} {who:?} {o:.3}");
                assert!(o <= limit, "{view:?} {lod:?} arms {arms} {who:?}: {o:.3}");
            }
        }
    }
}

#[test]
fn rigid_pieces_are_closed_and_hide_the_cuts() {
    for s in &ALL {
      for round in [0.0, 0.35, 0.65, 0.78] {
        let all = pieces(s, round);
        assert_eq!(all.len(), 10);
        let mut tris = 0;
        for (p, m) in &all {
            good(&format!("{:?} {p:?}", s.morph), m);
            tris += m.check().tris * if matches!(p, Piece::Pelvis | Piece::Belly | Piece::Ribs | Piece::Chest | Piece::Neck) { 1 } else { 2 };
        }
        // Step between two torso pieces when 40 deg of twist are shared over the three cuts, 16 deg at most.
        let mut worst = 0.0f32;
        for w in all[..4].windows(2) {
            let y = w[0].1.pos.iter().map(|p| p.y).fold(0.0, f32::max) - 0.02;
            let rim = |m: &PMesh| m.pos.iter().filter(|p| (p.y - y).abs() < 1e-4).copied().collect::<Vec<_>>();
            let (a, b) = (rim(&w[0].1), rim(&w[1].1));
            assert!(a.len() == 24 && b.len() == 24);
            let turn = glam::Quat::from_rotation_y(16f32.to_radians());
            // Radius of a ring in the direction of `d`, straight between its corners.
            let radius = |ring: &[glam::Vec3], d: glam::Vec3| {
                let at = |p: &glam::Vec3| p.x.atan2(p.z);
                let mut r: Vec<(f32, f32)> = ring.iter().map(|p| (at(p), p.x.hypot(p.z))).collect();
                r.sort_by(|x, y| x.0.total_cmp(&y.0));
                let i = r.partition_point(|x| x.0 < at(&d));
                let (p, q) = (r[(i + 23) % 24], r[i % 24]);
                let k = ((at(&d) - p.0).rem_euclid(6.2831855) / (q.0 - p.0).rem_euclid(6.2831855)).clamp(0.0, 1.0);
                p.1 + (q.1 - p.1) * k
            };
            for p in &a {
                let q = turn * *p;
                worst = worst.max((q.x.hypot(q.z) - radius(&b, q)).abs());
            }
        }
        // Bend of the surface across a cut at rest: the ink pass starts a line at 20 deg.
        let bend = all[..4].windows(2).map(|w| {
            let y = w[0].1.pos.iter().map(|p| p.y).fold(0.0, f32::max) - 0.02;
            let at = |m: &PMesh, side: f32| {
                let b = m.bake();
                let hit = (0..b.pos.len()).filter(|i| (b.pos[*i][1] - y).abs() < 1e-4 && b.nrm[*i][1] * side < 0.7);
                hit.map(|i| (b.pos[i], glam::Vec3::from(b.nrm[i]))).collect::<Vec<_>>()
            };
            let (a, b) = (at(&w[0].1, 1.0), at(&w[1].1, -1.0));
            a.iter().flat_map(|p| b.iter().filter(move |q| glam::Vec3::from(p.0).distance(q.0.into()) < 1e-4).map(move |q| p.1.angle_between(q.1).to_degrees())).fold(0.0, f32::max)
        }).fold(0.0, f32::max);
        println!("{:?} round {round}: {tris} triangles, step at 16 deg {:.1} mm, bend at rest {bend:.0} deg", s.morph, worst * 1000.0);
        if round == 0.0 {
            assert!(worst < 0.03 && bend < 20.0 && tris <= 4000, "{worst} {bend} {tris}");
        }
      }
    }
}

#[test]
fn one_buffer_per_colour_keeps_every_triangle() {
    for (p, m) in pieces(&STOCKY, 0.0) {
        let (all, cut) = (m.bake(), m.bake_by_tag());
        assert_eq!(cut.iter().map(|c| c.1.idx.len()).sum::<usize>(), all.idx.len(), "{p:?}");
        assert!(cut.windows(2).all(|w| w[0].0 < w[1].0));
        for (tag, b) in &cut {
            assert!(b.idx.iter().all(|i| (*i as usize) < b.pos.len()) && b.pos.len() == b.nrm.len(), "{p:?} {tag}");
            // Same triangles: each corner still finds its own position and normal in the whole bake.
            assert!((0..b.pos.len()).all(|i| (0..all.pos.len()).any(|k| all.pos[k] == b.pos[i] && all.nrm[k] == b.nrm[i])));
        }
    }
    let tags: Vec<u8> = pieces(&LEAN, 0.0)[0].1.bake_by_tag().iter().map(|c| c.0).collect();
    assert_eq!(tags, [JACKET, TROUSERS, BELT]);
}

#[test]
fn garments_clear_the_body() {
    for s in &ALL {
        for (y0, y1, ease, flare) in [(1.05, 1.3, 0.02, 0.0), (0.7, 1.0, 0.015, 0.03)] {
            let (k, g) = (s.props[0] / 1.85, garment(s, y0 * s.props[0] / 1.85, y1 * s.props[0] / 1.85, ease, flare));
            good("garment", &g);
            let y = (y0 * 0.4 + y1 * 0.6) * k;
            let r = torso_at(s, y.max(s.torso[1].0 * 0.01));
            for a in 0..16 {
                let p = r.point(a as f32 * 0.3927);
                assert!(g.winding(glam::Vec3::new(p.x, y, p.z)) > 0.9, "{:?} {p}", s.morph);
            }
        }
    }
}

#[test]
fn women_and_period_sizes_stay_sound() {
    for s in &ALL {
        for t in [s.resized(0.93, 0.85, 1.06), s.resized(0.97, 1.0, 1.0), s.resized(0.93 * 0.97, 0.85, 1.06)] {
            good("resized", &figure(&t, Lod::Near, 45.0).mesh);
            close(whole(&t, Lod::Near, 12.0).bounds().1.y, t.props[0], 0.005);
            assert!(pieces(&t, 0.0).iter().all(|p| p.1.check().solid()));
        }
    }
}

/// The outline test must be able to fail: the same body against itself, and against one 1 % taller.
#[test]
fn overlap_measure_is_honest() {
    let m = |s: &BodyShape| mask(&whole(s, Lod::Near, 12.0), View::Front);
    let a = m(&LEAN);
    assert_eq!(a.overlap(&a), 1.0);
    let o = a.overlap(&m(&LEAN.resized(1.01, 1.0, 1.0)));
    assert!(o > 0.88 && o < 0.99, "{o}");
    // A square of 1 m against one of half the width.
    let sq = |w: f32| mask(&slab(glam::Vec3::new(w, 1.0, 0.1), [0; 3]).moved(glam::Vec3::Y), View::Front);
    close(sq(1.0).overlap(&sq(0.5)), 0.5, 0.01);
    close(sq(1.0).area(), 1.0, 0.01);
}
