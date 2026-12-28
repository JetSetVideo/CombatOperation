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

/// Agent dossier lines in the comic's voice (one per CANON mission).
pub fn agent_blurb(mission: u32) -> &'static str {
    match mission {
        1 => "The Directorate's first field man: ex-mountain trooper, white smock, silenced .22 and a talent for climbing things that do not want to be climbed.",
        2 => "Cat burglar turned patriot. Works the Riviera rooftops in evening silk and leaves nothing behind but jasmine and an empty safe.",
        3 => "Navy frogman with a slide rule in one pocket and a pistol in the other. Considers a beam transmitter a perfectly good reason to swim at night.",
        4 => "Roman countess, card sharp, champion diver. Boards yachts uninvited and leaves them, as a rule, considerably less seaworthy.",
        5 => "Railwayman with a forged pass for every checkpoint and a thermos that has never once held coffee.",
        6 => "Ex-cop of the Vieux-Port: sideburns, a .357 and a long list of forgers who owe him an explanation.",
        7 => "Jungle-trained, rain-proof, allergic to colonels. Moves through a plantation like a rumour.",
        8 => "Hostage-rescue specialist who spends Christmas Eve forty floors up, because somebody has to.",
        9 => "Forensic accountant with a carbine. Follows the money, then follows the men carrying it.",
        10 => "Rooftop-raised in the White City; the last contractor of a programme nobody admits exists.",
        11 => "Hugo's grandson. Inherited the matricule prefix, the cold-weather smock and the family habit of ending villains' careers.",
        _ => "A recruit of the Directorate. File incomplete.",
    }
}

/// Armoury lines in the comic's voice (catalogue id -> blurb).
pub fn weapon_blurb(id: &str) -> Option<&'static str> {
    Some(match id {
        "p22s" => "Whisper-quiet, pocket-sized, polite. The .22 that says excuse me before it says goodnight.",
        "p765" => "Slips into a dinner jacket without spoiling the line. Seven-sixty-five millimetres of pure discretion.",
        "p9" => "Fifteen rounds of nine-millimetre common sense. Every service has one; every villain has met one.",
        "p45" => "Seven big, slow, persuasive arguments. It never needs to ask twice.",
        "r357" => "Six chambers, no jams, no apologies. The revolver that makes a door reconsider.",
        "r357s" => "Snub-nosed and short-tempered: the hideout gun for agents with nothing to hide but this.",
        "smg9s" => "Stamped from sheet steel over a weekend; it will still be rattling when the castle falls.",
        "smg45" => "The drum holds fifty, the noise holds the room. Gangster chic, government issue.",
        "smg9c" => "Compact, fast, fond of corridors. Thirty rounds in the time it takes to shout 'freeze'.",
        "br762" => "Full-power rifle for full-power problems. Heavy, honest, reaches the far side of the valley.",
        "ar762" => "Mud, sand, snow: it shrugs and fires. The rifle every villain's army ordered in bulk.",
        "ar556" => "Light, quick and black as a moonless night. Handles like a sports car, drinks like one too.",
        "cb556" => "A rifle cut down for doorways, lifts and bad moods. Short barrel, short temper.",
        "sg12p" => "Rack, BOOM, rack. The conversation-ender for close quarters.",
        "sg12d" => "Two barrels, two decisions, no regrets. Sawn short for coats with deep pockets.",
        "sn762" => "Bolt-action patience. One breath, one squeeze, one fewer guard on the wall.",
        "sn338" => "For messages that must arrive a kilometre away, before sunset, with no reply expected.",
        "am50" => "Built to stop trucks. Overkill is a matter of opinion.",
        "xbow" => "Silent, old-fashioned and deeply unsporting. The bolt lands before anyone hears a thing.",
        "frag" => "Pull the pin, count to three, throw. In that order. Always in that order.",
        "flash" => "A second sun in a small room: everybody forgets what they were doing.",
        // MIL-3 / MIL-15: this sentence is the reason the gun may stay in a historical game.
        "dart" => "The one invention in this book: no such gun ever put a man to sleep in seconds. Real darts needed minutes, and in 1975 the CIA told the Senate that its version for people never succeeded.",
        "smoke" => "Instant fog bank. Walk through it like you own the weather.",
        _ => return None,
    })
}

/// Wave 6: the three knives (MIL-12): codex id, a mission that carries it, name, year of the type, missions, blurb.
pub const KNIVES: [(&str, u32, &str, u32, &str, &str); 3] = [
    ("knife_dagger", 1, "Commando dagger", 1954, "0, 1, 3, 4", "Two edges, one argument. Drawn in 1941 by two men who had policed a very rough harbour, and never improved since."),
    ("knife_utility", 5, "Field utility knife", 1959, "5, 7, 11", "Opens crates, cuts wire, spreads margarine. The sort of tool a soldier forgets he is wearing until he needs it."),
    ("knife_folder", 6, "Folding pocket knife", 1954, "2, 6, 8, 9, 10", "Every docker owns one, so nobody remembers yours. In the tower it was a brass letter opener that filled the post."),
];

