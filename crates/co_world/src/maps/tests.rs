//! Level validity tests: bounds, spawns not in solids, reachability on the walk grid,
//! budgets (solids, shadow casters), ids, links, interactive variety.
use super::*;
use crate::analysis::{WalkGrid, HEADROOM, STEP_UP};
use crate::def::*;
use co_core::Vec3;

fn inside_xz(b: &co_core::Aabb, p: Vec3) -> bool {
    p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z
}

/// A standing capsule at feet `p` overlaps a solid (ignoring steppable tops).
fn embedded(l: &LevelDef, p: Vec3) -> Option<String> {
    for s in &l.solids {
        let h = s.size * 0.5 + Vec3::new(0.2, 0.0, 0.2);
        let lo = s.center.y - s.size.y * 0.5;
        let hi = s.center.y + s.size.y * 0.5;
        if (p.x - s.center.x).abs() < h.x && (p.z - s.center.z).abs() < h.z && lo < p.y + HEADROOM && hi > p.y + STEP_UP {
            return Some(format!("{} {:?} at {:?} size {:?}", s.tag, s.material, s.center, s.size));
        }
    }
    None
}

fn all() -> Vec<LevelDef> {
    LEVEL_IDS.iter().map(|&i| level(i).unwrap_or_else(|| panic!("level {i} missing"))).collect()
}

#[test]
fn every_level_exists_and_ids_match() {
    for l in all() {
        assert!(l.mission_id <= 10);
        assert!(!l.name.is_empty());
    }
    assert!(level(13).is_none());
}

/// Wave 5 (CORE): the stub levels (11 lair, 12 range) load, carry their climate and are walkable spawn -> end.
#[test]
fn stub_levels_load_and_are_walkable() {
    for &id in &STUB_LEVEL_IDS {
        let l = level(id).unwrap_or_else(|| panic!("stub level {id} missing"));
        assert_eq!(l.mission_id, id);
        assert_eq!((l.ambient_c, l.altitude_hint), climate(id));
        assert!(embedded(&l, l.player_spawn).is_none(), "{}: spawn embedded", l.name);
        let g = WalkGrid::build(&l);
        let s = g.nearest(l.player_spawn).unwrap_or_else(|| panic!("{}: no node at spawn", l.name));
        let e = g.nearest(l.end_zone.center().with_y(l.end_zone.min.y)).unwrap_or_else(|| panic!("{}: no node at end", l.name));
        assert!(g.flood(s)[e as usize], "{}: end unreachable", l.name);
    }
    assert_eq!(all_level_ids().len(), LEVEL_IDS.len() + STUB_LEVEL_IDS.len());
}

/// Wave 5 (CORE): ambient temperature is sensible per biome on every full level.
#[test]
fn climate_is_sensible_per_biome() {
    assert!(climate(1).0 < 0.0, "alpine winter night is below freezing");
    assert!(climate(10).0 > climate(5).0 + 20.0, "hot rooftops vs Berlin fog");
    for l in all() {
        assert!((-40.0..=50.0).contains(&l.ambient_c), "{}: {} C", l.name, l.ambient_c);
    }
}

/// Wave 5 (CORE): a pre-wave-5 level JSON (no ambient_c / altitude_hint / phys_props / entrances) still loads.
#[test]
fn pre_wave5_level_json_loads_with_defaults() {
    let mut l = level(0).unwrap();
    l.ambient_c = default_ambient_c();
    l.altitude_hint = 0.0;
    let mut j: serde_json::Value = serde_json::to_value(&l).unwrap();
    for k in ["ambient_c", "altitude_hint", "phys_props", "entrances"] {
        j.as_object_mut().unwrap().remove(k);
    }
    let back: LevelDef = serde_json::from_value(j).unwrap();
    assert_eq!(back, l);
}

#[test]
fn zones_objectives_spawns_inside_bounds() {
    for l in all() {
        let b = &l.bounds;
        assert!(inside_xz(b, l.player_spawn), "{} spawn out", l.name);
        assert!(l.start_zone.contains(l.player_spawn + Vec3::Y * 0.1), "{} spawn not in start zone", l.name);
        assert!(inside_xz(b, l.start_zone.center()) && inside_xz(b, l.end_zone.center()), "{} zones out", l.name);
        for o in &l.objectives {
            assert!(inside_xz(b, o.pos), "{} objective {} out", l.name, o.id);
        }
        for bot in &l.bots {
            assert!(inside_xz(b, bot.pos), "{} bot out {:?}", l.name, bot.pos);
            for p in &bot.patrol {
                assert!(inside_xz(b, *p), "{} patrol out {:?}", l.name, p);
            }
        }
    }
}

#[test]
fn spawns_and_patrols_not_inside_solids() {
    for l in all() {
        if let Some(s) = embedded(&l, l.player_spawn) {
            panic!("{}: player spawn inside {s}", l.name);
        }
        for b in &l.bots {
            for p in std::iter::once(&b.pos).chain(b.patrol.iter()) {
                if let Some(s) = embedded(&l, *p) {
                    panic!("{}: bot point {:?} inside {s}", l.name, p);
                }
            }
        }
    }
}

#[test]
fn end_objectives_and_bots_reachable_on_walk_grid() {
    for l in all() {
        let g = WalkGrid::build(&l);
        let s = g.nearest(l.player_spawn).unwrap_or_else(|| panic!("{}: no node at spawn", l.name));
        let reach = g.flood(s);
        let e = g.nearest(l.end_zone.center().with_y(l.end_zone.min.y)).unwrap_or_else(|| panic!("{}: no node at end", l.name));
        assert!(reach[e as usize], "{}: end unreachable from start", l.name);
        for o in &l.objectives {
            let n = g.nearest(o.pos).unwrap_or_else(|| panic!("{}: no node at objective {} {:?}", l.name, o.id, o.pos));
            assert!(reach[n as usize], "{}: objective {} {:?} unreachable", l.name, o.id, o.pos);
        }
        for b in &l.bots {
            let n = g.nearest(b.pos).unwrap_or_else(|| panic!("{}: no node at bot {:?}", l.name, b.pos));
            assert!((g.pos(n).y - b.pos.y).abs() < 0.6, "{}: bot {:?} not standing on a surface (node y {})", l.name, b.pos, g.pos(n).y);
        }
    }
}

