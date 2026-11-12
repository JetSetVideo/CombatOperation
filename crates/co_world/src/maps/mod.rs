//! MAPS lane. `level(mission_id)` returns the full `LevelDef` for missions 1..=10
//! (0 = Proving Ground test range). Stub until MAPS lands.
use crate::def::LevelDef;

pub fn level(_mission_id: u32) -> Option<LevelDef> {
    None
}
