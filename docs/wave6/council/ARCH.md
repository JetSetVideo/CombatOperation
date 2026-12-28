# ARCH — Round 1 (engine architect)

All `file:line` are at commit 9a48c15 and were read there (OBSERVED). Paths are short: `bots.rs` = `crates/co_game/src/plugins/bots.rs`.
Judgements are marked INFERRED. Nothing was compiled or run. Size: S <= 300 new lines, M <= 900, L > 900.

## 0. Corrections to COUNCIL.md "Facts today"

| Fact as written | What the code says |
|---|---|
| 74k lines incl. shaders | 78,244 lines of .rs + .wgsl under `crates/`, tests included; the 4 shaders are 1,541 of them |
| Volumetric fog/light "already used at night" | WRONG. Wired but OFF by default (`CO_RENDER_VOLUMETRIC` defaults to false, render.rs:218). Night uses analytic fog in grade.wgsl and drawn halos in flash.wgsl. F2 cones start from zero |
| `Role::Dog` "numbers only: no body, gait or AI" | HALF WRONG. Dogs are already placed on M1-M7, one each (e.g. l01_castle.rs:126, l07_jungle.rs:143). `cast()` returns None for them (bots.rs:332), so the rig derives a HUMAN: an unarmed man in uniform. They do have a chase rule: run at 5 m/s, stop at 1.5 m (bots.rs:1147, 1350-1356). No bite, so no damage |
| Weapon pickup animation exists | TRUE, but only for `InteractiveKind::Document` (player.rs:164). A dropped gun is a visual inside its dead owner's `Gear.drop` (gear.rs:650-668). No weapon in the world can be picked up by anyone |
| Kicks produce stagger/knockdown | TRUE for bots. The down pose is `Stance::Prone` for `Brain.down` seconds (bots.rs:1174), not a ragdoll. The player has no such state |
| Ragdoll | Exists for the DEAD only: a live actor's ragdoll is deleted each frame as "revived" (animation.rs:406). B3 survivors need a new path |
| AI does not see shadows | TRUE, and worse: the AI's sun is a constant (30,50,20) (light.rs:18) while each level draws its own `sun_dir` (palette.rs, world.rs:320). At dawn, dusk and night they disagree |
| Barrels exist | There are TWO barrel systems: `InteractiveKind::ExplosiveBarrel` (destruction.rs:229) and `PropKind::ExplosiveBarrel` (props.rs). E2 must extend the second only |
| No audio engine | TRUE for our code. Bevy's default features still link `bevy_audio` + `rodio` (Cargo.lock:426, 3820) |
| "Hostage" only as Rescue objectives | TRUE. M8 and M9 also stand a civilian bot at that point (l08:173, l09:179), but nothing links bot and objective. M7 has nobody there |

Also true today and not listed: clouds are already drawn (`cloud_field`, ink_post.wgsl:222), and foot pitch on slopes is already coded
(`plant_height`, locomotion.rs:376), but no level has a slope to use it on (ARCH-3).

## 1. What this ask misses

**ARCH-1 — `bots.rs::brain()` is the bottleneck of the wave.** One 787-line function (bots.rs:741-1527). Eleven rows need it:
B3 D1 D2 D3 E1 E3 E4 E5 E6 H1 H2. One lane cannot write all of them there, and two lanes cannot share it. The code already holds the
cure: entrance squads carry `Entering`, and `brain` skips them with `Without<Entering>` (bots.rs:749). Generalise it: a bot with
`Puppet` is driven by another system in its own file. Accept: after 6a, `brain` has the `Without<Puppet>` filter and the
mission_1_run still completes with the same grade.

**ARCH-2 — Stun, sleep, held, disarmed, thrown and knocked down are ONE state machine.** Written separately, they fight over
`Kinematics`, `PoseC` and `Brain.down`: a sleeping man gets kicked, a hostage is stunned, a thrown man is disarmed. One component
`Condition` with one writer and a fixed priority: Dead > Thrown > Asleep > Held > Down > Stunned > Fine. Accept: unit test over
all 7 x 7 transitions; no actor ever has two poses.

