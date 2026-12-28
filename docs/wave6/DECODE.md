# Wave 6 DECODE — spoken → decoded → where it lands

`FLAG` = inferred, may be wrong; a cheap thing for the owner to correct. Council: improve wording, never drop a row.

| id | Spoken | Decoded | Lands in | FLAG |
|---|---|---|---|---|
| A1 | Intrude, extrude, join, deform, reshape, morph | A pure mesh-operator library (extrude, inset, bevel, loft/join, bend/twist/taper, displace, blend between shapes) and models rebuilt with it | co_body (mesh), rig.rs, gear.rs | "Intrude" = inset / cut-in |
| A2 | 3 variations of soldier bodies, heights, morphologies | 3 enemy body types with real differences in height, mass and silhouette; hit boxes follow | co_body archetype/hitbox, rig.rs | |
| B1 | twist for head, knees, ankles while aiming, walking up or low, side stepping, jumping | Joint twist and foot adaptation: head/chest counter-twist, knees and ankles on slopes and stairs, strafing, jump take-off and landing | co_motion, animation.rs | |
| B2 | rolling on the floor | Dodge roll, playable | co_motion, player.rs, input | |
| B3 | projections rag dolls after explosions | Bodies thrown by blasts: launch, spin, ragdoll, settle; survivors get up | co_motion ragdoll, bots.rs | |
| C1 | specific colours for muzzle flashes per weapon, per weather | Muzzle flash colour, size and shape from weapon × weather/temperature | render.rs, fx.rs, co_combat | |
| C2 | fumes evaporating in the air after shooting | Gun smoke that leaves the muzzle, drifts with the wind and thins out | fx | |
| C3 | shadows while the bodies are hiding the lights emitted by the guns | Muzzle light casts real shadows of bodies on walls and floor | render.rs, world.rs | |
| D1 | see the shadows and deduct they should start searching | Enemies notice the player's CAST SHADOW (sun, lamp) without seeing him, then investigate | co_ai senses/mind, bots.rs | |
| D2 | start pointing their weapons at the target if suspicious before deciding to shoot | A visible "challenge" stage between suspicious and shooting: weapon raised, tracking, hesitation | co_ai, bots.rs, animation.rs | |
| D3 | 3 rankings: accurate, fast, behaviour changes (straight to the alarm) | 3 ranks; rank changes aim, reaction AND decisions; readable on the uniform | co_ai skill/mind, co_world missions, wardrobe | |
| E1 | knife: kill, take hostage, defuse a bomb, cut a rope | One knife, 4 context actions; hostage = human shield | co_combat, player.rs, co_motion, props | |
| E2 | pile of oil cylinder tanks roll down, spill, then lit | Rope-held stack of oil drums: cut → roll down a slope → spill oil → oil can be lit | co_destruction, props.rs, maps | |
| E3 | shoot at the gun or hand to disarm | Hit on weapon or hand drops the gun | co_ballistics, co_combat, bots.rs, gear.rs | |
| E4 | disarmed enemy may find another weapon | Disarmed AI looks for a nearby weapon, else melee, alarm or surrender | co_ai, bots.rs | |
| E5 | 3 stars turning with their tails around the head | Stun state for enemy or player, 3 comic stars with trails orbiting the head | state.rs, fx, bots.rs, player.rs | |
| E6 | sleeping gun shooting syringes | Dart gun, delayed sleep, sleeping body can be found and woken | co_combat, co_ballistics, co_ai | |
| E7 | combat dogs, dog master holding leashes, releasing, running, jumping, biting | Quadruped dog (model, gait, AI) + handler with a visible leash; heel → alert → release → chase → leap → bite → shake off | new co_body/co_motion/co_ai modules, plugin | |
| F1 | Ambient occlusion, particles, volumetric light, motion blur, procedural noise, roughness map, hdri sky | Render features that survive the ink/cel look, within the frame budget | render.rs, shaders | "hdri" = a procedural sky baked to an environment map, no downloaded HDRI |
| F2 | cone lights under street lamps, destructible lamps | Spot cones with visible beam; shooting a lamp kills its light, cone and shadow, and helps stealth | world.rs, render.rs, destruction, co_ai light | |
| G1 | complex and dynamic writing sound system for the onomatopoeia | A DRAWN sound engine: words grow vowels with duration, last, fade and scale by loudness, distance and context. Listed: shhh crash shrack tsss tink ting bong blam boom gloo bloop wooo | fx/lettering | The game has no audio at all today; read as LETTERING only |
| G2 | snow crunch + footprints, casings on wood, bomb ticking bigger as the player nears and time runs out | Named context cases G1 must nail, plus footprints left in packed snow and a timed bomb objective | fx, props, mission.rs | |
| H1 | animations and directions for all levels, enemies lighting cigarettes | Idle life directed per level: cigarettes (small light + smoke), warm hands, talk, lean | co_ai, co_motion, missions data | |
| H2 | hats blowing off in a big wind gust | Global wind with gusts; a gust can take a soldier's hat, he reacts and may fetch it | new wind resource, rig.rs, bots.rs | "rafale" = gust |
| I1 | bigger, better sky boxes, clouds | Larger skies and far landscape, layered moving clouds | render.rs grade/sky shader, maps | |
| I2 | improve the boats, add a submarine | Better boats (M4, M6), one proper docked submarine (M11 has a capsule placeholder) | co_world maps | "somewhere" = M11 lair first |
| I3 | vegetation generation, topography, erosions | Procedural plants with varied forms; eroded terrain relief that walk grid and routes follow | co_world | |
| I4 | more pencil strokes, mathematical noises, breaking too controlled patterns, lavish styles, slight mistakes | Hand-made ink: stroke jitter, overshoot, uneven hatching, rare misregistration; richer pages at key moments | ink_post.wgsl, cel.wgsl | |
