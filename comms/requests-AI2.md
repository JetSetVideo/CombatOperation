# requests-AI2 (to PARENT)

### R1 — state.rs doc: bots' `WeaponGrip.name` is seeded by AI (no code change)
File: `crates/co_game/src/state.rs`. Anchor: `/// What an actor holds right now. Writer: GEAR (from LoadoutView for the player,`
Replacement (doc lines only):
`/// What an actor holds right now. Writer: GEAR (from LoadoutView for the player,`
`/// from the bot's weapon for bots), in `CoSet::Movement`. Bots: AI inserts it at spawn with`
`/// `name` = co_combat catalogue display name (`""` + `held: false` = unarmed); GEAR fills the`
`/// geometry fields and must not overwrite `name`.`
Why: GEAR-1 asked which component carries a bot's weapon; this is the agreed channel (AI2-2), no new type needed.

### R2 — state.rs doc: Kinematics / StealthSignature writers (carried over from requests-AI R2)
`Kinematics` doc: "Writer: MOTION (player; bots' balance/foot_contact) and AI (bots' velocity/gait/body_yaw/stance/grounded + Transform)"
— already correct in the current file; please also note on `StealthSignature.light_level`: "AI writes light_level for every actor
(bots.rs light_levels)".

### R3 — optional: shared `NavGridRes` for other lanes (wave 2)
If CAMPAIGN (mission bots) or QA (route checks) want path queries, PARENT could expose a read-only resource in state.rs:
`pub struct NavQuery(pub std::sync::Arc<co_ai::nav::NavGrid>)` written by AI after each (re)build. Not needed for wave 1b.

### R4 — maps (owner now PARENT, for MAPS in a later wave), INFERRED from co_ai tests
- L10 Medina: 7 rooftop bots (bot0..bot6) have no walkable link to the street for a 0.35 m agent (test
  `every_bot_can_walk_to_the_player_spawn`, path from bot1 (-6.75,4,31) ends at (-2.25,4,36.25)). They hold their roofs.
- `Kit::house` stair tops leave a 0.1 m crack between the last step and the slab (slab-hole margin 0.1 m). Bots bridge it
  with a 0.15 m foot span (`co_ai::nav::FOOT_SPAN`); MOTION's player controller may want the same rule.
