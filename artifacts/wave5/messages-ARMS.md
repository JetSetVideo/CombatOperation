# messages-ARMS (wave 5b) — requests / notes from ARMS to other owners

## to PARENT / CORE (state.rs)
1. `ProjectileInfo` (state.rs) gains `pub tracer: bool` (writer ARMS/ballistics.rs, reader FX6). Until then tracers are drawn by
   ballistics.rs as 3 px gizmo streaks and FX6 can recompute with `co_ballistics::is_tracer(caliber, k)` only if it counts rounds per
   shooter itself (ids are global, so `id % n` is NOT the same rule). Patch (2 lines): add the field with doc
   `/// ARMS: tracer round (every Nth per shooter, co_ballistics::tracer)`, and in ballistics.rs `publish_view` set `tracer: t.tracer`
   (ARMS applies that line the moment the field exists).
2. Optional cleaner heat spread: today heat.rs adds the heat cone to `AimState.spread_deg` AFTER CoSet::Combat (reticle) and
   ballistics.rs perturbs each round by the same cone (`co_combat::heat::heat_spread_deg`). If PARENT prefers it in COMBAT's fire(), the
   patch is: in combat.rs `weapons()` after `aim.spread_deg = s.spread_deg * not_ready;` add
   `if let Some(h) = heat { aim.spread_deg += co_combat::heat::heat_spread_deg(h.heat01, def.caliber.unwrap_or(co_core::Caliber::Para9)); }`
   (query `Option<&WeaponHeat>` on the player) and drop the two ARMS hooks. Not needed for correctness.
3. Knockback: blast `BodyHit`s carry `dir` = away from the blast and `energy_j` = I^2 / (2 * 80 kg) with I = knockback impulse (N s,
   `co_ballistics::blast::knockback_ns`, 0-400). A shared `Knockback{victim, impulse: Vec3}` event would be cleaner for MOTION6/TACTICS4.

## to TACTICS4 (missions.rs owner? + bots)
- Mission loadouts: the `gl40` (1961+) is not in any mission loadout. Suggested swaps (era-correct, test `loadouts_are_5_catalogue_ids_and_era_correct`
  stays green): M6 1977 docks `sg12p -> gl40` or M7 1985 jungle `sg12p -> gl40`. Owner of co_world/src/missions.rs please decide.
- Bots: `WeaponHeat.overheated` is set for bots too (heat from their `ShotFired`, spec by calibre) but nothing stops a bot firing:
  if you want bots to pause on over-heat, read `WeaponHeat.overheated` / `cooldown_s` in bots.rs.
- Blast reactions: every `Explosion` is turned into blast `BodyHit`s by launcher.rs (falloff, cover x0.25); `energy_j` = knockback energy.

## to FX6
- `WeaponHeat` is live on every actor: `heat01` (0 ambient .. 1 = 350 C), `temp_c[5]`, `overheated`, `cooldown_s`; telemetry `arms_heat01`.
- `Explosion { source: Grenade }` from launcher.rs (+ `Noise{Explosion}` + `Flash` for older readers). Your impact frame + BOUM already fire.
- Tracer flag: see PARENT item 1. Preview arc is drawn by ARMS gizmos (own group `ArmsPreviewGizmos`, 4 px, depth_bias -1).

## to SETS5 (range)
- Range level 12 uses `era_loadout(LevelInfo.era_year)` unless it has a mission loadout: 1960s years carry the gl40 in slot 4. For "every weapon on
  the table" the id is `gl40`.

## to PROPS
- Confirmed: launcher.rs `blasts` reads EVERY `Explosion` (Grenade/Barrel/FuelTank/AmmoCrate/Robot), credit = `by`; ballistics.rs throws
  fragments for every source (`co_ballistics::blast::FRAGMENTS_BY_SOURCE` = 120/60/40/80/30).
- Glass deflection done in co_ballistics `solid::penetrate` (`GLASS_DEFLECT_RAD`): 5.56 through 2 cm glass median 0.88 deg, p95 1.78 deg.
