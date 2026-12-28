//! PROPS lane (wave 5b): D3 destructible props + D4 window glass, from `LevelDef::phys_props`.
//!
//! * Startup: every `PhysPropDef` (and the QA test bed, env `CO_PROPS_TESTBED=1`, laid out in front of the player
//!   spawn on any level) becomes a `co_destruction::props::PropSim` prop + a comic mesh + a `WorldSolids` collider
//!   (`chunk == u32::MAX` = PROPS-owned, DESTRUCTION leaves it alone; `entity` = the prop root so a kick ray on
//!   `WorldSolids` can name it in `KickTarget::Prop`).
//! * `CoSet::Destruction`: bullets (`GameEvent::Impact` / `Penetration` on a prop collider, dir + credit from
//!   `ProjectileView`), outside blasts (`Explosion` from ARMS / CHAR5, old DESTRUCTION barrels' `Noise{Explosion}`),
//!   kicks (`KickHit`: `Prop(e)` or `Nothing` = nearest prop within 1 m) and walkers (crunch / ammo pick-up) feed the
//!   sim; its events go out as `state::{Explosion (Barrel/FuelTank/AmmoCrate), Ignite, GlassBreak}` + `SimEvent`
//!   `Noise` (AI hears blasts, glass, cook-offs, crunches) / `Flash`. DESTRUCTION applies the blast to the level cells
//!   (it reads `Noise{Explosion}`); ARMS turns `Explosion` into blast `BodyHit`s.
//! * Visuals here are prop-bound only: the prop meshes, crack decals, shards / planks / ammo boxes, flames on burning
//!   props + the tank's fire jet, a short fireball + light, smoke puffs, cook-off sparks. FX6 adds onomatopoeia
//!   ("KRSSH", "KA-BOOM"), impact frames, fire emitters, fireballs and smoke from the same events, so PROPS' own
//!   flames / fireballs / smoke are a FALLBACK: on only with `CO_FX6_OFF=1` or `CO_PROPS_FX=1` (`CO_PROPS_FX_OFF=1` wins).
//!   Shards, cracks, planks, ammo boxes, fuel leak streams and cook-off sparks are always drawn here (prop state).
//! Telemetry: `props_*` counters + `props_us` (CPU of this lane per frame).
//! Kill switch for every runtime behaviour added here: `CO_PROPS_OFF=1`.
//! QA hooks: `CO_PROPS_TESTBED=1` (glass pane, 2 barrels, ammo crate, fuel tank, kick barrel, a lone ammo crate to shoot for
//! its spill, in front of the spawn),
//! `CO_PROPS_TEST_KICK=<s>` (a real `KickHit` on the kick barrel at sim time s).
mod drums;

use crate::cli::Args;
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::{Aabb, EntityId, GameEvent, MaterialId};
use co_destruction::props::{BlastKind, PEvent, PhysKind, PropSim};
use co_world::{PhysPropDef, PropKind};
use std::collections::{HashMap, VecDeque};

pub struct PropsPlugin;

/// `source` of the `Noise` events this lane emits.
pub const PROPS_SOURCE: EntityId = EntityId(u32::MAX - 9);
/// `Solid::chunk` marker of PROPS-owned colliders.
pub const PROP_CHUNK: u32 = u32::MAX;
const N_FLAMES: usize = 28;
const N_FIREBALLS: usize = 6;
const N_SMOKE: usize = 48;
const N_SPARKS: usize = 12;
const N_LEAKS: usize = 6;
const N_CRACK_LINES: usize = 72;
const CRACK_RAYS: usize = 6;

impl Plugin for PropsPlugin {
    fn build(&self, app: &mut App) {
        if env_on("CO_PROPS_OFF") {
            return;
        }
        app.add_systems(Startup, spawn_props).add_systems(Update, (test_kick, props_sim, props_draw).chain().in_set(CoSet::Destruction));
        if !w6_off("E2") {
            app.add_systems(Update, adopt_barrels.in_set(CoSet::Destruction).after(props_sim));
            drums::plugin(app);
        }
    }
}

fn env_on(k: &str) -> bool {
    std::env::var(k).ok().as_deref() == Some("1")
}

#[derive(Component)]
struct PropsEnt;
#[derive(Component)]
struct PropsLight;

/// Coarse 4 m column hash of the level's (non-prop) solids: floor + wall tests for props / bits.
#[derive(Default)]
struct SolidGrid {
    cells: HashMap<(i32, i32), Vec<u32>>,
    len: usize,
}

const GRID: f32 = 4.0;

