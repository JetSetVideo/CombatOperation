# MOTION6 -> PARENT requests (wave 5b)

## R1 Kick input (input.rs / co_input / state.rs are not mine)
- Please add `PlayerIntent.kick_pressed: bool` (state.rs) + `Action::Kick` in co_input bindings: keyboard [G] (free on
  QWERTY/AZERTY), pad `RightThumb` is taken (shoulder swap) -> suggest pad `DPadRight`-long or `East` double... simplest:
  pad `RightThumb` stays swap, Kick = pad `B::East` while standing (East = crouch toggle today) -> please decide; and a
  harness key `"kick": true` (edge like `reload`).
- Interim (live now): player.rs reads `ButtonInput<KeyCode>` KeyG directly + QA env `CO_MOTION6_TEST_KICK=<t0>[,period]`.
  When kick_pressed lands I switch to it in one line (`key_kick || intent.kick_pressed`).

## R2 (optional, cleaner than telemetry) ReloadCue event in state.rs
`#[derive(Event, Clone, Debug)] pub struct ReloadCue { pub who: EntityId, pub cue: u8 /* co_motion::Cue::code() */, pub pos: Vec3, pub weapon: String }`
writer MOTION6 (animation.rs), readers CHAR5 (dropped magazine prop), FX6 (clack / onomatopoeia). Today the same data is in
Telemetry: `motion6.mag_drops` (count), `motion6.mag_drop_{x,y,z,t,class}`, `motion6.cue_<Name>` counters,
`motion6.last_cue{,_t,_x,_y,_z}`.
