//! co_world — missions, maps, eras, briefings, scoring.
//! `def` is the PARENT-frozen contract between MAPS (produces `LevelDef`),
//! MISSIONS (produces `MissionDef`, scoring) and the client.
//! MAPS owns `maps/` + `analysis.rs`; MISSIONS owns `missions.rs` + `scoring.rs`.
pub mod analysis;
pub mod def;
pub mod grown;
pub mod maps;
pub mod missions;
pub mod scoring;

pub use def::*;
