use super::*;
use crate::maps::{all_level_ids, level};

const OFF: Rows = Rows { f1: false, f2: false, f3: false };

#[test]
fn every_style_is_inside_its_bounds() {
    use MaterialId::*;
    let mut years = Vec::new();
    for id in 0..=12 {
        let st = style(id);
        years.push(st.year);
        for m in [Brick, Plaster, Concrete, ReinforcedConcrete, SheetMetal, Drywall, Wood, Plywood] {
            assert!(st.on(m).lawful(), "M{id} on {m:?}: {:?}", st.on(m));
        }
    }
    assert_eq!(years, [1965, 1954, 1959, 1963, 1968, 1972, 1977, 1985, 1988, 1997, 2010, 2014, 1965]);
}

/// F3: bounded, repeatable, and a neighbour is told apart. 1000 seeds.
#[test]
fn a_thousand_seeds_stay_in_bounds_and_repeat() {
    let mut fittings = [0usize; 5];
    for s in 0..1000u32 {
        let x = vary(s);
        assert_eq!(x, vary(s));
        assert!((0.90..=1.10).contains(&x.tone) && (0.92..=1.08).contains(&x.width) && (0.0..1.0).contains(&x.amount) && x.patches < 4, "{x:?}");
        fittings[FITTINGS.iter().position(|f| *f == x.fitting).unwrap()] += 1;
        for id in 0..=12 {
            let st = style(id);
            let parts = leaf_parts(&st, 1.2, 2.2, &x);
            assert_eq!(parts, leaf_parts(&st, 1.2, 2.2, &x));
            for p in &parts {
                let b = prop_box(&PropDef { shape: p.shape, center: p.center, size: p.size, rot: p.rot, color: p.color, emissive: 0.0, material: p.material, tag: String::new() });
                let far = b.min.abs().max(b.max.abs());
                assert!(far.x <= 0.601 && far.y <= 1.101 && far.z <= 0.131, "M{id} seed {s}: {p:?} reaches {far}");
            }
        }
    }
    assert!(fittings.iter().all(|n| *n > 120), "every fitting is common: {fittings:?}");
}

#[test]
fn neighbours_differ_and_the_same_place_repeats() {
    for s in 0..1000u32 {
        // a facade: windows 3 m apart
        let at: Vec<Vec3> = (0..6).map(|i| v(s as f32 * 0.37 + i as f32 * 3.0, 0.9, s as f32 * 0.11)).collect();
        let looks = vary_all(s % 13, &at, true);
        assert_eq!(looks, vary_all(s % 13, &at, true));
        assert!(looks.windows(2).all(|w| w[0].differs(&w[1])), "{s}: {looks:?}");
    }
    assert!(vary_all(1, &[Vec3::ZERO, Vec3::X], false).iter().all(|x| *x == PLAIN));
}

/// Contract 4. The free middle of every gap (the hole minus 5 cm on each side) holds no frame, except the threshold a foot
/// steps over, the bars of a glazed window and what hangs behind its glass.
#[test]
fn frames_leave_the_gap_free() {
    let mut holes = 0;
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let pieces = trim(&l, ALL_ROWS);
        let all = openings(&l);
        for o in &all {
            holes += 1;
            let mut free = o.bounds(-MAX_NARROW_M - 1e-3);
            free.min.y = o.y0 + 0.055;
            for p in &pieces {
                let glazed = o.glass && p.prop.tag.starts_with("frame ");
                assert!(glazed || !prop_box(&p.prop).intersects(&free), "M{id} hole at {} ({} wide): {} at {}", o.c, o.w, p.prop.tag, p.prop.center);
            }
        }
    }
    assert!(holes > 250, "{holes}");
}

