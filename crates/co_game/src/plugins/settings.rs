//! INPUT lane (client side). Settings screen: QWERTY/AZERTY, key rebinding,
//! mouse/stick sensitivity, invert Y; persisted to settings.json.
//! Wave 0: empty on purpose.
use bevy::prelude::*;

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, _app: &mut App) {}
}
