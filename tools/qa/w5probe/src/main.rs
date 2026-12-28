//! VERIFY3 wave 5 — level probe for the D-items: per level id (all_level_ids), one JSON line:
//! ambient_c, altitude_hint (SETS5 target) vs measured relief (highest REACHABLE walk-grid node from the spawn, multi-level %),
//! budgets, phys_props per PropKind, entrances per EntranceKind, bots/objectives, and whether the id is a full level.
//! Plus one CANON line. Pure co_world, no Bevy.
use co_world::analysis::analyse;
use co_world::maps;
use std::collections::BTreeMap;

fn main() {
    let ids: Vec<u32> = maps::all_level_ids();
    for id in ids {
        let Some(l) = maps::level(id) else { println!("{{\"id\":{id},\"missing\":true}}"); continue };
        let a = analyse(&l, 0);
        let mut pk: BTreeMap<String, usize> = BTreeMap::new();
        for p in &l.phys_props {
            *pk.entry(format!("{:?}", p.kind)).or_default() += 1;
        }
        let mut ek: BTreeMap<String, usize> = BTreeMap::new();
        for e in &l.entrances {
            *ek.entry(format!("{:?}", e.kind)).or_default() += 1;
        }
        // D5 as the game spawns them: level-authored list wins, else the mission defaults (TACTICS4 review note)
        let eff = co_world::missions::entrances_for(&l);
        let mut ekf: BTreeMap<String, usize> = BTreeMap::new();
        for e in &eff {
            *ekf.entry(format!("{:?}", e.kind)).or_default() += 1;
        }
        let ys: Vec<f32> = a.grid.nodes.iter().zip(&a.reach).filter(|(_, r)| **r).map(|(n, _)| n.y).collect();
        let miny = ys.iter().copied().fold(f32::INFINITY, f32::min);
        let maxy = ys.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        // share of reachable nodes >= 3 m above the lowest reachable node
        let hi = ys.iter().filter(|y| **y >= miny + 3.0).count() as f32 / ys.len().max(1) as f32;
        let v = serde_json::json!({
            "id": id, "name": l.name, "full_level": maps::LEVEL_IDS.contains(&id),
            "ambient_c": l.ambient_c, "altitude_hint": l.altitude_hint,
            "reach_min_y": miny, "reach_max_y": maxy, "relief_m": maxy - miny,
            "multilevel_pct": a.multilevel_pct(), "walkable_pct": a.walkable_pct(), "high_share_3m": hi,
            "reach_nodes": ys.len(), "unreachable_objectives": a.unreachable_objectives,
            "solids": l.solids.len(), "props": l.props.len(), "interactives": l.interactives.len(),
            "bots": l.bots.len(), "objectives": l.objectives.len(), "lights": l.lights.len(),
            "phys_props": pk, "phys_props_n": l.phys_props.len(), "entrances": ek, "entrances_n": l.entrances.len(), "entrances_for": ekf, "entrances_for_n": eff.len(),
        });
        println!("{v}");
    }
    println!("{}", serde_json::json!({"canon_len": co_world::CANON.len(),
        "canon_last": format!("{:?}", co_world::CANON.last().map(|c| (c.0, c.1, c.2, c.3)))}));
}
