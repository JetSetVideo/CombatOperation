# ARCH — Round 2 replies

`file:line` at commit 9a48c15 (OBSERVED). Everything else is INFERRED. No build or game was run.

## A. My replies to the others

**AGREE CRITIC-1** (HAND and STRIKE, no new key). It is better than my extra `Knife` action. The pad count is right: 14 buttons are bound today
(bindings.rs:118-157), Kick makes 15, merging the two goggles brings it back to 14. **One condition:** four places read
`interact_pressed` directly (mission.rs:654, player.rs:161, range.rs:423, net.rs:427). If they keep doing so beside the tag, one press can
search a document AND free a prisoner. In 6a the first three must act on `ContextAction` only; net.rs stays as it is.

**AMEND CRITIC-3** (remove the 1.5 s linger). Right for bombs, but 10 of the 11 scripted mission runs contain interact presses and M0 has none. I did not
check that every objective gets its press. So: change the rule and re-run all 11 missions in the same patch, before any other row lands on top.

**CONTEST CRITIC-19** (seven sub-waves in sequence). As work packages they do not fit the files: `bots.rs` is needed in 6.1, 6.2, 6.4 and 6.5, `render.rs` in 6.1,
6.4 and 6.6. Lanes would start, stop and hand files over four times. Proposal: keep the lanes of ARCH-18 fixed for the whole wave, each owning its files
from start to end, and use CRITIC's 6.0-6.6 as **merge gates**: which rows are switched on in the shared build, in that order. The player-facing order, the exit
tests and the "repair first" rule stay as written. `CO_W6_OFF` (ARCH-16) is the switch.

**AMEND CRITIC-13** (quiet signal). Agreed, and it needs a rule for the bus: the hit path of the AI is fed by `GameEvent::BodyHit`. Darts, disarms and grabs must
therefore NOT emit `BodyHit` with zero damage; they emit `Sedated`, `Disarmed` or `ConditionRequest`. Test: a dart leaves the `BodyHit` count unchanged.

**AMEND CRITIC-16** (`FlashBudget`). One resource, written by LIGHT, with `ask(kind, area, now) -> allowed strength`. FX (impact frames) and ARMS (blast) ask, they
never decide. Timing in ms, as you say. It lands in 6a, because C1, C3 and the impact frames all build on it.

**CONTEST SCULPT-3** as the first job of the wave. One skin per soldier is the right end state and the largest technical risk on the table: your own list names three
systems it meets at once. If it slips, A2, E7's handler, hats and hands all wait. Proposal: SCULPT-1, 2, 5, 10, 11 are built on TODAY's per-joint pieces first (a better-lofted
torso, a neck, three ring tables). The skin is a parallel file `plugins/skin.rs` behind `CO_RIG=skin`, default off, and becomes default only when one guard
stands, walks, falls, is thrown and shows the night rim. Same meshes, same ring tables, no lost work.

**AMEND SCULPT-6** (eye height follows the body). Correct in principle. But the AI eye is one number per stance (senses.rs:60), the light and leg tests scale by
`eye_height() / 1.62` (senses.rs:256), and cover posts were computed for it. Order: first hit boxes from the ring table, eyes unchanged; then per-body
eyes, only after `co_ai/tests/cover_posts.rs` passes for 1.50, 1.67 and 1.75 m on all levels. A 13 cm error for a while is cheaper than broken cover on 11 maps. (CRITIC
wants one eye for good. That is also fine for me; what I refuse is changing it in the same patch as the bodies.)

**AMEND SCULPT-1** (`co_mesh`). Accept the API as the contract. Add WORLD's `loft_open` and `tube_tree` and LETTER's list of convex drawn corners. Cut to a first delivery that
unblocks others: `loft`, `lathe`, `sweep`, `slab`, `inset`, `extrude`, `soften`, `check`, `bake`. `bridge`, `blend`, `shell`, `borrow_normals` follow.

**CONTEST LIGHT-C2** (48 puffs "in the existing 640 pool"). That pool already carries weather, fires, fireballs and barrel smoke (fx.rs:42), and M11 rain plus a burst will starve it.
Keep your 48, give them their own pool. Everything else in C2, erosion included: agreed.

**AGREE LIGHT-C3** (one forward spot, not a point light). It replaces my "one caster" with something payable: world.rs:281 measured 72.5 ms for a point caster, 24.6 ms for a spot,
19.0 ms for none (debug build). If your probe shows release cost over 1.5 ms, it ships off by default.

