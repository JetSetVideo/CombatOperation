# requests-BALLISTICS (to PARENT)

## R1 — shared armour on actors (state.rs)
WHY: co_ballistics models Kevlar per part (vest: Chest/Heart/Abdomen/Upper/Middle/LowerBack, helmet: Head). Today the
client only applies it through a local component `BallisticArmour` set by env `CO_BOT_ARMOUR=1` (plugins/ballistics.rs).
COMBAT owns loadout/gear, so the natural writer is COMBAT.
ANCHOR (crates/co_game/src/state.rs, in `pub struct LoadoutView {`):
```
    pub weapon_name: String,
}
```
REPLACEMENT:
```
    pub weapon_name: String,
    /// Body armour worn: (vest Kevlar thickness m, helmet Kevlar thickness m); 0 = none.
    /// Writer: COMBAT (gear). Reader: BALLISTICS (per-part armour layers), MOTION (mass).
    pub armour_m: (f32, f32),
}
```

## R2 — move the hit-box history into the shared state (for NET lag compensation)
WHY: `co_ballistics::HitboxHistory` (ring buffer, `trace_at(tick, ray, max_t, exclude)`) is recorded every frame by
BALLISTICS in resource `plugins::ballistics::BallisticHistory { history, tick }`. Plugins cannot import each other, so
NET (wave 1b) needs it in state.rs.
ANCHOR (crates/co_game/src/state.rs, before `/// Comic palette of the running level.`):
REPLACEMENT (insert):
```
/// Per-tick hit boxes for lag compensation. Writer: BALLISTICS (CoSet::Ballistics). Reader: NET.
#[derive(Resource)]
pub struct HitboxHistoryRes { pub history: co_ballistics::HitboxHistory, pub tick: u32 }
impl Default for HitboxHistoryRes { fn default() -> Self { Self { history: co_ballistics::HitboxHistory::new(64), tick: 0 } } }
```
plus `.init_resource::<HitboxHistoryRes>()` in `StatePlugin::build`. BALLISTICS then drops its local copy.

## R3 — `NoiseKind::Crack` (optional)
Supersonic cracks are emitted today as `Noise { kind: Gunshot, loudness: 0.5 * caliber loudness, pos: where the round passed }`.
A dedicated `Crack` kind in `co_core::events::NoiseKind` would let AI tell "shot at me" from "shot somewhere".
