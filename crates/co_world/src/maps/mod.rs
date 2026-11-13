//! MAPS lane. `level(mission_id)` returns the full `LevelDef` for missions 1..=10
//! (0 = Proving Ground test range). Each map is a compact floor plan built with
//! `kit::Kit`; `palette::apply_canon` sets era palette, sun, ambient and fog from
//! `def::CANON`. Analysis (height / LOS / concentration maps) lives in `analysis.rs`.
use crate::def::LevelDef;

pub mod kit;
/// SETS-B helpers (wave 2): composite props for M5-M7.
pub mod kit_b;
/// SETS-C helpers (wave 2): composite props for M8-M10.
pub mod kit_c;
pub mod palette;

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

/// Ids that have a level (0 = Proving Ground, 1..=10 = CANON missions).
pub const LEVEL_IDS: [u32; 11] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

pub fn level(mission_id: u32) -> Option<LevelDef> {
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
        _ => return None,
    };
    if mission_id != 0 {
        palette::apply_canon(&mut k);
    }
    Some(k.finish())
}

#[cfg(test)]
mod tests;