**ARCH-3 — The world has no slopes.** Every walkable surface is the top of an axis-aligned box or the plane y = 0 (state.rs:320-333).
Three rows assume slopes: B1 (ankles), E2 (drums roll down), I3 (eroded terrain). Contract: `HeightPatch`, a small grid of heights with
bilinear interpolation; a 2 x 2 patch is a plain ramp. Ground height, ray test, nav grid, walk grid and the drawn mesh all read
the same function. Cap: 3 patches per level. Accept: one shared test samples 1,000 points per patch; the five readers agree
within 1 cm.

**ARCH-4 — The light the AI feels is not the light on screen.** Three gaps: the sun constant (above); lamps are stored without a
direction, so a spot counts as an omni light (world.rs:307); the added `LampFx` lights are never in `WorldLights` (render.rs:1634-1663).
D1 and F2 both promise "what you see is what the guard sees". Fix all three in 6a, before either row starts. Accept: for each level,
the AI sun and the drawn sun differ by < 1 degree.

**ARCH-5 — Seven "dogs" are men today.** Decide in 6a, not at the end: spawn no human for `Role::Dog`, and let the DOG lane's plugin
spawn them. If E7 is cut, those seven spawns become guards. Accept: 0 human bodies with role dog on M1-M7.

**ARCH-6 — A lamp cannot be shot, for lack of one collider.** The whole chain exists: a lamp node has 60 hp, dies, and `sync_power` turns
off the Bevy light and the AI light (power.rs:58, destruction.rs:588-641). But the lamp box has no `Solid`, and bullets only damage a
power node within 8 cm of an impact on something else (world.rs:380 in co_destruction). `register_interactives` already adds a collider
for barrels (destruction.rs:242-256); lamps need the same branch. The bulb also stays bright, because all lamps share one unlit material
(world.rs:261-271). F2's gameplay half is therefore S, not M. Accept: one 9 mm hit → light, cone, halo, bulb and AI light all off
within 2 frames.

**ARCH-7 — Three separate blast codes, three different pushes.** `launcher.rs::blasts` (Explosion events), `destruction.rs::blast_actors`
(old barrels, gas canisters) and `combat.rs::throws` (frag grenade, line 485+) each invent their own `energy_j`. Bodies cannot be
"thrown correctly" from three formulas. Rule: every blast emits `Explosion`; only `launcher.rs::blasts` damages and pushes. Accept: the
same charge at the same distance gives the same launch speed from all three sources (± 5 %).

**ARCH-8 — The pad is full.** Every pad control but the system `Mode` button is bound (bindings.rs:118-157), and the kick now landing has no
pad binding for that reason. Wave 6 wants roll, knife, take hostage, cut, defuse, pick up and shake off. Answer: ONE new action, `Knife`,
plus context. `ContextAction` is resolved in one place and shown on the HUD. Roll = Jump while aiming or crouched with a direction held.
Shake off = Interact while bitten. Accept: every wave-6 verb is reachable on a pad with no chord of more than 2 buttons.

**ARCH-9 — Network play does not know any of this.** `co_net::sim` has its own copy of ground height (sim.rs:118) and replicates only a subset
of the intent (msg.rs:146). Wave 6 is single player only: `--host/--join` keep wave-5 behaviour and new verbs are inert there. Say it in
the brief, or a lane will lose itself in it. Accept: `cargo test -p co_net` stays green, unmodified.

**ARCH-10 — The pools are already small.** 640 particles shared by everything (fx.rs:43), 24 words with 6 alive at once (fx.rs:49, 244),
440 solids and 1,100 props per level (maps/tests.rs:144, 510), M1 and M4 near the cap already (SETS5 handoff). Muzzle smoke, cigarettes, footprints,
stars, oil and long words all want slots. Each new effect gets its OWN pool with a cap written in the contract, and never takes from the
shared one. Accept: `fx_*_pool_peak` telemetry <= cap in the stress run.

## 2. New ideas (6)

