//! co_destruction — destructible cells, greedy re-cover, debris, heat + fire,
//! electrical power, explosives, structural collapse. Pure Rust, no Bevy.
//! Owner: lane DESTRUCTION. See docs/wave1/BRIEF.md and docs/wave1/DESTRUCTION-NOTES.md.
//!
//! Model in one paragraph: every destructible solid is cut into ~0.5 m cells
//! (capped per solid); cell HP = structural_strength * volume. Damage kills
//! cells; the remaining live cells of each touched piece are re-covered by a
//! greedy box merge so the game keeps ONE AABB list (`Diff::removed_solids` +
//! `Diff::new_boxes`). Cells with no contact path to the ground (or to an
//! indestructible solid) fall as debris. Heat moves between touching cells via
//! an exact pairwise solver; flammable cells ignite at `ignition_temp`, burn
//! down and lick their neighbours. Power flows generator -> cable/switch ->
//! lamp/alarm; cuts, wrecks and water shorts turn things off downstream.
pub mod bomb;
pub mod debris;
pub mod drums;
pub mod hinge; // wave 8
pub mod merge;
pub mod power;
pub mod props;
pub mod sim;
pub mod thermal;
pub mod world;

pub use debris::Debris;
pub use power::{PowerGraph, PowerKind, PowerNode};
pub use sim::{explosion_intensity, explosion_radius};
pub use world::{Config, DEvent, DestructionWorld, Diff, Explosive, ExplosiveKind, Piece};

/// Materials the client makes destructible (Concrete only gives chips).
pub fn default_destructible(m: co_core::MaterialId) -> bool {
    use co_core::MaterialId::*;
    matches!(m, Wood | Plywood | Drywall | Plaster | Glass | Fabric | Brick | SheetMetal)
}
