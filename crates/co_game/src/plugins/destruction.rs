//! DESTRUCTION lane (client side). Wires `co_destruction` to the game:
//! * PostStartup: builds a `DestructionWorld` from `WorldSolids` (destructible:
//!   Wood, Plywood, Drywall, Plaster, Glass, Fabric, Brick, SheetMetal; Concrete
//!   gives chips only).
//! * `CoSet::Destruction`: consumes `Impact` / `Penetration` / external
//!   `Noise{Explosion}` events, steps debris + heat + fire + power, applies each
//!   `Diff` (dead solids `alive=false`, new solids APPENDED to `WorldSolids`,
//!   mesh swap reusing the parent's material handle), emits `Destroyed` /
//!   `Ignited` / `Noise` / `Flash` / `BodyHit` (blast on actors), updates
//!   `WorldLights` + `InteractiveC`, pooled debris / flame / smoke / blast FX.
//! * Test bed (barrels, generator + cables + lamps, wooden shed) ONLY when env
//!   `CO_DESTRUCTION_TESTBED=1`.
//! Telemetry: cells_destroyed, debris_live, burning_cells, powered_lights,
//! destruction_pieces, explosions, destruction_us (CPU time of this lane per frame).
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::{Aabb, BodyPart, EntityId, GameEvent, MaterialId, Ray};
use co_destruction::{default_destructible, DEvent, DestructionWorld, Diff, ExplosiveKind, PowerKind, PowerNode};
use co_world::InteractiveKind;
use std::collections::{HashMap, HashSet};

mod lamps;

pub struct DestructionPlugin;

/// `source` of the Noise events this lane emits (so we never re-blast our own).
pub const SELF_SOURCE: EntityId = EntityId(u32::MAX - 7);
const MAX_FLAMES: usize = 40;
const MAX_FIRE_LIGHTS: usize = 4;
const MAX_SMOKE: usize = 24;
const MAX_BLASTS: usize = 4;

impl Plugin for DestructionPlugin {
    fn build(&self, app: &mut App) {
        // A/B switch for perf measurements: the whole lane off (no systems, no world).
        if std::env::var("CO_DESTRUCTION_OFF").ok().as_deref() == Some("1") {
            return;
        }
        app.init_resource::<Pools>()
            .add_systems(Startup, (setup_assets, spawn_testbed).chain())
            .add_systems(PostStartup, build_world)
            .add_systems(
                Update,
                (register_interactives, simulate, sync_debris, sync_fire, sync_power, telemetry).chain().in_set(CoSet::Destruction),
            );
        lamps::plugin(app);
        if !w6_off("B3") {
            app.add_systems(Update, blast_bits.in_set(CoSet::Destruction).after(simulate));
        }
    }
}

#[derive(Resource)]
pub struct DWorld {
    pub w: DestructionWorld,
    /// piece id -> `WorldSolids` index.
    piece_to_ws: Vec<usize>,
    /// destruction solid id -> render material of the original block.
    parent_mat: HashMap<u32, Handle<StandardMaterial>>,
    /// power / explosive interactive id -> entity.
    nodes: HashMap<u32, Entity>,
    /// Size and material of the level's interactives (F2): `InteractiveC` does not carry them.
    body: HashMap<u32, (Vec3, MaterialId)>,
    node_solid: HashMap<u32, u32>,
    explosive_of: HashMap<u32, usize>,
    registered: HashSet<u32>,
    dead_nodes: HashSet<u32>,
    interactive_dirty: bool,
}

impl DWorld {
    /// Wave 8 (S1): a hand moves the switch of this node; lamps, sirens and lights follow in this frame's `CoSet::Destruction`.
    pub fn throw_switch(&mut self, id: u32, closed: bool) {
        self.w.set_switch(id, closed);
        self.interactive_dirty = true;
    }
}

/// Size of a box of `switches8` in the world's axes.
fn box_size(b: &co_world::maps::switches8::Box8) -> Vec3 {
    let [w, h, d] = b.kind.size();
    if b.out.x.abs() > 0.5 { Vec3::new(d, h, w) } else { Vec3::new(w, h, d) }
}

#[derive(Resource)]
struct DAssets {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cone: Handle<Mesh>,
    mats: HashMap<MaterialId, Handle<StandardMaterial>>,
    charred: Handle<StandardMaterial>,
    flame: Handle<StandardMaterial>,
    flame_core: Handle<StandardMaterial>,
    smoke: Handle<StandardMaterial>,
    blast: Handle<StandardMaterial>,
}

#[derive(Resource, Default)]
struct Pools {
    /// (entity, material, charred, shown) per debris slot.
    debris: Vec<(Entity, MaterialId, bool, bool)>,
    flames: Vec<Entity>,
    fire_lights: Vec<Entity>,
    /// (entity, pos, age, alive)
    smoke: Vec<(Entity, Vec3, f32, bool)>,
    smoke_timer: f32,
    /// (mesh entity, light entity, age, radius, alive)
    blasts: Vec<(Entity, Entity, f32, f32, bool)>,
    pending_blasts: Vec<(Vec3, f32)>,
    lamp_base: HashMap<Entity, f32>,
    /// Lamps that went dark this frame outside the power graph: (place, on, broken).
    light_changes: Vec<(Vec3, bool, bool)>,
    /// B3: blasts of this file's own explosives, sent as `Explosion`.
    blasts_out: Vec<Explosion>,
    /// Loose pieces to throw next frame: (place, direction, material, count, size).
    scatter: Vec<(Vec3, Vec3, MaterialId, u32, f32)>,
    flames_shown: usize,
    frame_us: f32,
    frame_start: Option<std::time::Instant>,
}

#[derive(Component)]
struct DebrisTag;
#[derive(Component)]
struct FxPart;
#[derive(Component)]
struct FxLight;

