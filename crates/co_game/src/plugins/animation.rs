//! MOTION lane (client side). Procedural pose per actor -> `PoseC`
//! (`CoSet::Animation`): gait cycles, foot IK, landing tension, loadout weight,
//! hit reactions, ragdoll hand-off. Wave 0: empty on purpose.
use bevy::prelude::*;

pub struct AnimationPlugin;

impl Plugin for AnimationPlugin {
    fn build(&self, _app: &mut App) {}
}