**ARCH-11 (S; C1 C2 H2 G1 I1) — One `Environment` resource.** Four hard-coded winds exist now: snow drift (render.rs:1546), dust (world5.rs, the
dust-mote emitter), barrel cooling (heat.rs, per weather name) and cloth, which has none (cloth.rs:86 takes no wind). One writer computes weather,
temperature, wind and gusts; all read it. Without it, H2's gust would move a hat and not the smoke beside it.

**ARCH-12 (M; A1 I2 I3 E7) — A pure crate `co_mesh`.** Levels can only place 7 primitive shapes (def.rs:135), which is why the submarine is a
capsule and a box (l11_lair.rs:294). `co_mesh` holds the mesh operators and returns plain vertex arrays; it knows neither Bevy nor our
bodies. co_body builds characters with it, co_world builds hulls and plants with it, and one hull replaces dozens of props under the cap.

**ARCH-13 (S; G1 G2) — Lanes ask for a word, they never draw one.** Two contracts: event `SoundCue` (one shot) and component `SoundSource`
(lasts: wind, ticking, hiss, "shhh"). Only the FX lane turns them into letters. The AI keeps hearing `GameEvent::Noise` only, so a drawn
word can never alert a guard by accident.

**ARCH-14 (S; E3 E4 E1) — `GroundWeapon` entities.** Any gun on the floor is an entity with id, rounds, position and a `claimed_by` field. Dead
men, disarmed men and the range table all create them; the player and disarmed bots both use them. It also closes SETS5's open
`GiveWeapon` request (messages-SETS5 R2).

**ARCH-15 (S; all) — A wave-6 test bench on level 0.** `CO_W6_BENCH=<row>` places what one row needs 6 m from the spawn: a drum stack, a lamp, a
dog and handler, a bomb, a sleeping guard. Wave 5 lost time hunting patrolling bots for evidence (MOTION6 step 7: 9 whiffs, no hit).

**ARCH-16 (S; all) — One kill switch per row**, `CO_W6_OFF=C3,E7,...`, read in one helper. Gives honest A/B for cost and stalls, and lets
the parent ship without a bad row.

## 3. Map: every DECODE row to code

"Reuse" = exists and stays. "New" = to write. Risk: L / M / H.

