//! BALLISTICS lane (client side). Drives `co_ballistics`:
//! * `ShotFired` -> tracked `co_ballistics::Projectile`s (pellets for shotguns);
//! * every frame: hit boxes recorded into a `HitboxHistory` (lag-compensation ready),
//!   each live projectile stepped with `step_into` against `WorldSolids` + the
//!   latest hit-box frame (+ implicit ground plane y = 0 as Dirt when the level has
//!   no ground solid there);
//! * emits `Impact` / `Penetration` / `Ricochet` / `BodyHit` / `NearMiss` / `Noise`
//!   (impact, glass, ricochet, supersonic crack) on the `SimEvent` bus;
//! * fills `ProjectileView` for FXHUD ink tracers; telemetry counters;
//! * debug gizmo tracer only with env `CO_GIZMO_TRACERS=1` (FXHUD draws the real ones);
//! * env `CO_BAL_DEBUG=1`: every shot + ballistic event printed to stderr (`[bal] ...`);
//! * `--scenario ballistics_range`: a fixed range rig (shooter `RIG_SHOOTER`) fires each
//!   Proving Ground material with several calibers on the harness clock;
//! * env `CO_BOT_ARMOUR=1`: even-id bots wear a Kevlar vest + helmet (until a shared
//!   armour field exists; see comms/requests-BALLISTICS.md).
//! * ARMS (wave 5b, kill switch `CO_ARMS_OFF=1`): per-calibre drag (`co_ballistics::projectile::drag_k`, always on: pure
//!   crate); a hot barrel adds `co_combat::heat::heat_spread_deg(WeaponHeat.heat01)` to each round's direction (same cone
//!   heat.rs adds to the reticle); tracer every Nth round per shooter (`co_ballistics::is_tracer`) drawn as a bright
//!   gizmo streak + `arms_tracers`; every `Explosion` throws `co_ballistics::blast` steel fragments (real projectiles:
//!   cover stops them) — `arms_fragments`, `arms_fragment_hits`.
use crate::state::*;
use bevy::prelude::*;
use co_ballistics::history::HitboxFrame;
use co_ballistics::{step_into, Armour, BallisticEvent, BallisticWorld, BodyCandidate, NearCandidate, Projectile, ProjectileKind, SolidRef};
use co_core::events::NoiseKind;
use co_core::{EntityId, GameEvent, MaterialId, Ray, RayHit, Rng};

pub mod darts;

pub struct BallisticsPlugin;

impl Plugin for BallisticsPlugin {
    fn build(&self, app: &mut App) {
        let gizmos = std::env::var("CO_GIZMO_TRACERS").is_ok_and(|v| v == "1");
        let armour = std::env::var("CO_BOT_ARMOUR").is_ok_and(|v| v == "1");
        app.init_resource::<Projectiles>()
            .insert_resource(BalRng(Rng::new(0xBA11_1571)))
            .insert_resource(BalConfig { gizmos, bot_armour: armour, debug: std::env::var("CO_BAL_DEBUG").is_ok() })
            .init_resource::<BallisticHistory>()
            .init_resource::<darts::Darts>()
            .add_systems(Update, darts::sleep.after(CoSet::Ballistics).before(CoSet::Damage))
            .init_resource::<RangeRig>()
            .init_gizmo_group::<ArmsTracerGizmos>()
            .add_systems(Startup, |mut store: ResMut<GizmoConfigStore>| {
                let (cfg, _) = store.config_mut::<ArmsTracerGizmos>();
                cfg.line.width = 3.0;
            })
            .insert_resource(ArmsCfg { on: !std::env::var("CO_ARMS_OFF").is_ok_and(|v| v == "1"), ..default() })
            .add_systems(Startup, (zero_counters, spawn_range_dummy))
            .add_systems(
                Update,
                (assign_armour, record_hitboxes, range_rig, spawn_from_shots, spawn_fragments, darts::gun_hits, step_projectiles, darts::fly, publish_view, draw_gizmo_tracers, draw_tracers, darts::draw)
                    .chain()
                    .in_set(CoSet::Ballistics),
            );
    }
}