#[test]
fn budgets_and_counts() {
    for l in all() {
        let size = l.bounds.max - l.bounds.min;
        assert!(l.solids.len() <= 400, "{}: {} solids", l.name, l.solids.len());
        assert!(l.lights.iter().filter(|x| x.shadows).count() <= 3, "{}: too many shadow casters", l.name);
        if l.mission_id == 0 {
            continue;
        }
        assert!((80.0..=200.0).contains(&size.x) && (80.0..=200.0).contains(&size.z), "{}: size {:?}", l.name, size);
        assert!((3..=5).contains(&l.objectives.len()), "{}: {} objectives", l.name, l.objectives.len());
        assert!((6..=14).contains(&l.bots.len()), "{}: {} bots", l.name, l.bots.len());
        assert!(l.bots.iter().filter(|b| !b.patrol.is_empty()).count() >= 3, "{}: needs patrols", l.name);
    }
}

#[test]
fn ids_unique_and_links_valid() {
    for l in all() {
        let ids: Vec<u32> = l.interactives.iter().map(|i| i.id).collect();
        let mut d = ids.clone();
        d.sort();
        d.dedup();
        assert_eq!(d.len(), ids.len(), "{}: duplicate interactive ids", l.name);
        for i in &l.interactives {
            for k in &i.links {
                assert!(ids.contains(k), "{}: {} links to missing {}", l.name, i.id, k);
            }
        }
        for li in &l.lights {
            if let Some(p) = li.powered_by {
                assert!(ids.contains(&p), "{}: light powered by missing {}", l.name, p);
            }
        }
        let mut o: Vec<u32> = l.objectives.iter().map(|o| o.id).collect();
        assert!(o.iter().all(|&id| id / 10 == l.mission_id), "{}: objective ids must be mission*10+k", l.name);
        o.sort();
        o.dedup();
        assert_eq!(o.len(), l.objectives.len());
    }
}

#[test]
fn interactive_variety_per_level() {
    use InteractiveKind::*;
    for l in all() {
        if l.mission_id == 0 {
            continue;
        }
        let has = |k: InteractiveKind| l.interactives.iter().any(|i| i.kind == k);
        for k in [Door, Window, Lamp, LightSwitch, Generator, ElectricCable, ExplosiveBarrel, Alarm] {
            assert!(has(k), "{}: missing {:?}", l.name, k);
        }
        let extra = [Water, Ladder, Curtain, Radio, Document, Safe, Vehicle, GasCanister, Zipline].iter().filter(|k| has(**k)).count();
        assert!(extra >= 2, "{}: only {extra} extra interactive kinds", l.name);
    }
}

#[test]
fn palettes_follow_eras_and_canon_sky() {
    let mut seen = vec![];
    for l in all() {
        if l.mission_id == 0 {
            continue;
        }
        let c = CANON.iter().find(|c| c.0 == l.mission_id).unwrap();
        if c.6 == TimeOfDay::Night {
            assert!(l.sun_lux < 10.0, "{}: night sun {}", l.name, l.sun_lux);
            assert!(l.lights.len() >= 4, "{}: night needs lamps", l.name);
        } else {
            assert!(l.sun_lux > 500.0, "{}", l.name);
        }
        if c.7 == Weather::Fog {
            assert!(l.fog_end < 80.0);
        }
        seen.push(l.accents);
    }
    seen.dedup();
    assert!(seen.len() >= 6);
}

#[test]
fn missions_specs_match_placed_objectives() {
    // cross-lane contract: every MISSIONS spec id is placed by MAPS with the same kind
    for l in all() {
        let specs = crate::missions::objective_specs(l.mission_id);
        for s in &specs {
            let o = l.objectives.iter().find(|o| o.id == s.id).unwrap_or_else(|| panic!("{}: spec {} not placed", l.name, s.id));
            assert_eq!(o.kind, s.kind, "{}: objective {} kind", l.name, s.id);
        }
        // level 0's Eliminate target is the tower sniper (MISSIONS falls back to the bot nearest the objective)
        if l.mission_id != 0 && l.objectives.iter().any(|o| o.kind == ObjectiveKind::Eliminate) {
            assert_eq!(l.bots.iter().filter(|b| b.role == "officer").count(), 1, "{}: exactly one officer", l.name);
        }
    }
}

#[test]
fn patrol_legs_are_straight_walkable() {
    // bots walk patrol legs (spawn -> p0 -> p1 ... -> spawn) in straight lines: no solid may block them
    let mut bad = vec![];
    for l in all() {
        for (i, b) in l.bots.iter().enumerate() {
            if b.patrol.is_empty() {
                continue;
            }
            let mut pts = vec![b.pos];
            pts.extend(b.patrol.iter().copied());
            pts.push(b.pos);
            for w in pts.windows(2) {
                let n = ((w[1] - w[0]).length() / 0.25).ceil().max(1.0) as usize;
                for k in 0..=n {
                    let p = w[0].lerp(w[1], k as f32 / n as f32);
                    if let Some(s) = embedded(&l, p) {
                        bad.push(format!("{} bot {i} leg {:?}->{:?} blocked at {:?} by {s}", l.name, w[0], w[1], p));
                        break;
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
