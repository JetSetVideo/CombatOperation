//! F12 closure (behaviour side): bots idle on cover lines.
//! For every level: posts from `tactics::assign_posts` (spawn within 5 m, patrol stops within 3 m,
//! facing the player's entry) must be standable, reachable on foot from the spawn, and the share of
//! idle time spent within 1.5 m of cover must reach >= 60 % over all levels (authored points = V1
//! baseline, printed for the before/after pair).
use co_ai::nav::{NavGrid, NavParams, NavScratch, PathStatus};
use co_ai::tactics::{self, assign_posts, grid_stand, near_cover};
use co_ai::SolidList;
use co_core::{Aabb, Vec3};

/// Seconds a bot idles at a patrol stop on a cover post (bots.rs `POST_WAIT`), at a stop with no
/// cover in reach (`PASS_WAIT`), at every stop in V1 (`V1_WAIT`), and for static bots one cycle.
const POST_WAIT: f32 = tactics::POST_WAIT;
const PASS_WAIT: f32 = tactics::PASS_WAIT;
const V1_WAIT: f32 = 1.5;
const STATIC_IDLE: f32 = 12.0;

/// Waypoints (`goto`) of the authored mission run `crates/co_game/scenarios/mission_<id>_run.json`, if any.
fn route(id: u32) -> Vec<Vec3> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../co_game/scenarios/mission_{id}_run.json"));
    std::fs::read_to_string(path).map(|t| tactics::route_from_scenario(&t)).unwrap_or_default()
}

pub fn level_posts(id: u32) -> Option<(f32, f32, f32, f32, usize, usize, Vec<String>)> {
    let l = co_world::maps::level(id)?;
    let solids: Vec<Aabb> = l.solids.iter().map(|s| Aabb::new(s.center - s.size * 0.5, s.center + s.size * 0.5)).collect();
    let occ = SolidList(l.solids.iter().map(|s| (Aabb::new(s.center - s.size * 0.5, s.center + s.size * 0.5), s.material)).collect());
    let g = NavGrid::build_on(l.bounds.min, l.bounds.max, &solids, l.terrain(), NavParams::default());
    // Same rule as bots.rs: posts keep off the mission run route (the agent walks there).
    let rt = route(id);
    let stand = |p: Vec3| grid_stand(&g, p).filter(|q| tactics::route_dist(*q, &rt) >= tactics::ROUTE_CLEAR);
    let rsc = std::cell::RefCell::new((NavScratch::default(), Vec::new()));
    let reach = |a: Vec3, b: Vec3| {
        let mut r = rsc.borrow_mut();
        let (sc, path) = &mut *r;
        g.find_path(sc, a, b, path) == PathStatus::Found
    };
    let mut sc = NavScratch::default();
    let mut path = Vec::new();
    let (mut before_near, mut before_tot, mut after_near, mut after_tot) = (0.0, 0.0, 0.0, 0.0);
    let (mut posts, mut unreachable) = (0, 0);
    let mut protected = 0;
    let mut on_route = 0;
    let mut notes = Vec::new();
    for (bi, b) in l.bots.iter().enumerate() {
        let (home, stops) = assign_posts(b.pos, &b.patrol, l.player_spawn, tactics::HOME_R, tactics::STOP_R, &solids, &occ, &stand, &reach);
        if std::env::var("CO_AI_POST_LOG").is_ok_and(|v| v == format!("{id}")) {
            println!("L{id} bot{bi} spawn {:?} patrol {:?} -> home {:?} stops {:?}", b.pos, b.patrol, (home.pos, home.cover_dist, home.protected), stops.iter().map(|s| (s.pos, s.cover_dist, s.protected)).collect::<Vec<_>>());
        }
        protected += stops.iter().filter(|p| p.protected).count() + (b.patrol.len() < 2 && home.protected) as usize;
        // Moved posts must keep off the authored mission route (>= 1 m; the agent walks there).
        let moved: Vec<(Vec3, Vec3)> = if b.patrol.len() >= 2 { stops.iter().zip(&b.patrol).map(|(s, a)| (s.pos, *a)).collect() } else { vec![(home.pos, b.pos)] };
        for (p, a) in moved {
            if p.distance(a) > 0.3 && tactics::route_dist(p, &rt) < 1.0 {
                on_route += 1;
                notes.push(format!("L{id} bot{bi} post {p:?} is {:.2} m from the mission_{id}_run route", tactics::route_dist(p, &rt)));
            }
        }
        let mut check = |from: Vec3, to: Vec3, what: &str| {
            posts += 1;
            if from.distance(to) > 0.3 && g.find_path(&mut sc, from, to, &mut path) != PathStatus::Found {
                unreachable += 1;
                notes.push(format!("L{id} bot{bi} {what} {to:?} unreachable from {from:?}"));
            }
        };
        if b.patrol.len() >= 2 {
            for (i, s) in stops.iter().enumerate() {
                check(b.pos, s.pos, &format!("stop{i}"));
                before_tot += V1_WAIT;
                if near_cover(b.patrol[i], &solids) {
                    before_near += V1_WAIT;
                }
                if near_cover(s.pos, &solids) {
                    after_near += POST_WAIT;
                    after_tot += POST_WAIT;
                } else {
                    after_tot += PASS_WAIT;
                }
            }
        } else {
            check(b.pos, home.pos, "home");
            before_tot += STATIC_IDLE;
            after_tot += STATIC_IDLE;
            if near_cover(b.pos, &solids) {
                before_near += STATIC_IDLE;
            }
            if near_cover(home.pos, &solids) {
                after_near += STATIC_IDLE;
            }
        }
    }
    notes.push(format!("L{id} protected posts {protected}, moved posts on the mission route {on_route}"));
    Some((before_near, before_tot, after_near, after_tot, posts, unreachable, notes))
}

#[test]
fn bots_idle_on_cover_lines() {
    let (mut bn, mut bt, mut an, mut at, mut np, mut nu) = (0.0, 0.0, 0.0, 0.0, 0, 0);
    let mut report = String::new();
    let mut notes = Vec::new();
    for id in 0..=10u32 {
        let t0 = std::time::Instant::now();
        let Some((a, b, c, d, p, u, n)) = level_posts(id) else { continue };
        report.push_str(&format!(
            "L{id}: idle near cover before {:.0} % -> after {:.0} % ({p} posts, {u} unreachable, {:.0} ms)\n",
            100.0 * a / b.max(1e-3),
            100.0 * c / d.max(1e-3),
            t0.elapsed().as_secs_f64() * 1e3
        ));
        bn += a;
        bt += b;
        an += c;
        at += d;
        np += p;
        nu += u;
        notes.extend(n);
    }
    let before = 100.0 * bn / bt;
    let after = 100.0 * an / at;
    println!("{report}ALL: idle near cover before {before:.1} % -> after {after:.1} % ({np} posts, {nu} unreachable)\n{notes:#?}");
    assert!(after >= 60.0, "idle near cover {after:.1} % < 60 %");
    assert!(nu * 20 <= np, "too many unreachable posts {nu}/{np}");
    assert!(!notes.iter().any(|n| n.contains("from the mission_")), "posts on mission routes: {notes:#?}");
    let _ = tactics::COVER_NEAR;
}