/// Catalogue id -> display name (falls back to the id).
pub fn weapon_name(id: &str) -> String {
    co_combat::weapons::by_id(id).map_or_else(|| id.to_string(), |w| w.name.to_string())
}

fn concept(id: &str) -> String {
    format!("concept/{id}.png")
}

/// How to read a guard's upper arm. The marks are invented (MIL-11): only the railway police wore documented shoulder cords.
fn rank_line(mission: u32) -> String {
    let what = co_body::props6::rank_style(mission).what;
    let true_part = if mission == 5 { "; the real ones wore shoulder cords" } else { "" };
    format!("upper arm, {what}: none = recruit, one = regular, two = veteran (invented for this book{true_part})")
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
            blurb: agent_blurb(m.id).into(),
            stats: vec![
                ("Matricule".into(), m.agent_matricule.clone()),
                ("Operation".into(), format!("{} · mission {}", m.codename, m.id)),
                ("Posted to".into(), format!("{}, {}", m.city, m.country)),
                ("Costume".into(), co_body::wardrobe::look_name(co_body::wardrobe::outfit_for(Archetype::Agent, if missions::agent_is_female(m.id) { Sex::Female } else { Sex::Male }, m.id, m.year, 0, true).look).to_string()),
                ("Sidearm".into(), m.loadout.first().map(|w| weapon_name(w)).unwrap_or_default()),
                ("Loadout".into(), m.loadout.iter().map(|w| weapon_name(w)).collect::<Vec<_>>().join(", ")),
            ],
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
            stats: {
                let canon = CANON.iter().find(|c| c.0 == mid);
                let look = co_body::wardrobe::outfit_for(Archetype::Guard, Sex::Male, mid, year, 0, false).look;
                vec![
                    ("First seen".into(), format!("Mission {mid}, {year}")),
                    ("Turf".into(), canon.map_or(String::new(), |c| format!("{}, {}", c.3, c.4))),
                    ("Hideout".into(), canon.map_or(String::new(), |c| c.2.to_string())),
                    ("Uniform".into(), co_body::wardrobe::look_name(look).to_string()),
                    ("Rank marks".into(), rank_line(mid)),
                ]
            },
            model: CodexModel::Character { archetype: Archetype::Guard, sex: Sex::Male, mission: mid },
        });
    }
    for w in co_combat::weapons::catalogue().into_iter().chain([co_combat::weapons::dart_pistol()]) {
        let id = format!("weapon_{}", w.id);
        let mut stats = vec![("Class".into(), format!("{:?}", w.class)), ("In service".into(), format!("from {}", w.era_from)), ("Mass".into(), format!("{:.2} kg", w.mass_kg)), ("Length".into(), format!("{:.2} m", w.length_m))];
        if w.mag > 0 && w.caliber.is_some() {
            stats.push(("Magazine".into(), w.mag.to_string()));
            stats.push(("Rate".into(), format!("{:.0} rpm", w.rpm)));
            stats.push(("Accuracy".into(), format!("{:.2} deg", w.accuracy_deg)));
            stats.push(("Fire mode".into(), format!("{:?}", w.mode)));
            if w.suppressed {
                stats.push(("Suppressed".into(), "yes".into()));
            }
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
            blurb: weapon_blurb(w.id).map_or_else(|| format!("{}: in service from {}. Handle with the respect it demands.", w.name, w.era_from), str::to_string),
            stats,
            model: CodexModel::Weapon { id: w.id.into() },
        });
    }
    for (id, mission, name, era, missions, blurb) in KNIVES {
        let k = co_body::props6::knife::knife(mission);
        out.push(CodexEntry {
            concept: concept(id),
            id: id.into(),
            kind: CodexKind::Weapon,
            name: name.into(),
            faction: "Armoury".into(),
            era,
            blurb: blurb.into(),
            stats: vec![
                ("Class".into(), "Knife".into()),
                ("Length".into(), format!("{:.0} cm", (k.tip - k.pommel) * 100.0)),
                ("Missions".into(), missions.into()),
                ("Use".into(), "from behind; also cuts ropes and lifts covers".into()),
            ],
            model: CodexModel::Weapon { id: id.into() },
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
            ("Height".into(), format!("{:.1} m", co_body::robot::ROBOT_HEIGHT)),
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
        // The dart pistol is issued, not in the catalogue; three knives.
        assert_eq!(n(CodexKind::Weapon), co_combat::weapons::catalogue().len() + 1 + KNIVES.len());
        for (_, m, _, _, missions, _) in KNIVES {
            for x in missions.split(", ") {
                assert_eq!(co_body::props6::knife::KnifeKind::of_mission(x.parse().unwrap()), co_body::props6::knife::KnifeKind::of_mission(m), "mission {x}");
            }
        }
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
