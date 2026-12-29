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

/// Levels held to the full-level rules: `LEVEL_IDS` plus the levels SETS5 finished while `maps::STUB_LEVEL_IDS`
/// (CORE's mod.rs) still lists them (11 = the lair, a full mission since wave 5b; 12 = the range has no bots).
pub(crate) const FULL_IDS: [u32; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, crate::def::FINALE_MISSION_ID];

fn all() -> Vec<LevelDef> {
    FULL_IDS.iter().map(|&i| level(i).unwrap_or_else(|| panic!("level {i} missing"))).collect()
}

#[test]
fn every_level_exists_and_ids_match() {
    for l in all() {
        assert!(l.mission_id <= crate::def::FINALE_MISSION_ID);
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
        // SETS5 overrides altitude_hint per level (built relief target); the climate's temperature stays the seed.
        assert_eq!(l.ambient_c, climate(id).0);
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
    l.phys_props.clear();
    l.entrances.clear();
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
        // wave 5 (SETS5): +40 for the D1 altitude pieces (stairs are one solid per step); perf: docs/wave5/SETS5-HANDOFF.md
        assert!(l.solids.len() <= 440, "{}: {} solids", l.name, l.solids.len());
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
        // level 11's Eliminate target is GOLIATH (robot.rs spawns it on the boss spot), not an officer bot
        if l.mission_id != 0 && l.mission_id != crate::def::FINALE_MISSION_ID && l.objectives.iter().any(|o| o.kind == ObjectiveKind::Eliminate) {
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

// ---------------------------------------------------------------- SETS5 (wave 5b)

/// Highest walkable node reachable from the spawn on the walk grid (D1 relief number).
fn reach_height(l: &LevelDef) -> f32 {
    let g = WalkGrid::build(l);
    let Some(s) = g.nearest(l.player_spawn) else { return 0.0 };
    let r = g.flood(s);
    (0..r.len()).filter(|&i| r[i]).map(|i| g.pos(i as u32).y).fold(0.0, f32::max)
}

/// `cargo test -p co_world sets5_stats -- --nocapture` prints per-level budgets + relief.
#[test]
fn sets5_stats() {
    for id in all_level_ids() {
        let l = level(id).unwrap();
        println!(
            "L{id:>2} {:<28} solids {:>3} props {:>4} phys {:>2} ent {} lights {:>2} bots {:>2} reach_h {:>5.1} hint {:>4.1} ambient {:>5.1}",
            l.name,
            l.solids.len(),
            l.props.len(),
            l.phys_props.len(),
            l.entrances.len(),
            l.lights.len(),
            l.bots.len(),
            reach_height(&l),
            l.altitude_hint,
            l.ambient_c
        );
    }
}

/// Mission-run goto waypoints (spawn first) of `scenarios/mission_<id>_run.json`, empty when absent.
pub(crate) fn run_route(id: u32) -> Vec<Vec3> {
    let p = format!("{}/../co_game/scenarios/mission_{id}_run.json", env!("CARGO_MANIFEST_DIR"));
    let Ok(txt) = std::fs::read_to_string(&p) else { return vec![] };
    let j: serde_json::Value = serde_json::from_str(&txt).unwrap();
    let mut pts = vec![level(id).unwrap().player_spawn];
    for k in j["keys"].as_array().unwrap() {
        if let Some(g) = k.get("goto").and_then(|g| g.as_array()) {
            let f = |i: usize| g[i].as_f64().unwrap() as f32;
            let q = Vec3::new(f(0), f(1), f(2));
            if pts.last() != Some(&q) {
                pts.push(q);
            }
        }
    }
    pts
}

/// Debug aid: `SETS5_MAP=<dir> cargo test -p co_world sets5_map_pngs` writes a top view per level (4 px/m, north up):
/// height colours (dark = unreachable), 10 m grid (origin lines brighter), route magenta, patrols orange,
/// bots black, phys props red, entrances cyan.
#[test]
fn sets5_map_pngs() {
    use crate::analysis::{ramp, Img};
    let Ok(dir) = std::env::var("SETS5_MAP") else { return };
    let only: Option<u32> = std::env::var("SETS5_MAP_ID").ok().and_then(|s| s.parse().ok());
    std::fs::create_dir_all(&dir).unwrap();
    for id in all_level_ids() {
        if only.is_some_and(|o| o != id) {
            continue;
        }
        let l = level(id).unwrap();
        let g = WalkGrid::build(&l);
        let reach = g.flood(g.nearest(l.player_spawn).unwrap());
        const PX: f32 = 4.0;
        let (w, h) = (((l.bounds.max.x - l.bounds.min.x) * PX) as usize, ((l.bounds.max.z - l.bounds.min.z) * PX) as usize);
        let mut img = Img::new(w, h);
        let to = |p: Vec3| (((p.x - l.bounds.min.x) * PX) as i64, ((p.z - l.bounds.min.z) * PX) as i64);
        let hmax = g.top.iter().copied().fold(1.0f32, f32::max);
        for cz in 0..g.nz {
            for cx in 0..g.nx {
                let c = cz * g.nx + cx;
                let mut col = ramp(g.top[c] / hmax);
                if !g.cell_nodes[c].iter().any(|&n| reach[n as usize]) {
                    col = [col[0] / 3, col[1] / 3, col[2] / 3];
                }
                let k = (crate::analysis::CELL * PX) as i64;
                img.rect(cx as i64 * k, cz as i64 * k, cx as i64 * k + k - 1, cz as i64 * k + k - 1, col, true);
            }
        }
        let mut gx = (l.bounds.min.x / 10.0).ceil() * 10.0;
        while gx < l.bounds.max.x {
            let (x, _) = to(Vec3::new(gx, 0.0, 0.0));
            let c = if gx == 0.0 { [255, 255, 255] } else { [110, 110, 110] };
            for y in (0..h as i64).step_by(2) {
                img.set(x, y, c);
            }
            gx += 10.0;
        }
        let mut gz = (l.bounds.min.z / 10.0).ceil() * 10.0;
        while gz < l.bounds.max.z {
            let (_, y) = to(Vec3::new(0.0, 0.0, gz));
            let c = if gz == 0.0 { [255, 255, 255] } else { [110, 110, 110] };
            for x in (0..w as i64).step_by(2) {
                img.set(x, y, c);
            }
            gz += 10.0;
        }
        let line = |img: &mut Img, a: Vec3, b: Vec3, c: [u8; 3]| {
            let n = ((b - a).length() * PX * 2.0).ceil().max(1.0) as usize;
            for k in 0..=n {
                let (x, y) = to(a.lerp(b, k as f32 / n as f32));
                img.rect(x, y, x + 1, y + 1, c, true);
            }
        };
        for b in &l.bots {
            let mut pts = vec![b.pos];
            pts.extend(b.patrol.iter().copied());
            for wv in pts.windows(2) {
                line(&mut img, wv[0], wv[1], [255, 140, 0]);
            }
        }
        for wv in run_route(id).windows(2) {
            line(&mut img, wv[0], wv[1], [255, 0, 255]);
        }
        for b in &l.bots {
            let (x, y) = to(b.pos);
            img.rect(x - 3, y - 3, x + 3, y + 3, [0, 0, 0], true);
        }
        for p in &l.phys_props {
            let (x, y) = to(p.pos);
            img.rect(x - 2, y - 2, x + 2, y + 2, [255, 0, 0], true);
        }
        for e in &l.entrances {
            let (x, y) = to(e.pos);
            img.rect(x - 4, y - 4, x + 4, y + 4, [0, 255, 255], false);
        }
        let (x, y) = to(l.player_spawn);
        img.rect(x - 4, y - 4, x + 4, y + 4, [40, 255, 60], false);
        let (x, y) = to(l.end_zone.center());
        img.rect(x - 4, y - 4, x + 4, y + 4, [255, 40, 40], false);
        img.write_png(&std::path::Path::new(&dir).join(format!("L{id:02}.png"))).unwrap();
    }
}

/// Distance in XZ from p to segment a-b.
fn seg_dist_xz(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (p, a, b) = (p.with_y(0.0), a.with_y(0.0), b.with_y(0.0));
    let ab = b - a;
    let t = if ab.length_squared() < 1e-6 { 0.0 } else { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) };
    (a + ab * t - p).length()
}

/// Wave 5 placements (SETS5): every PhysPropDef stands on a surface (ground or a solid top), is not embedded in a
/// solid, keeps >= 0.9 m (plus its half size) off bot patrol legs and mission-run legs on its floor and 2 m off the
/// spawn; window panes sit in a wall gap (no solid overlaps the pane). Entrances are inside the bounds.
#[test]
fn sets5_phys_props_and_entrances_are_placed_sanely() {
    let mut bad = vec![];
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let route = run_route(id);
        for (i, p) in l.phys_props.iter().enumerate() {
            let s = p.size_or_default();
            let half = s.x.max(s.z) * 0.5;
            let tag = format!("L{id} phys {i} {:?} {:?} '{}'", p.kind, p.pos, p.tag);
            if !inside_xz(&l.bounds, p.pos) {
                bad.push(format!("{tag}: out of bounds"));
            }
            // footprint overlap with solids (shrunk 2 cm), between the base and the top
            let r = if p.kind == PropKind::WindowGlass { Vec3::new(s.x * 0.5 - 0.05, 0.0, 0.005) } else { Vec3::new(half - 0.02, 0.0, half - 0.02) };
            let (rx, rz) = if p.kind == PropKind::WindowGlass && (p.yaw - std::f32::consts::FRAC_PI_2).abs() < 0.1 { (r.z, r.x) } else { (r.x, r.z) };
            for so in &l.solids {
                if so.material == co_core::MaterialId::Glass {
                    continue;
                }
                let lo = so.center.y - so.size.y * 0.5;
                let hi = so.center.y + so.size.y * 0.5;
                let ox = (p.pos.x - so.center.x).abs() < so.size.x * 0.5 + rx;
                let oz = (p.pos.z - so.center.z).abs() < so.size.z * 0.5 + rz;
                if ox && oz && hi > p.pos.y + 0.05 && lo < p.pos.y + s.y - 0.05 {
                    bad.push(format!("{tag}: embedded in {} at {:?}", so.tag, so.center));
                }
            }
            if p.kind == PropKind::WindowGlass {
                continue;
            }
            // support: ground or a solid top within 5 cm under the centre
            let on_solid = l.solids.iter().any(|so| {
                let hi = so.center.y + so.size.y * 0.5;
                (p.pos.x - so.center.x).abs() < so.size.x * 0.5 && (p.pos.z - so.center.z).abs() < so.size.z * 0.5 && (hi - p.pos.y).abs() < 0.05
            });
            if !(p.pos.y.abs() < 0.05 || on_solid) {
                bad.push(format!("{tag}: floating (no surface at y {})", p.pos.y));
            }
            if (p.pos - l.player_spawn).with_y(0.0).length() < 2.0 + half {
                bad.push(format!("{tag}: on the spawn"));
            }
            let mut legs: Vec<(Vec3, Vec3)> = route.windows(2).map(|w| (w[0], w[1])).collect();
            for b in &l.bots {
                if !b.patrol.is_empty() {
                    let mut pts = vec![b.pos];
                    pts.extend(b.patrol.iter().copied());
                    pts.push(b.pos);
                    legs.extend(pts.windows(2).map(|w| (w[0], w[1])));
                }
            }
            for (a, b) in legs {
                let same_floor = (a.y - p.pos.y).abs() < 1.0 || (b.y - p.pos.y).abs() < 1.0;
                if same_floor && seg_dist_xz(p.pos, a, b) < 0.9 + half {
                    bad.push(format!("{tag}: {:.2} m from leg {a:?}->{b:?}", seg_dist_xz(p.pos, a, b)));
                }
            }
        }
        for e in &l.entrances {
            if !inside_xz(&l.bounds, e.pos) {
                bad.push(format!("L{id} entrance {} out of bounds", e.id));
            }
            assert_eq!(e.id / 100, id, "entrance ids are mission*100+n");
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// D7: the lair is a full mission with real altitude: a basement (control room under the yard), the yard, the dish
/// plateau and Voss's tower reachable; 5 entrance kinds; all four PropKinds placed; the boss spot on the arena floor.
#[test]
fn sets5_lair_d7() {
    let l = level(crate::def::FINALE_MISSION_ID).unwrap();
    let g = WalkGrid::build(&l);
    let reach = g.flood(g.nearest(l.player_spawn).unwrap());
    let reached = |p: Vec3| g.nearest(p).is_some_and(|n| reach[n as usize] && (g.pos(n).y - p.y).abs() < 0.3);
    for (what, p) in [
        ("basement archive", Vec3::new(-17.5, 0.0, -8.0)),
        ("yard", Vec3::new(0.0, 2.4, 20.0)),
        ("mezzanine", Vec3::new(-24.0, 5.0, 28.0)),
        ("bunker roof", Vec3::new(-15.0, 5.4, -6.0)),
        ("dish plateau", Vec3::new(30.0, 4.8, 8.0)),
        ("tower top", Vec3::new(32.0, 9.6, -56.0)),
        ("arena floor", Vec3::new(0.0, 0.0, -32.0)),
        ("end dock", Vec3::new(0.0, 0.0, -66.0)),
    ] {
        assert!(reached(p), "lair: {what} {p:?} not reachable on its floor");
    }
    let h = reach_height(&l);
    println!("lair: solids {} props {} phys {} entrances {} reach_h {h:.1}", l.solids.len(), l.props.len(), l.phys_props.len(), l.entrances.len());
    assert!(h >= 9.0 && h >= l.altitude_hint * 0.95);
    let kinds: std::collections::BTreeSet<_> = l.entrances.iter().map(|e| format!("{:?}", e.kind)).collect();
    assert_eq!(kinds.len(), 5, "{kinds:?}");
    for k in PropKind::ALL {
        assert!(l.phys_props.iter().any(|p| p.kind == k), "lair lacks {k:?}");
    }
    assert!(l.props.iter().any(|p| p.tag.contains("boss_spot")));
    assert!((l.ambient_c - 2.0).abs() < 0.01, "R4: 2 C");
    assert!((150..=1100).contains(&l.props.len()), "props {}", l.props.len());
}

/// Debug aid: `SETS5_FREE="<id> <w> <d> <clear>"` lists free ground rectangles w x d (no solid, walk-grid top 0, inside
/// the bounds by 3 m) whose edge keeps `clear` m off every route/patrol leg, bot, objective, interactive, zone and other
/// free pick; best-first by distance from the map centre (edges first). Plans D1 hills / towers.
#[test]
fn sets5_free_rects() {
    let Ok(q) = std::env::var("SETS5_FREE") else { return };
    let n: Vec<f32> = q.split_whitespace().map(|t| t.parse().unwrap()).collect();
    let (id, w, d, clear) = (n[0] as u32, n[1], n[2], n[3]);
    let l = level(id).unwrap();
    let mut legs: Vec<(Vec3, Vec3)> = run_route(id).windows(2).map(|p| (p[0], p[1])).collect();
    for b in &l.bots {
        let mut pts = vec![b.pos];
        pts.extend(b.patrol.iter().copied());
        pts.push(b.pos);
        legs.extend(pts.windows(2).map(|p| (p[0], p[1])));
    }
    let mut pts: Vec<Vec3> = l.objectives.iter().map(|o| o.pos).chain(l.interactives.iter().map(|i| i.center)).collect();
    pts.push(l.start_zone.center());
    pts.push(l.end_zone.center());
    let b = l.bounds;
    let wg = WalkGrid::build(&l);
    let wr = wg.flood(wg.nearest(l.player_spawn).unwrap());
    let mut out: Vec<(f32, f32, f32)> = vec![];
    let mut x = b.min.x + 3.0 + w * 0.5;
    while x < b.max.x - 3.0 - w * 0.5 {
        let mut z = b.min.z + 3.0 + d * 0.5;
        while z < b.max.z - 3.0 - d * 0.5 {
            let c = Vec3::new(x, 0.0, z);
            let (hx, hz) = (w * 0.5 + clear, d * 0.5 + clear);
            let near = |p: Vec3| (p.x - x).abs() < hx && (p.z - z).abs() < hz;
            let blocked = l.solids.iter().any(|s| (s.center.x - x).abs() < w * 0.5 + s.size.x * 0.5 + 0.5 && (s.center.z - z).abs() < d * 0.5 + s.size.z * 0.5 + 0.5)
                || pts.iter().any(|p| near(*p))
                || legs.iter().any(|(a, bb)| {
                    let n = ((*bb - *a).length() / 0.5).ceil().max(1.0) as usize;
                    (0..=n).any(|k| near(a.lerp(*bb, k as f32 / n as f32)))
                })
                || out.iter().any(|&(ox, oz, _)| (ox - x).abs() < w + clear && (oz - z).abs() < d + clear);
            let wet = l.interactives.iter().any(|i| i.kind == InteractiveKind::Water && (i.center.x - x).abs() < i.size.x * 0.5 + w * 0.5 + 1.0 && (i.center.z - z).abs() < i.size.z * 0.5 + d * 0.5 + 1.0);
            // optional 5th value: only spots whose edge is within `hug` m of a >= 1 m tall solid (props beside cover)
            let hugs = n.len() < 5
                || l.solids.iter().any(|s| {
                    let gx = ((s.center.x - x).abs() - s.size.x * 0.5 - w * 0.5).max(0.0);
                    let gz = ((s.center.z - z).abs() - s.size.z * 0.5 - d * 0.5).max(0.0);
                    s.size.y >= 1.0 && s.center.y - s.size.y * 0.5 < 0.2 && gx.max(gz) <= n[4]
                });
            let dry_reach = {
                let (g, r) = (&wg, &wr);
                g.nearest(c).is_some_and(|nn| r[nn as usize] && g.pos(nn).y.abs() < 0.2 && (g.pos(nn) - c).with_y(0.0).length() < 1.0)
            };
            if !blocked && !wet && hugs && dry_reach {
                out.push((x, z, if n.len() < 5 { c.length() } else { crate::maps::kit_b::h01((x * 13.0 + z * 7.0 + 1000.0) as u32) }));
            }
            z += 2.0;
        }
        x += 2.0;
    }
    out.sort_by(|a, b| b.2.total_cmp(&a.2));
    for (x, z, r) in out.iter().take(12) {
        println!("FREE L{id} {w}x{d} centre ({x:.0}, {z:.0}) r {r:.0}");
    }
}

/// Reachable walk-grid height bands (1 m buckets holding >= `min_nodes` reachable nodes).
fn height_bands(l: &LevelDef, min_nodes: usize) -> Vec<i32> {
    let g = WalkGrid::build(l);
    let r = g.flood(g.nearest(l.player_spawn).unwrap());
    let mut h: std::collections::BTreeMap<i32, usize> = Default::default();
    for i in 0..r.len() {
        if r[i] {
            *h.entry(g.pos(i as u32).y.round() as i32).or_default() += 1;
        }
    }
    h.into_iter().filter(|&(_, n)| n >= min_nodes).map(|(b, _)| b).collect()
}

/// D1 (wave 5): every level's relief reaches its `altitude_hint` (= the built target, SETS5 sets it per level), with
/// >= 3 walkable height bands; every campaign level except M4 (no free dry ground: harbour quays + water) gained a
/// reachable D1 piece (solid tagged `alt ...` or `stairs d1 ...` whose top is reachable from the spawn).
#[test]
fn sets5_d1_altitude() {
    let mut bad = vec![];
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let h = reach_height(&l);
        let bands = height_bands(&l, 40);
        let g = WalkGrid::build(&l);
        let r = g.flood(g.nearest(l.player_spawn).unwrap());
        let d1: Vec<&SolidDef> = l.solids.iter().filter(|s| s.tag.starts_with("alt ") || s.tag.contains("stairs d1")).collect();
        let d1_reached = d1.iter().filter(|s| {
            let top = s.center + Vec3::Y * (s.size.y * 0.5);
            g.nearest(top).is_some_and(|n| r[n as usize] && (g.pos(n).y - top.y).abs() < 0.3)
        }).count();
        println!("L{id:>2} reach {h:>5.1} hint {:>5.1} bands {:?} d1 solids {} reachable tops {d1_reached}", l.altitude_hint, bands, d1.len());
        if h < l.altitude_hint * 0.95 {
            bad.push(format!("L{id}: reach {h:.1} < hint {:.1}", l.altitude_hint));
        }
        if bands.len() < 3 {
            bad.push(format!("L{id}: only {} height bands {bands:?}", bands.len()));
        }
        if id != 4 && d1_reached == 0 {
            bad.push(format!("L{id}: no reachable D1 piece"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// D1 pieces (solids tagged `alt ...` / `stairs d1 ...`) never block a scripted mission route (0.4 m clearance in the
/// 0.3-1.8 m body band of each leg) nor a bot patrol leg.
#[test]
fn sets5_d1_keeps_routes_and_patrols_clear() {
    let mut bad = vec![];
    for id in all_level_ids() {
        let l = level(id).unwrap();
        let mut legs: Vec<(Vec3, Vec3, &str)> = run_route(id).windows(2).map(|w| (w[0], w[1], "route")).collect();
        for b in &l.bots {
            let mut pts = vec![b.pos];
            pts.extend(b.patrol.iter().copied());
            pts.push(b.pos);
            legs.extend(pts.windows(2).map(|w| (w[0], w[1], "patrol")));
        }
        for s in l.solids.iter().filter(|s| s.tag.starts_with("alt ") || s.tag.contains("stairs d1")) {
            let lo = s.center.y - s.size.y * 0.5;
            let hi = s.center.y + s.size.y * 0.5;
            for (a, b, what) in &legs {
                let n = ((*b - *a).length() / 0.2).ceil().max(1.0) as usize;
                for k in 0..=n {
                    let p = a.lerp(*b, k as f32 / n as f32);
                    let h = s.size * 0.5 + Vec3::new(0.4, 0.0, 0.4);
                    if (p.x - s.center.x).abs() < h.x && (p.z - s.center.z).abs() < h.z && lo < p.y + 1.8 && hi > p.y + 0.3 {
                        bad.push(format!("L{id} {what} {a:?}->{b:?} blocked at {p:?} by {} {:?}", s.tag, s.center));
                        break;
                    }
                }
            }
        }
    }
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// D6: the range has one solid per `kit_d::range_targets()` entry (tag `range target <i>`, centre/size match: range.rs
/// binds them by geometry), targets at 10/25/50/100 m with all three kinds, the table spans every slot, the course start
/// mat and both elevated positions are reachable.
#[test]
fn sets5_range_d6() {
    use crate::maps::kit_d::*;
    let l = level(crate::def::RANGE_LEVEL_ID).unwrap();
    let t = range_targets();
    for (i, tg) in t.iter().enumerate() {
        let s = l.solids.iter().find(|s| s.tag == format!("range target {i}")).unwrap_or_else(|| panic!("target {i} solid"));
        let c = tg.base + Vec3::Y * (tg.size.y * 0.5);
        assert!((s.center - c).length() < 0.01 && (s.size - tg.size).abs().max_element() < 0.01, "target {i} geometry");
    }
    let dists: std::collections::BTreeSet<u32> = t.iter().map(|x| x.dist as u32).collect();
    assert_eq!(dists.into_iter().collect::<Vec<_>>(), vec![10, 25, 50, 100]);
    for k in [TargetKind::Static, TargetKind::Popup, TargetKind::Mover] {
        assert!(t.iter().any(|x| x.kind == k), "{k:?}");
    }
    let table = l.solids.iter().find(|s| s.tag == "range table").unwrap();
    let n = RANGE_SLOTS;
    for i in [0, n - 1] {
        let p = range_table_slot(i, n);
        assert!((p.x - table.center.x).abs() < table.size.x * 0.5 && (p.z - table.center.z).abs() < table.size.z * 0.5);
    }
    let g = WalkGrid::build(&l);
    let r = g.flood(g.nearest(l.player_spawn).unwrap());
    let [x0, z0, x1, z1] = COURSE_START;
    for p in [Vec3::new((x0 + x1) * 0.5, 0.0, (z0 + z1) * 0.5), Vec3::new(-24.0, 4.0, 55.0), Vec3::new(24.0, 1.6, 58.0)] {
        let nn = g.nearest(p).unwrap();
        assert!(r[nn as usize] && (g.pos(nn).y - p.y).abs() < 0.3, "range: {p:?} unreachable");
    }
}

/// Debug aid: `SETS5_BELV="<id> <rise>"` finds spots for `kit_d::belvedere` on the highest reachable floors: a 1.6 m
/// flight of `rise` along a direction + a 3 x 3 m landing beyond it, all on one walkable floor, no solid in the volume
/// above, >= 1 m off route/patrol legs. Prints the best (highest) few: feet point + direction.
#[test]
fn sets5_belvedere_spots() {
    let Ok(q) = std::env::var("SETS5_BELV") else { return };
    let n: Vec<f32> = q.split_whitespace().map(|t| t.parse().unwrap()).collect();
    let (id, rise) = (n[0] as u32, n[1]);
    let l = level(id).unwrap();
    let g = WalkGrid::build(&l);
    let r = g.flood(g.nearest(l.player_spawn).unwrap());
    let mut legs: Vec<(Vec3, Vec3)> = run_route(id).windows(2).map(|p| (p[0], p[1])).collect();
    for b in &l.bots {
        let mut pts = vec![b.pos];
        pts.extend(b.patrol.iter().copied());
        pts.push(b.pos);
        legs.extend(pts.windows(2).map(|p| (p[0], p[1])));
    }
    let run = (rise / 0.4).ceil() * 0.4;
    let mut nodes: Vec<Vec3> = (0..r.len()).filter(|&i| r[i]).map(|i| g.pos(i as u32)).collect();
    nodes.sort_by(|a, b| b.y.total_cmp(&a.y));
    let mut found = 0;
    'outer: for p in nodes.iter().take(6000) {
        for (dn, d) in [("N", Vec3::new(0.0, 0.0, -1.0)), ("S", Vec3::Z), ("E", Vec3::X), ("W", Vec3::new(-1.0, 0.0, 0.0))] {
            let side = Vec3::new(-d.z, 0.0, d.x);
            // footprint samples: the flight (1.6 wide) + landing 3 x 3 beyond + 0.6 m margin around
            let mut ok = true;
            let mut samples = vec![];
            let mut t = -0.6;
            while t <= run + 3.6 {
                let half = if t > run { 2.1 } else { 1.4 };
                let mut s = -half;
                while s <= half {
                    samples.push(*p + d * t + side * s);
                    s += 0.5;
                }
                t += 0.5;
            }
            for sp in &samples {
                let Some(nn) = g.nearest(*sp) else { ok = false; break };
                let np = g.pos(nn);
                if !r[nn as usize] || (np.y - p.y).abs() > 0.06 || (np - *sp).with_y(0.0).length() > 0.5 {
                    ok = false;
                    break;
                }
                if l.solids.iter().any(|s| {
                    let lo = s.center.y - s.size.y * 0.5;
                    (sp.x - s.center.x).abs() < s.size.x * 0.5 && (sp.z - s.center.z).abs() < s.size.z * 0.5 && lo > p.y + 0.05 && lo < p.y + rise + 2.2
                }) {
                    ok = false;
                    break;
                }
                if legs.iter().any(|(a, b)| (a.y - p.y).abs() < 1.5 && seg_dist_xz(*sp, *a, *b) < 1.0) {
                    ok = false;
                    break;
                }
            }
            if ok {
                println!("BELV L{id} rise {rise} at ({:.1}, {:.2}, {:.1}) dir {dn}", p.x, p.y, p.z);
                found += 1;
                if found >= 6 {
                    break 'outer;
                }
            }
        }
    }
}

/// Gate 6.0: a "dog" bot is drawn as a man, so no level places one until lane DOG spawns real dogs (6.5).
#[test]
fn no_level_places_a_human_dog() {
    for id in 0..=12u32 {
        let Some(l) = crate::maps::level(id) else { continue };
        let roles = l.bots.iter().map(|b| b.role.clone()).chain(crate::missions::entrances_for(&l).into_iter().flat_map(|e| e.roles));
        assert!(roles.into_iter().all(|r| r != "dog"), "M{id}");
    }
}

/// Gate 6.0 (VERIFY3-8): the scripted M10 run stays on the roofs from the cafe to the end terrace (it used to step into
/// the 1.5 m gap at (-31.75, 4, 36.75) and stall in the street), and nothing stands in its way.
#[test]
fn m10_roof_route_has_floor_all_the_way() {
    let l = level(10).unwrap();
    let pts = run_route(10);
    let first = pts.iter().position(|p| p.y >= 3.9 && p.x > -33.5).expect("cafe roof, past its stair hole");
    let mut y = pts[first].y;
    for w in pts[first..].windows(2) {
        let n = ((w[1] - w[0]).length() / 0.1).ceil() as usize;
        for i in 0..=n {
            let p = w[0].lerp(w[1], i as f32 / n.max(1) as f32);
            let over = |s: &&crate::SolidDef, m: f32| (s.center.x - p.x).abs() <= s.size.x * 0.5 + m && (s.center.z - p.z).abs() <= s.size.z * 0.5 + m;
            let top = |s: &crate::SolidDef| s.center.y + s.size.y * 0.5;
            let g = l.solids.iter().filter(|s| over(s, 0.0) && top(s) <= y + 0.55).map(top).fold(0.0, f32::max);
            assert!((g - y).abs() <= 0.55, "floor {y} -> {g} at {p:?}");
            y = g;
            let hit = l.solids.iter().find(|s| over(s, 0.2) && top(s) > y + 0.55 && s.center.y - s.size.y * 0.5 < y + 1.7);
            assert!(hit.is_none(), "{} blocks the route at {p:?}", hit.unwrap().tag);
        }
    }
}

/// Wave 6: guards look through props, the player does not. No hill, mist bank or tower of the backdrop may stand between a man on the
/// scripted route and a guard, and none may reach into the bounds, with the far ring (I1) or without it. Before: 874 of 1,133
/// open lines cut on M11, 185 on M4, 145 on M2, 131 on M7.
#[test]
fn the_backdrop_hides_nobody() {
    for id in all_level_ids() {
        for ring in [false, true] {
            let l = level_with(id, true, true, true, true, ring).unwrap();
            for p in l.props.iter().filter(|p| p.tag.contains("layer:sky")) {
                let r = if p.shape == PropShape::Box { p.size.x.hypot(p.size.z) } else { p.size.x.max(p.size.z) } * 0.5;
                let c = p.center.with_y(0.0);
                let d = c.distance(c.clamp(l.bounds.min.with_y(0.0), l.bounds.max.with_y(0.0)));
                assert!(d >= r, "M{id}: {} at {c} reaches {:.0} m into the level", p.tag, r - d);
                assert!(c.length() + r < 420.0, "M{id}: {} at {c} stands in the far ring", p.tag);
            }
            let (n, cut) = crate::analysis::sight_lines_cut(&l, &[vec![l.player_spawn], run_route(id)].concat());
            let back: Vec<_> = cut.iter().filter(|c| c.0.contains("layer:")).collect();
            assert!(back.is_empty(), "M{id}: of {n} open lines these are cut: {back:?}");
        }
    }
}
