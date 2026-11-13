# requests-GEAR (wave 1b)

## G1 — state.rs doc of `WeaponGrip` (doc only, no code change)
Anchor (crates/co_game/src/state.rs):
```
/// What an actor holds right now. Writer: GEAR (from LoadoutView for the player,
/// from the bot's weapon for bots), in `CoSet::Movement`. Readers: MOTION (two-hand
/// arm IK along the aim), BODY rig, CAMERA (muzzle framing), FXHUD (muzzle point).
```
Replacement:
```
/// What an actor holds right now. `name` is SEEDED at spawn by AI2 (bots) / NET
/// (RemotePlayer) with the co_combat display name ("" + held=false = unarmed);
/// GEAR writes the player's name and every geometry field in `CoSet::Movement`, and
/// `muzzle_world` in `CoSet::Rig` (current frame for Combat/Hud, last frame for MOTION).
/// MOTION owns the hands: palm = WristR + 0.42 (FingerTipR - WristR), bore = hand axis.
/// Readers: MOTION (two-hand arm IK), CAMERA (muzzle framing), FXHUD (muzzle flash).
```