#[derive(Resource)]
struct BalRng(Rng);

/// ARMS: own gizmo group for tracer streaks (3 px) — other lanes' gizmo widths stay untouched.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct ArmsTracerGizmos;

/// ARMS wave-5b additions (tracers, heat cone, blast fragments).
#[derive(Resource, Default)]
struct ArmsCfg {
    on: bool,
    /// Rounds fired per shooter (tracer every Nth).
    rounds: std::collections::HashMap<EntityId, u64>,
    tracers: u64,
    fragments: u64,
    heat_cone_last: f32,
}

#[derive(Resource)]
struct BalConfig {
    gizmos: bool,
    debug: bool,
    bot_armour: bool,
}

/// Armour worn by an actor (local until PARENT adds a shared field).
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct BallisticArmour {
    pub vest: Option<Armour>,
    pub helmet: Option<Armour>,
}

/// Per-tick hit boxes of every live actor. Latest frame = ballistics body world;
/// older frames = NET lag compensation (`trace_at(tick, ..)`). Lives in the shared
/// state so NET can read it.
pub type BallisticHistory = crate::state::HitboxHistoryRes;

/// One tracked projectile + what the view needs.
struct Tracked {
    p: Projectile,
    /// ARMS: tracer round (bright streak).
    tracer: bool,
    prev: co_core::Vec3,
    /// Seconds since death (tracer fade), while it lingers.
    dead_for: f32,
}

/// Dead projectiles linger this long so tracers can fade.
const LINGER_S: f32 = 0.25;
/// Hard cap on tracked projectiles (spall is dropped first when full).
const MAX_TRACKED: usize = 768;

#[derive(Resource, Default)]
struct Projectiles {
    list: Vec<Tracked>,
    next_id: u32,
    total_fired: u64,
    max_live: usize,
    /// Reused per-frame scratch (no per-frame allocation once warm).
    events: Vec<BallisticEvent>,
    spawned: Vec<Projectile>,
    /// Debug marks (CO_GIZMO_TRACERS=1 only): (pos, kind 0 stop/1 pass entry/2 exit/3 ricochet/4 body, time).
    marks: std::collections::VecDeque<(co_core::Vec3, u8, f32)>,
}

const MARK_CAP: usize = 128;
const MARK_LIFE_S: f32 = 8.0;

/// `BallisticWorld` over the client's `WorldSolids` + the latest hit-box frame.
struct ClientWorld<'a> {
    solids: &'a WorldSolids,
    frame: Option<&'a HitboxFrame>,
}

/// Index used for the implicit ground plane (no `WorldSolids` entry).
pub const GROUND_INDEX: u32 = u32::MAX - 1;

impl BallisticWorld for ClientWorld<'_> {
    fn raycast_solids(&self, ray: &Ray, max_t: f32) -> Option<(SolidRef, RayHit)> {
        // Own loop instead of `WorldSolids::raycast`: a round that just left one box sits
        // 1 mm inside an abutting box (DESTRUCTION re-covers broken solids with touching
        // boxes), so entries down to -1 cm count as "entering now" instead of being skipped.
        let mut solid: Option<(SolidRef, RayHit)> = None;
        for (i, s) in self.solids.solids.iter().enumerate() {
            if !s.alive {
                continue;
            }
            if let Some(h) = s.aabb.ray(ray, max_t) {
                if h.t_enter >= -0.01 && h.t_exit > 1e-4 && solid.is_none_or(|(_, b)| h.t_enter < b.t_enter) {
                    solid = Some((SolidRef { index: i as u32, material: s.material, chunk: s.chunk }, h));
                }
            }
        }
        // Base ground: the plane y = 0, height patches, water in a hole (`WorldSolids::ground_ray`).
        if let Some((material, hit)) = self.solids.ground_ray(ray, max_t) {
            if solid.is_none_or(|(_, h)| hit.t_enter < h.t_enter) {
                return Some((SolidRef { index: GROUND_INDEX, material, chunk: u32::MAX }, hit));
            }
        }
        solid
    }
    fn raycast_bodies(&self, ray: &Ray, max_t: f32, exclude: EntityId) -> Vec<BodyCandidate> {
        let mut out = Vec::new();
        if let Some(f) = self.frame {
            f.raycast_into(ray, max_t, exclude, &mut out);
        }
        out
    }
    fn raycast_bodies_into(&self, ray: &Ray, max_t: f32, exclude: EntityId, out: &mut Vec<BodyCandidate>) {
        if let Some(f) = self.frame {
            f.raycast_into(ray, max_t, exclude, out);
        }
    }
    fn near_actors(&self, a: co_core::Vec3, b: co_core::Vec3, radius: f32, exclude: EntityId, out: &mut Vec<NearCandidate>) {
        if let Some(f) = self.frame {
            f.near_into(a, b, radius, exclude, out);
        }
    }
}

