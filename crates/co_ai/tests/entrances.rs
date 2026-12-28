//! D5 closure (TACTICS4): every authored entrance (`co_world::missions::entrances` merged with the level's own
//! `LevelDef::entrances`) fits its level: walkable end points, clear rope / drop column / exit path, a parked van
//! that does not overlap a wall, a wall behind lift doors; cues point at real objectives; used "elegantly" (a handful
//! of missions, at most 2 per mission, several kinds, squads end off the scripted mission route).
//!
//! Placement helper: `T4_FIND=<mission>,<kind>,<x>,<y>,<z>,<r> cargo test -p co_ai --test entrances -- --ignored --nocapture`
//! prints the 12 nearest valid anchors/yaws (kind = rappel|door|van|lift|chute).
use co_ai::entrance::{self, Kind};
use co_ai::nav::{NavGrid, NavParams};
use co_ai::tactics;
use co_core::{Aabb, Vec3};
use co_world::{EntranceCue, EntranceKind, InteractiveKind};

fn kind_of(k: EntranceKind) -> Kind {
    match k {
        EntranceKind::Rappel => Kind::Rappel,
        EntranceKind::DoorBreach => Kind::DoorBreach,
        EntranceKind::Van => Kind::Van,
        EntranceKind::Lift => Kind::Lift,
        EntranceKind::Parachute => Kind::Parachute,
    }
}

fn route(id: u32) -> Vec<Vec3> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../co_game/scenarios/mission_{id}_run.json"));
    std::fs::read_to_string(path).map(|t| tactics::route_from_scenario(&t)).unwrap_or_default()
}

fn world(id: u32) -> Option<(co_world::LevelDef, Vec<Aabb>, NavGrid)> {
    let l = co_world::maps::level(id)?;
    let solids: Vec<Aabb> = l.solids.iter().map(|s| Aabb::new(s.center - s.size * 0.5, s.center + s.size * 0.5)).collect();
    let g = NavGrid::build_on(l.bounds.min, l.bounds.max, &solids, l.terrain(), NavParams::default());
    Some((l, solids, g))
}

#[test]
fn authored_entrances_fit_their_levels() {
    let mut missions_used = 0;
    let mut kinds = std::collections::HashSet::new();
    let mut fails = Vec::new();
    for id in co_world::maps::all_level_ids() {
        let Some((l, solids, g)) = world(id) else { continue };
        let list = co_world::missions::entrances_for(&l);
        if list.is_empty() {
            continue;
        }
        missions_used += 1;
        let cap = if id == co_world::FINALE_MISSION_ID { 5 } else { 2 };
        assert!(list.len() <= cap, "L{id}: {} entrances is spam (max {cap})", list.len());
        let rt = route(id);
        let mut ids = std::collections::HashSet::new();
        for (ei, e) in list.iter().enumerate() {
            assert!(ids.insert(e.id), "L{id}: duplicate entrance id {}", e.id);
            let k = kind_of(e.kind);
            kinds.insert(k);
            let squad = entrance::squad(&e.roles);
            assert!((1..=entrance::MAX_SQUAD).contains(&squad.len()));
            if let EntranceCue::Objective(o) = e.cue {
                assert!(l.objectives.iter().any(|x| x.id == o) || co_world::missions::objective_spec(id, o).is_some(), "L{id}: entrance {} cues on unknown objective {o}", e.id);
            }
            match entrance::validate(k, e.pos, e.yaw, squad.len(), &solids, &g) {
                Ok(ground) => {
                    for s in 0..squad.len() {
                        let end = entrance::step(k, e.pos, e.yaw, ground, s, 120.0).pos;
                        let d = tactics::route_dist(end, &rt);
                        if !rt.is_empty() && d < 1.2 {
                            fails.push(format!("L{id} entrance#{ei} {:?} slot {s} ends {d:.2} m from the mission_{id}_run route at {end:?}", e.kind));
                        }
                        println!("L{id} entrance {} {:?} slot {s}: ground {ground:.2} end {end:?} route {d:.1} m", e.id, e.kind);
                    }
                    if k == Kind::DoorBreach {
                        assert!(
                            l.interactives.iter().any(|i| i.kind == InteractiveKind::Door && i.center.with_y(0.0).distance(e.pos.with_y(0.0)) < 1.0),
                            "L{id}: door breach {} is not at a door",
                            e.id
                        );
                    }
                }
                // Stub levels (11, 12) are still being built by SETS5: report, the runtime check disables a bad one.
                Err(why) if co_world::maps::STUB_LEVEL_IDS.contains(&id) => println!("WARN L{id} entrance {} {:?}: {why} (stub level)", e.id, e.kind),
                Err(why) => fails.push(format!("L{id} entrance {} {:?} at {:?} yaw {:.2}: {why}", e.id, e.kind, e.pos, e.yaw)),
            }
        }
    }
    assert!(fails.is_empty(), "{fails:#?}");
    assert!(missions_used >= 4, "entrances used in {missions_used} missions (want >= 4)");
    assert!(kinds.len() >= 4, "only {} entrance kinds used", kinds.len());
}

