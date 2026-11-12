//! NET lane (client side). Multiplayer seam: snapshot the sim each tick through
//! `co_net`, loopback prediction/reconciliation, lag-compensated hit checks.
//! Wave 0: empty on purpose.
use bevy::prelude::*;

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, _app: &mut App) {}
}
