//! A1 A3 A4: the scene alert, from what every living, awake, free guard reports. STUB of gate 7.1 step 1. Owner: ALERT7.
//! A child of `bots.rs`, so `Brain`, `AiWorld` and the other private things of the parent are in reach without editing it.
use super::*;

pub(super) fn build(app: &mut App) {
    app.add_systems(Update, scene_alert.after(brain).in_set(CoSet::Ai));
}

/// The one writer of `SceneAlertR`. Until ALERT7 fills it the resource keeps its default: calm, nothing measured.
fn scene_alert() {}