impl SolidGrid {
    fn key(x: f32, z: f32) -> (i32, i32) {
        ((x / GRID).floor() as i32, (z / GRID).floor() as i32)
    }
    /// Index solids `self.len..` (DESTRUCTION only ever APPENDS fragments; a shrink rebuilds from scratch).
    fn sync(&mut self, solids: &WorldSolids) {
        if solids.solids.len() < self.len {
            *self = Self::default();
        }
        for (i, s) in solids.solids.iter().enumerate().skip(self.len) {
            if s.chunk == PROP_CHUNK {
                continue;
            }
            let (a, b) = (Self::key(s.aabb.min.x, s.aabb.min.z), Self::key(s.aabb.max.x, s.aabb.max.z));
            if (b.0 - a.0 + 1) * (b.1 - a.1 + 1) > 4096 {
                continue; // absurd boxes (sky domes) never hold props
            }
            for x in a.0..=b.0 {
                for z in a.1..=b.1 {
                    self.cells.entry((x, z)).or_default().push(i as u32);
                }
            }
        }
        self.len = solids.solids.len();
    }
    fn ground(&self, solids: &WorldSolids, p: Vec3) -> f32 {
        let mut g: f32 = 0.0;
        if let Some(v) = self.cells.get(&Self::key(p.x, p.z)) {
            for &i in v {
                let Some(s) = solids.solids.get(i as usize) else { continue };
                let b = &s.aabb;
                if s.alive && p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z && b.max.y <= p.y + 0.55 {
                    g = g.max(b.max.y);
                }
            }
        }
        g
    }
    fn blocked(&self, solids: &WorldSolids, a: &Aabb) -> bool {
        let s = Aabb::new(a.min + Vec3::splat(0.02), a.max - Vec3::splat(0.02));
        let (k0, k1) = (Self::key(s.min.x, s.min.z), Self::key(s.max.x, s.max.z));
        for x in k0.0..=k1.0 {
            for z in k0.1..=k1.1 {
                if let Some(v) = self.cells.get(&(x, z)) {
                    for &i in v {
                        let Some(so) = solids.solids.get(i as usize) else { continue };
                        if so.alive && so.aabb.intersects(&s) && so.aabb.max.y > s.min.y + 0.25 {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

#[derive(Clone, Copy)]
struct Fireball {
    pos: Vec3,
    radius: f32,
    age: f32,
}

#[derive(Clone, Copy)]
struct Puff {
    pos: Vec3,
    vel: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

#[derive(Clone, Copy)]
struct Spark {
    pos: Vec3,
    dir: Vec3,
    age: f32,
}

#[derive(Resource)]
struct PropsRt {
    sim: PropSim,
    /// prop index -> `WorldSolids` index.
    ws: Vec<usize>,
    /// prop index -> root entity.
    roots: Vec<Entity>,
    root_of: HashMap<Entity, usize>,
    /// last collider written to `WorldSolids` per prop.
    synced: Vec<Aabb>,
    /// Actor credited per prop (last bullet that hit it) and the running chain credit.
    credit: Vec<Option<EntityId>>,
    chain_by: EntityId,
    grid: SolidGrid,
    shard_ents: Vec<Entity>,
    plank_ents: Vec<Entity>,
    ammo_ents: Vec<Entity>,
    crack_ents: Vec<Entity>,
    flame_ents: Vec<Entity>,
    fireball_ents: Vec<(Entity, Entity)>,
    smoke_ents: Vec<Entity>,
    spark_ents: Vec<Entity>,
    leak_ents: Vec<Entity>,
    fireballs: Vec<Option<Fireball>>,
    puffs: Vec<Option<Puff>>,
    sparks: Vec<Option<Spark>>,
    smoke_timer: f32,
    /// (projectile, prop) already handled (Impact + Penetration of one round count once).
    seen: VecDeque<(u32, usize)>,
    /// Recent outside blasts (pos, sim time) to drop duplicate `Noise{Explosion}` of the same blast.
    recent_blasts: VecDeque<(Vec3, f32)>,
    fx: bool,
    kick_at: Option<f32>,
    kick_barrel: Option<usize>,
    /// E2: the level's own barrels (`InteractiveKind::ExplosiveBarrel`), id -> prop.
    level_barrels: HashMap<u32, usize>,
    events_out: HashMap<&'static str, u32>,
    us: f32,
    t: f32,
}

#[derive(Resource, Clone)]
struct PropAssets {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cone: Handle<Mesh>,
    shard_mat: Handle<StandardMaterial>,
    plank_mat: Handle<StandardMaterial>,
    ammo_mat: Handle<StandardMaterial>,
    ink_mat: Handle<StandardMaterial>,
    flame_mat: Handle<StandardMaterial>,
    flame_core_mat: Handle<StandardMaterial>,
    smoke_mat: Handle<StandardMaterial>,
    fireball_mat: Handle<StandardMaterial>,
    spark_mat: Handle<StandardMaterial>,
    leak_mat: Handle<StandardMaterial>,
}

fn phys_kind(k: PropKind) -> PhysKind {
    match k {
        PropKind::ExplosiveBarrel => PhysKind::Barrel,
        PropKind::AmmoCrate => PhysKind::Crate,
        PropKind::FuelTank => PhysKind::Tank,
        PropKind::WindowGlass => PhysKind::Glass,
    }
}

fn material_of(k: PhysKind) -> MaterialId {
    match k {
        PhysKind::Barrel => MaterialId::SheetMetal,
        PhysKind::Crate => MaterialId::Wood,
        PhysKind::Tank => MaterialId::Steel,
        PhysKind::Glass => MaterialId::Glass,
    }
}

/// QA test bed in front of the spawn: glass pane (left), barrel + ammo crate + fuel tank + 2nd barrel (chain row
/// 8-10 m ahead), a kick barrel beside the spawn (a kick pushes it +right, away from the chain's 6 m reach).
fn testbed(spawn: Vec3, yaw: f32) -> Vec<PhysPropDef> {
    let f = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let r = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    let at = |fw: f32, rt: f32| Vec3::new(spawn.x, 0.0, spawn.z) + f * fw + r * rt;
    let d = |kind: PropKind, pos: Vec3, yaw: f32, tag: &str| PhysPropDef { kind, pos, yaw, size: Vec3::ZERO, tag: tag.into() };
    vec![
        d(PropKind::WindowGlass, at(3.0, -2.2), yaw, "testbed glass"),
        d(PropKind::ExplosiveBarrel, at(8.0, 0.0), 0.0, "testbed barrel A"),
        d(PropKind::AmmoCrate, at(8.0, 1.25), yaw + 0.2, "testbed crate"),
        d(PropKind::FuelTank, at(8.6, -2.9), yaw + std::f32::consts::FRAC_PI_2, "testbed tank"),
        d(PropKind::ExplosiveBarrel, at(10.0, 3.3), 0.0, "testbed barrel B"),
        d(PropKind::ExplosiveBarrel, at(0.4, 1.6), 0.0, "testbed kick barrel"),
        d(PropKind::AmmoCrate, at(2.5, 4.5), yaw - 0.3, "testbed crate 2 (shoot for ammo)"),
    ]
}

#[allow(clippy::too_many_arguments)]
fn spawn_props(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    args: Res<Args>,
    spawns: Res<SpawnPoints>,
    mut solids: ResMut<WorldSolids>,
) {
    let mut defs: Vec<PhysPropDef> = co_world::maps::level(args.mission).or_else(|| co_world::maps::level(0)).map(|l| l.phys_props).unwrap_or_default();
    // E2: one owner of barrels. With the row off DESTRUCTION simulates the level's own ones, as before.
    let mut level_barrels = HashMap::new();
    if !w6_off("E2") {
        for i in co_world::maps::level(args.mission).or_else(|| co_world::maps::level(0)).map(|l| l.interactives).unwrap_or_default() {
            if i.kind == co_world::InteractiveKind::ExplosiveBarrel {
                level_barrels.insert(i.id, defs.len());
                defs.push(PhysPropDef { kind: PropKind::ExplosiveBarrel, pos: i.center - Vec3::Y * i.size.y * 0.5, yaw: 0.0, size: i.size, tag: format!("level barrel {}", i.id) });
            }
        }
    }
    let testbed_on = env_on("CO_PROPS_TESTBED");
    if testbed_on {
        defs.extend(testbed(spawns.player, spawns.player_yaw));
    }
    let lit = |mats: &mut Assets<StandardMaterial>, c: Color| mats.add(StandardMaterial { base_color: c, perceptual_roughness: 0.8, ..default() });
    let unlit = |mats: &mut Assets<StandardMaterial>, c: Color, blend: bool| {
        mats.add(StandardMaterial { base_color: c, unlit: true, alpha_mode: if blend { AlphaMode::Blend } else { AlphaMode::Opaque }, ..default() })
    };
    let a = PropAssets {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        cone: meshes.add(Cone::new(0.5, 1.0)),
        shard_mat: mats.add(StandardMaterial {
            base_color: Color::srgb(0.70, 0.90, 0.98),
            emissive: LinearRgba::rgb(0.25, 0.35, 0.40),
            perceptual_roughness: 0.2,
            ..default()
        }),
        plank_mat: lit(&mut mats, Color::srgb(0.66, 0.44, 0.22)),
        ammo_mat: lit(&mut mats, Color::srgb(0.36, 0.40, 0.20)),
        ink_mat: unlit(&mut mats, Color::srgb(0.06, 0.06, 0.08), false),
        flame_mat: unlit(&mut mats, Color::srgb(1.0, 0.48, 0.06), false),
        flame_core_mat: unlit(&mut mats, Color::srgb(1.0, 0.88, 0.30), false),
        smoke_mat: unlit(&mut mats, Color::srgba(0.16, 0.15, 0.15, 0.6), true),
        fireball_mat: unlit(&mut mats, Color::srgb(1.0, 0.82, 0.28), false),
        spark_mat: unlit(&mut mats, Color::srgb(1.0, 0.95, 0.55), false),
        leak_mat: unlit(&mut mats, Color::srgb(0.32, 0.22, 0.10), false),
    };
    let barrel_red = lit(&mut mats, Color::srgb(0.80, 0.12, 0.08));
    let ring = lit(&mut mats, Color::srgb(0.20, 0.06, 0.05));
    let hazard = lit(&mut mats, Color::srgb(0.98, 0.80, 0.12));
    let wood = lit(&mut mats, Color::srgb(0.70, 0.50, 0.26));
    let wood_dark = lit(&mut mats, Color::srgb(0.42, 0.28, 0.14));
    let stencil = lit(&mut mats, Color::srgb(0.95, 0.92, 0.80));
    let tank_col = lit(&mut mats, Color::srgb(0.86, 0.86, 0.80));
    let tank_band = lit(&mut mats, Color::srgb(0.85, 0.15, 0.10));
    let steel = lit(&mut mats, Color::srgb(0.30, 0.33, 0.36));
    let glass = mats.add(StandardMaterial {
        base_color: Color::srgba(0.62, 0.86, 0.96, 0.38),
        emissive: LinearRgba::rgb(0.05, 0.08, 0.10),
        perceptual_roughness: 0.15,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let frame = lit(&mut mats, Color::srgb(0.32, 0.25, 0.18));
    let cyl = meshes.add(Cylinder::new(0.5, 1.0));

    let mut sim = PropSim::new();
    let mut ws = Vec::new();
    let mut roots = Vec::new();
    let mut root_of = HashMap::new();
    let mut synced = Vec::new();
    let mut kick_barrel = None;
    for d in &defs {
        let kind = phys_kind(d.kind);
        let size = d.size_or_default();
        let i = sim.add(kind, d.pos, d.yaw, size);
        sim.props[i].tag = d.tag.clone();
        if d.tag.contains("kick barrel") {
            kick_barrel = Some(i);
        }
        let root = commands
            .spawn((Transform::from_translation(d.pos).with_rotation(Quat::from_rotation_y(d.yaw)), Visibility::Inherited, PropsEnt, Name::new(format!("Prop {:?} {}", d.kind, d.tag))))
            .id();
        let part = |c: &mut Commands, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| {
            let e = c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t)).id();
            c.entity(root).add_child(e);
        };
        let c = &mut commands;
        match kind {
            PhysKind::Barrel => {
                let (r, h) = (size.x * 0.5, size.y);
                part(c, &cyl, &barrel_red, Transform::from_xyz(0.0, h * 0.5, 0.0).with_scale(Vec3::new(r * 2.0, h, r * 2.0)));
                for y in [0.2, 0.5, 0.8] {
                    part(c, &cyl, &ring, Transform::from_xyz(0.0, h * y, 0.0).with_scale(Vec3::new(r * 2.08, 0.035, r * 2.08)));
                }
                // Hazard diamond facing the yaw front + lid.
                part(c, &a.cube, &hazard, Transform::from_xyz(0.0, h * 0.62, r * 0.98).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)).with_scale(Vec3::new(0.17, 0.17, 0.02)));
                part(c, &cyl, &ring, Transform::from_xyz(0.0, h + 0.005, 0.0).with_scale(Vec3::new(r * 1.9, 0.01, r * 1.9)));
            }
            PhysKind::Crate => {
                part(c, &a.cube, &wood, Transform::from_xyz(0.0, size.y * 0.5, 0.0).with_scale(size));
                // Dark plank seams + corner battens, a stencil band on the front.
                for y in [0.33, 0.66] {
                    part(c, &a.cube, &wood_dark, Transform::from_xyz(0.0, size.y * y, 0.0).with_scale(Vec3::new(size.x + 0.01, 0.025, size.z + 0.01)));
                }
                for sx in [-1.0, 1.0] {
                    part(c, &a.cube, &wood_dark, Transform::from_xyz(sx * (size.x * 0.5 - 0.04), size.y * 0.5, 0.0).with_scale(Vec3::new(0.08, size.y + 0.01, size.z + 0.02)));
                }
                part(c, &a.cube, &stencil, Transform::from_xyz(0.0, size.y * 0.5, size.z * 0.5 + 0.006).with_scale(Vec3::new(size.x * 0.45, size.y * 0.16, 0.01)));
            }
            PhysKind::Tank => {
                let r = size.x.min(size.y) * 0.42;
                let len = size.z * 0.92;
                let cy = size.y - r - 0.02;
                part(c, &cyl, &tank_col, Transform::from_xyz(0.0, cy, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(r * 2.0, len, r * 2.0)));
                for z in [-0.5, 0.5] {
                    part(c, &a.sphere, &tank_col, Transform::from_xyz(0.0, cy, z * len).with_scale(Vec3::new(r * 2.0, r * 2.0, r * 0.9)));
                }
                part(c, &cyl, &tank_band, Transform::from_xyz(0.0, cy, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(r * 2.04, 0.22, r * 2.04)));
                for z in [-0.32, 0.32] {
                    part(c, &a.cube, &steel, Transform::from_xyz(0.0, (cy - r * 0.6) * 0.5, z * len).with_scale(Vec3::new(size.x * 0.8, cy - r * 0.6 + 0.05, 0.14)));
                }
                part(c, &cyl, &steel, Transform::from_xyz(0.0, cy + r + 0.06, len * 0.25).with_scale(Vec3::new(0.12, 0.14, 0.12)));
            }
            PhysKind::Glass => {
                part(c, &a.cube, &glass, Transform::from_xyz(0.0, size.y * 0.5, 0.0).with_scale(size));
                let t = 0.06;
                for (y, h) in [(0.0, t), (size.y, t)] {
                    part(c, &a.cube, &frame, Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::new(size.x + t, h, size.z + 0.05)));
                }
                for sx in [-0.5, 0.5] {
                    part(c, &a.cube, &frame, Transform::from_xyz(sx * size.x, size.y * 0.5, 0.0).with_scale(Vec3::new(t, size.y, size.z + 0.05)));
                }
            }
        }
        let aabb = sim.props[i].aabb();
        ws.push(solids.solids.len());
        solids.solids.push(Solid { aabb, material: material_of(kind), chunk: PROP_CHUNK, alive: true, entity: Some(root), surface: co_core::Surface::of(material_of(kind), "") });
        roots.push(root);
        root_of.insert(root, i);
        synced.push(aabb);
    }
    // Pools (hidden until used).
    let pool = |c: &mut Commands, n: usize, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, name: &str| -> Vec<Entity> {
        (0..n).map(|_| c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden, PropsEnt, Name::new(name.to_string()))).id()).collect()
    };
    let any = !defs.is_empty();
    let k = |n: usize| if any { n } else { 0 };
    // Glass slivers: thin triangular prisms (two outlines), thickness along local Y like the sim's `half.y`.
    let tri = |meshes: &mut Assets<Mesh>, a: Vec2, b: Vec2, c: Vec2| {
        meshes.add(Mesh::from(Extrusion::new(Triangle2d::new(a, b, c), 1.0)).rotated_by(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)))
    };
    let shard_meshes = [
        tri(&mut meshes, Vec2::new(-0.5, -0.5), Vec2::new(0.5, -0.3), Vec2::new(-0.1, 0.5)),
        tri(&mut meshes, Vec2::new(-0.5, 0.2), Vec2::new(0.5, -0.5), Vec2::new(0.3, 0.5)),
        tri(&mut meshes, Vec2::new(-0.2, -0.5), Vec2::new(0.5, 0.1), Vec2::new(-0.5, 0.5)),
    ];
    let shard_ents: Vec<Entity> = (0..k(co_destruction::props::MAX_SHARDS))
        .map(|i| {
            commands
                .spawn((Mesh3d(shard_meshes[i % 3].clone()), MeshMaterial3d(a.shard_mat.clone()), Transform::default(), Visibility::Hidden, PropsEnt, Name::new("PropShard")))
                .id()
        })
        .collect();
    let plank_ents = pool(&mut commands, k(co_destruction::props::MAX_PLANKS), &a.cube, &a.plank_mat, "PropPlank");
    let ammo_ents = pool(&mut commands, k(co_destruction::props::MAX_AMMO), &a.cube, &a.ammo_mat, "PropAmmo");
    let crack_ents = pool(&mut commands, k(N_CRACK_LINES), &a.cube, &a.ink_mat, "PropCrack");
    let mut flame_ents = pool(&mut commands, k(N_FLAMES / 2), &a.cone, &a.flame_mat, "PropFlame");
    flame_ents.extend(pool(&mut commands, k(N_FLAMES / 2), &a.cone, &a.flame_core_mat, "PropFlameCore"));
    let smoke_ents = pool(&mut commands, k(N_SMOKE), &a.sphere, &a.smoke_mat, "PropSmoke");
    let spark_ents = pool(&mut commands, k(N_SPARKS), &a.cube, &a.spark_mat, "PropSpark");
    let leak_ents = pool(&mut commands, k(N_LEAKS), &a.cube, &a.leak_mat, "PropLeak");
    let fb_mesh = pool(&mut commands, k(N_FIREBALLS), &a.sphere, &a.fireball_mat, "PropFireball");
    let fireball_ents = fb_mesh
        .into_iter()
        .map(|m| {
            let l = commands
                .spawn((
                    PointLight { intensity: 0.0, range: 22.0, color: Color::srgb(1.0, 0.75, 0.40), shadows_enabled: false, ..default() },
                    Transform::from_xyz(0.0, -50.0, 0.0),
                    PropsLight,
                    Name::new("PropFireballLight"),
                ))
                .id();
            (m, l)
        })
        .collect::<Vec<_>>();
    let n = sim.props.len();
    let kick_at = std::env::var("CO_PROPS_TEST_KICK").ok().and_then(|v| v.parse::<f32>().ok());
    info!("props: {} placements ({} test bed), {} colliders", n, if testbed_on { 7 } else { 0 }, ws.len());
    commands.insert_resource(PropsRt {
        sim,
        ws,
        roots,
        root_of,
        synced,
        credit: vec![None; n],
        chain_by: PROPS_SOURCE,
        grid: SolidGrid::default(),
        shard_ents,
        plank_ents,
        ammo_ents,
        crack_ents,
        flame_ents,
        fireball_ents,
        smoke_ents,
        spark_ents,
        leak_ents,
        fireballs: vec![None; k(N_FIREBALLS)],
        puffs: vec![None; k(N_SMOKE)],
        sparks: vec![None; k(N_SPARKS)],
        smoke_timer: 0.0,
        seen: VecDeque::new(),
        recent_blasts: VecDeque::new(),
        // FX6 draws fire / fireballs / smoke from Ignite + Explosion (CONTRACT): ours are the fallback.
        fx: (env_on("CO_FX6_OFF") || env_on("CO_PROPS_FX")) && !env_on("CO_PROPS_FX_OFF"),
        kick_at,
        kick_barrel,
        level_barrels,
        events_out: HashMap::new(),
        us: 0.0,
        t: 0.0,
    });
    commands.insert_resource(a);
}

/// QA hook `CO_PROPS_TEST_KICK=<s>`: a real `KickHit` (as MOTION6 sends it) on the test bed's kick barrel.
fn test_kick(mut rt: ResMut<PropsRt>, player: Query<(&Actor, &GlobalTransform), With<Player>>, mut kicks: EventWriter<KickHit>) {
    let (Some(at), Some(i)) = (rt.kick_at, rt.kick_barrel) else { return };
    if rt.t < at {
        return;
    }
    rt.kick_at = None;
    let Ok((actor, gt)) = player.single() else { return };
    let p = rt.sim.props[i].center();
    let mut dir = p - gt.translation();
    dir.y = 0.0;
    kicks.write(KickHit { by: actor.id, target: KickTarget::Prop(rt.roots[i]), pos: p, dir: dir.normalize_or_zero(), impulse: 260.0 });
}

fn source_of(k: BlastKind) -> ExplosionSource {
    match k {
        BlastKind::Barrel => ExplosionSource::Barrel,
        BlastKind::Crate => ExplosionSource::AmmoCrate,
        BlastKind::Tank => ExplosionSource::FuelTank,
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn props_sim(
    time: Res<Time>,
    mut rt: ResMut<PropsRt>,
    mut solids: ResMut<WorldSolids>,
    mut bus: SimBus,
    mut blasts: EventBus<Explosion>,
    mut kicks: EventReader<KickHit>,
    mut ignite_w: EventWriter<Ignite>,
    mut glass_w: EventWriter<GlassBreak>,
    pv: Res<ProjectileView>,
    walkers: Query<(&GlobalTransform, &Kinematics, &Health, Has<Player>), With<Actor>>,
) {
    let t0 = std::time::Instant::now();
    let rt = &mut *rt;
    let dt = time.delta_secs().min(0.25);
    rt.t += dt;
    if rt.sim.props.is_empty() {
        let _ = bus.read_new();
        let _ = blasts.read_new();
        kicks.clear();
        return;
    }
    if rt.grid.len != solids.solids.len() {
        rt.grid.sync(&solids);
        rt.sim.wake_all();
    }
    // --- bullets + outside blasts from the sim bus
    let mut outside: Vec<(Vec3, f32, f32)> = Vec::new();
    for ev in bus.read_new() {
        match ev {
            GameEvent::Impact { projectile, pos, normal, material, energy_j } => {
                if matches!(material, MaterialId::Flesh | MaterialId::Bone | MaterialId::Kevlar) {
                    continue;
                }
                if let Some(i) = rt.sim.find(pos, 0.06) {
                    if rt.seen.contains(&(projectile, i)) {
                        continue;
                    }
                    let info = pv.list.iter().find(|p| p.id == projectile);
                    let dir = info.map(|p| p.vel.normalize_or_zero()).filter(|d| d.length_squared() > 0.5).unwrap_or(-normal);
                    if let Some(p) = info {
                        rt.credit[i] = Some(p.shooter);
                    }
                    rt.seen.push_back((projectile, i));
                    rt.sim.hit(i, pos, dir, energy_j);
                }
            }
            GameEvent::Penetration { projectile, entry, exit, energy_left_j, .. } => {
                if let Some(i) = rt.sim.find(entry, 0.06) {
                    if rt.seen.contains(&(projectile, i)) {
                        continue;
                    }
                    rt.seen.push_back((projectile, i));
                    if let Some(p) = pv.list.iter().find(|p| p.id == projectile) {
                        rt.credit[i] = Some(p.shooter);
                    }
                    rt.sim.hit(i, entry, (exit - entry).normalize_or_zero(), energy_left_j.max(50.0) * 1.3);
                }
            }
            GameEvent::Noise { pos, loudness, kind: NoiseKind::Explosion, source } if source != PROPS_SOURCE && loudness >= 1.4 => {
                outside.push((pos, 5.0, 6.0e5 * loudness));
            }
            _ => {}
        }
    }
    while rt.seen.len() > 96 {
        rt.seen.pop_front();
    }
    // Contract blasts (ARMS grenades, CHAR5 robot parts). Our own sources were chained inside the sim already.
    let now = rt.t;
    for e in blasts.read_new() {
        if matches!(e.source, ExplosionSource::Barrel | ExplosionSource::FuelTank | ExplosionSource::AmmoCrate) {
            continue;
        }
        rt.recent_blasts.push_back((e.pos, now));
        rt.chain_by = e.by;
        rt.sim.blast(e.pos, e.radius, e.energy_j, None);
    }
    while rt.recent_blasts.front().is_some_and(|b| now - b.1 > 0.5) {
        rt.recent_blasts.pop_front();
    }
    for (pos, r, en) in outside {
        if rt.recent_blasts.iter().any(|b| b.0.distance(pos) < 1.5) {
            continue; // the same blast already came in as an `Explosion`
        }
        rt.recent_blasts.push_back((pos, now));
        rt.sim.blast(pos, r, en, None);
    }
    // --- kicks
    for k in kicks.read() {
        let i = match k.target {
            KickTarget::Prop(e) => rt.root_of.get(&e).copied(),
            KickTarget::Nothing => rt.sim.nearest(k.pos, 1.0),
            _ => None,
        };
        if let Some(i) = i {
            rt.credit[i] = Some(k.by);
            rt.sim.kick(i, k.dir, k.impulse);
            *rt.events_out.entry("kicks").or_default() += 1;
        }
    }
    // --- walkers: crunch shards, pick up spilled ammo (player only)
    for (gt, kin, hp, is_player) in &walkers {
        if !hp.alive {
            continue;
        }
        let v = Vec2::new(kin.velocity.x, kin.velocity.z).length();
        rt.sim.walk(gt.translation(), v, is_player);
    }
    // --- step
    {
        let grid = &rt.grid;
        let s = &*solids;
        let ground = |p: Vec3| grid.ground(s, p);
        let blocked = |a: &Aabb| grid.blocked(s, a);
        rt.sim.step(dt, &ground, &blocked);
    }
    // --- events out
    for ev in rt.sim.drain() {
        match ev {
            PEvent::Explosion { prop, pos, radius, energy_j, kind } => {
                let by = rt.credit[prop].unwrap_or(rt.chain_by);
                rt.chain_by = by;
                blasts.emit(Explosion { pos, radius, energy_j, source: source_of(kind), by });
                bus.emit(GameEvent::Noise { pos, loudness: (1.6 + energy_j / 2.0e6).min(3.0), kind: NoiseKind::Explosion, source: PROPS_SOURCE });
                bus.emit(GameEvent::Flash { pos, intensity: 1.0 });
                if let Some(slot) = rt.fireballs.iter().position(|f| f.is_none()).or(if rt.fireballs.is_empty() { None } else { Some(0) }) {
                    rt.fireballs[slot] = Some(Fireball { pos, radius, age: 0.0 });
                }
                for k in 0..6 {
                    let a = k as f32 * 1.047;
                    spawn_puff(rt, pos + Vec3::new(a.cos(), 0.2, a.sin()) * radius * 0.12, Vec3::new(a.cos() * 0.8, 1.2, a.sin() * 0.8), 1.0 + radius * 0.08);
                }
                *rt.events_out.entry(match kind {
                    BlastKind::Barrel => "explosions_barrel",
                    BlastKind::Crate => "explosions_crate",
                    BlastKind::Tank => "explosions_tank",
                })
                .or_default() += 1;
            }
            PEvent::Ignite { pos, radius, seconds, jet_dir, .. } => {
                ignite_w.write(Ignite { pos, radius, seconds, jet_dir });
                *rt.events_out.entry("ignite_events").or_default() += 1;
            }
            PEvent::Leak { pos, .. } => {
                bus.emit(GameEvent::Noise { pos, loudness: 0.35, kind: NoiseKind::Impact, source: PROPS_SOURCE });
            }
            PEvent::Crack { pos, normal, size, .. } => {
                glass_w.write(GlassBreak { pos, normal, size, crack_only: true, crunch: false });
                bus.emit(GameEvent::Noise { pos, loudness: 0.4, kind: NoiseKind::Glass, source: PROPS_SOURCE });
                *rt.events_out.entry("glassbreak_events").or_default() += 1;
            }
            PEvent::Shatter { pos, normal, size, .. } => {
                glass_w.write(GlassBreak { pos, normal, size, crack_only: false, crunch: false });
                bus.emit(GameEvent::Noise { pos, loudness: 0.8, kind: NoiseKind::Glass, source: PROPS_SOURCE });
                *rt.events_out.entry("glassbreak_events").or_default() += 1;
            }
            PEvent::Splinter { pos, .. } => {
                bus.emit(GameEvent::Noise { pos, loudness: 0.5, kind: NoiseKind::Impact, source: PROPS_SOURCE });
            }
            PEvent::CookOff { pos, dir, .. } => {
                bus.emit(GameEvent::Noise { pos, loudness: 0.7, kind: NoiseKind::Gunshot, source: PROPS_SOURCE });
                if let Some(slot) = rt.sparks.iter().position(|s| s.is_none()) {
                    rt.sparks[slot] = Some(Spark { pos, dir, age: 0.0 });
                }
            }
            PEvent::Crunch { pos } => {
                glass_w.write(GlassBreak { pos, normal: Vec3::Y, size: Vec2::splat(0.4), crack_only: false, crunch: true });
                bus.emit(GameEvent::Noise { pos, loudness: 0.25, kind: NoiseKind::Glass, source: PROPS_SOURCE });
                *rt.events_out.entry("glassbreak_events").or_default() += 1;
                *rt.events_out.entry("crunch_events").or_default() += 1;
            }
            PEvent::AmmoSpill { .. } | PEvent::AmmoPicked { .. } | PEvent::Pushed { .. } => {}
        }
    }
    // --- colliders follow the props (only on a real move: every `WorldSolids` write wakes nav rebuilds)
    for i in 0..rt.sim.props.len() {
        let p = &rt.sim.props[i];
        let ws = rt.ws[i];
        let Some(s) = solids.solids.get(ws) else { continue };
        let want_alive = p.solid();
        if s.alive != want_alive {
            solids.solids[ws].alive = want_alive;
        }
        if want_alive && p.moved {
            let b = p.aabb();
            let still = p.vel.length_squared() < 1e-4;
            let d = b.center().distance(rt.synced[i].center());
            if d > 0.1 || (still && d > 0.005) {
                solids.solids[ws].aabb = b;
                rt.synced[i] = b;
            }
            if still {
                rt.sim.props[i].moved = false;
            }
        }
    }
    rt.us = t0.elapsed().as_secs_f32() * 1.0e6;
}

/// The level's `InteractiveC` of a barrel stays the thing missions read: hidden, and off once the barrel is gone.
fn adopt_barrels(mut commands: Commands, rt: Res<PropsRt>, mut all: Query<(Entity, &mut InteractiveC)>) {
    for (e, mut ic) in &mut all {
        let Some(&i) = rt.level_barrels.get(&ic.id) else { continue };
        if ic.is_added() {
            commands.entity(e).insert(Visibility::Hidden);
        }
        if ic.on && rt.sim.props[i].dead {
            (ic.on, ic.hp) = (false, 0.0);
        }
    }
}

fn spawn_puff(rt: &mut PropsRt, pos: Vec3, vel: Vec3, size: f32) {
    if let Some(slot) = rt.puffs.iter().position(|p| p.is_none()) {
        rt.puffs[slot] = Some(Puff { pos, vel, age: 0.0, life: 3.2, size });
    }
}

type PartQuery<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut Visibility), With<PropsEnt>>;

fn show(q: &mut PartQuery, e: Entity, tr: Option<Transform>) {
    if let Ok((mut tf, mut v)) = q.get_mut(e) {
        match tr {
            Some(x) => {
                if *tf != x {
                    *tf = x;
                }
                if *v != Visibility::Inherited {
                    *v = Visibility::Inherited;
                }
            }
            None => {
                if *v != Visibility::Hidden {
                    *v = Visibility::Hidden;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn props_draw(
    time: Res<Time>,
    mut rt: ResMut<PropsRt>,
    mut q: PartQuery,
    mut lights: Query<(&mut Transform, &mut PointLight), (With<PropsLight>, Without<PropsEnt>)>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let rt = &mut *rt;
    let dt = time.delta_secs().min(0.25);
    let t = rt.t;
    // Props.
    for (i, p) in rt.sim.props.iter().enumerate() {
        let tr = if p.solid() {
            // A lit fuse rattles the drum.
            let jit = if p.fuse.is_some() { Vec3::new((t * 61.0).sin(), 0.0, (t * 47.0).cos()) * 0.012 } else { Vec3::ZERO };
            Some(Transform::from_translation(p.pos + jit).with_rotation(Quat::from_rotation_y(p.yaw)))
        } else {
            None
        };
        show(&mut q, rt.roots[i], tr);
    }
    // Glass crack decals: CRACK_RAYS ink lines radiating from each hit point on a standing pane.
    let mut line = 0;
    for p in rt.sim.props.iter().filter(|p| p.kind == PhysKind::Glass && p.solid()) {
        let n = p.normal();
        let rot_pane = Quat::from_rotation_y(p.yaw);
        for (ci, c) in p.cracks.iter().enumerate() {
            for k in 0..CRACK_RAYS {
                if line >= rt.crack_ents.len() {
                    break;
                }
                let ang = k as f32 * std::f32::consts::TAU / CRACK_RAYS as f32 + ci as f32 * 0.7 + 0.3 * ((k * 7 + 3) as f32).sin();
                let len = 0.18 + 0.12 * ((k * 13 + ci * 5) as f32 * 1.3).sin().abs();
                let dir = rot_pane * Vec3::new(ang.cos(), ang.sin(), 0.0);
                // Both faces of the pane carry the decal.
                let side = if (*c - p.center()).dot(n) >= 0.0 { 1.0 } else { -1.0 };
                let mid = *c + dir * len * 0.5 + n * 0.012 * side;
                let rot = rot_pane * Quat::from_rotation_z(ang);
                show(&mut q, rt.crack_ents[line], Some(Transform::from_translation(mid).with_rotation(rot).with_scale(Vec3::new(len, 0.006, p.size.z + 0.03))));
                line += 1;
                // A short branch off every other ray, 60 % out.
                if k % 2 == 0 && line < rt.crack_ents.len() {
                    let ba = ang + if k % 4 == 0 { 0.6 } else { -0.6 };
                    let bl = len * 0.45;
                    let start = *c + dir * len * 0.6;
                    let bdir = rot_pane * Vec3::new(ba.cos(), ba.sin(), 0.0);
                    let bmid = start + bdir * bl * 0.5 + n * 0.012 * side;
                    show(&mut q, rt.crack_ents[line], Some(Transform::from_translation(bmid).with_rotation(rot_pane * Quat::from_rotation_z(ba)).with_scale(Vec3::new(bl, 0.005, p.size.z + 0.03))));
                    line += 1;
                }
            }
        }
    }
    for k in line..rt.crack_ents.len() {
        show(&mut q, rt.crack_ents[k], None);
    }
    // Shards / planks / ammo boxes.
    for (pool, ents) in [(&rt.sim.shards, &rt.shard_ents), (&rt.sim.planks, &rt.plank_ents), (&rt.sim.ammo, &rt.ammo_ents)] {
        for (k, &e) in ents.iter().enumerate() {
            let tr = pool.bits.get(k).filter(|b| b.alive).map(|b| Transform::from_translation(b.pos).with_rotation(b.rot).with_scale(b.half * 2.0));
            show(&mut q, e, tr);
        }
    }
    let fx = rt.fx;
    // Flames on burning props + the tank jet + leaks.
    let half = rt.flame_ents.len() / 2;
    let mut fl = 0;
    let mut leak = 0;
    let mut smoke_from: Vec<Vec3> = Vec::new();
    // (base, width, height, rotation of local +Y) per tongue.
    let mut tongues: Vec<(Vec3, f32, f32, Quat, usize)> = Vec::new();
    for (i, p) in rt.sim.props.iter().enumerate() {
        if p.dead || !fx {
            continue;
        }
        match p.kind {
            PhysKind::Barrel if p.burning > 0.0 => {
                let top = p.pos + Vec3::Y * p.size.y;
                tongues.push((top, 0.42, 0.75, Quat::IDENTITY, i * 7));
                smoke_from.push(top + Vec3::Y * 0.6);
            }
            PhysKind::Crate if p.burning > 0.0 => {
                let (s, c) = p.yaw.sin_cos();
                let r = Vec3::new(c, 0.0, -s);
                for (k, off) in [-0.3f32, 0.0, 0.3].into_iter().enumerate() {
                    tongues.push((p.pos + r * off * p.size.x, 0.38, 0.9 - 0.2 * off.abs(), Quat::IDENTITY, i * 7 + k));
                }
                smoke_from.push(p.pos + Vec3::Y * 1.1);
            }
            PhysKind::Tank => {
                if let Some((hole, dir)) = p.leak {
                    if p.jet_on {
                        // Jet: cone tip at the hole, widening along `dir` (the cone's +Y tip points back at the hole).
                        let up = Quat::from_rotation_arc(Vec3::Y, -dir);
                        let len = co_destruction::props::JET_LEN;
                        tongues.push((hole + dir * len, 0.9, len, up, i * 7 + 9));
                        tongues.push((p.pos + Vec3::Y * p.size.y * 0.9, 0.6, 0.8, Quat::IDENTITY, i * 7 + 3));
                        smoke_from.push(hole + dir * 2.5 + Vec3::Y * 0.8);
                    } else if leak < rt.leak_ents.len() {
                        // Fuel spurting out of the hole, arcing down.
                        let end = hole + dir * 0.6 + Vec3::new(0.0, -hole.y.min(0.9), 0.0);
                        let mid = (hole + end) * 0.5;
                        let d = end - hole;
                        let rot = Quat::from_rotation_arc(Vec3::Y, d.normalize_or_zero());
                        show(&mut q, rt.leak_ents[leak], Some(Transform::from_translation(mid).with_rotation(rot).with_scale(Vec3::new(0.05, d.length(), 0.05))));
                        leak += 1;
                    }
                }
            }
            _ => {}
        }
    }
    for (base, w, h, up, k) in tongues {
        if fl >= half {
            break;
        }
        let flick = 1.0 + 0.28 * (t * 13.0 + k as f32 * 1.9).sin() * (t * 7.7 + k as f32).cos();
        let hh = h * flick;
        let lean = Quat::from_rotation_z(0.15 * (t * 3.1 + k as f32).sin());
        let rot = up * lean;
        show(&mut q, rt.flame_ents[fl], Some(Transform::from_translation(base + rot * Vec3::Y * hh * 0.5).with_rotation(rot).with_scale(Vec3::new(w, hh, w))));
        let hc = hh * 0.6;
        show(&mut q, rt.flame_ents[half + fl], Some(Transform::from_translation(base + rot * Vec3::Y * hc * 0.5).with_rotation(rot).with_scale(Vec3::new(w * 0.55, hc, w * 0.55))));
        fl += 1;
    }
    for k in fl..half {
        show(&mut q, rt.flame_ents[k], None);
        show(&mut q, rt.flame_ents[half + k], None);
    }
    for k in leak..rt.leak_ents.len() {
        show(&mut q, rt.leak_ents[k], None);
    }
    // Smoke from burning props.
    rt.smoke_timer -= dt;
    if fx && rt.smoke_timer <= 0.0 && !smoke_from.is_empty() {
        rt.smoke_timer = 0.2 / smoke_from.len().min(4) as f32;
        let k = ((t * 977.0) as usize) % smoke_from.len();
        let p = smoke_from[k];
        spawn_puff(rt, p, Vec3::new(0.15 * (t * 1.3).sin(), 0.9, 0.1 * (t * 0.7).cos()), 0.45);
    }
    for k in 0..rt.puffs.len() {
        let e = rt.smoke_ents[k];
        let mut tr = None;
        if let Some(pf) = rt.puffs[k].as_mut().filter(|_| fx) {
            pf.age += dt;
            pf.pos += pf.vel * dt;
            pf.vel *= 1.0 - 0.3 * dt;
            pf.vel.y = pf.vel.y.max(0.5);
            if pf.age < pf.life {
                tr = Some(Transform::from_translation(pf.pos).with_scale(Vec3::splat(pf.size * (0.6 + 0.9 * pf.age / pf.life))));
            }
        }
        if tr.is_none() {
            rt.puffs[k] = None;
        }
        show(&mut q, e, tr);
    }
    // Fireballs + their lights.
    for k in 0..rt.fireballs.len() {
        let (m, l) = rt.fireball_ents[k];
        let mut light = (Vec3::new(0.0, -50.0, 0.0), 0.0);
        let mut tr = None;
        if let Some(f) = rt.fireballs[k].as_mut().filter(|_| fx) {
            f.age += dt;
            let u = f.age / 0.6;
            if u < 1.0 {
                let s = f.radius * 0.45 * if u < 0.25 { u / 0.25 } else { 1.0 - (u - 0.25) / 0.75 * 0.7 };
                light = (f.pos + Vec3::Y * 1.2, 4.0e6 * (1.0 - u));
                tr = Some(Transform::from_translation(f.pos + Vec3::Y * (0.4 + u)).with_scale(Vec3::splat(s.max(0.05) * 2.0)));
            }
        }
        if tr.is_none() {
            rt.fireballs[k] = None;
        }
        show(&mut q, m, tr);
        if let Ok((mut lt, mut pl)) = lights.get_mut(l) {
            lt.translation = light.0;
            pl.intensity = light.1;
        }
    }
    // Cook-off sparks.
    for k in 0..rt.sparks.len() {
        let e = rt.spark_ents[k];
        let mut tr = None;
        if let Some(s) = rt.sparks[k].as_mut().filter(|_| fx) {
            s.age += dt;
            if s.age <= 0.15 {
                let pos = s.pos + s.dir * (0.2 + s.age * 18.0);
                tr = Some(Transform::from_translation(pos).with_rotation(Quat::from_rotation_arc(Vec3::Y, s.dir)).with_scale(Vec3::new(0.03, 0.5, 0.03)));
            }
        }
        if tr.is_none() {
            rt.sparks[k] = None;
        }
        show(&mut q, e, tr);
    }
    // Telemetry.
    let st = &rt.sim.stats;
    let props = &rt.sim.props;
    let count = |k: PhysKind| props.iter().filter(|p| p.kind == k).count() as f64;
    let alive = |k: PhysKind| props.iter().filter(|p| p.kind == k && p.solid()).count() as f64;
    tel.set("props_total", props.len() as f64);
    tel.set("props_barrels", count(PhysKind::Barrel));
    tel.set("props_barrels_alive", alive(PhysKind::Barrel));
    tel.set("props_crates_alive", alive(PhysKind::Crate));
    tel.set("props_tanks_alive", alive(PhysKind::Tank));
    tel.set("props_glass_alive", alive(PhysKind::Glass));
    tel.set("props_hits", st.hits as f64);
    tel.set("props_explosions", st.explosions as f64);
    tel.set("props_ignites", st.ignites as f64);
    tel.set("props_leaks", st.leaks as f64);
    tel.set("props_chain_links", st.chain_links as f64);
    tel.set("props_glass_cracks", st.cracks as f64);
    tel.set("props_glass_shatters", st.shatters as f64);
    tel.set("props_crunches", st.crunches as f64);
    tel.set("props_splinters", st.splinters as f64);
    tel.set("props_ammo_spilled", st.ammo_spilled as f64);
    tel.set("props_ammo_picked", st.ammo_picked as f64);
    tel.set("props_cookoffs", st.cookoffs as f64);
    tel.set("props_pushes", st.pushes as f64);
    tel.set("props_burning", rt.sim.burning() as f64);
    tel.set("props_jets", props.iter().filter(|p| p.jet_on && !p.dead).count() as f64);
    tel.set("props_jets_started", st.jets as f64);
    tel.set("props_shards_live", rt.sim.shards.live() as f64);
    tel.set("props_shards_settled", rt.sim.shards.settled() as f64);
    tel.set("props_shards_recycled", rt.sim.shards.recycled as f64);
    tel.set("props_planks_live", rt.sim.planks.live() as f64);
    for (k, v) in &rt.events_out {
        tel.set(&format!("props_{k}"), *v as f64);
    }
    if let Some(i) = rt.kick_barrel {
        let p = &rt.sim.props[i];
        tel.set("props_kick_barrel_x", p.pos.x as f64);
        tel.set("props_kick_barrel_z", p.pos.z as f64);
    }
    tel.set("props_us", (rt.us + t0.elapsed().as_secs_f32() * 1.0e6) as f64);
}