#[test]
#[ignore]
fn t4_find() {
    let Ok(spec) = std::env::var("T4_FIND") else { return };
    let v: Vec<&str> = spec.split(',').collect();
    let id: u32 = v[0].parse().unwrap();
    let kind = match v[1] {
        "rappel" => Kind::Rappel,
        "door" => Kind::DoorBreach,
        "van" => Kind::Van,
        "lift" => Kind::Lift,
        _ => Kind::Parachute,
    };
    let c = Vec3::new(v[2].parse().unwrap(), v[3].parse().unwrap(), v[4].parse().unwrap());
    let r: f32 = v[5].parse().unwrap();
    let (l, solids, g) = world(id).unwrap();
    let rt = route(id);
    let yaws: Vec<f32> = (0..8).map(|i| i as f32 * std::f32::consts::FRAC_PI_4 - std::f32::consts::PI).collect();
    let mut cands: Vec<(Vec3, f32)> = Vec::new();
    match kind {
        Kind::Rappel => {
            for s in &solids {
                let sz = s.max - s.min;
                if sz.x < 2.0 || sz.z < 2.0 || s.max.y < 2.5 {
                    continue;
                }
                let top = s.max.y;
                let mut x = s.min.x + 0.5;
                while x < s.max.x - 0.5 {
                    cands.push((Vec3::new(x, top, s.min.z), 0.0)); // forward -Z
                    cands.push((Vec3::new(x, top, s.max.z), std::f32::consts::PI)); // forward +Z
                    x += 1.0;
                }
                let mut z = s.min.z + 0.5;
                while z < s.max.z - 0.5 {
                    cands.push((Vec3::new(s.min.x, top, z), std::f32::consts::FRAC_PI_2)); // forward -X
                    cands.push((Vec3::new(s.max.x, top, z), -std::f32::consts::FRAC_PI_2)); // forward +X
                    z += 1.0;
                }
            }
        }
        Kind::DoorBreach => {
            for i in l.interactives.iter().filter(|i| i.kind == InteractiveKind::Door) {
                let p = Vec3::new(i.center.x, i.center.y - i.size.y * 0.5, i.center.z);
                for y in &yaws {
                    cands.push((p, *y));
                }
            }
        }
        _ => {
            let mut x = c.x - r;
            while x <= c.x + r {
                let mut z = c.z - r;
                while z <= c.z + r {
                    let y = g.ground_at(x, z, c.y + 0.6);
                    for yw in &yaws {
                        cands.push((Vec3::new(x, y, z), *yw));
                    }
                    z += 1.0;
                }
                x += 1.0;
            }
        }
    }
    let mut ok: Vec<(f32, Vec3, f32, f32, f32)> = cands
        .into_iter()
        .filter(|(p, _)| p.with_y(0.0).distance(c.with_y(0.0)) <= r && (p.y - c.y).abs() < 8.0)
        .filter_map(|(p, y)| {
            let gr = entrance::validate(kind, p, y, 3, &solids, &g).ok()?;
            let rd = (0..3).map(|s| tactics::route_dist(entrance::step(kind, p, y, gr, s, 120.0).pos, &rt)).fold(f32::MAX, f32::min);
            (rd >= 1.5).then_some((p.distance(c), p, y, gr, rd))
        })
        .collect();
    ok.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (d, p, y, gr, rd) in ok.iter().take(12) {
        println!("FIND {kind:?} d {d:.1} anchor ({:.2}, {:.2}, {:.2}) yaw {y:.3} ground {gr:.2} route {rd:.1}", p.x, p.y, p.z);
    }
    println!("FIND total {}", ok.len());
}
