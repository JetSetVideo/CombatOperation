//! C1: medical packs, the only full healing. STUB of gate 7.1 step 1. Owner: VITALS7, together with `plugins/combat.rs`.
//! Places come from `co_world::maps::packs7` (PLACES7). A pack is a `MedPack` entity; its tag is a `Candidate` with `Hand::Take` and
//! `Target::Entity`, offered in `ContextSet::Submit`; what happens to it is told with `PackUse`.
use crate::state::*;
use bevy::prelude::*;

pub struct PacksPlugin;

impl Plugin for PacksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, use_pack.in_set(CoSet::Damage));
    }
}

/// Heals through `BodyC.0.take_pack`. VITALS7 orders it before the damage of the frame, so that a hit breaks it off.
fn use_pack() {}