/// A man behind a window stays visible: what hangs in it covers at most the top 30 % and 15 % on each side.
#[test]
fn blinds_and_curtains_hide_nobody() {
    let mut n = 0;
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let pieces = trim(&l, ALL_ROWS);
        for o in openings(&l).iter().filter(|o| o.glass) {
            let (u, _) = o.axes();
            for p in pieces.iter().filter(|p| (p.prop.tag == "frame blind" || p.prop.tag == "frame curtain") && prop_box(&p.prop).intersects(&o.bounds(0.0))) {
                n += 1;
                let b = prop_box(&p.prop);
                if p.prop.tag == "frame blind" {
                    assert!(b.min.y >= o.y0 + (o.y1 - o.y0) * 0.699, "M{id} {}", o.c);
                } else {
                    let inner = (b.min - o.c).dot(u).abs().min((b.max - o.c).dot(u).abs());
                    assert!(inner >= o.w * 0.349, "M{id} {}: {inner} of {}", o.c, o.w);
                }
            }
        }
    }
    assert!(n > 40, "{n}");
}

/// No flicker: overlapping faces in different colours are 1 cm apart, against solids, the level's props and each other.
#[test]
fn no_two_surfaces_share_a_plane() {
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let p = trim(&l, ALL_ROWS);
        let c = clashes(&Map::new(&l), &p);
        assert!(c.is_empty(), "M{id}: {} left, first {:?}", c.len(), p[c[0].0].prop);
    }
}

#[test]
fn trim_is_repeatable_and_the_rows_switch_it_off() {
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let before = l.clone();
        let a = trim(&l, ALL_ROWS);
        assert_eq!(a, trim(&l, ALL_ROWS));
        assert!(l == before && trim(&l, OFF).is_empty());
        let tags = |r: Rows| trim(&l, r).iter().map(|p| p.prop.tag.split(' ').next().unwrap().to_string()).collect::<std::collections::BTreeSet<_>>();
        assert!(tags(Rows { f1: true, ..OFF }).iter().all(|t| t == "frame"));
        assert!(tags(Rows { f2: true, ..OFF }).iter().all(|t| t == "junction" || t == "eave"));
        assert!(a.iter().all(|p| p.prop.size.is_finite() && p.prop.center.is_finite() && p.prop.size.min_element() > 0.0));
    }
}

/// Every hole gets its frame, every door leaf hangs in a hole.
#[test]
fn every_gap_is_framed_and_every_leaf_hangs() {
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let holes = openings(&l);
        let lintels = l.solids.iter().filter(|s| s.tag == "lintel").count();
        // the back gate of M9 is walled up around its door (`sets82`): two lintels, one hole
        assert!(holes.len() + (id == 9) as usize >= lintels, "M{id}: {} holes for {lintels} lintels", holes.len());
        let pieces = trim(&l, Rows { f1: true, ..OFF });
        for o in &holes {
            let b = o.bounds(0.0);
            let n = pieces.iter().filter(|p| ["frame jamb", "frame sash"].contains(&p.prop.tag.as_str()) && prop_box(&p.prop).intersects(&b) && (p.prop.center - o.c).with_y(0.0).length() < o.w).count();
            assert!(n >= 2, "M{id}: bare hole at {}", o.c);
        }
        for d in l.interactives.iter().filter(|d| d.kind == InteractiveKind::Door) {
            assert!(holes.iter().any(|o| o.door && (o.c - d.center).with_y(0.0).length() < 0.5), "M{id}: leaf {} at {} hangs nowhere", d.id, d.center);
            assert!(!leaf(&l, d.id, ALL_ROWS).is_empty());
        }
    }
}

/// The two ends of a leaf: hinge low, handle high, for both directions.
#[test]
fn the_handle_is_at_the_far_end_from_the_hinge() {
    for size in [v(1.2, 2.2, 0.08), v(0.08, 2.2, 1.2)] {
        let q = glam::Quat::from_rotation_y(leaf_yaw(size));
        let x = q * Vec3::X;
        assert!(x.distance(if size.x > size.z { Vec3::X } else { Vec3::Z }) < 1e-5, "{x}");
    }
}

