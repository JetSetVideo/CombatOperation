//! DESTRUCTION lane (client side). Wires `co_destruction` to `WorldSolids`:
//! chunk damage from `Impact`/`Penetration`, fire, conduction, debris.
//! Wave 0: empty on purpose.
use bevy::prelude::*;

pub struct DestructionPlugin;

impl Plugin for DestructionPlugin {
    fn build(&self, _app: &mut App) {}
}