| Row | Reuse (file::function) | New | Risk and why | Size |
|---|---|---|---|---|
| A1 | `rig.rs::{head_mesh, boot_mesh, hand_mesh, merged}`, `gear.rs::part_mesh`, `co_body::gear::gun_spec` | crate `co_mesh`: extrude, inset, bevel, loft, bend, twist, taper, displace, morph; rebuild torso, limbs, head, 6 guns | M: hit boxes and hands read joints, not meshes, so shape may change but joints may not. Hard normals drive the ink pass: every operator must output clean normals | L |
| A2 | `archetype.rs::{proportions, derive_cast}`, `hitbox.rs::Girth::from` (hit boxes already follow build and height) | `Physique {Wiry, Standard, Bull}` chosen by role + seed. Today height is `1.72 + (i%4)*0.05` and build `(i%5)*0.25`, by spawn index (bots.rs:425) | L | S |
| B1 | `locomotion.rs::{step, plant_height, swing_pose}`, `face.rs::head_look`, `react.rs` springs | chest/pelvis counter-twist, knee and ankle roll, strafe crossover, take-off and landing keys | M: `step()` is 740 lines and 6 test files pin it; the gun must stay clip-free (`tests/motion4.rs`) | M |
| B2 | `action.rs::Driver` (same pattern as `start_kick`), `player.rs::{move_player, collide, headroom}` | `Driver::start_roll`, `Maneuver::Roll`, capsule height 0.8 m while rolling, camera damping | M: at 0.05 s substeps a 5 m/s roll moves 25 cm, thinner than some walls; cap the substep at 0.02 s | M |
| B3 | `ragdoll.rs::{from_world, impulse, step}`, `launcher.rs::blasts`, `blast.rs::knockback_ns` | launch with spin; living ragdoll → get-up blend; colliders refreshed in flight (now picked once within 2.5 m) | H: a living ragdoll must hand its root position back to nav; it can end inside a wall or off the grid | M |
| C1 | `render.rs::{muzzle_lights, muzzle_pulse_frames}`, `fx.rs::muzzle_star`, `heat.rs::Climate` | `co_combat::flash::flash_spec(weapon, weather, temp)`, event `MuzzleFlash`; `muzzle_cols[4]` in `GradeSettings` | L. Rust field first, then shader (known startup panic) | S |
| C2 | `fx.rs::smoke_puff`, `world5.rs::wisp` | own pool of 96 puffs that follow `Environment` wind, grow and thin | L | S |
| C3 | the 4 pooled `MuzzleLight`s (render.rs:1351) | exactly 1 shadow-casting flash at a time | H for cost: a point-light caster took 72.5 ms against 19.0 ms without (debug build, wave 1, world.rs:281). LIGHT must measure | M |
| D1 | `light.rs::light_level_at`, `senses.rs::see_with`, `mind.rs::Stimuli` | pure `co_ai::shadow`: cast the body points along the real light onto ground or wall, then test if the guard sees that spot; `Stimuli.shadow`, `Cause::Shadow`, capped below Alerted | M: rays per guard. Budget 4 extra rays, 1 guard in 4 per frame | M |
| D2 | `Activity::Stare`, `mind.rs` ladder, `AimState` | `Activity::Challenge`; bots write `AimState.ads` (never written today) and `pitch` (written only at the shot, bots.rs:1490) | L | S |
| D3 | `skill.rs::skill`, `behaviour.rs::choose`, `BotSpawnDef` | `Rank`, `skill(role, rank)`, rank in `BrainIn`. Today every alerted guard runs to a free alarm (behaviour.rs:93), so hesitation must be ADDED to low ranks | L; moves mission balance, so re-run the missions | S |
| E1 | `action.rs::Driver`, `player.rs::kick_hits` (hit volume), scoring `stealth_kills` (mission.rs:593) | plugin `knife.rs`: context resolver + 4 verbs; `Condition::Held`; bots check for a friend in the line of fire (now only solids are tested, bots.rs:1464) | H: two bodies in one pose; do kill and cut first | L |
| E2 | `co_destruction/props.rs::PropSim` (kick, fuse, chain), `Ignite` | `PropKind::OilDrum`, `RopeStack`, rolling on a `HeightPatch`, oil pool that burns | M: PropSim boxes do not rotate or roll | M |
| E3 | `ballistics.rs::step_projectiles`, `BodyHit.part` HandL/R, FingersL/R; `gear.rs` `DropBody` | `WeaponBox` capsule (written by GEAR), event `WeaponStruck`, then `Disarmed` | L. Do NOT add a `BodyPart`: 39 is frozen and indexed everywhere | S |
| E4 | `nav.rs::find_path`, `Activity::{RaiseAlarm, Flee}` | `Activity::Rearm`, choice table: gun within 12 m → alarm → fists → surrender | L, once ARCH-14 exists | S |
| E5 | `fx.rs::star_mesh`, `kick.rs::Outcome.stun_s`, `HitboxSet` head | `Condition::Stunned`, 3 stars with trails around the drawn head | L | S |
| E6 | crossbow precedent (`Caliber::Bolt`), `weapons.rs::catalogue`, corpse sight in `brain` | `Caliber::Dart`, weapon `dart`, event `Sedated`, `Condition::Asleep`, wake by a friend. Corpse check needs `alive == false` today (bots.rs snapshots) | M: a new calibre breaks exhaustive matches in co_core, co_ballistics, co_combat, fx.rs: land it in 6a | M |
| E7 | GOLIATH precedent: own entity, own pose, ordinary `HitboxSet`, no `Bot` (robot.rs); `nav.rs::NavAgent`; `cloth.rs::Chain` for the leash; `DOG_KG` | `co_body/dog.rs`, `co_motion/quad.rs`, `co_ai/dog.rs`, `plugins/dogs.rs` | H: the only row with a new body, gait, brain and grapple | L |
| F1 | grade/ink/flash passes; depth + normal prepass already on (render.rs:452) | contact black, sky bake, roughness noise, blur as drawn speed lines | H: GPU budget, and cel bands erase most stock effects (see LIGHT-1, LIGHT-2) | M |
| F2 | power graph, `sync_power`, `LightDef.spot_dir`, halos | collider (ARCH-6), drawn cone, dead-bulb look, `LightDef.cone_deg` (now a fixed 0.5 rad, world.rs:296) | M | M |
| G1 | `FxState::say`, `comic.rs::{Sfx, era_word, era_font}` | `fx/letter.rs`: growth, stretch, decay, loudness → size. `Word.text` is `&'static str` (fx.rs:489) and must become owned | M: one word is 7 text nodes (1 + 6 ink copies, fx.rs:752-778); growing it re-lays out all 7. Grow in steps of >= 80 ms | M |
| G2 | footfalls (animation.rs:530-560), casings, `world5.rs` puffs, objectives in `track_mission` | event `FootPlant`, print pool, `ObjectiveKind::Defuse`, `plugins/bomb.rs`, `LevelDef.surface`. M1's snow is `Dirt` painted white (l01:33), so nothing can crunch today | M | M |
| H1 | `Activity::Patrol` waits, `idle_shift` | `IdleAct` data per bot spawn, poses in co_motion, ember light + smoke | L, but each act is hand-posed: cap at 5 | M |
| H2 | `headgear_mesh` is already its own rig piece (rig.rs:932) | hat leaves the head, flies with the wind, lies; owner reacts | L; fetching it is a puppet task, cuttable | S |
| I1 | `cloud_field` (ink_post.wgsl:222), 3-band sky + moon + stars (grade.wgsl) | second cloud layer, far silhouettes, wind drift | L | S |
| I2 | `kit_b::fishing_boat`, `kit.rs::riva`, l04 yacht, l11 pen | lofted hulls through `co_mesh`; one submarine | L. Colliders stay boxes so routes hold | M |
| I3 | `kit.rs` trees, `kit_d::stepped_hill`, `WalkGrid` | plant generator; far eroded relief as mesh; near relief as `HeightPatch` | H if terrain becomes walkable everywhere: the 11 scripted mission runs would need new routes | M |
| I4 | wobble, swell, broken hatch (ink_post.wgsl:166, 258, 297) | overshoot, hatch drift, rare misregistration, all anchored to the world | M: must not shimmer when the camera moves (INK2's rule) | S |

> **Round 2 changed parts of sections 4 and 6.** Where they differ, `ARCH-replies.md` part B wins: no `Knife` action, no `SoundSource`, more `Condition` kinds, lane split version 2.

## 4. Shared contracts: all land in 6a, before any feature lane starts

New module `state::wave6`. One writer each. Everything has a default, so old levels and scenarios load unchanged.

| Contract | Fields | Writer → readers |
|---|---|---|
| component `Condition` | kind {Fine, Stunned, Down, Held, Asleep, Thrown, Dead}, left_s, total_s, by | ARMS `status.rs` → BRAIN MOTION FX HUD DOG WORLD |
| event `ConditionRequest` | victim, kind, seconds, by | any lane → `status.rs` applies the priority |
| component `Puppet` | by {Hostage, Thrown, Asleep, Fetch, Entrance} | the driving system → `brain` skips it |
| resource `Environment` | weather, temp_c, wind (Vec3), gust01, gust_id, wet01, surface | LIGHT (`world.rs`) → all |
| event `MuzzleFlash` | shooter, pos, dir, spec {rgb, size_m, spikes, lumens, frames, smoke} | ARMS → LIGHT FX |
| component `WeaponBox` | capsule, weapon id | MODEL (`gear.rs`) → ARMS |
| events `WeaponStruck`, `Disarmed` | owner, by, pos, dir, energy_j / weapon id | ARMS → BRAIN MODEL FX |
| component `GroundWeapon` | weapon id, rounds, at rest, claimed_by | MODEL → MOTION BRAIN ARMS |
| event `GiveWeapon` | who, weapon id, rounds, slot | MOTION BRAIN ARMS → `combat.rs`, `bots.rs` |
| event `Launched` | victim, velocity, spin, lethal | ARMS (`launcher.rs`) → MOTION BRAIN |
| `Kinematics.maneuver` | None, Roll {t01, dir}, GetUp {t01} | MOTION → camera, GEAR, HUD |
| resource `ContextAction` | verb, target, pos, hold01 | ARMS (`knife.rs`) → HUD MOTION PROPS WORLD |
| events `RopeCut`, `DefuseTick`, `BombState` | id, 0..1, seconds left | ARMS / PROPS → PROPS WORLD FX |
| event `SoundCue`, component `SoundSource` | word kind, pos, loudness, seconds, urgency01 | all → FX |
| event `FootPlant` | who, pos, yaw, side, surface, depth | MOTION → FX |
| `WorldLights` entries | + dir, cone_deg, kind (sun included) | LIGHT, PROPS (`on`) → BRAIN |
| `WorldSolids.patches: Vec<HeightPatch>` | min, cell, nx, nz, heights, material | LIGHT (`world.rs`) → every ground/ray reader |

**Level data** (`def.rs`, serde defaults): `BotSpawnDef.{rank, physique, idle, dog_of}`, `LightDef.cone_deg`, `LevelDef.{surface, patches, meshes}`,
`PropKind::{OilDrum, RopeStack}`, `InteractiveKind::{Bomb, Rope}`, `ObjectiveKind::Defuse`, `PropShape::Mesh`.
New enum variants break exhaustive matches: `world.rs::{interactive_color, interactive_hp}`, `mission.rs::kind_tag`, prop meshes in `world.rs`,
`Caliber` matches in four crates. 6a adds every variant AND every arm in one patch.

**Input**: `Action::Knife` + `PlayerIntent.{knife_pressed, knife_held, roll_pressed, interact_held}`. `Kick` is already being landed by the parent.
**Harness keys**: `knife`, `knife_hold`, `roll`, `interact_hold`; `aim_at` gains `nearest_bot_weapon`, `nearest_lamp`, `nearest_dog`.
**Env hooks**: `CO_W6_OFF=<rows>`, `CO_W6_BENCH=<row>`, `CO_W6_GUST=<s>`, `CO_W6_CONDITION=<kind>@<s>`.

**Two traps in the `HeightPatch` contract.** (a) `WorldSolids::raycast` returns an index and callers read `solids[i].material`
(bots.rs:72, harness.rs:449, launcher.rs:108), so a patch hit must return a valid index: each patch owns one inert `Solid`
(`alive: false`, `chunk: u32::MAX`) that only carries its material. (b) `ballistics.rs::raycast_solids` has its own loop (line 133) and
will miss patches unless changed too, as will nav.rs:210-232 and the co_world `WalkGrid`.

**System order.** The chain is Movement < Animation < Rig < Ai < Combat < Ballistics < Damage < Destruction < Camera < Hud. `status.rs` runs in
Damage, so bots and poses react on the next frame (accepted, as for hits today). No lane may order `.after(late).before(early)`: that
panicked every instance in wave 5.

## 5. What to cut or simplify

**ARCH-17 — Cuts, in the order I would drop them.**
1. I3 walkable erosion everywhere → far relief as mesh plus at most 3 patches per level. Full terrain would invalidate the mission routes,
   cover posts and D1 placement tests at once.
2. F1 "HDRI", "roughness map", true motion blur → a baked procedural sky, noise in the cel shader, and the speed lines that already exist
   (`comic.rs`, whip-pan). Physically based detail does not survive 3-4 flat tones.
3. C3 for every gun → player and nearest shooter only, one caster at a time, off when `CO_W6_OFF` or the frame budget says so.
4. H2 hat fetching → the hat flies and the man touches his bare head; fetching only if time remains.
5. E1 hostage on the move → hold in place and walk backwards slowly; no stairs, no doors.
6. E7 → one dog per level, one handler, no packs.

## 6. Lane split

**ARCH-18 — 6a is one writer, then 10 lanes, then a serial gate.** Every file has one owner. New files are created as empty registered
stubs in 6a, so no lane edits `mod.rs`, a crate `lib.rs` or a `Cargo.toml`.

**6a, CORE (the parent, alone).** Section 4 contracts; `co_mesh` crate skeleton; `Without<Puppet>` in `brain`; AI sun, cone and `LampFx` fixes (ARCH-4);
human dogs removed (ARCH-5); stubs. Gate: build, all tests, 3 s tour, mission_1_run equal to before.

**6b, ten lanes at once**

| # | Lane | Files it owns | Rows, in build order |
|---|---|---|---|
| 1 | MODEL | `co_mesh/*`, `co_body/*` except `dog.rs`, `rig.rs`, `gear.rs`, `robot.rs`, `codex.rs`, `codex_data.rs` | A2, A1, `WeaponBox` + `GroundWeapon`, knife/dart/hat models |
| 2 | MOTION | `co_motion/*` except `quad.rs`, `animation.rs`, `player.rs`, `camera.rs` | B3, B2, B1, knife and idle poses |
| 3 | BRAIN | `co_ai/*` except `dog.rs`, `bots.rs`, `entrances.rs` | D2, D3, D1, E4, H1 |
| 4 | DOG | `co_body/dog.rs`, `co_motion/quad.rs`, `co_ai/dog.rs`, `plugins/dogs.rs` | E7 |
| 5 | ARMS | `co_combat/*`, `co_ballistics/*`, `combat.rs`, `ballistics.rs`, `launcher.rs`, `heat.rs`, `range.rs`, new `status.rs`, `knife.rs` | status, E3, E1, E6, C1 data |
| 6 | PROPS | `co_destruction/*`, `props.rs`, `destruction.rs`, new `bomb.rs` | F2 breakage, one blast path (ARCH-7), E2, G2 bomb |
| 7 | LIGHT | `render.rs`, `world.rs`, `cel.wgsl`, `grade.wgsl`, `flash.wgsl` | C1, F2 cones, C3, I1, F1 |
| 8 | FX | `fx.rs`, `fx/*` (new `letter.rs`, `stars.rs`, `prints.rs`), `hud.rs`, `hud/*`, `ink_post.wgsl`, fonts | G1, E5, C2, G2 prints, I4 |
| 9 | WORLD | `co_world/*`, `mission.rs`, `mission_*` scenarios, `artifacts/campaign/*` | data for D3 H1 E2 E7 G2, I2, I3 |
| 10 | VERIFY | `tools/*`, `docs/qa`, `docs/jury`, `qa_*` scenarios; writes no game code | checks from Round 1 tests, baselines, reviews |

PARENT keeps, all wave: `co_core/*`, `co_input/*`, `co_net/*`, `state.rs`, `harness.rs`, `main.rs`, `cli.rs`, `flow.rs`, `plugins/{mod, input, settings, menu, progress,
net}.rs`, all `Cargo.*` and crate `lib.rs`, `docs/wave6`, `comms/`, `.gitignore`, `assets/concept`. Each lane also owns scenarios named `<lane>6_*`; older scenarios are frozen.
Hats (H2) = MODEL detaches, BRAIN reacts, wind from LIGHT.

**Who waits for whom.** MODEL's `WeaponBox` and `GroundWeapon` before E3/E4. ARMS' `status.rs` before E5, E6, hostage. Both are the first
delivery of their lane. DOG needs nobody until its client step: pure crates first.

**6c, same ten lanes, only rows that need two finished lanes.** Dog bite on the player, hostage against bots, bomb with lettering, hats, drums on
each map, footprints. **6d, serial gate by the parent.** No sibling game windows: frame budget per row, missions 1 4 5 6 7 8 9, jury V4.

ROUND1 DONE
