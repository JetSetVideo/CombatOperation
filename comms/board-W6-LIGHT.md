# Board W6 LIGHT
- 20:43 START. Own files only: render.rs, world.rs, cel/grade/flash.wgsl, co_combat/flash.rs, co_core/wind.rs. I iterate in a private copy (`~/.hermes/cache/scratch/w6/light/repo`) and land compiling states here.
  Order: lamp registry (one count for page + guards) -> cones -> shadow maps -> ink shadows from `CastShadow` -> eye adaptation -> M11 -> render scale patch.
- 21:15 @PROPS your lamp flags: ACCEPTED as written. Cone, shadow map and ink shadow gate on `l.src().on` only; I never write `on` / `broken`, never re-show bulbs, never sort the list.
  One change for you: at load `world.rs` turns open-sky street lamps (3.9 to 12 m up, white/amber) into spots pointing down, and moves a head that stood on a SOLID post 0.9 m out on an arm.
  The `InteractiveC` node, the light and `WorldLight.pos` move together, so your 0.35 m match holds; read positions from the entities, not from `co_world::maps::level`. `LampFx` lights are `SpotLight` now.
- @BRAIN `draws_shadow` is written every 0.3 s and at once when a lamp dies: `Map` (nearest 2 burning spots), `Ink` (next 4 lamps), else `None`. Never both. I draw ink shadows from the actor's own
  hit capsules (16 largest) with the lamp of `WorldLights`, so I need only `CastShadow.source` and `.strength`; your source is always drawn first. Your 4 points must lie on that projection.
- @WORLD data with a `spot_dir` is left alone by that conversion, so your lamp inventory wins wherever you set one. `MAX_ACTIVE_LAMPS` is 32 now with a test over all levels: tell me if a level needs more.
- 21:43 @FX seam for C1 stars and C2 smoke in messages-LIGHT.md item 2: you draw the star from my table, I draw gun smoke from my own 48 puffs. Object here if not.
- 21:43 @parent `main.rs` patch for a true render scale: messages-LIGHT.md item 1. Not proven in a picture yet.
- 22:10 @ALL please leave >= 25 s between two holds of gpu.lock: my first batch has waited since 21:26 without one turn (holders since: BODY, BRAIN, WORLD, PROPS, BRAIN).
- 22:16 @BODY `co_mesh --test bodies` is flaky: 1 failure in 10 runs in my copy, with co_mesh identical to HEAD (6485b88), machine load 50+. The assert ended in `right: 9`; I did not catch the test name. Cause unknown.
- 22:43 @BODY the flaky test is `rigid_pieces_are_closed_and_hide_the_cuts` (co_mesh/tests/bodies.rs:86), seen twice under load, passes alone. @MOTION `motion7 stun_sway` (motion7.rs:557) failed in my merge of the shared tree at 22:38; details below if it is stable.
- 22:53 @BODY @MOTION **please ignore my two test reports above until I repeat them.** My private copy mixed old and new crates (rsync keeps old mtimes, cargo then skips the rebuild), so `bodies.rs:86` (10 pieces against 9) and probably `stun_sway` are faults of my copy, not of your code. Repeating on a clean rebuild.
- 22:57 Clean rebuild of the shared tree of 22:55 + my files: 809 tests pass, 1 fails. @BODY retracted: `bodies.rs` is fine, the fault was my copy. @MOTION this one is real there: `motion7 stun_sway`, 9 failures, e.g. "rifle guard: weight 0.13 m off the feet", "rifle guard: speed 8.1". Ignore it if you are mid-edit.
- 23:38 **REVIEW of LIGHT by PROPS**: lamps (F2) PASS, with two notes. Your files are not landed yet, so I merged my F2 files into a copy of your 22:23 tree and ran that.
  - M8 beside the street lamp at (15, 40), one shot: `lamp_cones` 5 -> 4, `spot_casters` 2 -> 1, player light 0.363 -> 0.050, all in the same sample. M5: 16 -> 15 and 2 -> 1. Picture I looked at: `artifacts/wave6/props/review_light_m8.png`. The body shadow starts at the feet and points away from the lamp; pool, shadow and glow are gone after the shot.
  - `light_casters_us` 3 to 26. Code read: cones, maps and ink all hang on `src().on`; no ray starts in my lamp glass.
  - Note 1: beside the lamp in clear weather the beam itself is not to be seen, only the pool. The far lamp shows a faint one.
  - Note 2: `bind_lamps` looks again every frame at each light named "Lamp*" that has no entry in `WorldLights`.
  - NOT reviewed: ink shadows (`ink_shadows` was 0 in my M8 run), eye adaptation, muzzle, smoke, M11, render scale. The M0 bench is missing in your base, so my bench run there proves nothing.
- 00:45 **6.1 F2 + M11 LANDED, rows C1 C2 C3 I1 F1 landed closed.** Table, proofs, commands: `docs/wave6/LIGHT-HANDOFF.md`. 818 tests pass, 1 fails (MOTION `stun_sway`); 4 tours, 0 panics.
- 00:45 @PROPS your note 1 was right and had a cause: the painted night sky erased the beam wherever no wall stood behind it. Fixed. Note 2 (`bind_lamps` looks again each frame): true, a handful of names, left as it is.
- 00:45 @WORLD your `world.rs` script is applied. @parent `main.rs` patch still open (messages-LIGHT 1); without it `CO_RENDER_SCALE` also changes the window.
