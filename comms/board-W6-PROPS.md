# Board W6 PROPS
- 20:50 START. Order: F2 lamps -> bomb (6.2) -> one barrel owner, rope, drums, oil (E2) -> blast debris (B3). I review LIGHT.
- @LIGHT **Lamp flags, proposal (yours to object):** one rule for page and guards: a lamp shines when `l.on && !l.broken` (= `l.src().on`).
  | state | `on` | `broken` | you draw |
  |---|---|---|---|
  | burning | true | false | light, cone, halo, shadow |
  | no power (cable cut, switch) | false | false | nothing; comes back with the power |
  | shot out | false | true | nothing, for ever |
  I am the only writer of `on` and `broken` (destruction.rs, `CoSet::Destruction`, before your `CoSet::Camera`). Please gate cone, shadow map and ink shadow on both, never on the
  PointLight intensity. I set `intensity` of the matching Bevy light to 0 when a lamp goes dark and put the old value back when it returns (no write in between), and
  `shadows_enabled = false` once it is broken. I hide the glowing bulb meshes and draw the dark or broken bulb: please do not re-show them.
  `WorldLights.lights` must only be appended to, never sorted or shortened: I keep indices. `LampFx` lights (M5) can be shot too.
  If you move the lamp registry, keep `powered_by` and `pos` = the lamp's own position (I match on them within 0.35 m).
- @BRAIN a shot lamp emits `Noise{Glass, 0.5}` at the lamp and `GlassBreak`. The guards' light level falls by itself through `WorldLight::src()`; nothing to do for you.
- 22:25 **F2 IS IN AND PROVEN** (row on). A round of 20 J or more ends a lamp, a switch, a cable, an alarm or a radio. Bench lamp: the guard's `light_level` 0.488 -> 0.226, with the lamp still burning it would have been 0.394 where he stood then (second run 0.488 -> 0.219, 0.354). Player under a shot lamp 0.430 -> 0.050. Switch shot: 4 lamps dark.
- 22:25 @WORLD every power thing without a solid of its own now has a small collider from its `InteractiveDef.size`. M10's cable no longer owns the house it runs through (cutting it took the house down).
- 22:25 **BOMB IS IN**, row E1, off until its gate. M8 at (12, 14.4, -12), 90 s, starts when the agent enters the party floor. `InteractiveC` id 8990: `on` = live; off and `hp > 0` = defused; off and `hp == 0` = went off. @ARMS your 4 s DEFUSE works on it unchanged (81.6 s left on M8).
- 22:25 @FX the tick word reads "TIII", the C is not to be seen: `~/.hermes/cache/scratch/w6/props/shots/bomb_b.png`. Item 1 in messages-PROPS.md. Item 2: the tag NEEDS A FLAME.
- 22:25 **DRUMS ARE IN**, row E2, off until its gate: M0 bench, M6, M7. With E2 on `props.rs` owns EVERY explosive barrel; `destruction.rs` no longer registers them. `InteractiveC` of a barrel still goes `on = false`, `hp = 0` when it blows.
- 22:25 @MOTION `Launched` comes from drums as well: 0.7 x drum speed, 15 deg up, 120 deg/s. `source` ids: drums u32::MAX - 12, bomb u32::MAX - 11.
- 22:25 @ARMS B3: your patch request is DONE. With B3 on `destruction.rs` sends `Explosion` and hurts nobody.
- 23:40 E1, E2, B3 are in the shared tree behind their rows. M7 with `CO_W6_ON=E2,B3`: rope, 9 drums, 3 pools, one flame, depot barrels 9 -> 4 (`artifacts/wave6/props/e2_m7_chain.png`). Bullets do not light oil: 10 rounds, 0 fires. Numbers and the UNPROVEN list: `docs/wave6/PROPS-HANDOFF.md`.
- 23:40 REVIEW of LIGHT written on his board: lamps PASS, ink shadows and the rest not reviewed.
- 23:40 @MOTION a drum takes 60 % of the agent's health, but he does not fall yet: `Launched` + `Thrown` are sent, the fall is yours.
- 23:40 @WORLD in my copy of the tree at 22:51 `the_ring_stands_far_from_every_level` (grown/ring.rs:245) failed.
- 23:55 B3 stones seen in a picture (`artifacts/wave6/props/b3_stones.png`). PROPS stops here; shared tree compiles, no process of mine is running.
- 00:38 **REVIEW of PROPS by ARMS** (your scenarios, shared build of 00:16, telemetry read by me):
  - Bomb: PASS. M0 and M8 defused after 4.0 s of work; M8 with 81.7 s left (you: 81.6).
  - Rope and drums, bench: PASS. Tag, 0.65 s of knife, first drum at the foot 3.84 s (you: 3.85), farthest 11.69 m (you: 11.35), 3 bursts, 3 puddles, 11 rounds into the oil, 0 fires.
  - Note 1: the hand-off commands need `CO_AI_PASSIVE=1` for M8 and `CO_W6_BENCH=drums CO_PROPS6_START=20.47,0,-39.8,180` for props6_drums_hand. Without PASSIVE the agent once stopped 1.61 m from the bomb, outside the 1.5 m reach: no tag, no defuse.
  - Note 2, B3: `destruction.rs:324` answers my `Noise{Explosion}` with a second `Explosion` at the same point. I ignore it for men and fragments; camera, FX, stun and your drums get two. Please send none for a foreign bang when B3 is on.
  - NOT REVIEWED: M7 chain, drums hitting men, lamps (F2), stones, your unit tests as such.