fn zero_counters(mut tel: ResMut<Telemetry>) {
    for k in ["projectiles_live", "projectiles_max_live", "projectiles_fired", "penetrations", "ricochets", "near_misses", "spall_fragments", "body_hits"] {
        tel.set(k, 0.0);
    }
}

fn assign_armour(mut commands: Commands, cfg: Res<BalConfig>, new_bots: Query<(Entity, &Actor), (Added<Actor>, With<Bot>)>) {
    if !cfg.bot_armour {
        return;
    }
    for (e, a) in &new_bots {
        if a.id.0 % 2 == 0 {
            commands.entity(e).insert(BallisticArmour { vest: Some(Armour::VEST), helmet: Some(Armour::HELMET) });
        }
    }
}

/// Static range dummy (ballistics_range only): a hit-box-only target standing behind the
/// plywood fence so the fence -> body path does not depend on bot patrol timing.
pub const RANGE_DUMMY: EntityId = EntityId(9001);
const DUMMY_FEET: [f32; 3] = [1.5, 0.0, -9.0];

#[derive(Resource)]
struct RangeDummy {
    parts: Vec<(co_core::BodyPart, co_core::Capsule)>,
}

fn is_range_scenario(args: &crate::cli::Args) -> bool {
    args.scenario.as_deref() == Some("ballistics_range")
}

fn spawn_range_dummy(mut commands: Commands, args: Res<crate::cli::Args>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    if !is_range_scenario(&args) {
        return;
    }
    let feet = co_core::Vec3::from(DUMMY_FEET);
    let parts = co_ballistics::mock::humanoid(feet);
    // One-off visible silhouette (spawned once, never per frame): a capsule per hit box.
    let mat = mats.add(StandardMaterial { base_color: Color::srgb(0.78, 0.70, 0.52), perceptual_roughness: 1.0, ..default() });
    for (_, c) in &parts {
        let len = c.a.distance(c.b);
        let mid = (c.a + c.b) * 0.5;
        let dir = (c.b - c.a).normalize_or(co_core::Vec3::Y);
        commands.spawn((
            Mesh3d(meshes.add(Capsule3d::new(c.radius, len))),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(mid).with_rotation(Quat::from_rotation_arc(co_core::Vec3::Y, dir)),
            Name::new("RangeDummyPart"),
        ));
    }
    commands.insert_resource(RangeDummy { parts });
}

fn record_hitboxes(
    mut hist: ResMut<BallisticHistory>,
    actors: Query<(&Actor, &HitboxSet, Option<&Health>, Option<&BallisticArmour>)>,
    dummy: Option<Res<RangeDummy>>,
) {
    let tick = hist.tick;
    hist.tick = hist.tick.wrapping_add(1);
    let frame = hist.history.begin(tick);
    if let Some(d) = &dummy {
        frame.push_actor(RANGE_DUMMY, &d.parts, None, None);
    }
    for (actor, hb, hp, armour) in &actors {
        if hp.is_some_and(|h| !h.alive) {
            continue;
        }
        let a = armour.copied().unwrap_or_default();
        frame.push_actor(actor.id, &hb.parts, a.vest, a.helmet);
    }
}

