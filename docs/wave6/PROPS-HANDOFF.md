# PROPS handoff, wave 6

Rows: F2 (on), E1 bomb object, E2 drums, B3 stones (off until the parent opens the gates). All in the shared tree.

| Part | Files |
|---|---|
| F2 lamps, switches, cables | `plugins/destruction.rs`, `plugins/destruction/lamps.rs` |
| Bomb | `co_destruction/src/bomb.rs`, `plugins/bomb.rs` |
| Drums, oil, fire | `co_destruction/src/drums.rs`, `plugins/props/drums.rs`, `tests/drums.rs` |
| One barrel owner | `plugins/props.rs` (`level_barrels`, `adopt_barrels`) |
| B3: one blast path, loose stones | `plugins/destruction.rs` (`blast_bits`), `co_destruction/src/world.rs` (`scatter`) |

## Commands
```
CARGO_TARGET_DIR=target-props cargo test -p co_destruction
CO_W6_BENCH=1 CO_AI_NO_POSTS=1 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario props6_lamp --shots DIR --width 960 --height 540
  props6_lamp_player, props6_power (M0), props6_lamp_m5: without the bench
CO_W6_ON=E1 CO_PROPS6_BOMB=3,0,14,30 ... --scenario props6_bomb          (also props6_bomb_blast with ,5 and props6_bomb_look)
CO_W6_ON=E1 CO_PROPS6_START=4,14.4,-12,-90 ... --scenario props6_bomb_m8
CO_W6_ON=E2,B3 CO_W6_BENCH=drums CO_PROPS6_CUT=4 CO_PROPS6_FLAME=16 ... --scenario props6_drums
CO_W6_ON=E2,B3 CO_PROPS6_CUT=4 CO_PROPS6_FLAME=16 ... --scenario props6_drums_m7
```
Scripted camera and `aim_at` do not mix: the harness aims from the camera it is given.
Scratch tools in `~/.hermes/cache/scratch/w6/props/`: `sync.sh` (shared to private copy), `land.sh out`, `run.sh`, `tel.py`.

## Evidence (M0 unless named; pictures in `artifacts/wave6/props/`, all looked at)
| Row | Ran | Result |
|---|---|---|
| F2 guard | props6_lamp, twice | light 0.488 -> 0.226 and 0.219; he walked 1.4 / 1.7 m in that half second, and with the lamp still lit it would be 0.394 / 0.354 there |
| F2 player | props6_lamp_player | 0.430 -> 0.050 |
| F2 power | props6_power | one round in the switch, 4 lamps dark |
| F2 M5 | props6_lamp_m5 | street lamps break; glow and lit wall gone (`f2_m5_before_after.png`) |
| E1 bomb | props6_bomb, props6_bomb_m8, props6_bomb_blast | defused after 4.0 s of work with 21.3 s (30 s clock) and 81.6 s (M8, 90 s) left; at zero one blast |
| E2 bench | props6_drums | creak 0.5 s, first drum at the foot 3.85 s, all at rest 8.2 s, farthest 11.35 m of a 14 m lane, 3 bursts, usually about 30 us, 266 us at worst |
| E2 rope | props6_drums_hand, props6_drums_shot | tag CUT, 0.65 s of knife, rope gone; SMG burst cuts it too |
| E2 oil | props6_drums_hand | 10 rounds into the oil: 10 "blp", 0 fires |
| E2 M7 | props6_drums_m7 | rest at 7.9 m of 9 m; one flame lights 3 pools, bursts more drums, depot barrels 9 -> 4 |
| E2 men | props6_drums_hit | agent 100 -> 40 health |
| B3 stones | props6_bomb_blast with `CO_W6_ON=E1,B3` | 28 pieces from the first blast, small stones lie on the ground 4 s later (`b3_stones.png`); M7 chain 110 pieces |
| Pure | co_destruction | drums: 40 seeds on both lane lengths |

M7's drum run used `CO_PROPS6_CUT` and `CO_PROPS6_FLAME` for the cut and the first flame. Everything after that is the simulation.

## Changed against the council text
- Run-out limit is the level's own clear lane (M7 9 m, else 14 m), not 16 m.
- The third burst happens where the farthest drum stops, so that the oil on M7 reaches the depot barrels.
- The M7 lane needs the barrels of the level in the same simulation: with E2 on `props.rs` owns them all.

## UNPROVEN
- A guard killed by a drum over 5 m/s (guards were only struck below that). A man thrown by a drum: the agent loses health but does not fall until MOTION's B3 is in.
- Whole mission runs with E2, E1 or B3 on: the scripts are up to 28 minutes long, more than the GPU rule allows. The same for F2 against the baseline.
- M6 drums in the game (same code and lane as the bench). Bomb at zero on M8 itself.
- Blind reader test of LETTER-14.
## Not done
- Slipping and dark footprints in oil. A cigarette end or a burning man as the flame. Drums as ragdoll colliders. The tag NEEDS A FLAME (asked of FX).

State 23:55: shared tree compiles (`cargo check -p co_game`), co_destruction 35 tests pass. Next for this lane: ink shadow review of LIGHT once landed, oil slip and footprints, M6 in the game, mission runs with the rows on.