/// F2, a player's look: at the foot of a wall there is a skirting or a band, at its head a cornice, a course or an eave.
#[test]
fn a_house_has_no_bare_edge() {
    use crate::maps::kit::{House, Kit};
    let mut k = Kit::new(1, "one house", 20.0, 20.0, 20.0);
    k.house(&House { x1: 8.0, z1: 8.0, floors: 2, stairs: false, parapet: false, ..House::default() });
    let l = k.finish();
    let p = trim(&l, ALL_ROWS);
    let near = |at: Vec3, tag: &str| p.iter().any(|p| p.prop.tag.contains(tag) && prop_box(&p.prop).contains(at));
    let mut bare = Vec::new();
    for i in 0..=16 {
        let s = i as f32 * 0.5;
        for (out, along, n) in [(v(0.0, 0.0, 8.0), Vec3::X, Vec3::Z), (v(0.0, 0.0, 0.0), Vec3::X, Vec3::NEG_Z), (v(0.0, 0.0, 0.0), Vec3::Z, Vec3::NEG_X), (v(8.0, 0.0, 0.0), Vec3::Z, Vec3::X)] {
            let at = out + along * s.clamp(0.01, 7.99);
            let hole = openings(&l).iter().any(|o| o.bounds(0.25).contains(at - n * 0.1 + Vec3::Y * 0.2));
            for (y, tag) in [(0.2, "band"), (3.25, "string course"), (6.75, "roof edge"), (6.65, "gutter")] {
                let d = if tag == "gutter" { style(1).eave_m + 0.06 } else { 0.015 };
                if !(hole && y < 1.0) && !near(at + n * d + Vec3::Y * y, tag) {
                    bare.push(format!("outside {tag} at {at}"));
                }
            }
            if (1.0..=7.0).contains(&s) {
                for (y, tag) in [(0.05, "skirting"), (3.05, "cornice"), (3.45, "skirting"), (6.45, "cornice")] {
                    if !(hole && y < 1.0) && !near(at - n * 0.315 + Vec3::Y * y, tag) {
                        bare.push(format!("inside {tag} at {at}"));
                    }
                }
            }
        }
    }
    assert!(bare.is_empty(), "{} bare: {:?}", bare.len(), &bare[..bare.len().min(6)]);
}

#[test]
fn eaves_look_away_from_the_house() {
    let mut all = 0;
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let map = Map::new(&l);
        for e in eaves(&l) {
            all += 1;
            let mid = (e.a + e.b) * 0.5;
            assert!((e.out.length() - 1.0).abs() < 1e-3 && e.out.y.abs() < 1e-3 && e.out.dot(e.b - e.a).abs() < 1e-2, "M{id} {e:?}");
            assert!(map.at(mid + e.out * 0.08 - Vec3::Y * 0.12).is_none(), "M{id}: gutter in a wall {e:?}");
        }
    }
    assert!(all > 20, "{all}");
}

/// M3's hazard stripe, M7's plank lines and M8's facade line ran through the doors.
#[test]
fn no_stripe_runs_across_a_door() {
    let mut cut = 0;
    for id in all_level_ids() {
        let mut l = level(id).unwrap();
        let area = |l: &LevelDef| l.props.iter().filter(|p| p.shape == PropShape::Box).map(|p| p.size.x * p.size.y * p.size.z).sum::<f32>();
        let before = area(&l);
        cut += cut_at_doors(&mut l);
        assert!(area(&l) <= before + 1.0, "M{id}: a cut never adds");
        for o in openings(&l).iter().filter(|o| o.door) {
            let (u, _) = o.axes();
            for p in l.props.iter().filter(|p| p.shape == PropShape::Box && p.rot == Vec3::ZERO && prop_box(p).intersects(&{ let (b, n) = (o.bounds(-0.2), o.axes().1 * 0.12); Aabb::new(b.min - n, b.max + n) })) {
                assert!(p.size.dot(u) < o.w + 0.1 && !p.tag.contains("shutter"), "M{id} {}: {}", o.c, p.tag);
            }
        }
        assert_eq!(cut_at_doors(&mut l), 0);
    }
    assert!(cut >= 5, "{cut}");
}

