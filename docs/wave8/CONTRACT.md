# Wave 8 CONTRACT (gate 8.0), code in `co_game/src/state/wave8.rs`

| Type | Writer | Readers | Default means |
|---|---|---|---|
| `Exposure` | LIGHT | GAUGE MIND CAM | not measured |
| `Beams`, `BeamCaught` | LIGHT | MIND PAINT GAUGE | no searchlight |
| `Switched` | SWITCH | MIND PAINT GAUGE | - |
| `DoorC` (component) | SWITCH | CAM MIND PAINT | shut |
| `DoorPush` | SWITCH MIND GAIT | SWITCH only | - |
| `Enclosure` | RAIN | PAINT CAM GAUGE | outside |
| `Ghost` | MIND | GAUGE PAINT | nothing to draw |
| `HandWork` | SWITCH | GAIT | hands free |
| `w8_off(row)` | environment `CO_W8_OFF` | every system of the row | on |

## Seams, settled now
1. **One light truth.** `StealthSignature.light_level` stays what guards read. LIGHT adds a searchlight as a `WorldLight` with a cone that MOVES, so guards, meter and picture agree.
2. **Power.** Switches, lamps, sirens and searchlights hang on `co_destruction::power::PowerGraph`. Nobody flips `WorldLight.on` by hand except `destruction.rs`.
3. **Doors block when shut.** SWITCH gives the leaf a solid while `open01 < 0.15`, removes it above, and bumps the nav version. Routes `mission_<id>_run` must
   still pass: a door ON such a route starts ajar (`open01 = 1`), or the harness key opens it. Guards open doors through `DoorPush`.
4. **Frames are props, never solids** wider than the wall: FRAME may not narrow a gap by more than 2 x 5 cm. Leaf size: 1.2 x 2.2 m, `Kit::door_leaf`.
5. **Eaves:** FRAME tags roof-edge props `eave`; RAIN also finds edges by itself from solids open to the sky, so it does not wait.
6. **HandWork:** contact at `t01 = 0.5` is the frame the switch flips and the door starts to move.
7. **MIND never reads `Player`'s transform** to choose where to search: only `Mind`, `BeamCaught`, `Switched`, `DoorC`, noises, friends. VERIFY will move the agent
   away silently and check that nobody follows.
8. **GAUGE draws near today's radar without editing `hud.rs`.** `spec/FOR-DISC7.md` tells wave 7's DISC7 how the moon sits on his ring (his arcs: alert 262 to 98 deg, health
   98 to 262 deg clockwise from the top; the moon hangs outside, lower left).
9. **PAINT:** a new uniform field lands in Rust first, the shader second. Beam wedges read `Beams`, inside/outside reads `Enclosure.camera`.
10. Law structs: `pub struct XLaw { .. }` with `Default`, every field's unit and bounds in its doc line, `k_` coefficients at 1.0. A sweep test runs all low, all default, all high.