/// Shooter id of the range rig (no actor behind it).
pub const RIG_SHOOTER: EntityId = EntityId(9000);

/// One scripted test-range round: fired at `t` seconds from `muzzle` toward `target`
/// (`at_bot`: muzzle/target snap to the nearest live bot's chest, muzzle 6 m in front of it, +Z side).
struct RigShot {
    t: f32,
    caliber: co_core::Caliber,
    muzzle: [f32; 3],
    target: [f32; 3],
    at_bot: bool,
}

/// Fixed range rig for `--scenario ballistics_range`: shoots every Proving Ground
/// material with several calibers, square-on and oblique, independent of the player's
/// aim, so each material/caliber pair is exercised every run. Off for every other scenario.
#[derive(Resource, Default)]
struct RangeRig {
    next: usize,
    t: f32,
    active: Option<bool>,
}

const fn rs(t: f32, caliber: co_core::Caliber, muzzle: [f32; 3], target: [f32; 3]) -> RigShot {
    RigShot { t, caliber, muzzle, target, at_bot: false }
}

const RIG: &[RigShot] = {
    use co_core::Caliber::*;
    &[
        // Plywood fence (z = -6, 4 cm) -> range dummy (9mm), then the nearest bot behind it (7.62).
        rs(8.2, Para9, [1.5, 1.32, -1.0], [1.5, 1.32, -9.0]),
        RigShot { t: 8.6, caliber: Nato762, muzzle: [0.0; 3], target: [0.0; 3], at_bot: true },
        rs(9.0, Acp45, [-1.5, 1.0, -1.0], [-1.5, 1.0, -12.0]),
        // Glass pane (x = 10, z = -8, 2 cm): spall.
        rs(10.2, Para9, [10.0, 1.3, -3.0], [10.0, 1.3, -14.0]),
        rs(10.6, Nato762, [9.6, 1.0, -3.0], [9.6, 1.0, -14.0]),
        rs(11.0, Bmg50, [10.4, 1.6, -3.0], [10.4, 1.6, -14.0]),
        // Sheet-metal plate (x = -10, z = -8, 2 cm).
        rs(12.7, Para9, [-10.0, 1.3, -3.0], [-10.0, 1.3, -14.0]),
        rs(13.1, Nato556, [-10.4, 0.8, -3.0], [-10.4, 0.8, -14.0]),
        rs(13.5, Para9, [-6.0, 1.0, -6.9], [-10.0, 1.0, -8.0]),
        rs(13.9, Nato762, [-4.0, 1.5, -7.0], [-10.0, 1.5, -8.0]),
        // Concrete wall (z = 2, 30 cm).
        rs(15.7, Para9, [-7.0, 1.2, 7.0], [-7.0, 1.2, 0.0]),
        rs(16.1, Nato762, [-6.0, 1.0, 7.0], [-6.0, 1.0, 0.0]),
        rs(16.5, Bmg50, [-8.0, 1.5, 7.0], [-8.0, 1.5, 0.0]),
        rs(16.9, Nato556, [-2.5, 1.0, 3.0], [-11.0, 1.0, 2.0]),
        // Wood crate stack (1 m cube at (-3.5, 1.5, 12)).
        rs(18.7, Para9, [-3.5, 1.5, 16.0], [-3.5, 1.5, 12.0]),
        rs(19.1, Nato762, [-3.4, 1.4, 16.0], [-3.4, 1.4, 12.0]),
        rs(19.5, Gauge12, [-3.6, 1.6, 16.0], [-3.6, 1.6, 12.0]),
    ]
};

