# Wave 6 contracts (gate 6.0, CORE)

One writer each. Client types live in `crates/co_game/src/state/wave6.rs` (re-exported by `crate::state`), pure types in the crate named.
"stub" = the type compiles and is registered, nobody writes it yet. Lanes are those of ARCH-18 version 2.

## Types

| Contract | Where | Writer | Readers | Test or hook |
|---|---|---|---|---|
| `ConditionC` {kind, left_s, total_s, by, pose_ready} (council name `Condition`; Bevy's prelude owns that word) | wave6.rs | ARMS `plugins/status.rs`; MOTION writes only `pose_ready` | BRAIN MOTION FX HUD DOG WORLD | unit: all 64 transitions, thrown → down → up. `CO_W6_CONDITION=asleep@4,20` |
| `CondKind`: Fine < Stunned < Down < Surrendered < Held < Asleep < Thrown < Dead | wave6.rs | - | - | derived order = priority |
| `ConditionRequest` {victim, kind, seconds, by}; kind `Fine` releases (never Thrown or Dead) | wave6.rs | any lane | `status.rs` | same |
| `Puppet` {by} | wave6.rs | the driving system | `brain` skips it, `snapshot_bots` keeps it | telemetry `ai_snaps`, `ai_sleepers_found` |
| `Launched`, `Sedated`, `Disarmed` (never `BodyHit`) | wave6.rs | ARMS (+ PROPS for drums) | MOTION BRAIN GEAR FX | stub |
| `GroundWeapon` {weapon, rounds, at_rest, broken, claimed_by} | wave6.rs | GEAR | MOTION BRAIN ARMS | stub |
| `Rank` {Recruit, Regular, Elite}, `RankC`, `BotSpawnDef.rank` | co_core, wave6.rs, def.rs | WORLD (data), BRAIN (component) | BRAIN GEAR BODY | stub; every bot is `Regular` |
| `PoseTwist`, `PoseTwistC` | co_body, wave6.rs | MOTION | BODY `rig.rs` | stub |
| `Activity::Challenge`, `Activity::COUNT` | co_ai | BRAIN | telemetry `ai_act_challenge`, `ai_botN_cond` | nothing chooses it yet |
| `WorldLight` {pos, intensity, range, on, powered_by, cone, broken, draws_shadow, eye} | state.rs | WORLD at load, RENDER (`LampFx`), DESTRUCTION (`on`, `broken`), LIGHT (`draws_shadow`) | BRAIN RENDER | co_ai `light.rs` tests |
| `WorldLights.sun_dir` | state.rs | WORLD | BRAIN | telemetry `ai_sun_err_deg` must be 0 |
| `CastShadow` {points, source, strength} | wave6.rs | BRAIN (`co_ai::shadow`) | LIGHT | stub |
| `Environment` + `wind_at`, `gust_at`, `gust_eta_s` | wave6.rs, `co_core/wind.rs` | LIGHT `world.rs` | all | unit: continuous, bounded, the front travels. No reader yet: snow, dust, barrels keep their own wind |
| `SoundCue`, `CueId`, `Surface` | wave6.rs, `co_core/onoma.rs` | any lane | FX only, never the AI | stub |
| `WorldSolids::surface_at` | state.rs | - | MOTION FX | unit `m11_water_is_one_truth` |
| `Terrain` {`GroundHole`, `HeightPatch`}, `LevelDef.{ground_holes, height_patches}` | `co_core/terrain.rs`, def.rs | WORLD | drawn ground, feet, `NavGrid::build_on`, `WalkGrid`, sight, bullets, launcher | unit: height = ray at 1000 points |
| `FlashBudget::ask(kind, area, now)` → 0..1 | `co_combat/flash.rs`, wave6.rs | LIGHT | whoever brightens the page | unit: never 4 in 1 s; telemetry `w6_flash_refused` |
| `ContextCandidates`, `ContextAction`, `context::pick` | wave6.rs, `co_input/context.rs` | lanes submit, ARMS `plugins/context.rs` picks | mission player range HUD | unit: one press = one action; telemetry `ctx_tag`, `ctx_hand`, `ctx_hand_void` |
| `w6_off("C3")` ← `CO_W6_OFF=C3,E7` or `ALL` | wave6.rs | env | every row | unit |
| `InkPostSettings.j` (x = INK clean 0, hand 1, lavish 1.4), `GradeSettings.muzzle_cols[4]` | render.rs | FX, LIGHT | shaders, later | at the END of both structs |
| `LetterNode` between ink and flash | `plugins/letter_pass.rs` | FX | - | empty node |

## Rules that bite

- **Submit a tag only for what you can do.** Push `Candidate`s in `ContextSet::Submit`, act later in the frame on
  `ctx.hand_on(target)` or `ctx.kick()`. Only `net.rs` reads the raw interact key. Doors, ropes and grabs have no tag yet.
- **Objectives need the key.** Standing still no longer completes them. Their tag works at any view angle (the authored points lie
  inside desks and at feet), a deviation from CRITIC-1's 60 degrees.
- **A patch hit returns a valid index**: each patch owns one inert `Solid` (`alive: false`). The plane y = 0 is still not part of
  `WorldSolids::raycast`; use `ground_ray` for bullets.
- **The skirt of a raised patch is drawn, not solid.** Put a solid behind any side a man or a bullet can reach.
- **Every water hole needs a bed that slopes out** (`l11_lair.rs::water_hole`), or whoever falls in stays there.
- **Frozen binaries read the live shaders** (asset path compiled in). A WGSL uniform struct longer than the binary's own panics at
  pipeline creation. Rust first, WGSL second, and not while an older binary runs.
- **Pad**: D-pad up cycles off, night vision, thermal; D-pad left kicks. Settings files of version 1 migrate if untouched.

## Files opened for the lanes (registered, empty)

`co_ai/{shadow,dog}.rs`, `co_body/{dog,props6}.rs`, `co_motion/{idle,pair,quad}.rs`, `plugins/{skin,hats,dogs,knife,bomb,letter_pass}.rs`.
With first content: `plugins/{status,context}.rs`, `co_input/context.rs`, `co_combat/flash.rs`, `co_core/{wind,onoma,terrain,rank}.rs`.
