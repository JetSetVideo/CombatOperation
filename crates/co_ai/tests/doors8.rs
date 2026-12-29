//! Wave 8, S2: guards plan through doors: with the leaves hidden from the grid (`doors.rs`) both sides of every shut door are
//! connected. `--nocapture` prints which authored patrol leg meets which doorway;
//! `rounds82.rs` proves the rounds as the game really walks them.
use co_ai::nav::{NavGrid, NavParams, NavScratch, PathStatus};
use co_core::{Aabb, Vec3};
use co_world::maps::{all_level_ids, level, switches8::doors};

/// Does the path go through this doorway? Exact: where a segment meets the plane of the leaf.
fn crosses(path: &[Vec3], c: Vec3, size: Vec3) -> bool {
    let x = size.x > size.z;
    path.windows(2).any(|w| {
        let (a, b) = if x { (w[0].z - c.z, w[1].z - c.z) } else { (w[0].x - c.x, w[1].x - c.x) };
        if a * b > 0.0 || (a - b).abs() < 1e-6 {
            return false;
        }
        let p = w[0].lerp(w[1], a / (a - b));
        let off = if x { p.x - c.x } else { p.z - c.z };
        off.abs() < 0.65 && (p.y + 1.1 - c.y).abs() < 1.0
    })
}

#[test]
fn both_sides_of_every_shut_door_are_one_world_for_guards() {
    let (mut met, mut cut, mut legs) = (0, 0, 0);
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let boxes: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
        let all = doors(&l);
        let shut: Vec<_> = all.iter().filter(|d| !d.ajar).collect();
        let mut gaps: Vec<(Vec3, Vec3)> = vec![];
        for s in l.solids.iter().filter(|s| s.tag == "lintel" && (1.1..1.5).contains(&s.size.x.max(s.size.z))) {
            let c = s.center.with_y(s.center.y - s.size.y * 0.5 - 1.2);
            if all.iter().all(|d| d.center.distance(c) > 1.0) {
                gaps.push((c, s.size));
            }
        }
        let mut with = boxes.clone();
        with.extend(shut.iter().map(|d| Aabb::from_center_half(d.center, d.size * 0.5)));
        let open = NavGrid::build_on(l.bounds.min, l.bounds.max, &boxes, l.terrain(), NavParams::default());
        let walled = NavGrid::build_on(l.bounds.min, l.bounds.max, &with, l.terrain(), NavParams::default());
        let mut sc = NavScratch::default();
        for (n, b) in l.bots.iter().enumerate().filter(|b| b.1.patrol.len() > 1) {
            for i in 0..b.patrol.len() {
                let (from, to) = (b.patrol[i], b.patrol[(i + 1) % b.patrol.len()]);
                let mut path = vec![];
                if open.find_path(&mut sc, from, to, &mut path) != PathStatus::Found {
                    continue;
                }
                legs += 1;
                path.insert(0, from);
                for d in all.iter().filter(|d| d.ajar && crosses(&path, d.center, d.size)) {
                    println!("M{id} guard {n} AJAR {}", d.id);
                }
                for (c, _) in gaps.iter().filter(|g| crosses(&path, g.0, g.1)) {
                    println!("M{id} guard {n} GAP {c:.2}");
                }
                for d in shut.iter().filter(|d| crosses(&path, d.center, d.size)) {
                    met += 1;
                    let mut p2 = vec![];
                    let still = walled.find_path(&mut sc, from, to, &mut p2) == PathStatus::Found;
                    cut += !still as u32;
                    println!("M{id} guard {n} {} door {} at {:.1}: {from:.1} -> {to:.1}, with the leaf in the grid {}", b.role, d.id, d.center, if still { "a detour" } else { "NO WAY" });
                }
            }
        }
        for d in &shut {
            // Both sides of a shut door belong to one connected world for the guards.
            let n = if d.size.x > d.size.z { Vec3::Z } else { Vec3::X } * 0.9;
            let c = d.center.with_y(d.center.y - d.size.y * 0.5);
            let mut p = vec![];
            assert_eq!(open.find_path(&mut sc, c + n, c - n, &mut p), PathStatus::Found, "M{id} door {}", d.id);
        }
    }
    println!("{legs} patrol legs, {met} meet a shut door, {cut} of them would be cut");
}
