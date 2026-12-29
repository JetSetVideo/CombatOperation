# SWITCH (Set mechanic): S1 switches, fuse boxes, sirens. S2 doors

`ran` = seen in a test or a run on this tree. `read` = from the code. `guess` = say so.

## What the player sees
- On a wall in every level but M12: a wall switch (cream, 1954 and 1959 wood), a grey **fuse box** with a yellow plate and a red lever, a red **siren box**. A black conduit
  climbs from each. The lever is up when on, down when off.
- F on the tag: `LIGHTS OFF`, `PULL FUSE`, `SILENCE`, `STOP` (a generator). The light goes out when the hand touches, not when the key goes down.
- Alarm raised: every siren on a live wire turns two red blades and holds one long word (`HOUUU` 1954, `WEEEE` 1963 to 1988, `BIIII` later). Take the power away and the word breaks: `WEEEE-`.
- Doors: `OPEN` (upright), `PUSH` (sneaking or low: slower, quiet), `CLOSE`, `LOCKED`. The leaf turns away from him about its hinge, stays where he leaves it, blocks feet, sight and rounds
  while shut. A kick throws it open, or slams it if he kicks it from behind. A lock breaks under a boot, a round within 25 cm of it, or a blast.
- Guards open doors in front of them (they carry the keys), calm ones shut them behind them, never on a friend. M5's wagon door slides.

## Laws and numbers
| Name | Value | Bounds | Where |
|---|---|---|---|
| fully open | 100 deg | 57..137 | `hinge::HingeLaw` |
| damping / inertia, `k_c` | 3.5 1/s, 1.0 | 1..5, 0.5..2 | |
| quiet / hurried hand / kick | 0.8 / 2.6 / 11 rad/s | 0.4..1.2 / 2..4 / 8..16 | |
| bounce at the open stop | 0.25, at most a third of the way back | 0..0.35 | |
| noise | 0.04 + 0.5 (v / kick)^2 | 0..0.1, 0.2..0.8 | a kick 0.54, a hand 0.04 to 0.06 |
| blocks below | `open01` 0.15 | contract | `doors.rs` |
| hand reach | 1.6 m from the feet | contract | `switches.rs` |
| hand job | switch 0.5 s, door 0.6, fuse 0.7, generator 1.2; x 1.5 when quiet; contact at half | | |
| siren | ends by itself after 180 s | | |
| guard reaches for a leaf | 1.5 m before it | | |

`PowerKind::Breaker`: carries nothing, COMMANDS its `links`: while it is open or shot they are dead, on a generator or on the mains. `closed` now counts for every node, so a hand can stop
a generator or silence an alarm. Without breakers the graph answers as in wave 6 (old tests unchanged).

## Files and seams
- Pure: `co_destruction/src/{hinge,power}.rs`; places `co_world/src/maps/switches8.rs` (`boxes(&level)`, `doors(&level)`; lamps and sirens found by place, never by number).
- `plugins/switches.rs` (boxes, the one hand job, `SirenC`), `plugins/doors.rs`, `destruction.rs` (register breakers, `throw_switch`).
- Everything new is spawned at run time (ids 80000..): `level(id)` is unchanged and needs no PARENT file.
- One event for all: `DoorPush { id, by, from, force }`. Door id: moves the leaf. Switch id: the agent toggles, a guard only switches ON. `force` >= 0.7 is a blow.
- `DoorC`: yaw = `swing * open01 * 100 deg` about +Y at `hinge`; `swing` 0 = slides along `along`. `guards_left01` changes only when a guard moved the leaf.
- **Changed against the contract:** the leaf does not bump the nav version. It is hidden from `nav_sync`, because a shut leaf in the grid cuts the route and then nobody comes to open it
  (control test). Price: on a frame on which some solid changed, guards also SEE through shut doors for that one frame; a rolling drum changes solids every frame.
  Clean fix, MIND's file: skip `chunk == doors::LEAF_CHUNK` in `nav_sync` and `ai.solids` (patch on my board), then `hide_from_nav` can go.
- Leaves carry `LEAF_CHUNK` (u32::MAX - 1), not the props' marker, so `props.rs` indexes a shut leaf as a solid. A drum against a door: read, not run.
- Off: `CO_W8_OFF=S1` or `S2`. The entrance swings of wave 6 then draw the doors again.

## Proof
| What | Command | Result |
|---|---|---|
| hinge, breaker | `tools/co t co_destruction` | 41 of 41 (5 new, swept over all bounds). Broken on purpose: no bounce limit, Euler step: each caught |
| places | `tools/co t co_world switches8` | 3 of 3: 38 boxes reachable, on a wall, wired to real lamps, not behind trim; two doors per level; a route never meets a shut one |
| systems | `tools/co t co_game doors:: switches::` | 19 of 19 with the real power graph; one control without the hiding |
| guards' routes | `cargo test -p co_ai --test doors8` | both sides of every shut door are connected for guards |
| siren | `switch8_siren`, `CO_SWITCH8_ALARM=1.5 CO_LIGHT_SPAWN=-0.25,0,-6.5,180` | `artifacts/wave8/switch/siren.png`: rings, breaks off, rings again |
| fuse | `switch8_fuse`, `CO_LIGHT_SPAWN=1.75,0,-6.5,180` | `fuse.png`: 15 lights, 7, 15 (the 7 left hang on other wires) |
| door | `switch8_door` | `door.png`: open 0.05 loud, shut, kick 0.54 |
| squad | `tactics4_entr_m1`, `CO_TACTICS4_TEST_ENTRANCE=all@2.5` | `breach.png` |

Missions, rows on against `CO_W8_OFF=S1,S2`, first 165 s only (lock rule), one run each (ran):
| Level | Objectives on / off | Score on / off | Note |
|---|---|---|---|
| M2 | 1 / 1 | 400 / 400 | the siren rings from about 100 s |
| M11 | 2 / 2 | 1400 / 1400 | one door kicked on the way, nobody stuck |
| M10 | 2 / not run | 1400 / - | siren rings after the alarm |

Found by looking: the open leaf was out of reach from where he had opened it; the leaf stopped on the man who pulled it; the first man of M1's squad shut the door on the third;
M10's fuse box hung behind a shutter.

## NOT proven
- **No mission was run to its end by me** (M2 lasts 1546 s, M10 420, M11 330). MIND runs 1, 3, 5 in full. Later doors on a route rest on the placement test.
- **No patrol of any level goes through a doorway** (200 legs, exact test). Calm guards shutting doors is true in tests only; in play it needs one leg per level through a door (level data).
- Frame cost under load: `doors_us` 3 to 6 us, sirens and boxes not measured. No frame times (shared machine).
- Nobody but me has played it with a mouse or a pad. No sound: the game has none.
- Dogs plan with their own grid and may pass a leaf they should stop at (read).
- In a fight the tag needs the box within 15 deg of the reticle (rule of wave 6): silencing a siren under fire takes aim.
- M0's old switch hangs in the air inside the doorway, as in wave 6. M12 has no lamps, so no boxes.

## What I would cut
The sliding case (one door in the game), the generator crank word, wooden plates.
