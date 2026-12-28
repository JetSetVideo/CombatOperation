//! Navigation tests on the 11 real levels + synthetic cases.
use co_ai::nav::{changed_region, NavGrid, NavParams, NavScratch, PathStatus};
use co_core::{Aabb, Vec3};

fn grid_for(id: u32) -> (co_world::LevelDef, NavGrid) {
    let l = co_world::maps::level(id).expect("level");
    let solids: Vec<Aabb> = l.solids.iter().map(|s| Aabb::new(s.center - s.size * 0.5, s.center + s.size * 0.5)).collect();
    let g = NavGrid::build_on(l.bounds.min, l.bounds.max, &solids, l.terrain(), NavParams::default());
    (l, g)
}

/// Walk the path the way the client moves a bot (feet follow the floor: highest solid top at most
/// 0.55 m above the previous foot height) and check the body (radius 0.2 core, from a step above the
/// feet to 1.6 m) never overlaps a solid, and no step up/down exceeds 0.6 m.
fn path_clear(g: &NavGrid, path: &[Vec3]) -> Result<(), String> {
    let Some(first) = path.first() else { return Ok(()) };
    let mut y = first.y;
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        let n = ((a.with_y(0.0).distance(b.with_y(0.0)) / 0.05).ceil() as usize).max(1);
        for i in 0..=n {
            let p = a.lerp(b, i as f32 / n as f32);
            let floor_at = |x: f32, z: f32| {
                let mut f: f32 = 0.0;
                for s in g.solids() {
                    if x >= s.min.x && x <= s.max.x && z >= s.min.z && z <= s.max.z && s.max.y <= y + 0.55 {
                        f = f.max(s.max.y);
                    }
                }
                f
            };
            let mut floor = floor_at(p.x, p.z);
            if floor < y - 0.6 {
                // foot span bridges cracks < 0.3 m (same rule as nav::FOOT_SPAN and the client mover)
                for (dx, dz) in [(0.15, 0.0), (-0.15, 0.0), (0.0, 0.15), (0.0, -0.15)] {
                    floor = floor.max(floor_at(p.x + dx, p.z + dz));
                }
            }
            if (floor - y).abs() > 0.6 {
                return Err(format!("segment {a:?}->{b:?}: floor jumps {y:.2} -> {floor:.2} at {p:?}"));
            }
            y = floor;
            for s in g.solids() {
                let r = 0.2;
                if p.x > s.min.x - r && p.x < s.max.x + r && p.z > s.min.z - r && p.z < s.max.z + r && s.max.y > y + 0.6 && s.min.y < y + 1.6 {
                    return Err(format!("segment {a:?}->{b:?} crosses solid {:?}..{:?} at {p:?} (feet {y:.2})", s.min, s.max));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn every_level_bot_reaches_its_patrol_points() {
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    let mut report = String::new();
    let mut failures = Vec::new();
    let mut total = 0;
    for id in 0..=10u32 {
        let t0 = std::time::Instant::now();
        let (l, g) = grid_for(id);
        let build_ms = t0.elapsed().as_secs_f64() * 1e3;
        let mut longest: f32 = 0.0;
        for (bi, b) in l.bots.iter().enumerate() {
            for (pi, p) in b.patrol.iter().enumerate() {
                total += 1;
                let st = g.find_path(&mut sc, b.pos, *p, &mut path);
                if st != PathStatus::Found {
                    failures.push(format!("L{id} bot{bi} ({}) {:?} -> patrol{pi} {:?}: {st:?}", b.role, b.pos, p));
                    continue;
                }
                let end = *path.last().unwrap();
                if end.with_y(0.0).distance(p.with_y(0.0)) > 1.0 {
                    failures.push(format!("L{id} bot{bi} path ends {end:?}, patrol point {p:?}"));
                }
                if let Err(e) = path_clear(&g, &path) {
                    failures.push(format!("L{id} bot{bi}: {e}"));
                }
                longest = longest.max(path.windows(2).map(|w| w[0].distance(w[1])).sum());
            }
        }
        report.push_str(&format!("L{id}: grid {}x{} nodes {} build {build_ms:.0} ms longest patrol path {longest:.1} m\n", g.w, g.h, g.node_count()));
    }
    println!("{report}checked {total} spawn->patrol paths");
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// Multi-floor: every bot of the 5-floor tower (L8) and of every other level can walk to the
/// player's spawn (stairs between floors), except roles authored on isolated perches.
#[test]
fn every_bot_can_walk_to_the_player_spawn() {
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    let mut fails = Vec::new();
    let mut found = 0;
    let mut total = 0;
    for id in 0..=10u32 {
        let (l, g) = grid_for(id);
        for (bi, b) in l.bots.iter().enumerate() {
            total += 1;
            let st = g.find_path(&mut sc, b.pos, l.player_spawn, &mut path);
            if st == PathStatus::Found {
                found += 1;
                path_clear(&g, &path).unwrap();
            } else {
                fails.push(format!("L{id} bot{bi} {} {:?}: {st:?}", b.role, b.pos));
            }
        }
    }
    println!("bot -> player spawn: {found}/{total} Found; unreachable: {fails:#?}");
    let l8: Vec<_> = fails.iter().filter(|f| f.starts_with("L8 ")).collect();
    assert!(l8.is_empty(), "tower floors must connect by stairs: {l8:?}");
    assert!(found * 10 >= total * 9, "at least 90 % of bots reach the player spawn on foot ({found}/{total})");
}

fn bx(min: [f32; 3], max: [f32; 3]) -> Aabb {
    Aabb::new(Vec3::from(min), Vec3::from(max))
}

#[test]
fn routes_around_a_wall_and_replans_when_it_is_removed() {
    // A 12 m wall across x in [-6, 6] at z = 0 (0.3 m thick, 3 m tall); go from z=+5 to z=-5.
    let wall = bx([-6.0, 0.0, -0.15], [6.0, 3.0, 0.15]);
    let mut solids = vec![wall];
    let mut g = NavGrid::build(Vec3::new(-20.0, 0.0, -20.0), Vec3::new(20.0, 0.0, 20.0), &solids, NavParams::default());
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    let (a, b) = (Vec3::new(0.0, 0.0, 5.0), Vec3::new(0.0, 0.0, -5.0));
    assert_eq!(g.find_path(&mut sc, a, b, &mut path), PathStatus::Found);
    path_clear(&g, &path).unwrap();
    let len: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(len > 14.0, "must go around the 12 m wall, got {len:.1} m");
    assert!(path.len() <= 5, "string pulling keeps few waypoints, got {}", path.len());
    // Destruction removes the wall.
    let old: Vec<(Aabb, bool)> = solids.iter().map(|s| (*s, true)).collect();
    let new: Vec<(Aabb, bool)> = solids.iter().map(|s| (*s, false)).collect();
    let region = changed_region(&old, &new).expect("changed");
    solids.clear();
    let v0 = g.version;
    g.rebuild_region(&solids, region);
    assert!(g.version != v0);
    assert_eq!(g.find_path(&mut sc, a, b, &mut path), PathStatus::Found);
    let len2: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!((len2 - 10.0).abs() < 0.6 && path.len() == 2, "straight after removal: {len2:.2} m, {} pts", path.len());
    // A new wall closes the gap fully -> Partial.
    let block = bx([-20.0, 0.0, -0.2], [20.0, 3.0, 0.2]);
    let old: Vec<(Aabb, bool)> = vec![];
    let new = vec![(block, true)];
    g.rebuild_region(&[block], changed_region(&old, &new).unwrap());
    assert_eq!(g.find_path(&mut sc, a, b, &mut path), PathStatus::Partial);
}

#[test]
fn climbs_stairs_to_an_upper_floor() {
    // Platform 2 m high at x in [4, 10]; stairs of 0.25 m risers along +x from x = 0.
    let mut solids = vec![bx([4.0, 0.0, -3.0], [10.0, 2.0, 3.0])];
    for i in 0..8 {
        let x0 = i as f32 * 0.5;
        solids.push(bx([x0, 0.0, -0.8], [x0 + 0.5, 0.25 * (i + 1) as f32, 0.8]));
    }
    // Wall blocking the way under/around except via the stairs is not needed: dy 2 m can't be stepped.
    let g = NavGrid::build(Vec3::new(-10.0, 0.0, -10.0), Vec3::new(14.0, 0.0, 10.0), &solids, NavParams::default());
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    let st = g.find_path(&mut sc, Vec3::new(-5.0, 0.0, 0.0), Vec3::new(8.0, 2.0, 2.0), &mut path);
    assert_eq!(st, PathStatus::Found);
    let end = *path.last().unwrap();
    assert!((end.y - 2.0).abs() < 0.05, "ends on the platform: {end:?}");
    path_clear(&g, &path).unwrap();
    // Every segment is walkable (step rule).
    for w in path.windows(2) {
        assert!(g.walkable_line(w[0], w[1]), "{:?} -> {:?}", w[0], w[1]);
    }
}

#[test]
fn local_avoidance_separates_head_on_agents() {
    use co_ai::nav::avoid;
    let me = Vec3::new(0.0, 0.0, 0.0);
    let dir = Vec3::new(0.0, 0.0, -1.0);
    let other = Vec3::new(0.05, 0.0, -0.6);
    let d = avoid(me, dir, &[me, other], 1.2);
    assert!(d.x > 0.2, "steps to its right (+x) to pass: {d:?}");
    assert!(d.z < 0.0, "still makes progress");
    let far = avoid(me, dir, &[Vec3::new(0.0, 0.0, -5.0)], 1.2);
    assert!((far - dir).length() < 1e-5);
}

/// `cargo test -p co_ai --test nav_levels -- --ignored --nocapture route_report`: per-bot detour ratios (scenario design).
#[test]
#[ignore]
fn route_report() {
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    for id in [1u32, 8] {
        let (l, g) = grid_for(id);
        println!("L{id} player {:?}", l.player_spawn);
        for (bi, b) in l.bots.iter().enumerate() {
            let mut from = b.pos;
            for p in b.patrol.iter().chain(b.patrol.first()) {
                g.find_path(&mut sc, from, *p, &mut path);
                let len: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
                let straight = from.with_y(0.0).distance(p.with_y(0.0));
                println!("  bot{bi} {} {:?} -> {:?}: straight {straight:.1} path {len:.1} pts {} {:?}", b.role, from, p, path.len(), path.iter().map(|v| (v.x.round(), v.y.round(), v.z.round())).collect::<Vec<_>>());
                from = *p;
            }
        }
    }
}

#[test]
#[ignore]
fn detour_report() {
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    for (id, targets) in [(1u32, vec![Vec3::new(0.0, 0.0, 80.0), Vec3::new(0.0, 0.0, 60.0), Vec3::new(10.0, 0.0, 20.0)]), (8, vec![Vec3::new(0.0, 0.0, 50.0), Vec3::new(0.0, 0.0, 20.0), Vec3::new(10.0, 0.0, 0.0)])] {
        let (l, g) = grid_for(id);
        for t in &targets {
            for (bi, b) in l.bots.iter().enumerate() {
                let st = g.find_path(&mut sc, b.pos, *t, &mut path);
                let len: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
                let straight = b.pos.distance(*t);
                if len > straight * 1.15 && len < 90.0 {
                    println!("L{id} -> {t:?} bot{bi} {} {:?} {st:?} straight {straight:.1} path {len:.1} {:?}", b.role, b.pos, path.iter().map(|v| (v.x.round(), v.y.round(), v.z.round())).collect::<Vec<_>>());
                }
            }
        }
    }
}

/// Planner cost (debug-opt1 test profile): `-- --ignored --nocapture plan_bench`.
#[test]
#[ignore]
fn plan_bench() {
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    for id in 0..=10u32 {
        let (l, g) = grid_for(id);
        let t0 = std::time::Instant::now();
        let mut exp = 0;
        let mut worst = 0.0f64;
        for b in &l.bots {
            let t1 = std::time::Instant::now();
            g.find_path(&mut sc, b.pos, l.player_spawn, &mut path);
            worst = worst.max(t1.elapsed().as_secs_f64() * 1e6);
            exp += sc.expanded;
        }
        println!("L{id}: {} plans, mean {:.0} us, worst {worst:.0} us, mean expanded {}", l.bots.len(), t0.elapsed().as_secs_f64() * 1e6 / l.bots.len() as f64, exp / l.bots.len());
    }
}

/// Follow the planned path with the real mover (`NavGrid::move_body`, 2 m/s, 30 Hz):
/// every bot of every level actually ARRIVES at each patrol point and at the player
/// spawn (when a path exists), i.e. no waypoint leads into a corner the mover can't pass.
#[test]
fn bots_walk_their_paths_to_the_end() {
    use co_ai::nav::NavAgent;
    let mut sc = NavScratch::default();
    let mut stuck = Vec::new();
    let mut walks = 0;
    for id in 0..=10u32 {
        let (l, g) = grid_for(id);
        for (bi, b) in l.bots.iter().enumerate() {
            let mut goals: Vec<Vec3> = b.patrol.clone();
            goals.push(l.player_spawn);
            let mut pos = b.pos;
            let mut agent = NavAgent::default();
            for goal in goals {
                let st = agent.plan(&g, &mut sc, pos, goal);
                if st != PathStatus::Found {
                    continue;
                }
                walks += 1;
                let len: f32 = agent.path.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() + 1.0;
                let dt = 1.0 / 30.0;
                let mut t = 0.0;
                let mut arrived = false;
                while t < 3.0 * len / 2.0 + 5.0 {
                    if agent.needs_plan(pos, goal, g.version) {
                        agent.plan(&g, &mut sc, pos, goal);
                    }
                    let Some(w) = agent.waypoint(pos, dt) else {
                        arrived = true;
                        break;
                    };
                    let d = Vec3::new(w.x - pos.x, 0.0, w.z - pos.z);
                    let dist = d.length();
                    if dist > 1e-4 {
                        pos = g.move_body(pos, d / dist * (2.0 * dt).min(dist));
                    }
                    t += dt;
                }
                if !arrived || pos.with_y(0.0).distance(agent.path.last().copied().unwrap_or(goal).with_y(0.0)) > 0.8 {
                    stuck.push(format!("L{id} bot{bi} ({}) stuck at {pos:?} going to {goal:?} (next {:?})", b.role, agent.remaining().first()));
                    break;
                }
            }
        }
    }
    println!("walked {walks} paths, {} stuck", stuck.len());
    assert!(stuck.is_empty(), "{}", stuck.join("\n"));
}

/// The client's per-query time budget: an over-budget plan returns Partial (a usable path toward
/// the goal) instead of eating the frame.
#[test]
fn time_budget_turns_long_plans_into_partial_paths() {
    let l = co_world::maps::level(8).unwrap();
    let solids: Vec<Aabb> = l.solids.iter().map(|s| Aabb::new(s.center - s.size * 0.5, s.center + s.size * 0.5)).collect();
    let g = NavGrid::build_on(l.bounds.min, l.bounds.max, &solids, l.terrain(), NavParams { max_plan_us: 0.0, ..NavParams::default() });
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    let st = g.find_path(&mut sc, l.bots[11].pos, l.player_spawn, &mut path);
    assert_eq!(st, PathStatus::Partial);
    assert!(!path.is_empty() && sc.expanded <= 128, "stopped at the first check: {} expanded", sc.expanded);
}

/// Gate 6.0: a ramp made of a `HeightPatch` (no solid under it) is walked by bots like any floor, and a hole is not.
#[test]
fn bots_climb_a_height_patch_and_avoid_a_pit() {
    use co_core::{GroundHole, HeightPatch, MaterialId, Terrain};
    // Platform 2.4 m high; the ramp is the only way up (12 m long, 11 degrees). A pit lies between start and ramp foot.
    let solids = vec![Aabb::new(Vec3::new(-3.0, 0.0, -20.0), Vec3::new(3.0, 2.4, -12.0))];
    let ramp = HeightPatch::ramp([-2.0, -12.0], [2.0, 0.0], [2.4, 2.4, 0.0, 0.0], MaterialId::Dirt);
    let pit = GroundHole { min: [-6.0, 3.0], max: [4.0, 6.0], water_y: None };
    let (lo, hi) = (Vec3::new(-15.0, 0.0, -25.0), Vec3::new(15.0, 0.0, 15.0));
    let (from, to) = (Vec3::new(0.0, 0.0, 10.0), Vec3::new(0.0, 2.4, -16.0));
    let run = |t: Terrain| {
        let g = NavGrid::build_on(lo, hi, &solids, t, NavParams::default());
        let mut path = Vec::new();
        (g.find_path(&mut NavScratch::default(), from, to, &mut path), path, g)
    };
    assert_ne!(run(Terrain::default()).0, PathStatus::Found, "no way up without the ramp");
    let (st, path, g) = run(Terrain { holes: vec![pit], patches: vec![ramp.clone()] });
    assert_eq!(st, PathStatus::Found);
    // Walk it with the client's mover: feet on the ramp surface, never in the pit.
    let mut p = from;
    let mut on_ramp = 0;
    for w in &path {
        for _ in 0..2000 {
            let d = Vec3::new(w.x - p.x, 0.0, w.z - p.z);
            if d.length() < 0.05 {
                break;
            }
            p = g.move_body(p, d.normalize() * d.length().min(0.05));
            assert!(p.y > -0.01 && !pit.contains(p.x, p.z), "{p:?}");
            if let (Some(h), true) = (ramp.height(p.x, p.z), p.z > -11.9) {
                on_ramp += 1;
                assert!((p.y - h).abs() < 0.02, "{p:?} vs {h}");
            }
        }
    }
    assert!((p - to).length() < 0.6 && on_ramp > 150, "{p:?} {on_ramp}");
}