/// Flat comic colours (same table as WORLD's `material_color`; plugins never import each other).
fn color_of(m: MaterialId) -> Color {
    use MaterialId::*;
    match m {
        Wood | Plywood => Color::srgb(0.72, 0.48, 0.26),
        Drywall | Plaster => Color::srgb(0.92, 0.89, 0.80),
        Brick => Color::srgb(0.70, 0.30, 0.22),
        Concrete | ReinforcedConcrete => Color::srgb(0.66, 0.67, 0.66),
        Steel | SheetMetal => Color::srgb(0.38, 0.45, 0.52),
        Glass => Color::srgba(0.65, 0.85, 0.95, 0.35),
        Sand => Color::srgb(0.90, 0.80, 0.55),
        Dirt => Color::srgb(0.55, 0.47, 0.33),
        Water => Color::srgba(0.20, 0.45, 0.70, 0.7),
        Fabric => Color::srgb(0.75, 0.20, 0.18),
        Rubber => Color::srgb(0.12, 0.12, 0.12),
        Ice => Color::srgb(0.85, 0.95, 1.0),
        _ => Color::srgb(0.8, 0.8, 0.8),
    }
}

fn setup_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    use MaterialId::*;
    let mut table = HashMap::new();
    for m in [Wood, Plywood, Drywall, Plaster, Brick, Concrete, ReinforcedConcrete, Steel, SheetMetal, Glass, Sand, Dirt, Water, Fabric, Rubber, Ice] {
        let c = color_of(m);
        let h = mats.add(StandardMaterial {
            base_color: c,
            perceptual_roughness: 0.9,
            metallic: if matches!(m, Steel | SheetMetal) { 0.6 } else { 0.0 },
            alpha_mode: if c.alpha() < 0.99 { AlphaMode::Blend } else { AlphaMode::Opaque },
            ..default()
        });
        table.insert(m, h);
    }
    let unlit = |mats: &mut Assets<StandardMaterial>, c: Color, blend: bool| {
        mats.add(StandardMaterial { base_color: c, unlit: true, alpha_mode: if blend { AlphaMode::Blend } else { AlphaMode::Opaque }, ..default() })
    };
    commands.insert_resource(DAssets {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        cone: meshes.add(Cone::new(0.5, 1.0)),
        mats: table,
        charred: mats.add(StandardMaterial { base_color: Color::srgb(0.13, 0.11, 0.10), perceptual_roughness: 1.0, ..default() }),
        flame: unlit(&mut mats, Color::srgb(1.0, 0.50, 0.08), false),
        flame_core: unlit(&mut mats, Color::srgb(1.0, 0.86, 0.25), false),
        smoke: unlit(&mut mats, Color::srgba(0.18, 0.17, 0.17, 0.55), true),
        blast: unlit(&mut mats, Color::srgb(1.0, 0.86, 0.30), false),
    });
}

fn mat_for(a: &DAssets, m: MaterialId) -> Handle<StandardMaterial> {
    a.mats.get(&m).cloned().unwrap_or_else(|| a.mats[&MaterialId::Concrete].clone())
}

fn build_world(mut commands: Commands, args: Res<crate::cli::Args>, solids: Res<WorldSolids>, q_mat: Query<&MeshMaterial3d<StandardMaterial>>) {
    // `chunk == u32::MAX` = a PROPS collider (plugins/props.rs simulates it): never cut into cells here.
    let input: Vec<(Aabb, MaterialId, bool)> = solids.solids.iter().map(|s| (s.aabb, s.material, s.alive && s.chunk != u32::MAX && default_destructible(s.material))).collect();
    let t0 = std::time::Instant::now();
    let mut w = DestructionWorld::new(&input);
    // Dead-at-load solids never collide.
    for (i, s) in solids.solids.iter().enumerate() {
        if !s.alive {
            w.pieces[i].alive = false;
        }
    }
    let mut parent_mat = HashMap::new();
    for (i, s) in solids.solids.iter().enumerate() {
        if let Some(h) = s.entity.and_then(|e| q_mat.get(e).ok()) {
            parent_mat.insert(i as u32, h.0.clone());
        }
    }
    info!(
        "destruction: {} solids -> {} cells, {} destructible, built in {:.1} ms",
        input.len(),
        w.cells.len(),
        input.iter().filter(|s| s.2).count(),
        t0.elapsed().as_secs_f32() * 1000.0
    );
    let body = if w6_off("F2") {
        HashMap::new()
    } else {
        co_world::maps::level(args.mission).or_else(|| co_world::maps::level(0)).map(|l| {
            // S1: the boxes of `switches.rs` can be shot like the switches of the level.
            let hung = if w8_off("S1") { vec![] } else { co_world::maps::switches8::boxes(&l) };
            l.interactives.iter().map(|i| (i.id, (i.size, i.material))).chain(hung.iter().map(|b| (b.id, (box_size(b), MaterialId::SheetMetal)))).collect()
        }).unwrap_or_default()
    };
    commands.insert_resource(DWorld {
        body,
        piece_to_ws: (0..input.len()).collect(),
        w,
        parent_mat,
        nodes: HashMap::new(),
        node_solid: HashMap::new(),
        explosive_of: HashMap::new(),
        registered: HashSet::new(),
        dead_nodes: HashSet::new(),
        interactive_dirty: true,
    });
}

