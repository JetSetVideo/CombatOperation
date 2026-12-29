//! Wave 7 contracts (gate 7.1). One writer each, readers named; every default means "nothing measured", so a reader that finds it does
//! what wave 8 did. Table: `docs/wave7/CONTRACT.md`. Owner: CORE7; lanes ask, they do not edit.
#![allow(dead_code)] // contracts land before their writers
use super::*;
use co_law::{alert, mission, radar, style, vitals};

/// Is this row of wave 7 switched off? `CO_W7_OFF=B3,C1` or `ALL`. `G4` closes its parts (`G4R`, `G4C`) too. Read once.
pub fn w7_off(row: &str) -> bool {
    static OFF: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    listed(OFF.get_or_init(|| rows(&std::env::var("CO_W7_OFF").unwrap_or_default())), row)
}

fn rows(list: &str) -> Vec<String> {
    list.split(',').map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()).collect()
}

fn listed(off: &[String], row: &str) -> bool {
    let row = row.to_uppercase();
    off.iter().any(|r| r == "ALL" || row.strip_prefix(r.as_str()).is_some_and(|part| part.chars().all(|c| c.is_ascii_alphabetic())))
}

/// Tests of "row off = wave 8": closes every row for this process. False when `CO_W7_OFF` was read before (plain `cargo test` runs all
/// tests in one process; `tools/co t` gives each its own): print SKIPPED then.
#[cfg(test)]
pub fn close_all_rows() -> bool {
    std::env::set_var("CO_W7_OFF", "ALL");
    w7_off("ANY")
}

/// Test hook `CO_W7_ALERT=<0..1>`: ALERT7 holds the scene alert there. Read once.
pub fn w7_alert_hold() -> Option<f32> {
    static HOLD: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *HOLD.get_or_init(|| std::env::var("CO_W7_ALERT").ok()?.trim().parse::<f32>().ok().filter(|a| a.is_finite()).map(|a| a.clamp(0.0, 1.0)))
}

/// G4: the look of this level. None = row off or an unknown level: use `Palette` and the wave 8 look. Colours are sRGB 0..1.
pub fn identity_of(level: &LevelInfo) -> Option<&'static style::Identity> {
    if w7_off("G4") { None } else { style::identity(level.mission_id) }
}

/// A1 A3 A4: what the guards know together. Writer: ALERT7 (`bots/alert.rs`), in `CoSet::Ai` after `brain`.
/// Readers: DISC7 (ring, size), SHEET7, later animation and hostage. Colour, size steps and orders read `latch.level`, never `Level::of(a)`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneAlertR {
    pub alert: alert::SceneAlert,
    pub latch: alert::Latch,
}

/// B3 B4: what the player knows about one man. `mem` is all a reader may draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub id: EntityId,
    pub mem: radar::Memory,
}

/// Writer: KNOW7 (`hud/know.rs::remember`), before `hud/disc.rs::radar`. Readers: DISC7 (marks, cones), KNOW7 (? and !), SHEET7, VERIFY7.
#[derive(Resource, Clone, Debug, Default)]
pub struct MemoryR {
    /// False = nobody measures (row off): draw the men as wave 8 did. True with an empty list = he knows of nobody.
    pub live: bool,
    pub men: Vec<Known>,
}

impl MemoryR {
    pub fn of(&self, id: EntityId) -> Option<&radar::Memory> {
        self.men.iter().find(|k| k.id == id).map(|k| &k.mem)
    }
}

/// C1 to C3: wounds of an actor. Writer: VITALS7 (`plugins/combat.rs`), which inserts it and keeps `Health.hp` equal to `body.hp`.
/// Readers: DISC7 (red arc, pale sting), motion (limp). Missing = nobody measures: read `Health`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct BodyC(pub vitals::Body);

/// C2: a hit was counted. Writer: VITALS7, one per `BodyHit` that did damage. Readers: DISC7 (flash of a part), later BRAIN and FX.
#[derive(Event, Clone, Copy, Debug)]
pub struct Wounded {
    pub who: EntityId,
    pub part: vitals::Part,
    pub hp: f32,
    /// Part of it comes back by itself.
    pub light: bool,
}

/// C1: a pack on the floor or a wall. Writer: VITALS7 (`plugins/packs.rs`) from `co_world::maps::packs7`. Reader: SHEET7 (mark on the map).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MedPack {
    pub id: u32,
    pub used: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackStep {
    Started,
    /// A step or a hit broke it off; the pack is still there.
    Broken,
    Used,
}

/// C1. Writer: VITALS7 (`packs.rs`). Readers: SHEET7, DISC7, later FX and motion. Progress is `BodyC.0.pack_t`.
#[derive(Event, Clone, Copy, Debug)]
pub struct PackUse {
    pub id: u32,
    pub by: EntityId,
    pub step: PackStep,
    pub pos: Vec3,
}

/// C8: loose rounds were picked up. Writer: CARDS7 (`props.rs`). Reader: CARDS7 (`combat/ammo7.rs`), which owns the way into the reserve.
#[derive(Event, Clone, Copy, Debug)]
pub struct AmmoTaken {
    pub by: EntityId,
    pub pos: Vec3,
    pub rounds: u32,
}

/// B9: one objective on the sketch map. `id` = objective id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetMark {
    pub id: u32,
    pub mark: mission::Mark,
}

/// B6 B9: the big sheet. Writer: SHEET7 (`hud/sheet.rs` turns `open`, `mission.rs` fills `marks`).
/// Readers: DISC7 and the floating marker (`mark.shown(..)` is the only place they may point at), CARDS7 (cards step aside while open).
#[derive(Resource, Clone, Debug, Default)]
pub struct Sheet {
    pub open: bool,
    /// Empty, or an id without a mark = draw the objective at its true place, as wave 8 did.
    pub marks: Vec<SheetMark>,
}

impl Sheet {
    pub fn of(&self, id: u32) -> Option<&mission::Mark> {
        self.marks.iter().find(|m| m.id == id).map(|m| &m.mark)
    }
}

pub(super) fn register(app: &mut App) {
    app.init_resource::<SceneAlertR>()
        .init_resource::<MemoryR>()
        .init_resource::<Sheet>()
        .add_event::<Wounded>()
        .add_event::<PackUse>()
        .add_event::<AmmoTaken>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_closes_itself_its_lettered_parts_and_nothing_else() {
        let off = rows(" b3, G4 ,");
        assert!(listed(&off, "B3") && listed(&off, "b3") && listed(&off, "G4") && listed(&off, "G4R"));
        assert!(!listed(&off, "B") && !listed(&off, "B4") && !listed(&off, "G") && !listed(&off, "B33"));
        assert!(!listed(&rows(""), "B3") && listed(&rows("ALL"), "B3") && !listed(&rows("G4R"), "G4"));
    }

    #[test]
    fn defaults_mean_nothing_measured() {
        let (a, m, s) = (SceneAlertR::default(), MemoryR::default(), Sheet::default());
        assert_eq!((a.alert.a, a.latch.level), (0.0, alert::Level::Calm));
        assert!(!m.live && m.of(EntityId(1)).is_none() && !s.open && s.of(1).is_none());
        assert_eq!((BodyC::default().0.hp, BodyC::default().0.sting), (Health::default().hp, 0.0));
    }

    #[test]
    fn every_level_has_its_look() {
        for id in co_world::maps::all_level_ids() {
            assert_eq!(style::identity(id).map(|d| d.id), Some(id));
        }
        assert!(style::identity(99).is_none());
    }
}
