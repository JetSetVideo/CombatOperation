//! Gate 8.2, R-SETS: one calm guard per mission (M1 to M11) walks through a shut door on his round, with the stops the game really gives him
//! (`assign_posts` moves a stop up to 6 m to cover, so the authored points alone prove nothing).
use co_ai::nav::{NavGrid, NavParams, NavScratch, PathStatus};
use co_ai::tactics::{assign_posts, grid_stand, route_dist, route_from_scenario, HOME_R, ROUTE_CLEAR, STOP_R};
use co_ai::SolidList;
use co_core::{Aabb, Vec3};
use co_world::maps::{level, sets82::ROUNDS, switches8::doors};

/// How often a path goes through this doorway.
fn crossings(path: &[Vec3], c: Vec3, size: Vec3) -> usize {
    let x = size.x > size.z;
    path.windows(2)
        .filter(|w| {
            let (a, b) = if x { (w[0].z - c.z, w[1].z - c.z) } else { (w[0].x - c.x, w[1].x - c.x) };
            if a * b > 0.0 || (a - b).abs() < 1e-6 {
                return false;
            }
            let p = w[0].lerp(w[1], a / (a - b));
            (if x { p.x - c.x } else { p.z - c.z }).abs() < 0.65 && (p.y + 1.1 - c.y).abs() < 1.0
        })
        .count()
}

#[test]
fn one_calm_guard_per_level_goes_through_a_shut_door() {
    let mut bad = vec![];
    for id in 1..=11u32 {
        let l = level(id).unwrap();
        let solids: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
        let occ = SolidList(l.solids.iter().map(|s| (Aabb::from_center_half(s.center, s.size * 0.5), s.material)).collect());
        let g = NavGrid::build_on(l.bounds.min, l.bounds.max, &solids, l.terrain(), NavParams::default());
        let rt = std::fs::read_to_string(format!("{}/../co_game/scenarios/mission_{id}_run.json", env!("CARGO_MANIFEST_DIR"))).map(|t| route_from_scenario(&t)).unwrap_or_default();
        let sc = std::cell::RefCell::new(NavScratch::default());
        let walk = |a: Vec3, b: Vec3| {
            let mut p = vec![];
            (g.find_path(&mut sc.borrow_mut(), a, b, &mut p) == PathStatus::Found).then(|| {
                p.insert(0, a);
                p
            })
        };
        let stand = |p: Vec3| grid_stand(&g, p).filter(|q| route_dist(*q, &rt) >= ROUTE_CLEAR);
        let reach = |a: Vec3, b: Vec3| walk(a, b).is_some();
        // whoever carries the round, found from the level itself: with the row off there is nobody
        let mut met = 0;
        for (n, b) in l.bots.iter().enumerate().filter(|b| b.1.patrol.len() > 1 && b.1.role != "civilian") {
            let (_, stops) = assign_posts(b.pos, &b.patrol, l.player_spawn, HOME_R, STOP_R, &solids, &occ, &stand, &reach);
            let at: Vec<Vec3> = stops.iter().map(|s| s.pos).collect();
            let mut round: Vec<Vec3> = vec![];
            for i in 0..at.len() {
                match walk(at[i], at[(i + 1) % at.len()]) {
                    Some(p) => round.extend(p),
                    None => bad.push(format!("M{id} bot {n}: no way {} -> {}", at[i], at[(i + 1) % at.len()])),
                }
            }
            let mine = ROUNDS.iter().any(|r| r.0 == id && r.1 == n);
            for d in doors(&l).iter() {
                let k = crossings(&round, d.center, d.size);
                if k > 0 && d.ajar {
                    println!("M{id} bot {n}: also through the open door {} ({k})", d.id);
                }
                if k > 0 && !d.ajar {
                    met += 1;
                    let u = if d.size.x > d.size.z { Vec3::Z } else { Vec3::X };
                    // `doors.rs` lets him shut it from 0.8 m on: a stop nearer than that would hold the door open
                    let near = at.iter().map(|p| ((*p - d.center).dot(u)).abs().max((*p - d.center).with_y(0.0).length() - 0.8)).fold(99.0f32, f32::min);
                    let len: f32 = round.windows(2).map(|w| w[0].distance(w[1])).sum();
                    let off = round.iter().map(|p| route_dist(*p, &rt)).fold(99.0f32, f32::min);
                    println!("M{id} bot {n} door {} x{k} a round of {len:.0} m, stop {near:.1} m from it, {off:.1} m from the script, stops {at:.1?}", d.id);
                    if near < 0.85 {
                        bad.push(format!("M{id} bot {n}: stops {near:.1} m from door {}", d.id));
                    }
                }
            }
            if mine && met == 0 {
                println!("M{id} bot {n}: NO DOOR, stops {at:.1?}");
            }
        }
        if met == 0 {
            bad.push(format!("M{id}: no guard goes through a door"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