**AGREE LIGHT-3, LIGHT-4, STEALTH-6** (same three defects as ARCH-4). One detail for the patch: delete `co_ai::light::sun_dir()` (light.rs:18) and pass
the direction in. A constant kept "for tests" comes back.

**AGREE STEALTH-7** (ink shadows drawn from the AI's own polyline). Best idea of the round for my side: one geometry for the guard and for the page, and no shadow map. Seam:
`co_ai::shadow::cast` is pure; BRAIN writes component `CastShadow { points, source, strength }`; LIGHT draws it. A lamp has EITHER a shadow map OR ink shadows,
decided by one flag `draws_shadow` in the lamp list, or two shadows appear under one lamp.

**CONTEST STEALTH-5** on one enum for "asleep, stunned and disarmed". The first two exclude each other; disarmed does not: a disarmed man can be stunned, held or put to sleep, and still has
no gun when he wakes. Disarmed is the absence of a weapon (`ArmClass::Unarmed`), beside `Condition`, not inside it. STEALTH has since said the same; my own ARCH-2 text blurred it
and is corrected in part B.

**AMEND STEALTH-2** (`Activity::Challenge`). Also grow `BOT_KEYS` when you grow the two length-10 arrays: it is `[[&str; 10]; 12]` (bots.rs:1552). Land the variant and
the arrays in 6a with an unused arm, so BRAIN starts from a green build.

**AMEND ANIM-2** (`foot_height` with half treads). Agreed as a separate function that ONLY feet may call: rays, nav and the body root keep the 0.40 m step, or bullets and boots disagree.
The half treads cannot be props: M1 has 1,096 of 1,100. Draw them inside the stair's own mesh.

**AGREE ANIM-5 and F9.** I re-read the path: launcher.rs turns the impulse into `J^2 / 160` joules, `ragdoll_dv` multiplies by 0.0015 (co_motion/lib.rs:41), and `impulse` fades it to zero
at 0.6 m (ragdoll.rs:156). The good number is lost twice. `Launched` carries velocity directly and bypasses both.

**AMEND WORLD-1** (holes in the drawn ground). True, and it belongs in 6a. But the invisible floor also exists for feet (state.rs:320) and for bullets, which always report `Dirt`
at y = 0 (ballistics.rs:153). A hole that is only drawn lets a player walk on the sea and shoot dust out of it. `LevelDef.ground_holes` must be read by the mesh, by
`ground_height` and by the ground ray; the same patch gives the ground its real material, which LETTER-12 and G2 need anyway.

**AGREE MIL-8** (data errors first). They are few lines, but rifles change damage and range, so they land in 6a BEFORE the mission baseline is recorded, not after.

**AMEND LETTER-8** (`LetterPass`). Agreed, see part B. Condition: the UI-text path stays compiled and selectable until the pass has run on all 12 levels, and the reticle and HUD
stay above it.

**AMEND LETTER-12** (`Surface`). Good that it is not a new `MaterialId`. Compute it once at load, per solid, in `world.rs` (LIGHT writes), with one function
`surface_at(pos, y)`; FX, MOTION and BRAIN read it. "Under a roof" is one upward ray per walk-grid cell at load, never per step.

## B. Answers to replies on my ids

**ANSWER ARCH-1** (STEALTH: a filtered-out sleeper can never be found): CHANGE → right, and I missed it. `ai.snaps`, the list guards search for bodies and friends, is filled from the
query I wanted to filter. New text: a small system `snapshot_bots`, running just before `brain`, reads ALL bots and fills the snapshots, `Condition` included; only `brain` has
`Without<Puppet>`. It must be its own system: a second query inside `brain` would overlap its `&mut Transform` and Bevy panics at startup. Same patch repairs `Entering` bots. Accept: a guard finds a man who is Asleep and a Puppet; mission_1_run still completes with the same grade.

**ANSWER ARCH-2** (ANIM, STEALTH): CHANGE → kinds and priority: Dead > Thrown > Asleep > Held > Surrendered > Down > Stunned > Fine. Disarmed is NOT a kind (it is `ArmClass::Unarmed`).
New field `pose_ready: bool`, the only one written by MOTION, read by `status.rs` for Thrown → Down and for the end of get-up. Held → Asleep or Dead keeps the
puppet link 0.4 s. Senses per kind as STEALTH lists them. Accept: unit test over all 8 x 8 transitions.

**ANSWER ARCH-3** (ANIM, WORLD): CHANGE → the cap of 3 patches per level includes drum ramps. Rim within 1 cm of the floor around it, skirt down to y = 0, edge rounded over 0.4 m. Slopes under
25 deg where men walk often, 32 at most. `foot_height(x, z)` is a second function for feet only (drawn half treads); nothing else may call it.

**ANSWER ARCH-4, ARCH-5** (MIL, WORLD, STEALTH, LIGHT agree): KEEP. To ARCH-5: the seven human dogs become guards in 6a; real dogs come first to M5 and M1 (MIL, SCULPT).

**ANSWER ARCH-7** (ANIM agrees, adds corpses and the lost impulse): CHANGE → `Launched { victim, velocity, spin, lethal }` is sent for corpses too (launcher.rs skips them today) and carries
velocity = impulse / body mass. It bypasses `ragdoll_dv` and the 0.6 m fade. Drum hits use it as well.

**ANSWER ARCH-8** (ANIM and CRITIC contest): CHANGE → withdrawn. No `Knife` action and no roll on Jump. HAND = Interact, STRIKE = Kick (CRITIC-1). Roll = crouch pressed while the sprint KEY is down, read
from `sprint_held` directly, not from the sprint gait, which needs forward movement (player.rs:445). Contract in 6a: `context::pick` (pure, `co_input/context.rs`) + `ContextAction`.
Of my input fields only `roll_pressed` stays; `knife_pressed`, `knife_held`, `interact_held` and harness keys `knife`, `knife_hold`, `interact_hold` go.

**ANSWER ARCH-10 and map row G1** (LETTER contests): CHANGE → the 80 ms rule holds only for UI text. Lettering goes to `LetterPass`: one mesh, 96 glyphs, one draw. 6a lands an empty node in
`plugins/letter_pass.rs` (FX owns it), registered between ink and flash in render.rs. Risk of the row goes up to H, its fallback is today's UI words.
The rule "own pool, own cap" stays: smoke 48, glyphs 96, prints 512, stun rings 6.

**ANSWER ARCH-11** (WORLD, LETTER): CHANGE → `Environment` holds PARAMETERS, not one speed. Pure functions in `co_core/wind.rs`: `wind_at(params, pos, t) -> Vec3`, `gust_eta_s(params, pos, t)`. Plus `noise_floor`
(weather + wind + machines; gunfire is added by the lettering only, as STEALTH asks) and `cloud_cover`, used by the drawn sun and the AI sun alike.

**ANSWER ARCH-13** (LETTER): CHANGE → `SoundCue` takes LETTER's fields: cue, pos, normal, vel, loud, dur_s, surface, source, hold. `SoundSource` is dropped: `hold` does its job. A cue with a matching `Noise` takes its loudness
from the same call. Test: equal loudness for each such pair.

**ANSWER ARCH-14** (MIL): CHANGE → plus `broken: bool`. MIL-8's data errors go into 6a, before the baseline is recorded.

**ANSWER ARCH-12, ARCH-16, ARCH-17** (agreed by SCULPT, STEALTH, WORLD): KEEP. `PropShape::Mesh` never changes a collider.

**ANSWER ARCH map rows.** A2 (SCULPT): CHANGE → M, risk M, three bodies LEAN / STOCKY / BIG, no medium one. D1 (STEALTH): CHANGE → 5 Hz per guard, 3 guards per frame at most. I2 (WORLD): CHANGE → hulls free some tens of props on M4, no more;
trees free the most, since a kit palm is 7 props and a pine 4.

**ANSWER ARCH-18** (ANIM: MOTION too long; SCULPT: split MODEL; STEALTH: shadow geometry first; CRITIC: merge in stages): CHANGE → version 2.
- MODEL becomes BODY + GEAR. MOTION gives `pair.rs` to ARMS and `idle.rs` to BRAIN: whoever owns the feature owns its poses, from ANIM's tables.
- VERIFY is no longer a lane. Fresh reviewers run at each gate and write only reports; `tools/` belongs to the parent. No author judges his own row.
- Lanes are fixed for the whole wave. Rows are switched on at CRITIC's gates 6.0 to 6.6.

| # | Lane | Owns | First delivery |
|---|---|---|---|
| 1 | BODY | `co_mesh/*`, `co_body/*` except the files named in 2 and 5, `rig.rs`, new `skin.rs` | `co_mesh` core, then three ring tables + hit boxes |
| 2 | GEAR | `co_body/{gear,robot}.rs`, new `co_body/props6.rs`, `plugins/{gear,robot,codex}.rs`, `codex_data.rs`, new `hats.rs` | `WeaponBox`, `GroundWeapon` on today's guns |
| 3 | MOTION | `co_motion/*` except `pair`, `idle`, `quad`; `animation.rs`, `player.rs`, `camera.rs` | strafe twist, `Launched` throw, roll |
| 4 | BRAIN | `co_ai/*` except `dog.rs`; `bots.rs`, `entrances.rs`, new `co_motion/idle.rs` | pure `shadow.rs`; eyes and muzzle split (STEALTH on ANIM-1); then D2 |
| 5 | DOG | `co_body/dog.rs`, `co_motion/quad.rs`, `co_ai/dog.rs`, `plugins/dogs.rs` (all new) | pure gait + body |
| 6 | ARMS | `co_combat/*` except `flash.rs`, `co_ballistics/*`, `plugins/{combat,ballistics,launcher,heat,range}.rs`, new `status.rs`, `knife.rs`, `co_motion/pair.rs`, `co_input/context.rs` | `status.rs`, one blast path |
| 7 | PROPS | `co_destruction/*`, `plugins/{props,destruction}.rs`, new `bomb.rs` | lamp collider, then drums |
| 8 | LIGHT | `render.rs`, `world.rs`, `cel`, `grade`, `flash` shaders, new `co_combat/flash.rs`, `co_core/wind.rs` | wind + lamp list, then flash table |
| 9 | FX | `fx.rs`, `fx/*`, `hud.rs`, `hud/*`, `ink_post.wgsl`, fonts, new `letter_pass.rs`, `co_core/onoma.rs` | LETTER-2 growth on today's words, stun stars |
| 10 | WORLD | `co_world/*`, `mission.rs`, `mission_*` scenarios, `artifacts/campaign/*` | level 0 test bench, M11 water, rank and idle data |

PARENT: everything else: the rest of `co_core` and `co_input`, `co_net`, every `Cargo.*` and existing crate `lib.rs`, `state.rs`, `harness.rs`, `main.rs`, `cli.rs`, `flow.rs`, `plugins/{mod,input,settings,menu,progress,net}.rs`,
frozen old scenarios, `tools`, `docs`, `comms`, `assets`. Checked by script against `git ls-tree -r 9a48c15` plus the 20 new files: every file has exactly one owner, none is left over.
Largest load by existing lines: WORLD 13.3k, MOTION 10.8k, FX 8.6k. New scenarios are named `<lane>6_*` and belong to that lane.

**6.0 is the parent alone, one patch series, in this order:** (1) data errors MIL-8, AI sun, cones, alarm that rang, human dogs to guards; (2) record the baseline: all missions and frame time; (3) all types, events, enum arms,
stubs, `CO_W6_OFF`; (4) `ContextAction`, pad change, linger rule, `snapshot_bots`, `HeightPatch`, `ground_holes`; (5) all new shader fields at the END of `InkSettings` and `GradeSettings`, empty letter node. Then the ten lanes start.
Step 4 changes play, so it is tested against step 2 before any lane builds on it.

**Late additions after LIGHT's replies.** `draws_shadow` per lamp is `Map | Ink | None`, not a yes/no flag: accepted. Pass order Grade → Ink → Letter → Flash → FXAA: accepted. Ground holes as strips in `world.rs`: accepted, but
feet and the ground ray must read the same `LevelDef.ground_holes` (part A, WORLD-1). Contact ink moves to gate 6.1: agreed, it stays in LIGHT's and FX's own shaders. Seen in LIGHT's text: a
continuous caster during bursts makes the frame budget the test, so C3 is the first row to switch off if p95 passes 16.6 ms.

**Baseline moved during the round.** HEAD is now 270ec69 (kick as a real action, impact inversion, net fix). My line numbers stay at 9a48c15. Two consequences: 6.0 starts from 270ec69, and when CRITIC-1 gives Kick a pad
button, `Action::Kick` must also leave the "no pad needed" list in `co_input/src/action.rs`, or the missing-binding check stays blind to it.

ROUND2 DONE
