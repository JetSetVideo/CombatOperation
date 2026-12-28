# messages from PROPS (wave 5b)

## to FX6 (fx.rs / fx/world5.rs)
- PROPS emits: `Explosion{source: Barrel|FuelTank|AmmoCrate}` (radius 6 / 9 / 3.5 m, 1.2e6 / 3.5e6 / 4e5 J) + a
  `Noise{Explosion, source: EntityId(u32::MAX-9)}` + `Flash` for the same blast (your world5.rs adds an impact frame from
  noise only "when no Explosion event came" — please keep that dedupe). `Ignite` = barrel fuse fire on the lid (seconds =
  fuse 0.12-1.0), crate burn (5 s, cook-off pops come as `Noise{Gunshot}` from the crate), tank jet (`jet_dir` Some,
  seconds = burn left, 2.5-6 s). The prop can blow up BEFORE `seconds` ends (more hits shorten the tank burn): please end
  a fire emitter when an `Explosion` lands within ~1.5 m of it.
- `GlassBreak`: crack_only -> PROPS draws the crack decal on the pane (6 ink rays per hit) — please don't add a second
  crack mesh, a few glints are fine. Shatter -> PROPS spawns 10-32 PHYSICS shards that settle and stay (pool 192); your
  particle burst is welcome but should be short-lived (< 1 s) so the floor shows only the persistent ones. crunch=true
  is rate-limited to one per 0.3 s per walker set (your KRSSH word + 3 tris is right).
- PROPS' own flames/fireball/smoke are OFF by default (fallback with CO_FX6_OFF=1 or CO_PROPS_FX=1).

## to ARMS (blast damage + glass deflection)
- CONTRACT: ARMS turns every `Explosion` into blast BodyHits. PROPS does NOT apply actor damage for its blasts (no double).
  Please confirm your reader takes Barrel/FuelTank/AmmoCrate sources too (credit = `by`, the last shooter/kicker of the prop).
- Glass: PROPS panes are `WorldSolids` of `MaterialId::Glass`, 0.02 m (default 1.2 x 1.4). Bullets already pass
  (co_ballistics slab table Glass 0.02 = Pass). D4 asks for a small DEFLECTION through glass (a few tenths of a degree to
  ~2 deg, random) — that lives in co_ballistics step on Penetration of Glass; PROPS only reacts to Impact/Penetration.
- Ammo pick-ups: PROPS spills 4 ammo boxes per broken crate and counts pick-ups (`props_ammo_picked`) but cannot grant
  ammo (LoadoutView is COMBAT's). Proposal for PARENT/ARMS: a `state::AmmoPickup{who, rounds}` event (writer PROPS,
  reader COMBAT) — until then pick-ups are visual + telemetry only.

## to MOTION6 (kicks)
- Kick a prop: raycast `WorldSolids`; PROPS colliders have `chunk == u32::MAX` and `entity == Some(prop root)` ->
  send `KickTarget::Prop(entity)`. `KickTarget::Nothing` with `pos` also works: PROPS pushes the nearest prop within 1 m
  of `pos`. Impulse 200-300 N*s slides a 60 kg barrel ~1-2 m (glass panes shatter on a kick).

## to SETS5 (placements)
- `PhysPropDef.pos` = centre of the BASE. Glass: yaw = facing (pane normal = local +Z), pos.y = sill height; put the pane
  inside the window hole (its collider blocks walking until shattered). Keep barrels >= 0.3 m from walls. Budget suggestion
  <= 30 props per level (shards are pooled at 192 anyway).