/// Every place in every level where a wall meets a ceiling has its cornice (M6: the slab beside a stair hole had none).
#[test]
fn no_ceiling_corner_is_bare() {
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let map = Map::new(&l);
        let pieces: Vec<Aabb> = trim(&l, Rows { f2: true, ..OFF }).iter().filter(|p| p.prop.tag == "junction cornice").map(|p| prop_box(&p.prop)).collect();
        let st = style(id);
        let (mut seen, mut bare) = (0, Vec::new());
        for s in l.solids.iter().filter(|s| (s.tag == "wall" || s.tag == "lintel") && st.on(s.material).cornice_m > 0.0) {
            let top = s.center.y + s.size.y * 0.5;
            let (u, n) = if s.size.x > s.size.z { (Vec3::X, Vec3::Z) } else { (Vec3::Z, Vec3::X) };
            for (side, t) in [(1.0f32, -0.3f32), (1.0, 0.0), (1.0, 0.3), (-1.0, -0.3), (-1.0, 0.0), (-1.0, 0.3)] {
                let face = (s.center + u * (s.size.dot(u) * t) + n * (side * s.size.dot(n) * 0.5)).with_y(top);
                let ceiling = map.at(face + n * (side * 0.2) + Vec3::Y * 0.05).filter(|j| l.solids[*j].size.x.min(l.solids[*j].size.z) >= 0.3 && l.solids[*j].tag != "parapet" && !["wall", "lintel", "sill", "house"].contains(&l.solids[*j].tag.as_str()));
                let over = map.at(face - n * (side * 0.06) + Vec3::Y * 0.05);
                let blocked = [0.02, 0.06, 0.2].iter().any(|d| map.at(face + n * (side * d) - Vec3::Y * 0.05).is_some());
                let lid = over.is_none() && map.lid(face + n * (side * 0.12));
                if (ceiling.is_none() || over.is_none()) && !lid || over.is_some_and(|j| ["wall", "sill", "lintel"].contains(&l.solids[j].tag.as_str())) || blocked {
                    continue;
                }
                seen += 1;
                // closed right under the ceiling, and still there three quarters of its height down
                if ![0.004, 0.75 * st.on(s.material).cornice_m].iter().all(|d| pieces.iter().any(|b| b.contains(face + n * (side * 0.015) - Vec3::Y * *d))) {
                    bare.push(face);
                }
            }
        }
        println!("M{id}: {seen} ceiling corners, {} bare", bare.len());
        assert!(bare.len() * 50 <= seen, "M{id}: {} of {seen} bare, first {:?}", bare.len(), &bare[..bare.len().min(5)]);
    }
}

/// A villa with a tiled band all round is still stone at its corners, and its foot is a band, not a skirting.
#[test]
fn wide_eaves_do_not_make_an_outside_an_inside() {
    let l = level(2).unwrap();
    let p = trim(&l, ALL_ROWS);
    let count = |t: &str| p.iter().filter(|p| p.prop.tag == t).count();
    assert!(count("junction quoin") >= 60, "{} quoins", count("junction quoin"));
    assert!(openings(&l).iter().filter(|o| o.c.y > 0.0 && o.glass).all(|o| o.inside[0] != o.inside[1]), "every villa window looks out");
}

/// Trim is for places a player can stand near: nothing of it hangs on the houses of the backdrop.
#[test]
fn no_trim_outside_the_level() {
    let mut bad = vec![];
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let out: Vec<(f32, String, Vec3)> = trim(&l, ALL_ROWS)
            .iter()
            .map(|p| {
                let b = prop_box(&p.prop);
                let far = (l.bounds.min - b.max).max(b.min - l.bounds.max).with_y(0.0).max_element();
                (far, p.prop.tag.clone(), p.prop.center)
            })
            .filter(|p| p.0 > OUTSIDE_M)
            .collect();
        if !out.is_empty() {
            bad.push(format!("M{id}: {} pieces, up to {:.0} m outside, first {} at {}", out.len(), out.iter().fold(0.0f32, |a, b| a.max(b.0)), out[0].1, out[0].2));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
