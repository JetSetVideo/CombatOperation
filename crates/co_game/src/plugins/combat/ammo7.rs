//! C8: loose rounds go into the reserve. STUB of gate 7.1 step 1. Owner: CARDS7, so that `combat.rs` stays with VITALS7.
//! A child of `combat.rs`: `Weapons` (loadout, magazines, reserve) is in reach.
use super::*;

pub(super) fn build(app: &mut App) {
    app.add_systems(Update, take_rounds.after(weapons).before(fire).in_set(CoSet::Combat));
}

/// Reader of `AmmoTaken`, which `props.rs` writes a frame earlier (props move in `CoSet::Destruction`).
fn take_rounds() {}
