//! Wave 5 (CORE seed): the Codex entry table (A4) — pure data, no Bevy. One entry per model page: the agent of
//! every mission, each faction, every catalogue weapon, the robot boss, the physical props.
//!
//! Writer: FRONT (owns this table after CORE; blurbs in the comic's voice), CHAR5 adds concept art paths/models.
//! Readers: FRONT (`plugins/codex.rs` pages + turning 3-D preview), VERIFY3 (every page has a model + concept slot).
//! Stats come from the real game data (`co_combat::weapons`, `co_core::RobotPart`), never typed twice.
use co_body::{Archetype, Sex};
use co_world::{missions, PropKind, CANON};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodexKind {
    Agent,
    Faction,
    Weapon,
    Robot,
    Prop,
}

/// What the turning 3-D preview draws (the REAL in-game model).
#[derive(Clone, Debug, PartialEq)]
pub enum CodexModel {
    /// RIG body with the mission's wardrobe (`co_body::wardrobe`).
    Character { archetype: Archetype, sex: Sex, mission: u32 },
    /// GEAR weapon model by catalogue id.
    Weapon { id: String },
    /// CHAR5's robot model.
    Robot,
    /// PROPS' prop model.
    Prop(PropKind),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CodexEntry {
    /// Stable key ("agent_m3", "faction_m7", "weapon_p9", "robot_goliath", "prop_fueltank").
    pub id: String,
    pub kind: CodexKind,
    pub name: String,
    /// Owning faction / organisation ("C.O.D." for agents).
    pub faction: String,
    /// Year the entry belongs to (first appearance / era_from).
    pub era: u32,
    pub blurb: String,
    /// (label, value) rows for the stats panel.
    pub stats: Vec<(String, String)>,
    /// Concept panel image, relative to `crates/co_game/assets/` (Nano Banana job output; may not exist yet:
    /// readers show a code-drawn stand-in when the file is missing).
    pub concept: String,
    pub model: CodexModel,
}

/// Antagonist organisation per CANON mission (from the MISSIONS briefings), with its comic-voice blurb.
pub const FACTIONS: [(u32, &str, &str); 11] = [
    (1, "The Grey Hand", "Former officers with pressed collars and empty consciences, selling radar drawings for gold from a castle in the snow."),
    (2, "Le Syndicat Opale", "Bankers of stolen jewels on the Riviera; they smile, they pour champagne, they count everything twice."),
    (3, "The Obsidian Foundation", "A mining concern with spotless paperwork, white overalls, real rifles and no visible mine."),
    (4, "Varga's Household", "Bodyguards in dinner jackets aboard the Calypso Nera, led by a gentleman called Le Requin who does not swim."),
    (5, "Section Grey", "Railway security police of the freight yards: grey coats, dogs, cigarettes offered to the wrong people."),
    (6, "The Carlotti Syndicate", "Smugglers turned forgers on the Marseille quays, quicker and better armed than the old networks."),
    (7, "Frente Sombra", "A deposed colonel's mercenaries dug into a coffee plantation, nervous in the rain and the trees."),
    (8, "Kessel's Crew", "Professional thieves who call themselves a liberation front on the phone and work like a Swiss clock."),
    (9, "The Jade Lantern", "A tidy crown of shell companies and debt collectors laundering money through a glass shopping centre."),
    (10, "Project NOCTUA", "A closed deniable programme whose last contractor never got the memo."),
    (11, "Terminus (Alaric Voss)", "Sixty years and four fortunes of other people's secrets, guarded by a war machine on an island at the end of the world."),
];

fn concept(id: &str) -> String {
    format!("concept/{id}.png")
}

/// The full table, built from the game's own data. Ordered: agents, factions, weapons, robot, props.
pub fn entries() -> Vec<CodexEntry> {
    let mut out = Vec::new();
    for c in CANON.iter() {
        let Some(m) = missions::mission(c.0) else { continue };
        let id = format!("agent_m{}", m.id);
        out.push(CodexEntry {
            concept: concept(&id),
            id,
            kind: CodexKind::Agent,
            name: m.agent_name.clone(),
            faction: "C.O.D. Directorate".into(),
            era: m.year,
            blurb: format!("Operation {} ({}), {}, {}. Matricule {}.", m.codename, m.title, m.city, m.year, m.agent_matricule),
            stats: vec![("Matricule".into(), m.agent_matricule.clone()), ("Mission".into(), m.id.to_string()), ("Loadout".into(), m.loadout.join(", "))],
            model: CodexModel::Character { archetype: Archetype::Agent, sex: if missions::agent_is_female(m.id) { Sex::Female } else { Sex::Male }, mission: m.id },
        });
    }
    for (mid, name, blurb) in FACTIONS {
        let year = CANON.iter().find(|c| c.0 == mid).map_or(0, |c| c.1);
        let id = format!("faction_m{mid}");
        out.push(CodexEntry {
            concept: concept(&id),
            id,
            kind: CodexKind::Faction,
            name: name.into(),
            faction: name.into(),
            era: year,
            blurb: blurb.into(),
            stats: vec![("First seen".into(), format!("Mission {mid}, {year}"))],
            model: CodexModel::Character { archetype: Archetype::Guard, sex: Sex::Male, mission: mid },
        });
    }
    for w in co_combat::weapons::catalogue() {
        let id = format!("weapon_{}", w.id);
        let mut stats = vec![("Class".into(), format!("{:?}", w.class)), ("Mass".into(), format!("{:.2} kg", w.mass_kg)), ("Length".into(), format!("{:.2} m", w.length_m))];
        if w.mag > 0 && w.caliber.is_some() {
            stats.push(("Magazine".into(), w.mag.to_string()));
            stats.push(("Rate".into(), format!("{:.0} rpm", w.rpm)));
            stats.push(("Accuracy".into(), format!("{:.2} deg", w.accuracy_deg)));
        }
        if let Some(c) = w.caliber {
            stats.push(("Calibre".into(), format!("{c:?}")));
        }
        out.push(CodexEntry {
            concept: concept(&id),
            id,
            kind: CodexKind::Weapon,
            name: w.name.into(),
            faction: "Armoury".into(),
            era: w.era_from as u32,
            blurb: format!("{} — in service from {}.", w.name, w.era_from),
            stats,
            model: CodexModel::Weapon { id: w.id.into() },
        });
    }
    let total_hp: f32 = co_core::RobotPart::ALL.iter().map(|p| p.base_hp()).sum();
    out.push(CodexEntry {
        id: "robot_goliath".into(),
        kind: CodexKind::Robot,
        name: "GOLIATH".into(),
        faction: "Terminus (Alaric Voss)".into(),
        era: 2014,
        blurb: "Two legs, two weapon arms, armour plates that come off and no conscience to appeal to. An arm that is gone no longer shoots.".into(),
        stats: vec![
            ("Parts".into(), co_core::RobotPart::COUNT.to_string()),
            ("Plates".into(), co_core::RobotPart::ALL.iter().filter(|p| p.is_plate()).count().to_string()),
            ("Total hp".into(), format!("{total_hp:.0}")),
        ],
        concept: concept("robot_goliath"),
        model: CodexModel::Robot,
    });
    for k in PropKind::ALL {
        let id = format!("prop_{}", format!("{k:?}").to_lowercase());
        let s = k.default_size();
        out.push(CodexEntry {
            concept: concept(&id),
            id,
            kind: CodexKind::Prop,
            name: format!("{k:?}"),
            faction: "Set dressing".into(),
            era: 1954,
            blurb: match k {
                PropKind::ExplosiveBarrel => "Red drum. Shoot it and step back; shoot it twice and run.",
                PropKind::AmmoCrate => "Wooden crate of rounds: spills when broken, cooks off when it burns.",
                PropKind::FuelTank => "A leak, a jet of fire, then the loudest word in the comic.",
                PropKind::WindowGlass => "Cracks where you hit it, shatters, and crunches underfoot. KRSSH.",
            }
            .into(),
            stats: vec![("Size".into(), format!("{:.1} x {:.1} x {:.1} m", s.x, s.y, s.z))],
            model: CodexModel::Prop(k),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_covers_agents_factions_weapons_robot_props_with_unique_ids() {
        let e = entries();
        let n = |k: CodexKind| e.iter().filter(|x| x.kind == k).count();
        assert_eq!(n(CodexKind::Agent), CANON.len());
        assert_eq!(n(CodexKind::Faction), CANON.len());
        assert_eq!(n(CodexKind::Weapon), co_combat::weapons::catalogue().len());
        assert_eq!(n(CodexKind::Robot), 1);
        assert_eq!(n(CodexKind::Prop), PropKind::ALL.len());
        let mut ids: Vec<&str> = e.iter().map(|x| x.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), e.len(), "unique ids");
        for x in &e {
            assert!(!x.name.is_empty() && !x.blurb.is_empty() && !x.stats.is_empty(), "{}", x.id);
            assert!(x.concept.starts_with("concept/") && x.concept.ends_with(".png"));
            assert!(x.era >= 1950 && x.era <= 2014, "{} era {}", x.id, x.era);
        }
    }
}