fn range_rig(
    time: Res<Time>,
    args: Res<crate::cli::Args>,
    mut rig: ResMut<RangeRig>,
    harness: Option<Res<crate::harness::HarnessState>>,
    bots: Query<(&HitboxSet, Option<&Health>), With<Bot>>,
    mut out: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    let active = *rig.active.get_or_insert_with(|| is_range_scenario(&args));
    if !active {
        return;
    }
    // Follow the harness scenario clock (it skips boot frames) so salvos line up with the cam keys.
    rig.t = harness.map_or(rig.t + time.delta_secs(), |h| h.t);
    while rig.next < RIG.len() && RIG[rig.next].t <= rig.t {
        let s = &RIG[rig.next];
        rig.next += 1;
        let (mut muzzle, mut target) = (co_core::Vec3::from(s.muzzle), co_core::Vec3::from(s.target));
        if s.at_bot {
            // Nearest live bot chest behind the fence line (z < -6).
            let chest = bots
                .iter()
                .filter(|(_, h)| h.is_none_or(|h| h.alive))
                .filter_map(|(hb, _)| hb.parts.iter().find(|(p, _)| *p == co_core::BodyPart::Chest).map(|(_, c)| (c.a + c.b) * 0.5))
                .filter(|c| c.z < -6.2 && c.x.abs() < 2.8)
                .min_by(|a, b| a.z.abs().total_cmp(&b.z.abs()));
            // No bot in the window (patrol timing): fall back to the range dummy, never skip silently.
            let c = chest.unwrap_or_else(|| {
                tel.add("rig_dummy_fallback", 1.0);
                co_core::Vec3::from(DUMMY_FEET) + co_core::Vec3::new(0.0, 1.32, 0.0)
            });
            target = c;
            muzzle = co_core::Vec3::new(c.x, c.y, -1.0);
        }
        let dir = (target - muzzle).normalize_or_zero();
        out.write(SimEvent(GameEvent::ShotFired { shooter: RIG_SHOOTER, origin: muzzle, dir, caliber: s.caliber, suppressed: false }));
        out.write(SimEvent(GameEvent::Noise { pos: muzzle, loudness: s.caliber.props().loudness, kind: NoiseKind::Gunshot, source: RIG_SHOOTER }));
        tel.add("rig_shots", 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_from_shots(
    mut ev: EventReader<SimEvent>,
    mut pj: ResMut<Projectiles>,
    mut rng: ResMut<BalRng>,
    cfg: Res<BalConfig>,
    mut arms: ResMut<ArmsCfg>,
    heat: Query<(&Actor, &WeaponHeat)>,
    mut tel: ResMut<Telemetry>,
) {
    for e in ev.read() {
        if let GameEvent::ShotFired { shooter, origin, dir, caliber, .. } = e.0 {
            if cfg.debug {
                eprintln!("[bal] shot {shooter:?} {caliber:?} first_id {} origin {origin:?} dir {dir:?}", pj.next_id);
            }
            // ARMS: hot-barrel cone (uniform in the cone, deterministic stream) + tracer every Nth round per shooter.
            let mut dir = dir;
            let mut tracer = false;
            if arms.on {
                let h01 = heat.iter().find(|(a, _)| a.id == shooter).map(|(_, w)| w.heat01).unwrap_or(0.0);
                let cone = co_combat::heat::heat_spread_deg(h01, caliber).to_radians();
                if cone > 0.0 {
                    let r = &mut rng.0;
                    let (rr, th) = (r.f32().sqrt() * cone, r.f32() * std::f32::consts::TAU);
                    let side = dir.cross(co_core::Vec3::Y).normalize_or(co_core::Vec3::X);
                    let up = side.cross(dir).normalize_or(co_core::Vec3::Y);
                    dir = (dir + side * rr * th.cos() + up * rr * th.sin()).normalize_or(dir);
                    arms.heat_cone_last = cone.to_degrees();
                    tel.set("arms_heat_cone_last_deg", arms.heat_cone_last as f64);
                }
                let k = arms.rounds.entry(shooter).or_insert(0);
                tracer = co_ballistics::is_tracer(caliber, *k);
                *k += 1;
                if tracer {
                    arms.tracers += 1;
                    tel.set("arms_tracers", arms.tracers as f64);
                }
            }
            let pellets = caliber.props().pellets.max(1);
            for _ in 0..pellets {
                let mut d = dir;
                if pellets > 1 {
                    let r = &mut rng.0;
                    d = (dir + co_core::Vec3::new(r.gauss(), r.gauss(), r.gauss()) * 0.025).normalize();
                }
                let id = pj.next_id;
                pj.next_id = pj.next_id.wrapping_add(1);
                pj.total_fired += 1;
                let mut p = Projectile::new(id, shooter, caliber, origin, d, 0xC0DE);
                p.max_age = 3.0;
                if pj.list.len() < MAX_TRACKED {
                    pj.list.push(Tracked { prev: origin, p, dead_for: 0.0, tracer });
                }
            }
        }
    }
}

/// ARMS: steel fragments for every `Explosion` (count by source), real projectiles stepped like any round.
fn spawn_fragments(time: Res<Time>, mut echo: Local<super::launcher::Echo>, mut ev: EventReader<Explosion>, mut pj: ResMut<Projectiles>, mut arms: ResMut<ArmsCfg>, solids: Res<WorldSolids>, mut tel: ResMut<Telemetry>) {
    for e in ev.read() {
        if !w6_off("B3") && !echo.is_new(e.pos, time.elapsed_secs()) {
            continue;
        }
        if !arms.on {
            continue;
        }
        let n = co_ballistics::blast::FRAGMENTS_BY_SOURCE[match e.source {
            ExplosionSource::Grenade => 0,
            ExplosionSource::Barrel => 1,
            ExplosionSource::FuelTank => 2,
            ExplosionSource::AmmoCrate => 3,
            ExplosionSource::Robot => 4,
        }];
        // Ground burst -> hemisphere; air burst -> full sphere.
        let g = solids.ground_height(e.pos.x, e.pos.z, e.pos.y + 0.1);
        let normal = if e.pos.y - g < 0.4 { co_core::Vec3::Y } else { co_core::Vec3::ZERO };
        let seed = (e.pos.x.to_bits() as u64) ^ ((e.pos.z.to_bits() as u64) << 21) ^ ((e.pos.y.to_bits() as u64) << 42);
        for mut f in co_ballistics::blast::fragments(e.pos, normal, n, e.by, seed) {
            if pj.list.len() >= MAX_TRACKED {
                break;
            }
            f.id = pj.next_id;
            pj.next_id = pj.next_id.wrapping_add(1);
            pj.list.push(Tracked { prev: f.pos, p: f, dead_for: 0.0, tracer: false });
            arms.fragments += 1;
        }
        tel.set("arms_fragments", arms.fragments as f64);
    }
}

/// ARMS: tracer rounds as a bright streak (FX6 may draw a nicer one from `co_ballistics::is_tracer`).
fn draw_tracers(arms: Res<ArmsCfg>, pj: Res<Projectiles>, mut gizmos: Gizmos<ArmsTracerGizmos>) {
    if !arms.on {
        return;
    }
    for t in pj.list.iter().filter(|t| t.tracer && t.p.alive) {
        let tail = t.p.pos - t.p.dir() * 6.0;
        gizmos.line(tail, t.p.pos, Color::srgb(1.0, 0.55, 0.15));
    }
}

fn material_key(prefix: &str, m: MaterialId) -> String {
    format!("{prefix}{}", format!("{m:?}").to_lowercase())
}

/// Audible loudness of an impact (same scale as `CaliberProps::loudness`).
fn impact_loudness(e: f32, m: MaterialId) -> f32 {
    let base = 0.12 + 0.06 * (1.0 + e.max(0.0)).log10();
    let mat = match m {
        MaterialId::Glass | MaterialId::SheetMetal | MaterialId::Steel => 1.6,
        MaterialId::Flesh | MaterialId::Fabric | MaterialId::Sand | MaterialId::Dirt => 0.5,
        _ => 1.0,
    };
    (base * mat).min(1.0)
}

#[allow(clippy::too_many_arguments)]
fn step_projectiles(
    time: Res<Time>,
    mut pj: ResMut<Projectiles>,
    solids: Res<WorldSolids>,
    hist: Res<BallisticHistory>,
    mut rng: ResMut<BalRng>,
    mut out: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
    cfg: Res<BalConfig>,
    player: Query<&Actor, With<Player>>,
) {
    let t0 = std::time::Instant::now();
    let player_id = player.single().ok().map(|a| a.id);
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    let world = ClientWorld { solids: &solids, frame: hist.history.latest() };
    let pj = &mut *pj;
    let mut events = std::mem::take(&mut pj.events);
    let mut spawned = std::mem::take(&mut pj.spawned);
    let mut marks = std::mem::take(&mut pj.marks);
    for t in pj.list.iter_mut() {
        if !t.p.alive {
            t.dead_for += dt;
            t.prev = t.p.pos;
            continue;
        }
        t.prev = t.p.pos;
        events.clear();
        step_into(&mut t.p, dt, &world, &mut rng.0, &mut events);
        let p = &t.p;
        let is_frag = matches!(p.kind, ProjectileKind::Fragment(_));
        for e in events.drain(..) {
            if cfg.debug {
                eprintln!("[bal] #{} {:?}", p.id, e);
            }
            if cfg.gizmos && !is_frag {
                let m = match &e {
                    BallisticEvent::Stopped { pos, .. } => Some((*pos, 0)),
                    BallisticEvent::Penetration { entry, exit, .. } => {
                        marks.push_back((*entry, 1, now));
                        Some((*exit, 2))
                    }
                    BallisticEvent::Ricochet { pos, .. } => Some((*pos, 3)),
                    BallisticEvent::BodyHit { pos, .. } => Some((*pos, 4)),
                    _ => None,
                };
                if let Some((pos, k)) = m {
                    marks.push_back((pos, k, now));
                }
                while marks.len() > MARK_CAP {
                    marks.pop_front();
                }
            }
            match e {
                BallisticEvent::Impact { pos, normal, material, energy_j, .. } => {
                    out.write(SimEvent(GameEvent::Impact { projectile: p.id, pos, normal, material, energy_j }));
                    tel.add(&material_key("impacts_", material), 1.0);
                    if Some(p.shooter) == player_id && !is_frag {
                        // Where the player's last round landed (scenario calibration + review).
                        tel.set("player_impact_x", pos.x as f64);
                        tel.set("player_impact_y", pos.y as f64);
                        tel.set("player_impact_z", pos.z as f64);
                        tel.set("player_impact_material", material as u8 as f64);
                        tel.set("player_impact_energy_j", energy_j as f64);
                        tel.add("player_impacts", 1.0);
                    }
                    if !is_frag {
                        let kind = if material == MaterialId::Glass { NoiseKind::Glass } else { NoiseKind::Impact };
                        out.write(SimEvent(GameEvent::Noise { pos, loudness: impact_loudness(energy_j, material), kind, source: p.shooter }));
                    }
                }
                BallisticEvent::Penetration { entry, exit, material, energy_left_j, .. } => {
                    out.write(SimEvent(GameEvent::Penetration { projectile: p.id, entry, exit, material, energy_left_j }));
                    tel.add("penetrations", 1.0);
                }
                BallisticEvent::Ricochet { pos, new_dir, .. } => {
                    out.write(SimEvent(GameEvent::Ricochet { projectile: p.id, pos, new_dir }));
                    out.write(SimEvent(GameEvent::Noise { pos, loudness: 0.3, kind: NoiseKind::Impact, source: p.shooter }));
                    tel.add("ricochets", 1.0);
                }
                BallisticEvent::BodyHit { victim, part, pos, dir, damage, energy_j, armour_stopped, .. } => {
                    out.write(SimEvent(GameEvent::BodyHit { victim, shooter: p.shooter, part, pos, dir, damage, energy_j, projectile: Some(p.id) }));
                    tel.add("body_hits", 1.0);
                    if is_frag {
                        tel.add("arms_fragment_hits", 1.0);
                    }
                    tel.add(&format!("body_hits_{}", format!("{:?}", part.region()).to_lowercase()), 1.0);
                    if armour_stopped {
                        tel.add("armour_stops", 1.0);
                    }
                }
                BallisticEvent::NearMiss { victim, distance, pos, .. } => {
                    out.write(SimEvent(GameEvent::NearMiss { victim, shooter: p.shooter, distance, pos }));
                    tel.add("near_misses", 1.0);
                }
                BallisticEvent::Crack { pos, loudness } => {
                    out.write(SimEvent(GameEvent::Noise { pos, loudness, kind: NoiseKind::Crack, source: p.shooter }));
                    tel.add("supersonic_cracks", 1.0);
                }
                BallisticEvent::Spall { fragment } => spawned.push(fragment),
                BallisticEvent::Stopped { .. } | BallisticEvent::Expired { .. } => {}
            }
        }
    }
    for mut f in spawned.drain(..) {
        if pj.list.len() >= MAX_TRACKED {
            break;
        }
        f.id = pj.next_id;
        pj.next_id = pj.next_id.wrapping_add(1);
        tel.add("spall_fragments", 1.0);
        pj.list.push(Tracked { prev: f.pos, p: f, dead_for: 0.0, tracer: false });
    }
    pj.events = events;
    pj.spawned = spawned;
    while marks.front().is_some_and(|m| now - m.2 > MARK_LIFE_S) {
        marks.pop_front();
    }
    pj.marks = marks;
    pj.list.retain(|t| t.p.alive || t.dead_for < LINGER_S);
    let live = pj.list.iter().filter(|t| t.p.alive).count();
    pj.max_live = pj.max_live.max(live);
    tel.set("projectiles_live", live as f64);
    tel.set("projectiles_max_live", pj.max_live as f64);
    tel.set("projectiles_fired", pj.total_fired as f64);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    tel.set("ballistics_cpu_ms", ms);
    let peak = tel.counters.get("ballistics_cpu_ms_max").copied().unwrap_or(0.0).max(ms);
    tel.set("ballistics_cpu_ms_max", peak);
}

fn publish_view(pj: Res<Projectiles>, mut view: ResMut<ProjectileView>) {
    view.list.clear();
    for t in &pj.list {
        let p = &t.p;
        view.list.push(ProjectileInfo {
            id: p.id,
            shooter: p.shooter,
            caliber: p.caliber,
            pos: p.pos,
            prev: t.prev,
            vel: p.vel,
            energy_j: p.energy(),
            alive: p.alive,
            age: if p.alive { p.age } else { t.dead_for },
        });
    }
}

fn draw_gizmo_tracers(cfg: Res<BalConfig>, pj: Res<Projectiles>, mut gizmos: Gizmos) {
    if !cfg.gizmos {
        return;
    }
    for t in &pj.list {
        let a = if t.p.alive { 0.9 } else { 0.9 * (1.0 - t.dead_for / LINGER_S).max(0.0) };
        let tail = t.p.pos - t.p.dir() * 3.0;
        let from = if t.prev.distance(t.p.pos) > 0.01 { t.prev } else { tail };
        gizmos.line(from, t.p.pos, Color::srgba(1.0, 0.85, 0.3, a));
    }
    // Impact marks: red = stopped, green = entry, cyan = exit, blue = ricochet, magenta = body.
    for &(p, k, _) in &pj.marks {
        let c = match k {
            0 => Color::srgb(1.0, 0.1, 0.1),
            1 => Color::srgb(0.1, 1.0, 0.2),
            2 => Color::srgb(0.1, 0.9, 1.0),
            3 => Color::srgb(0.2, 0.3, 1.0),
            _ => Color::srgb(1.0, 0.1, 0.9),
        };
        gizmos.sphere(Isometry3d::from_translation(p), 0.06, c);
    }
}
