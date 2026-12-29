//! MAPS lane. `level(mission_id)` returns the full `LevelDef` for missions 1..=11
//! (0 = Proving Ground test range, 12 = wave-5 shooting range; 11/12 are stubs until SETS5 lands them). Each map is a compact floor plan built with
//! `kit::Kit`; `palette::apply_canon` sets era palette, sun, ambient and fog from
//! `def::CANON`. Analysis (height / LOS / concentration maps) lives in `analysis.rs`.
use crate::def::LevelDef;

pub mod kit;
/// SETS-B helpers (wave 2): composite props for M5-M7.
pub mod kit_b;
/// SETS-C helpers (wave 2): composite props for M8-M10.
pub mod kit_c;
/// SETS5 helpers (wave 5): lair / range composites (CORE stub, SETS5 owns).
pub mod kit_d;
/// Wave 8.
pub mod beams8;
pub mod kit_f;
pub mod sets82;
pub mod secrets8;
pub mod switches8;
/// Wave 7.
pub mod packs7;
pub mod palette;

/// Wave 6: rank of every guard, and the M0 test bench (`CO_W6_BENCH=1`).
mod banks;
pub mod bench;
pub mod ramps;
pub mod ranks;
/// Wave 6: the directed idle scenes (H1).
pub mod scenes;

mod l00_proving;
mod l01_castle;
mod l02_villa;
mod l03_base;
mod l04_yacht;
mod l05_railyard;
mod l06_docks;
mod l07_jungle;
mod l08_tower;
mod l09_mall;
mod l10_medina;
mod l11_lair;
mod l12_range;

/// Ids that have a FULL level, validated by every test in `maps/tests.rs` (0 = Proving Ground,
/// 1..=10 = CANON missions).
pub const LEVEL_IDS: [u32; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/// Wave-5 levels that load and are walkable but are still stubs (11 = villain's lair, 12 = shooting range).
/// SETS5 moves an id into `LEVEL_IDS` once its level passes the full-level tests (bots, objectives, budgets).
pub const STUB_LEVEL_IDS: [u32; 2] = [crate::def::FINALE_MISSION_ID, crate::def::RANGE_LEVEL_ID];

/// Every id `level()` builds.
pub fn all_level_ids() -> Vec<u32> {
    LEVEL_IDS.iter().chain(STUB_LEVEL_IDS.iter()).copied().collect()
}

/// Climate seed per level id: (ambient air deg C, altitude hint m). `Kit::new` copies it into
/// `LevelDef::{ambient_c, altitude_hint}`; SETS5 may override per level. Readers: ARMS (barrel cooling,
/// B4: arctic cools fast, hot levels slowly), FX6 (breath / haze), VERIFY3 (D1 relief target).
pub fn climate(mission_id: u32) -> (f32, f32) {
    match mission_id {
        0 => (20.0, 6.0),   // proving ground, temperate summer
        1 => (-9.0, 18.0),  // Werfen, alpine winter night, snow
        2 => (27.0, 12.0),  // Cap Ferrat, August dusk
        3 => (31.0, 15.0),  // Kingfisher Cay, tropical day
        4 => (24.0, 8.0),   // Monaco harbour, July night
        5 => (4.0, 10.0),   // East Berlin, November fog
        6 => (13.0, 14.0),  // Marseille, October, mistral
        7 => (27.0, 16.0),  // Costa Sombra jungle, dawn rain
        8 => (13.0, 30.0),  // Los Angeles, December night (tower)
        9 => (29.0, 18.0),  // Hong Kong, June typhoon rain
        10 => (33.0, 14.0), // Tangier rooftops, sun-baked (hottest level)
        11 => (2.0, 20.0),  // Kerguelen, austral winter night, rain
        12 => (18.0, 4.0),  // shooting range
        _ => (18.0, 0.0),
    }
}

/// Wave 6 rows whose level content is switched off (`w6_off` in co_game): bit 0 = H1 (scenes and their set pieces),
/// bit 1 = E2 (drum ramps),
/// bit 2 = I3 (grown plants), bit 3 = I2 (lofted boats),
/// bit 4 = I1 (far landscape). Pure crates and their tests see everything.
static ROWS_OFF: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The game calls this once, before the first `level()` (`MissionPlugin::build`).
pub fn switch_rows_off(h1: bool, e2: bool, i3: bool, i2: bool, i1: bool) {
    ROWS_OFF.store(h1 as u8 | (e2 as u8) << 1 | (i3 as u8) << 2 | (i2 as u8) << 3 | (i1 as u8) << 4, std::sync::atomic::Ordering::Relaxed);
}

pub fn level(mission_id: u32) -> Option<LevelDef> {
    let off = ROWS_OFF.load(std::sync::atomic::Ordering::Relaxed);
    level_with(mission_id, off & 1 == 0, off & 2 == 0, off & 4 == 0, off & 8 == 0, off & 16 == 0)
}

/// `level` with the H1, E2, I3, I2 and I1 content chosen by the caller.
pub fn level_with(mission_id: u32, h1: bool, e2: bool, i3: bool, i2: bool, i1: bool) -> Option<LevelDef> {
    let mut k = match mission_id {
        0 => l00_proving::build(),
        1 => l01_castle::build(),
        2 => l02_villa::build(),
        3 => l03_base::build(),
        4 => l04_yacht::build(),
        5 => l05_railyard::build(),
        6 => l06_docks::build(),
        7 => l07_jungle::build(),
        8 => l08_tower::build(),
        9 => l09_mall::build(),
        10 => l10_medina::build(),
        11 => l11_lair::build(),
        12 => l12_range::build(),
        _ => return None,
    };
    // Range (12) keeps its own sky like the Proving Ground; the lair (11) is in CANON.
    if mission_id != 0 && mission_id != crate::def::RANGE_LEVEL_ID {
        palette::apply_canon(&mut k);
    }
    k.grow(i1, i2, i3);
    ranks::apply(&mut k.l);
    if h1 {
        scenes::add(&mut k);
    }
    if e2 {
        ramps::add(&mut k);
    }
    if i3 {
        banks::add(&mut k);
    }
    sets82::add(&mut k);
    if mission_id == 0 {
        bench::apply(&mut k);
    }
    Some(k.finish())
}

#[cfg(test)]
pub(crate) mod tests;
