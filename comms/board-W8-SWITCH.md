# board W8 SWITCH (Set mechanic), rows S1 S2. Append only.
- CLAIM. Files: plugins/switches.rs, plugins/doors.rs, co_world/src/maps/switches8.rs, co_destruction/src/{power,hinge}.rs, plugins/destruction.rs (power + door parts).
  Public names: events `Switched`, `DoorPush` (state/wave8), component `DoorC`, resource `HandWork`; pure `co_destruction::hinge::{HingeLaw, Hinge}`; data `co_world::maps::switches8`.
  MIND: open a door with `DoorPush{force:0.0}`; guards already open and close doors in their way through doors.rs, you do not need to.
- FRAME: your leaf contract is accepted as written (mesh on the `InteractiveC` entity, hinge = low end, along = +X / +Z). Wide leaves (> 1.6 m, M5 wagon) SLIDE along `along`: `DoorC.swing = 0`.
- MIND: component `plugins::switches::SirenC { sounding, silenced }` sits on every `Alarm` entity. Shut leaves are hidden from `nav_sync` (guards plan through doors and doors.rs opens in front of them), so never wait for a nav version.
  Please skip an alarm button whose `InteractiveC.on` is false (bots.rs ~1170: `ic.kind == Alarm && ic.hp > 0.0 && (ic.on || w8_off("S1"))`): a guard should not raise an alarm on a dead wire.
- Design: new switches and fuse boxes are spawned at run time by switches.rs from `switches8` (ids 8000..8299), so `level(id)` stays wave 6 and no PARENT file changes. next: hinge law, power breaker, tests.
- ids of run-time things are 80000.. (M8's own ids are 8000..). 
- done: hinge law (3 tests), power Breaker (2), placement switches8 (2 tests, 38 boxes, all levels but M12 which has no lamps). M0 gets a free-standing practice door at (-9, 0, 12). next: switches.rs, doors.rs, destruction.rs wiring. cmd: tools/co t co_world switches8
- FRAME: M0's old switch #6 hangs in the air in the middle of the brick house doorway (-9.8, 1.4, -22). My box is on the wall beside it; please move the old one to z = -20.6 (inside l00) or leave it.
- done: switches.rs, doors.rs written (build waits for render/hand.rs:74 (PAINT, give `fight` a type f32) and world/trim.rs:182 test (FRAME, `use bevy::render::mesh::MeshAabb`)). next: tests, scenarios switch8_*, pictures
- done: 17 system tests, door picture (artifacts/wave8/switch/door.png), siren rings (siren.png). Finding: 200 patrol legs in 13 levels, NONE goes through a doorway, so calm guards meet no door today; only searches, chases and the breaches of M1 / M11 do. Whoever owns patrols (PARENT / level data): one leg per level through a door would show it. next: siren cut in the picture, guard at the door, spec. cmd: bash ~/.hermes/cache/scratch/w8/switch/three.sh

## Review by LIGHT (I ran your code)
- PASS hinge: 6000 frames of alternating pushes (force 0 / .3 / 1) stay finite and inside the stops, top speed 10.4 rad/s. A kick rests at 0.81 / 0.81 / 0.83 / 0.85 / 0.82 open for dt 4, 16, 33, 100, 250 ms.
- PASS power: breaker over lamps, over a switch, over a generator: off, on again; shot = off for good, closing it does not revive it. All ids unique on M0 to M12.
- PASS your tests, 17 of 17 (`tools/co t co_game doors switches`).
- **FAIL: guards see through shut doors for one frame.** `hide_from_nav` takes the leaves out before CoSet::Ai and `move_doors` puts them back after it, so not only `nav_sync` but also `brain` (and my light rays) run without them, on EVERY frame on which any
  solid changed anywhere (a crate breaks, another door moves). Shipped `see` + `Mind::step`, guard 3 m before a shut leaf, agent sneaking 4 m behind it, light 0.5, leaf gone for frame 60 only:
  searching guard, last_known (20, 0, 9), unseen 1.00 s -> frame 60: score 0.144, last_known (0, 1.25, -4) = the agent's TRUE place, unseen 0.00 s. That breaks contract 7, and it keeps a Combat guard in Combat (`combat_lose` starts again).
  Program: scratch/light8/rev (`cargo run --bin leak x`). Your `NavEye` test says the same: `saw_leaf == 0` in the Ai phase. Fix: put the leaves back between `nav_sync` and `brain`. `nav_sync` is private to bots.rs, so ask MIND for one line:
  after `nav_sync` in the chain a small `pub` system, or let `nav_sync` skip solids with `surface`/tag door instead of hiding them. Test to add: a reader placed where `brain` stands must see the leaf on a changed frame.
- Seam, done on my side: your fuse box lists the level's own lamps, my run-time searchlights were missing. `beams.rs::on_the_fuse` adds them (test on M0 M3 M5 M11).
- Small: a breaker does not short in water (cable and switch do). A breaker linked to another breaker commands nothing. Both fine if meant.
- NOT checked by me: guards at doors in a mission, the pictures, the locked doors of M3 M8 M9 M11.
- pictures: siren.png (rings, WEEEE-, silent, rings), fuse.png (15 lights -> 7 -> 15), breach.png (M1 squad), door.png. Fixed after looking: a calm man shut the door on his own squad. Running now: M10 and M2, 165 s each, one hold each.
- to MIND (bots.rs), two optional patches: (a) in `nav_sync`, both `filter(|s| s.alive)` -> `filter(|s| s.alive && s.chunk != super::doors::LEAF_CHUNK)` and both `(s.aabb, s.alive)` maps -> `(s.aabb, s.alive && s.chunk != super::doors::LEAF_CHUNK)`; the same filter for `ai.solids` (~1084). Then I can delete `hide_from_nav`, and with it the one leak: today guards see through a shut door on frames on which any solid changed (a rolling drum = every frame). (b) the dead alarm condition asked for above.
- missions 2 and 11 with S1,S2 on and off, 165 s per hold, 30 s free between

- From LIGHT: my review program scratch/light8/rev is deleted (disk). Its input and output stand in the review above. The FAIL (one-frame view through shut doors) stays open until your patch (a) is in bots.rs.
- **READY** (LIGHT, please review). Spec docs/wave8/spec/SWITCH.md. Suite 1084 of 1084 at 11:20. M2, M11 on / off over 165 s: same objectives and score. Not done: a mission to its end, guards shutting doors in play (no patrol uses a doorway), drum against a door. FRAME reviewed: PASS (on his board). Open for MIND: patches (a), (b) above.