/// Power nodes + explosives from `InteractiveC` (WORLD's or the test bed's).
fn register_interactives(
    mut dw: ResMut<DWorld>,
    mut solids: ResMut<WorldSolids>,
    q: Query<(Entity, &InteractiveC, &GlobalTransform), Added<InteractiveC>>,
) {
    for (e, ic, gt) in &q {
        if !dw.registered.insert(ic.id) {
            continue;
        }
        let p = gt.translation();
        // The solid that holds this interactive (smallest live box containing it).
        let mut best: Option<(usize, f32)> = None;
        for (i, s) in solids.solids.iter().enumerate() {
            let grow = Aabb::new(s.aabb.min - Vec3::splat(0.02), s.aabb.max + Vec3::splat(0.02));
            if s.alive && grow.contains(p) {
                let d = s.aabb.max - s.aabb.min;
                let v = d.x * d.y * d.z;
                if best.is_none_or(|(_, bv)| v < bv) {
                    best = Some((i, v));
                }
            }
        }
        let ws_to_solid = |dw: &DWorld, ws: usize| dw.piece_to_ws.iter().position(|&x| x == ws).map(|p| dw.w.pieces[p].solid);
        let aabb = best.map(|(i, _)| solids.solids[i].aabb).unwrap_or(Aabb::from_center_half(p, Vec3::splat(0.25)));
        let solid = best.and_then(|(i, _)| ws_to_solid(&dw, i));
        // F2: a node is as large as it is drawn, and owns only a solid of about its own size. (M10's cable runs through a
        // house: cutting it used to take the house down; M5's bunker lamp sits inside the roof slab.)
        let (aabb, solid) = match dw.body.get(&ic.id) {
            Some((size, _)) => {
                let own = Aabb::from_center_half(p, *size * 0.5);
                let vol = |b: &Aabb| (b.max - b.min).max(Vec3::splat(0.05)).element_product();
                let mine = best.is_some_and(|(_, v)| v <= 4.0 * vol(&own).max(0.05));
                (if mine { aabb } else { own }, solid.filter(|_| mine))
            }
            None => (aabb, solid),
        };
        let pk = match ic.kind {
            InteractiveKind::Generator => Some(PowerKind::Generator),
            InteractiveKind::ElectricCable => Some(PowerKind::Cable),
            InteractiveKind::LightSwitch if super::switches::is_box(ic.id) => Some(PowerKind::Breaker),
            InteractiveKind::LightSwitch => Some(PowerKind::Switch),
            InteractiveKind::Lamp => Some(PowerKind::Lamp),
            InteractiveKind::Alarm => Some(PowerKind::Alarm),
            InteractiveKind::Radio => Some(PowerKind::Other),
            _ => None,
        };
        if let Some(kind) = pk {
            let mut n = PowerNode::new(ic.id, kind, aabb, ic.links.clone());
            n.closed = ic.on || !matches!(kind, PowerKind::Switch | PowerKind::Breaker);
            dw.w.add_power_node(n);
            dw.nodes.insert(ic.id, e);
            if let Some(s) = solid {
                dw.node_solid.insert(ic.id, s);
            }
        }
        let ek = match ic.kind {
            // E2: PROPS (`props.rs`) owns every barrel; only this file's own test bed keeps its one.
            InteractiveKind::ExplosiveBarrel if w6_off("E2") || ic.id == 9001 => Some(ExplosiveKind::Barrel),
            InteractiveKind::GasCanister => Some(ExplosiveKind::GasCanister),
            _ => None,
        };
        if let Some(kind) = ek {
            let s = match solid {
                Some(s) => s,
                None => {
                    // No collider yet: add one so bullets can hit it (appended in lockstep).
                    let half = if kind == ExplosiveKind::Barrel { Vec3::new(0.3, 0.45, 0.3) } else { Vec3::new(0.15, 0.3, 0.15) };
                    let b = Aabb::from_center_half(p, half);
                    let pid = dw.w.add_solid(b, MaterialId::SheetMetal, false);
                    let ws = solids.solids.len();
                    solids.solids.push(Solid { aabb: b, material: MaterialId::SheetMetal, chunk: ws as u32, alive: true, entity: Some(e), surface: co_core::Surface::of(MaterialId::SheetMetal, "") });
                    dw.piece_to_ws.push(ws);
                    dw.w.pieces[pid as usize].solid
                }
            };
            let k = dw.w.add_explosive(s, kind);
            dw.explosive_of.insert(ic.id, k);
            dw.nodes.insert(ic.id, e);
        }
        dw.interactive_dirty = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn simulate(
    mut commands: Commands,
    time: Res<Time>,
    mut dw: ResMut<DWorld>,
    mut solids: ResMut<WorldSolids>,
    mut bus: SimBus,
    assets: Res<DAssets>,
    mut pools: ResMut<Pools>,
    actors: Query<(&Actor, &GlobalTransform, &Health)>,
) {
    let t0 = std::time::Instant::now();
    pools.frame_start = Some(t0);
    let dt = time.delta_secs().min(0.05);
    let mut diffs: Vec<Diff> = Vec::new();
    for ev in bus.read_new() {
        match ev {
            GameEvent::Impact { pos, normal, material, energy_j, .. } => {
                // Body hits arrive as Impact{Flesh|Bone|Kevlar}: not world matter (BALLISTICS-8 N2).
                if matches!(material, MaterialId::Flesh | MaterialId::Bone | MaterialId::Kevlar) {
                    continue;
                }
                diffs.push(dw.w.apply_impact_at(pos, Some(material), energy_j, -normal));
            }
            GameEvent::Penetration { entry, exit, material, energy_left_j, .. } => {
                let dir = (exit - entry).normalize_or_zero();
                diffs.push(dw.w.apply_impact_at(exit, Some(material), energy_left_j * 0.15, dir));
            }
            GameEvent::Noise { pos, loudness, kind: NoiseKind::Explosion, source } if source != SELF_SOURCE && loudness >= 1.4 => {
                // One `Explosion` per blast: whoever made this noise has sent it. (Row off: the old echo, as before.)
                let e = 6.0e5 * loudness;
                diffs.push(if w6_off("B3") { dw.w.apply_explosion(pos, e) } else { dw.w.apply_foreign_explosion(pos, e) });
            }
            _ => {}
        }
    }
    // Cut / wrecked power nodes take their collider with them.
    let newly_dead: Vec<u32> = dw.w.power.nodes.iter().filter(|n| !n.alive).map(|n| n.id).filter(|id| !dw.dead_nodes.contains(id)).collect();
    for id in newly_dead {
        dw.dead_nodes.insert(id);
        if let Some(&s) = dw.node_solid.get(&id) {
            diffs.push(dw.w.destroy_solid(s));
        }
        dw.interactive_dirty = true;
    }
    for (pos, dir, m, n, size) in std::mem::take(&mut pools.scatter) {
        diffs.push(dw.w.scatter(pos, dir, m, n, size));
    }
    diffs.push(dw.w.step(dt));
    for d in diffs {
        apply_diff(&d, &mut commands, &mut dw, &mut solids, &assets, &mut pools, &mut bus, &actors);
    }
    pools.frame_us = t0.elapsed().as_secs_f32() * 1.0e6;
}

#[allow(clippy::too_many_arguments)]
fn apply_diff(
    d: &Diff,
    commands: &mut Commands,
    dw: &mut DWorld,
    solids: &mut WorldSolids,
    assets: &DAssets,
    pools: &mut Pools,
    bus: &mut SimBus,
    actors: &Query<(&Actor, &GlobalTransform, &Health)>,
) {
    if d.is_empty() {
        return;
    }
    dw.interactive_dirty = true;
    for &p in &d.removed_solids {
        let Some(&ws) = dw.piece_to_ws.get(p as usize) else { continue };
        let s = &mut solids.solids[ws];
        s.alive = false;
        if let Some(e) = s.entity.take() {
            // Interactive entities (barrels) keep existing as data; hide their mesh.
            if dw.nodes.values().any(|&n| n == e) {
                commands.entity(e).insert(Visibility::Hidden);
            } else {
                commands.entity(e).despawn();
            }
        }
    }
    if d.first_new_piece as usize != dw.piece_to_ws.len() {
        warn!("destruction: piece index drift ({} vs {})", d.first_new_piece, dw.piece_to_ws.len());
    }
    for &(parent, aabb, m) in &d.new_boxes {
        let mat = dw.parent_mat.get(&parent).cloned().unwrap_or_else(|| mat_for(assets, m));
        let size = aabb.max - aabb.min;
        let e = commands
            .spawn((Mesh3d(assets.cube.clone()), MeshMaterial3d(mat), Transform::from_translation(aabb.center()).with_scale(size), Name::new(format!("{m:?}#frag"))))
            .id();
        let ws = solids.solids.len();
        solids.solids.push(Solid { aabb, material: m, chunk: ws as u32, alive: true, entity: Some(e), surface: co_core::Surface::of(m, "") });
        dw.piece_to_ws.push(ws);
    }
    for db in &d.debris {
        let slot = db.id as usize;
        while pools.debris.len() <= slot {
            let e = commands
                .spawn((Mesh3d(assets.cube.clone()), MeshMaterial3d(mat_for(assets, db.material)), Transform::default(), Visibility::Hidden, DebrisTag, Name::new("Debris")))
                .id();
            pools.debris.push((e, db.material, false, false));
        }
        let entry = &mut pools.debris[slot];
        if entry.1 != db.material || entry.2 != db.charred {
            let h = if db.charred { assets.charred.clone() } else { mat_for(assets, db.material) };
            commands.entity(entry.0).insert(MeshMaterial3d(h));
            entry.1 = db.material;
            entry.2 = db.charred;
        }
        entry.3 = false; // force a transform + visibility refresh in sync_debris
    }
    for ev in &d.events {
        match *ev {
            DEvent::CellsDestroyed { solid, pos, material, count } => {
                bus.emit(GameEvent::Destroyed { chunk: solid, pos, material });
                let (kind, loud) = if material == MaterialId::Glass { (NoiseKind::Glass, 0.5) } else { (NoiseKind::Impact, (0.25 + 0.05 * count as f32).min(0.8)) };
                bus.emit(GameEvent::Noise { pos, loudness: loud, kind, source: SELF_SOURCE });
            }
            DEvent::Collapse { solid, pos, cells } => {
                let m = dw.w.solids.get(solid as usize).map(|s| s.material).unwrap_or(MaterialId::Wood);
                bus.emit(GameEvent::Destroyed { chunk: solid, pos, material: m });
                bus.emit(GameEvent::Noise { pos, loudness: (0.4 + 0.03 * cells as f32).min(1.2), kind: NoiseKind::Impact, source: SELF_SOURCE });
            }
            DEvent::Ignited { pos, material } => bus.emit(GameEvent::Ignited { pos, material }),
            DEvent::Explosion { pos, energy_j, radius } => {
                bus.emit(GameEvent::Noise { pos, loudness: (1.0 + energy_j / 1.0e6).min(3.0), kind: NoiseKind::Explosion, source: SELF_SOURCE });
                bus.emit(GameEvent::Flash { pos, intensity: 1.0 });
                if w6_off("B3") {
                    pools.pending_blasts.push((pos, radius));
                    blast_actors(pos, energy_j, radius, solids, actors, bus);
                } else {
                    // One blast path (ARCH-7): ARMS hurts and throws, FX draws, both from `Explosion`.
                    pools.blasts_out.push(Explosion { pos, radius, energy_j, source: ExplosionSource::Barrel, by: SELF_SOURCE });
                }
            }
            DEvent::Short { pos, .. } => {
                bus.emit(GameEvent::Flash { pos, intensity: 0.35 });
                bus.emit(GameEvent::Noise { pos, loudness: 0.4, kind: NoiseKind::Impact, source: SELF_SOURCE });
            }
            DEvent::Punctured { pos } => bus.emit(GameEvent::Noise { pos, loudness: 0.3, kind: NoiseKind::Impact, source: SELF_SOURCE }),
            DEvent::Power { .. } | DEvent::BurntOut { .. } => {}
        }
    }
}

/// B3: every blast tears stones, earth or boards out of the floor under it. They fly, bounce and stay.
fn blast_bits(mut pools: ResMut<Pools>, mut ev: EventBus<Explosion>, solids: Res<WorldSolids>, mut tel: ResMut<Telemetry>) {
    for e in std::mem::take(&mut pools.blasts_out) {
        ev.emit(e);
    }
    for e in ev.read_new() {
        let down = Ray::new(e.pos + Vec3::Y * 0.3, Vec3::NEG_Y);
        let floor = solids.raycast(&down, 2.8).map(|(i, h)| (solids.solids[i].material, h.t_enter)).or_else(|| solids.ground_ray(&down, 2.8).map(|(m, h)| (m, h.t_enter)));
        // In the air (a round against a tower) or over water nothing is torn out.
        let Some((m, t)) = floor.filter(|f| f.0 != MaterialId::Water) else { continue };
        let n = (4.0 + (e.energy_j / 2.0e5).sqrt() * 3.0).clamp(5.0, 16.0) as u32;
        let at = e.pos + Vec3::Y * (0.3 - t + 0.12);
        // Two sprays: high and flat. A piece is 8 to 16 cm.
        pools.scatter.push((at, Vec3::Y * 3.4, m, n / 2, 0.16));
        pools.scatter.push((at, Vec3::new(0.0, 1.8, 0.0), m, n - n / 2, 0.10));
        tel.add("blast_bits", n as f64);
    }
}

/// Blast on actors (same convention as COMBAT's frag: `BodyHit` on the abdomen,
/// blocked by cover). `dir` + `energy_j` let MOTION push ragdolls.
fn blast_actors(pos: Vec3, energy_j: f32, radius: f32, solids: &WorldSolids, actors: &Query<(&Actor, &GlobalTransform, &Health)>, bus: &mut SimBus) {
    let lethal = (radius * 0.6).max(3.0);
    for (a, gt, hp) in actors.iter() {
        if !hp.alive {
            continue;
        }
        let chest = gt.translation() + Vec3::Y * 1.2;
        let d = chest.distance(pos);
        if d > radius {
            continue;
        }
        let dir = (chest - pos).normalize_or_zero();
        if solids.raycast(&Ray::new(pos + Vec3::Y * 0.2, dir), d - 0.3).is_some() {
            continue;
        }
        if d < lethal {
            let k = (1.0 - d / lethal).powi(2);
            let dmg = 160.0 * k * (energy_j / 1.6e6).sqrt();
            bus.emit(GameEvent::BodyHit { victim: a.id, shooter: SELF_SOURCE, part: BodyPart::Abdomen, pos: chest, dir, damage: dmg, energy_j: energy_j * 0.002 * k, projectile: None });
        } else {
            bus.emit(GameEvent::NearMiss { victim: a.id, shooter: SELF_SOURCE, distance: d - lethal, pos });
        }
    }
}

fn sync_debris(dw: Res<DWorld>, mut pools: ResMut<Pools>, mut q: Query<(&mut Transform, &mut Visibility), With<DebrisTag>>) {
    let n = pools.debris.len().min(dw.w.debris.len());
    for i in 0..n {
        let d = &dw.w.debris[i];
        let (e, _, _, shown) = pools.debris[i];
        let Ok((mut t, mut v)) = q.get_mut(e) else { continue };
        if d.alive {
            if !d.sleeping || !shown {
                *t = Transform { translation: d.pos, rotation: d.rot, scale: d.half * 2.0 };
            }
            if !shown {
                *v = Visibility::Inherited;
                pools.debris[i].3 = true;
            }
        } else if shown {
            *v = Visibility::Hidden;
            pools.debris[i].3 = false;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_fire(
    mut commands: Commands,
    time: Res<Time>,
    dw: Res<DWorld>,
    assets: Res<DAssets>,
    mut pools: ResMut<Pools>,
    mut parts: Query<(&mut Transform, &mut Visibility), (With<FxPart>, Without<FxLight>)>,
    mut lights: Query<(&mut Transform, &mut PointLight), (With<FxLight>, Without<FxPart>)>,
) {
    let t = time.elapsed_secs();
    let dt = time.delta_secs().min(0.05);
    // Lazily create pools on first fire / blast.
    let fire = dw.w.stats.burning > 0;
    if (fire || !pools.pending_blasts.is_empty()) && pools.flames.is_empty() {
        for k in 0..MAX_FLAMES {
            let m = if k % 3 == 2 { assets.flame_core.clone() } else { assets.flame.clone() };
            let e = commands.spawn((Mesh3d(assets.cone.clone()), MeshMaterial3d(m), Transform::default(), Visibility::Hidden, FxPart, Name::new("Flame"))).id();
            pools.flames.push(e);
        }
        for _ in 0..MAX_SMOKE {
            let e = commands.spawn((Mesh3d(assets.sphere.clone()), MeshMaterial3d(assets.smoke.clone()), Transform::default(), Visibility::Hidden, FxPart, Name::new("Smoke"))).id();
            pools.smoke.push((e, Vec3::ZERO, 0.0, false));
        }
        for _ in 0..MAX_FIRE_LIGHTS {
            let e = commands
                .spawn((PointLight { intensity: 0.0, range: 9.0, color: Color::srgb(1.0, 0.55, 0.2), shadows_enabled: false, ..default() }, Transform::default(), FxLight, Name::new("FireLight")))
                .id();
            pools.fire_lights.push(e);
        }
        for _ in 0..MAX_BLASTS {
            let m = commands.spawn((Mesh3d(assets.sphere.clone()), MeshMaterial3d(assets.blast.clone()), Transform::default(), Visibility::Hidden, FxPart, Name::new("Blast"))).id();
            let l = commands
                .spawn((PointLight { intensity: 0.0, range: 25.0, color: Color::srgb(1.0, 0.8, 0.45), shadows_enabled: false, ..default() }, Transform::default(), FxLight, Name::new("BlastLight")))
                .id();
            pools.blasts.push((m, l, 0.0, 0.0, false));
        }
        return; // entities exist from next frame
    }
    if pools.flames.is_empty() {
        return;
    }
    // Flames on burning cells (+ a few lights spread over the fire).
    let mut shown = 0;
    let mut light_pos: Vec<Vec3> = Vec::new();
    if fire {
        for (ci, c) in dw.w.cells.iter().enumerate() {
            if !c.burning || shown >= MAX_FLAMES {
                continue;
            }
            let size = c.aabb.max - c.aabb.min;
            // Tongue of flame: a cone licking up from the cell's face, flickering + leaning.
            let flick = 1.0 + 0.3 * (t * 11.0 + ci as f32 * 1.7).sin() * (t * 7.3 + ci as f32).cos();
            let h = (0.55 + 0.35 * size.y.min(0.5)) * flick;
            let w = size.x.max(size.z).clamp(0.25, 0.6) * 0.8;
            let pos = Vec3::new(c.aabb.center().x, c.aabb.center().y.max(c.aabb.max.y - 0.25) + h * 0.5, c.aabb.center().z);
            let lean = Quat::from_rotation_z(0.15 * (t * 3.1 + ci as f32).sin()) * Quat::from_rotation_x(0.12 * (t * 2.3 + ci as f32 * 0.7).cos());
            if let Ok((mut tr, mut v)) = parts.get_mut(pools.flames[shown]) {
                *tr = Transform::from_translation(pos).with_rotation(lean).with_scale(Vec3::new(w, h, w));
                *v = Visibility::Inherited;
            }
            shown += 1;
            if light_pos.len() < MAX_FIRE_LIGHTS && light_pos.iter().all(|p| p.distance(pos) > 2.5) {
                light_pos.push(pos);
            }
        }
    }
    for k in shown..pools.flames_shown.max(shown) {
        if let Ok((_, mut v)) = parts.get_mut(pools.flames[k]) {
            *v = Visibility::Hidden;
        }
    }
    pools.flames_shown = shown;
    for (k, &e) in pools.fire_lights.iter().enumerate() {
        if let Ok((mut tr, mut l)) = lights.get_mut(e) {
            match light_pos.get(k) {
                Some(p) => {
                    tr.translation = *p + Vec3::Y * 0.6;
                    l.intensity = 90_000.0 * (1.0 + 0.2 * (t * 17.0 + k as f32).sin());
                }
                None => l.intensity = 0.0,
            }
        }
    }
    // Smoke: rising, growing puffs fed from random flames.
    pools.smoke_timer -= dt;
    let mut spawn_at = if shown > 0 && pools.smoke_timer <= 0.0 {
        pools.smoke_timer = 0.12;
        let k = ((t * 977.0) as usize) % shown;
        parts.get(pools.flames[k]).ok().map(|(tr, _)| tr.translation)
    } else {
        None
    };
    for s in pools.smoke.iter_mut() {
        if !s.3 {
            if let Some(p) = spawn_at.take() {
                *s = (s.0, p + Vec3::Y * 0.3, 0.0, true);
            } else {
                continue;
            }
        }
        s.2 += dt;
        s.1 += Vec3::new(0.15, 0.9, 0.05) * dt;
        let alive = s.2 < 3.0;
        if let Ok((mut tr, mut v)) = parts.get_mut(s.0) {
            *tr = Transform::from_translation(s.1).with_scale(Vec3::splat(0.3 + 0.45 * s.2));
            *v = if alive { Visibility::Inherited } else { Visibility::Hidden };
        }
        s.3 = alive;
    }
    // Blasts: fireball grows fast then collapses, light decays.
    let pending = std::mem::take(&mut pools.pending_blasts);
    for (pos, radius) in pending {
        if let Some(b) = pools.blasts.iter_mut().find(|b| !b.4).or(None) {
            *b = (b.0, b.1, 0.0, radius, true);
            if let Ok((mut tr, _)) = parts.get_mut(b.0) {
                tr.translation = pos + Vec3::Y * 0.5;
            }
            if let Ok((mut tr, _)) = lights.get_mut(b.1) {
                tr.translation = pos + Vec3::Y * 1.0;
            }
        }
    }
    for b in pools.blasts.iter_mut().filter(|b| b.4) {
        b.2 += dt;
        let k = b.2 / 0.55;
        let alive = k < 1.0;
        let s = b.3 * 0.4 * if k < 0.35 { k / 0.35 } else { (1.0 - k).max(0.0) / 0.65 };
        if let Ok((mut tr, mut v)) = parts.get_mut(b.0) {
            tr.scale = Vec3::splat(s.max(0.01) * 2.0);
            *v = if alive { Visibility::Inherited } else { Visibility::Hidden };
        }
        if let Ok((_, mut l)) = lights.get_mut(b.1) {
            l.intensity = if alive { 3.0e6 * (1.0 - k) } else { 0.0 };
        }
        b.4 = alive;
    }
}

/// Power -> `InteractiveC.on/hp`, `WorldLights.on` and the matching Bevy lights.
#[allow(clippy::type_complexity)]
fn sync_power(
    mut dw: ResMut<DWorld>,
    mut pools: ResMut<Pools>,
    mut wl: ResMut<WorldLights>,
    mut ics: Query<&mut InteractiveC>,
    mut points: Query<(Entity, &GlobalTransform, &mut PointLight), Without<FxLight>>,
    mut spots: Query<(Entity, &GlobalTransform, &mut SpotLight), Without<FxLight>>,
) {
    if !dw.interactive_dirty {
        return;
    }
    dw.interactive_dirty = false;
    for (&id, &e) in dw.nodes.iter() {
        let Ok(mut ic) = ics.get_mut(e) else { continue };
        if let Some(n) = dw.w.power.get(id) {
            let on = if matches!(n.kind, PowerKind::Switch | PowerKind::Breaker) { n.closed && n.alive } else { n.powered };
            if ic.on != on {
                ic.on = on;
            }
            ic.hp = n.hp.max(0.0);
        } else if let Some(&k) = dw.explosive_of.get(&id) {
            let x = &dw.w.explosives[k];
            ic.on = !x.exploded;
            ic.hp = x.hp.max(0.0);
        }
    }
    let mut changed = std::mem::take(&mut pools.light_changes);
    for l in wl.lights.iter_mut() {
        if let Some(id) = l.powered_by {
            if let Some(n) = dw.w.power.get(id) {
                l.broken = !n.alive;
                // A node cut this frame is still `powered` until the next step.
                let on = n.powered && n.alive;
                if l.on != on {
                    l.on = on;
                    changed.push((l.pos, on, l.broken));
                }
            }
        }
    }
    for (pos, on, broken) in changed {
        for (e, gt, mut pl) in points.iter_mut() {
            if gt.translation().distance(pos) < 0.35 {
                let base = *pools.lamp_base.entry(e).or_insert(pl.intensity);
                pl.intensity = if on { base } else { 0.0 };
                pl.shadows_enabled &= !broken;
            }
        }
        for (e, gt, mut sl) in spots.iter_mut() {
            if gt.translation().distance(pos) < 0.35 {
                let base = *pools.lamp_base.entry(e).or_insert(sl.intensity);
                sl.intensity = if on { base } else { 0.0 };
                sl.shadows_enabled &= !broken;
            }
        }
    }
}

fn telemetry(dw: Res<DWorld>, pools: Res<Pools>, wl: Res<WorldLights>, mut tel: ResMut<Telemetry>) {
    tel.set("cells_destroyed", dw.w.stats.cells_destroyed as f64);
    tel.set("cells_collapsed", dw.w.stats.cells_collapsed as f64);
    tel.set("debris_live", dw.w.debris_live() as f64);
    tel.set("burning_cells", dw.w.stats.burning as f64);
    tel.set("powered_lights", wl.lights.iter().filter(|l| l.on).count() as f64);
    tel.set("explosions", dw.w.stats.explosions as f64);
    tel.set("destruction_pieces", dw.w.pieces.iter().filter(|p| p.alive).count() as f64);
    tel.set("destruction_sim_us", pools.frame_us as f64);
    // Whole lane chain (simulate -> debris -> fire -> power -> here), CPU microseconds.
    tel.set("destruction_us", pools.frame_start.map_or(0.0, |t| t.elapsed().as_secs_f64() * 1.0e6));
}

// ---------------------------------------------------------------------------
// Test bed (env CO_DESTRUCTION_TESTBED=1): in front of the Proving Ground
// spawn (player at (0,0,22) facing -Z). Barrel 6 m ahead, gas canister, a
// wooden shed with a fabric curtain, a generator feeding two cables -> two
// lamps on posts. Cable A runs past the barrel: the blast cuts it (lamp A
// dark), lamp B stays lit, the shed catches fire.
// ---------------------------------------------------------------------------
fn spawn_testbed(mut commands: Commands, assets: Res<DAssets>, mut solids: ResMut<WorldSolids>, mut wl: ResMut<WorldLights>) {
    if std::env::var("CO_DESTRUCTION_TESTBED").ok().as_deref() != Some("1") {
        return;
    }
    let block = |commands: &mut Commands, solids: &mut WorldSolids, c: Vec3, size: Vec3, m: MaterialId, extra: Option<InteractiveC>| {
        let mut ec = commands.spawn((Mesh3d(assets.cube.clone()), MeshMaterial3d(mat_for(&assets, m)), Transform::from_translation(c).with_scale(size), Name::new(format!("Testbed{m:?}"))));
        if let Some(ic) = extra {
            ec.insert((Name::new(format!("{:?}#{}", ic.kind, ic.id)), ic));
        }
        let e = ec.id();
        let idx = solids.solids.len() as u32;
        solids.solids.push(Solid { aabb: Aabb::from_center_half(c, size * 0.5), material: m, chunk: idx, alive: true, entity: Some(e), surface: co_core::Surface::of(m, "") });
    };
    let ic = |id: u32, kind: InteractiveKind, links: Vec<u32>| Some(InteractiveC { id, kind, on: true, hp: 100.0, links });
    use MaterialId::*;
    let s = &mut *solids;
    let c = &mut commands;
    // Explosives.
    // Barrel on a wooden crate (0.7 m) so a level shot finds it.
    block(c, s, Vec3::new(0.0, 0.35, 16.0), Vec3::new(0.8, 0.7, 0.8), Wood, None);
    block(c, s, Vec3::new(0.0, 1.15, 16.0), Vec3::new(0.6, 0.9, 0.6), SheetMetal, ic(9001, InteractiveKind::ExplosiveBarrel, vec![]));
    block(c, s, Vec3::new(1.1, 0.3, 15.4), Vec3::new(0.3, 0.6, 0.3), SheetMetal, ic(9002, InteractiveKind::GasCanister, vec![]));
    // Wooden shed x 1.6..4.6, z 13..16, walls 0.1 thick, roof on top, fabric curtain inside.
    let (x0, x1, z0, z1, h) = (1.6f32, 4.6f32, 13.0f32, 16.0f32, 2.4f32);
    block(c, s, Vec3::new((x0 + x1) * 0.5, h * 0.5, z1 - 0.05), Vec3::new(x1 - x0, h, 0.1), Wood, None);
    block(c, s, Vec3::new((x0 + x1) * 0.5, h * 0.5, z0 + 0.05), Vec3::new(x1 - x0, h, 0.1), Wood, None);
    block(c, s, Vec3::new(x0 + 0.05, h * 0.5, (z0 + z1) * 0.5), Vec3::new(0.1, h, z1 - z0 - 0.2), Wood, None);
    block(c, s, Vec3::new(x1 - 0.05, h * 0.5, (z0 + z1) * 0.5), Vec3::new(0.1, h, z1 - z0 - 0.2), Wood, None);
    block(c, s, Vec3::new((x0 + x1) * 0.5, h + 0.05, (z0 + z1) * 0.5), Vec3::new(x1 - x0 + 0.2, 0.1, z1 - z0 + 0.2), Wood, None);
    block(c, s, Vec3::new(2.6, 0.9, 14.5), Vec3::new(1.2, 1.8, 0.05), Fabric, None);
    // Generator + cables + lamp posts.
    block(c, s, Vec3::new(-3.6, 0.4, 15.0), Vec3::new(1.0, 0.8, 0.6), Steel, ic(9010, InteractiveKind::Generator, vec![9011, 9013]));
    block(c, s, Vec3::new(-1.85, 1.0, 15.0), Vec3::new(2.5, 0.06, 0.06), Rubber, ic(9011, InteractiveKind::ElectricCable, vec![9012]));
    block(c, s, Vec3::new(-0.6, 1.0, 13.0), Vec3::new(0.06, 0.06, 3.94), Rubber, ic(9012, InteractiveKind::ElectricCable, vec![9020]));
    block(c, s, Vec3::new(-0.6, 1.5, 10.9), Vec3::new(0.15, 3.0, 0.15), Wood, None);
    block(c, s, Vec3::new(-0.6, 3.1, 10.9), Vec3::new(0.3, 0.2, 0.3), Glass, ic(9020, InteractiveKind::Lamp, vec![]));
    block(c, s, Vec3::new(-5.35, 1.0, 15.0), Vec3::new(2.5, 0.06, 0.06), Rubber, ic(9013, InteractiveKind::ElectricCable, vec![9021]));
    block(c, s, Vec3::new(-6.7, 1.5, 15.0), Vec3::new(0.15, 3.0, 0.15), Wood, None);
    block(c, s, Vec3::new(-6.7, 3.1, 15.0), Vec3::new(0.3, 0.2, 0.3), Glass, ic(9021, InteractiveKind::Lamp, vec![]));
    for (id, p) in [(9020u32, Vec3::new(-0.6, 2.85, 10.9)), (9021, Vec3::new(-6.7, 2.85, 15.0))] {
        commands.spawn((PointLight { intensity: 150_000.0, range: 14.0, color: Color::srgb(1.0, 0.85, 0.55), shadows_enabled: false, ..default() }, Transform::from_translation(p), Name::new(format!("TestbedLamp#{id}"))));
        wl.lights.push(WorldLight::new(p, 1.0, 14.0, Some(id)));
    }
    info!("destruction: test bed spawned ({} solids total)", solids.solids.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever sets off a charge sends one `Explosion` and one `Noise`. This lane used to answer with a second `Explosion` at the
    /// same point: two shocks for camera, page, stun and drums. Runs the real systems.
    #[test]
    fn one_blast_is_one_explosion() {
        if w6_off("B3") {
            println!("SKIPPED: row B3 is off, run with CO_W6_ON=B3");
            return;
        }
        let mut w = World::new();
        let wall = Aabb::new(Vec3::new(1.0, 0.0, -2.0), Vec3::new(1.2, 2.4, 2.0));
        let mut dw = DestructionWorld::new(&[(wall, MaterialId::Drywall, true)]);
        dw.step(0.016);
        w.insert_resource(DWorld { w: dw, piece_to_ws: vec![0], parent_mat: default(), nodes: default(), body: default(), node_solid: default(), explosive_of: default(), registered: default(), dead_nodes: default(), interactive_dirty: false });
        let mut solids = WorldSolids::default();
        solids.solids.push(Solid { aabb: wall, material: MaterialId::Drywall, chunk: 0, alive: true, entity: None, surface: co_core::Surface::of(MaterialId::Drywall, "") });
        w.insert_resource(solids);
        w.insert_resource(DAssets { cube: default(), sphere: default(), cone: default(), mats: [(MaterialId::Concrete, default())].into_iter().collect(), charred: default(), flame: default(), flame_core: default(), smoke: default(), blast: default() });
        w.init_resource::<Pools>();
        w.init_resource::<Time>();
        w.init_resource::<Telemetry>();
        w.init_resource::<Events<SimEvent>>();
        w.init_resource::<Events<Explosion>>();
        w.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
        let (pos, by) = (Vec3::new(0.0, 0.05, 0.0), EntityId(1));
        w.send_event(Explosion { pos, radius: 8.0, energy_j: 1.9e5, source: ExplosionSource::Grenade, by });
        w.send_event(SimEvent(GameEvent::Noise { pos, loudness: 1.5, kind: NoiseKind::Explosion, source: by }));
        let mut frame = Schedule::default();
        frame.add_systems((simulate, blast_bits).chain());
        (0..4).for_each(|_| frame.run(&mut w));
        assert!(w.resource::<DWorld>().w.stats.cells_destroyed > 0, "the wall still answers the blast");
        assert_eq!(w.resource_mut::<Events<Explosion>>().drain().count(), 1);
        let bangs = w.resource_mut::<Events<SimEvent>>().drain().filter(|e| matches!(e.0, GameEvent::Noise { kind: NoiseKind::Explosion, .. })).count();
        assert_eq!(bangs, 1, "and it is heard once");
    }
}

/// Power only, for the tests of `switches.rs`: the real graph, the real `sync_power`, nothing to break.
#[cfg(test)]
pub(super) fn power_bench(w: &mut World, s: &mut Schedule, nodes: Vec<(Entity, PowerNode)>) {
    let mut d = DWorld { w: DestructionWorld::new(&[]), piece_to_ws: vec![], parent_mat: HashMap::new(), nodes: HashMap::new(), body: HashMap::new(), node_solid: HashMap::new(), explosive_of: HashMap::new(), registered: HashSet::new(), dead_nodes: HashSet::new(), interactive_dirty: true };
    for (e, n) in nodes {
        d.nodes.insert(n.id, e);
        d.w.add_power_node(n);
    }
    w.insert_resource(d);
    w.init_resource::<Pools>();
    s.add_systems((|mut d: ResMut<DWorld>| { d.w.step(0.016); }, sync_power).chain().in_set(CoSet::Destruction));
}
