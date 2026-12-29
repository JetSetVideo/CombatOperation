//! GEAR lane (3D artist, weapons). Real weapon models in the actors' hands,
//! holster / sling / belt carry spots, the holster -> draw switch motion,
//! dropped weapons on death, and `WeaponGrip` for MOTION's two-hand arm IK.
//!
//! * Models: `co_body::gear::gun_spec` (pure, tested) builds every co_combat
//!   catalogue entry from boxes / cylinders / balls in 3 flat material groups
//!   (blued metal, era furniture = wood / polymer / olive / steel, bright accents).
//!   Meshes are merged once at Startup (`GearAssets`), never per frame.
//! * `CoSet::Movement`: `attach_gear` gives every `Actor` its items + `WeaponGrip`;
//!   `write_grips` fills `WeaponGrip` (held, two_handed, length, grip distances, name).
//! * `CoSet::Rig`: `place_gear` puts the held weapon's grip in the right palm
//!   (`PoseC` WristR -> FingerTipR), bore along the aim (`AimState` yaw/pitch, the
//!   player's converges on `target_point`), blends hands <-> carry spot during a
//!   switch (`LoadoutView.switch_phase/progress`), parks the other slots on the body
//!   (pistol right hip, long guns across the back, grenade on the belt) and drops
//!   the weapon when the actor dies (`DropBody`: fall, bounce, rest on its side).
//!   It also writes `WeaponGrip.muzzle_world` (readers in later sets see this frame).
//! * Bots: weapon from `co_ai::behaviour::bot_weapon(Actor.id - 100)` (same rule
//!   bots.rs uses), caliber -> era catalogue model. Default: assault rifle.
//! * Telemetry: `gear_us`, `gear_items`, `gear_held`, `gear_dropped`,
//!   `gear_player_model`, `gear_foregrip_gap_cm` (left wrist -> foregrip, for MOTION2).
use crate::state::*;
use bevy::prelude::*;
use co_body::gear::{self as cg, CarryPolicy, CarrySpot, DropBody, GunFamily, GunSpec, PartMat, Shape};
use co_body::{hitboxes_into, pose_is_valid, rest_pose, Archetype, BodyDims, BodyFrame, Girth, Joint, Pose, Proportions};
use co_combat as cc;
use std::collections::HashMap;

/// Wave 6: rank blocks on the upper arms (row D3).
mod rank;
/// Wave 6: the agent's knife in hand and on the belt (row E1).
pub mod knife;
/// Wave 6: guns as targets and guns on the floor (row E3).
pub mod ground;
/// Wave 6: the syringe that stays in a man (row E6).
mod dart;
/// Wave 6: small things in the hands of idle men (row H1).
pub mod hold;
/// Wave 8: drawn guns with moving parts (rows G1, F3).
pub mod work;
/// Gate 8.2: what a man wears catches up with him when he has moved.
pub mod keep;

pub struct GearPlugin;

impl Plugin for GearPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((rank::plugin, knife::plugin, ground::plugin, dart::plugin, hold::plugin, keep::plugin))
            .insert_resource(GearActive)
            .init_resource::<GearCost>()
            .add_systems(Startup, init_gear_assets)
            .add_systems(PostStartup, gun_rack)
            .add_systems(Update, (attach_gear, refit_gear, write_grips).chain().in_set(CoSet::Movement))
            .init_resource::<MagDrops>()
            .add_systems(Update, (place_gear, work::hang, work::work_guns, barrel_glow, mag_drops).chain().in_set(CoSet::Rig));
    }
}

/// Microseconds spent in GEAR systems this frame (published by `place_gear`).
#[derive(Resource, Default)]
struct GearCost {
    us: f64,
}

#[allow(dead_code)]
pub struct GunModel {
    pub id: &'static str,
    pub spec: GunSpec,
    /// Merged mesh per material group (Metal, Furniture, Accent); None = no part.
    pub meshes: [Option<Handle<Mesh>>; 3],
    /// Index into `FURNITURE` (which furniture child shows the furniture mesh).
    pub furn: usize,
    /// CHAR5 (B4): barrel/suppressor glow sleeve (weapon-local), None = nothing glows (grenades, crossbow).
    pub glow: Option<Handle<Mesh>>,
    /// CHAR5 (B3): dropped magazine mesh centred on its own centroid + that centroid (weapon-local) + half thickness.
    pub mag: Option<(Handle<Mesh>, Vec3, f32)>,
    /// CHAR5 (B3): metal group without the magazine (shown while MOTION6 reports the magazine out).
    pub metal_nomag: Option<Handle<Mesh>>,
    /// Wave 8 (G1): drawn meshes by look, the agent's clean gun last. Empty = row off.
    looks: Vec<work::LookMeshes>,
    /// Pump or turn-bolt a hand works: part, the hand's place on it, its way.
    hand: Option<(co_body::guns8::Moving, Vec3, co_body::guns8::Travel)>,
    /// Seconds from shot to shot; no calibre, so no `ShotFired`.
    cycle_s: f32,
    silent: bool,
}

/// Furniture kinds, one child entity each per item (RENDER swaps every
/// StandardMaterial for its cel material on `Added`, so items never change
/// materials: they only swap meshes and toggle visibility).
const FURNITURE: [cg::Furniture; 4] = [cg::Furniture::Wood, cg::Furniture::Polymer, cg::Furniture::Olive, cg::Furniture::Steel];
/// Children per item: metal, accent, then one per furniture kind.
const N_PARTS: usize = 2 + FURNITURE.len();

#[derive(Resource)]
pub struct GearAssets {
    pub models: Vec<GunModel>,
    by_id: HashMap<&'static str, usize>,
    by_name: HashMap<String, usize>,
    names: Vec<&'static str>,
    metal: Handle<StandardMaterial>,
    accent: Handle<StandardMaterial>,
    furn: [Handle<StandardMaterial>; 4],
    empty: Handle<Mesh>,
    /// Sling strap: unit cube stretched per segment + webbing material.
    strap_mesh: Handle<Mesh>,
    strap_mat: Handle<StandardMaterial>,
    /// Wave 8 (G1): one material for all guns, the colours sit in the vertices.
    paint: Handle<StandardMaterial>,
}

/// Strap segments of the slung long gun (front swivel -> left shoulder -> across the chest -> right hip -> butt).
pub const STRAP_SEGS: usize = 5;
/// Drawn deltoid ball radius (rig.rs: 0.07 x s x limb girth) + a little cloth.
const DELTOID_R: f32 = 0.078;

#[derive(Component)]
pub struct StrapPiece;

impl GearAssets {
    fn id(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }
    /// Display name OR id (AI2 seeds bots' `WeaponGrip.name` with the display name).
    fn lookup(&self, s: &str) -> Option<usize> {
        self.by_name.get(s).or_else(|| self.by_id.get(s)).copied()
    }
}

/// Per-actor gear state (GEAR-owned).
#[derive(Component)]
pub struct Gear {
    /// Item drawn in the hands (or falling / lying on the ground after death).
    pub hand: Entity,
    /// One item per loadout slot, parked at its carry spot when not in the hands.
    pub carried: Vec<Entity>,
    /// Model index per loadout slot.
    pub loadout: Vec<usize>,
    pub spots: Vec<CarrySpot>,
    /// Model currently in the hands.
    pub current: usize,
    pub rest: Pose,
    pub s: f32,
    pub hip_half: f32,
    pub chest_depth: f32,
    pub belly_depth: f32,
    pub drop: Option<DropBody>,
    pub props: Proportions,
    /// Strap segment entities (player only; empty for bots).
    pub strap: Vec<Entity>,
    /// Loadout slots of the last / previous long gun held: the one shown on the back.
    pub last_long: Option<usize>,
    pub prev_long: Option<usize>,
    /// G1: what the body shows besides the hands' weapon (player: from the mission; bots: military,
    /// they carry only their held weapon anyway).
    pub policy: CarryPolicy,
}

#[derive(Component)]
pub struct GearItem {
    pub parts: [Entity; N_PARTS],
    pub model: usize,
    /// CHAR5 (B4): glow sleeve child + its own unlit material (per item, so each gun glows on its own heat).
    pub glow: Entity,
    pub glow_mat: Handle<StandardMaterial>,
    /// Model whose glow mesh the sleeve shows, and the last heat step written to the material (u8::MAX = none).
    pub glow_model: usize,
    pub glow_step: u8,
    /// CHAR5 (B3): the metal child currently shows the magazine-less mesh.
    pub mag_hidden: bool,
    /// Wave 8 (G1): index into `GunModel::looks`, how it is drawn, what its parts do, rounds seen last.
    look: usize,
    draw: work::Draw,
    work: co_body::guns8::Work,
    ammo: u32,
}

/// CHAR5: barrel glow sleeve child of a `GearItem`.
#[derive(Component)]
pub struct GlowMesh;

/// CHAR5 (B3): a magazine that left the gun on a reload; falls and stays (oldest removed past `MAG_KEEP`).
#[derive(Component)]
pub struct DroppedMag;

/// Dropped magazines kept on the ground at once.
const MAG_KEEP: usize = 30;

#[derive(Resource, Default)]
struct MagDrops {
    /// (entity, body, half thickness)
    list: Vec<(Entity, DropBody, f32)>,
    /// Scheduled drop: (time to release, model index).
    pending: Option<(f32, usize)>,
    /// No new drop before this time (one per reload).
    next_ok: f32,
    total: u32,
}

#[derive(Component)]
pub struct GearMesh;

/// Actor seeded as unarmed (civilian): GEAR leaves it alone.
#[derive(Component)]
pub struct Unarmed;

// --- assets --------------------------------------------------------------------------

fn part_mesh(p: &cg::GunPart) -> Mesh {
    match p.shape {
        Shape::Box => Mesh::from(Cuboid::new(1.0, 1.0, 1.0)).transformed_by(Transform { translation: p.center, rotation: p.rot, scale: p.size }),
        Shape::Cyl => Mesh::from(Cylinder::new(0.5, 1.0).mesh().resolution(12)).transformed_by(Transform {
            translation: p.center,
            rotation: p.rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            scale: Vec3::new(p.size.x, p.size.z, p.size.y),
        }),
        Shape::Ball => Sphere::new(0.5).mesh().uv(12, 8).transformed_by(Transform { translation: p.center, rotation: p.rot, scale: p.size }),
    }
}

fn merge_parts(parts: &[cg::GunPart]) -> Option<Mesh> {
    let mut it = parts.iter().map(part_mesh);
    let mut m = it.next()?;
    for p in it {
        let _ = m.merge(&p);
    }
    Some(m)
}

fn group_mesh(spec: &GunSpec, mat: PartMat) -> Option<Mesh> {
    let mut it = spec.parts.iter().filter(|p| p.mat == mat).map(part_mesh);
    let mut m = it.next()?;
    for p in it {
        let _ = m.merge(&p);
    }
    Some(m)
}

fn flat(mats: &mut Assets<StandardMaterial>, rgb: [f32; 3], rough: f32) -> Handle<StandardMaterial> {
    mats.add(StandardMaterial { base_color: Color::srgb(rgb[0], rgb[1], rgb[2]), perceptual_roughness: rough, reflectance: 0.3, ..default() })
}

/// Model family for a catalogue entry (by id, else by class).
pub fn family_of(d: &cc::WeaponDef) -> GunFamily {
    GunFamily::from_id(d.id).unwrap_or(match d.class {
        cc::WeaponClass::Pistol => GunFamily::Pistol,
        cc::WeaponClass::Revolver => GunFamily::Revolver,
        cc::WeaponClass::Smg => GunFamily::CompactSmg,
        cc::WeaponClass::BattleRifle => GunFamily::BattleRifle,
        cc::WeaponClass::AssaultRifle => GunFamily::ModernAssault,
        cc::WeaponClass::Shotgun => GunFamily::PumpShotgun,
        cc::WeaponClass::Sniper => GunFamily::BoltSniper,
        cc::WeaponClass::Crossbow => GunFamily::Crossbow,
        cc::WeaponClass::Throwable => match d.throwable {
            Some(cc::Throwable::Flash) => GunFamily::FlashGrenade,
            Some(cc::Throwable::Smoke) => GunFamily::SmokeGrenade,
            _ => GunFamily::FragGrenade,
        },
        // CHAR5 (B1): any class ARMS adds this wave (the 40 mm launcher) gets the launcher model.
        #[allow(unreachable_patterns)]
        _ => GunFamily::Launcher,
    })
}

fn init_gear_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, level: Option<Res<LevelInfo>>, mut tel: ResMut<Telemetry>) {
    let (g1, year) = (!w8_off("G1"), level.map_or(1965, |l| l.era_year as u16));
    let t0 = std::time::Instant::now();
    let metal = flat(&mut mats, cg::METAL_RGB, 0.45);
    let accent = flat(&mut mats, cg::ACCENT_RGB, 0.3);
    let furn_mats = FURNITURE.map(|f| flat(&mut mats, f.rgb(), 0.85));
    let mut models = Vec::new();
    let (mut by_id, mut by_name, mut names) = (HashMap::new(), HashMap::new(), Vec::new());
    let mut tris = 0usize;
    // The dart pistol is issued, not chosen: ARMS keeps it out of `catalogue()`.
    let defs: Vec<cc::WeaponDef> = cc::catalogue().into_iter().chain([cc::weapons::dart_pistol()]).collect();
    let spec_of = |d: &cc::WeaponDef| cg::gun_spec(family_of(d), d.length_m, d.suppressed && family_of(d) != GunFamily::Crossbow, d.era_from);
    let specs: Vec<GunSpec> = if g1 { defs.iter().map(spec_of).collect() } else { vec![] };
    let (drawn, tris8) = work::looks(&specs, year, &mut meshes);
    tel.set("gear8_build_ms", t0.elapsed().as_secs_f64() * 1e3);
    let mut drawn = drawn.into_iter();
    for d in defs {
        // The crossbow's "suppressed" flag means quiet, not a can.
        let spec = spec_of(&d);
        let groups = [PartMat::Metal, PartMat::Furniture, PartMat::Accent].map(|m| {
            group_mesh(&spec, m).map(|mesh| {
                tris += mesh.indices().map_or(0, |i| i.len() / 3);
                meshes.add(mesh)
            })
        });
        let furn = FURNITURE.iter().position(|f| *f == spec.furniture).unwrap_or(1);
        let looks = drawn.next().unwrap_or_default();
        let glow = match looks.last() {
            Some(l) => l.glow.clone(),
            None => merge_parts(&spec.glow_parts(0.0025)).map(|m| meshes.add(m)),
        };
        let mag = spec.dropped_mag().and_then(|parts| {
            let c = parts.iter().map(|p| p.center).sum::<Vec3>() / parts.len() as f32;
            let half = parts.iter().map(|p| p.size.x.min(p.size.y).min(p.size.z)).fold(0.0f32, f32::max) * 0.5;
            let shifted: Vec<cg::GunPart> = parts.iter().map(|p| cg::GunPart { center: p.center - c, ..*p }).collect();
            merge_parts(&shifted).map(|m| (meshes.add(m), c, half.max(0.012)))
        });
        by_id.insert(d.id, models.len());
        by_name.insert(d.name.to_string(), models.len());
        names.push(d.name);
        let metal_nomag = mag.as_ref().and_then(|_| {
            let parts: Vec<cg::GunPart> = spec.parts.iter().filter(|p| p.mat == PartMat::Metal && p.tag != cg::PartTag::Magazine).copied().collect();
            merge_parts(&parts).map(|m| meshes.add(m))
        });
        let mag = looks.last().and_then(|l| l.mag.clone()).or(mag);
        let hand = co_body::guns8::hand_part(&spec);
        models.push(GunModel { id: d.id, hand, spec, meshes: groups, furn, glow, mag, metal_nomag, looks, cycle_s: d.cycle_s(), silent: d.caliber.is_none() });
    }
    tel.set("gear8_tris_most", tris8 as f64);
    tel.set("gear_models", models.len() as f64);
    tel.set("gear_model_tris", tris as f64);
    let strap_mat = flat(&mut mats, [0.30, 0.25, 0.15], 0.9);
    commands.insert_resource(GearAssets {
        models,
        by_id,
        by_name,
        names,
        metal,
        accent,
        furn: furn_mats,
        empty: meshes.add(Cuboid::new(0.001, 0.001, 0.001)),
        strap_mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        strap_mat,
        paint: work::paint(&mut mats),
    });
}

/// Mesh shown by child `i` of an item displaying `m` (None = child hidden).
fn part_for(m: &GunModel, i: usize, look: usize, draw: work::Draw) -> Option<Handle<Mesh>> {
    if let Some(l) = m.looks.get(look) {
        return l.slot(i, draw);
    }
    match i {
        0 => m.meshes[0].clone(),
        1 => m.meshes[2].clone(),
        k if k - 2 == m.furn => m.meshes[1].clone(),
        _ => None,
    }
}

/// Name of the root of a thing in somebody's hands. RENDER tells by it whose night rim the thing gets: the player's or the guards'.
fn root_name(foe: bool) -> &'static str {
    if foe { "GearItemFoe" } else { "GearItem" }
}

fn spawn_item(commands: &mut Commands, a: &GearAssets, mats: &mut Assets<StandardMaterial>, model: usize, foe: bool, look: usize, draw: work::Draw) -> Entity {
    let m = &a.models[model];
    let mut parts = [Entity::PLACEHOLDER; N_PARTS];
    let root = commands.spawn((Name::new(root_name(foe)), Transform::default(), Visibility::Hidden)).id();
    for i in 0..N_PARTS {
        let mat = match i {
            _ if !m.looks.is_empty() => a.paint.clone(),
            0 => a.metal.clone(),
            1 => a.accent.clone(),
            k => a.furn[k - 2].clone(),
        };
        let (mesh, vis) = match part_for(m, i, look, draw) {
            Some(h) => (h, Visibility::Inherited),
            None => (a.empty.clone(), Visibility::Hidden),
        };
        parts[i] = commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), vis, GearMesh, ChildOf(root))).id();
    }
    // Unlit (RENDER leaves unlit materials alone), so `barrel_glow` can recolour it in place.
    let glow_mat = mats.add(StandardMaterial { base_color: Color::BLACK, unlit: true, ..default() });
    let glow = commands
        .spawn((Name::new("GearGlow"), Mesh3d(m.glow.clone().unwrap_or_else(|| a.empty.clone())), MeshMaterial3d(glow_mat.clone()), Transform::default(), Visibility::Hidden, GlowMesh, ChildOf(root)))
        .id();
    commands.entity(root).insert(GearItem { parts, model, glow, glow_mat, glow_model: model, glow_step: u8::MAX, mag_hidden: false, look, draw, work: default(), ammo: 0 });
    root
}

/// QA hook (CHAR3, weapon silhouettes vs labels): `CO_CHAR3_GUNS=1` hangs every catalogue model on a
/// rack 3 m in front (+X) of the player spawn, right side toward the spawn, muzzles to +Z, in two columns
/// (catalogue order top-down, left column first). Static, never touched by `place_gear`.
fn gun_rack(mut commands: Commands, assets: Option<Res<GearAssets>>, spawns: Option<Res<SpawnPoints>>, mut mats: ResMut<Assets<StandardMaterial>>, mut tel: ResMut<Telemetry>) {
    if !std::env::var("CO_CHAR3_GUNS").is_ok_and(|v| v == "1") {
        return;
    }
    let (Some(a), Some(sp)) = (assets, spawns) else { return };
    let rows = a.models.len().div_ceil(2);
    for (n, (i, look, draw, open)) in work::rack_order(&a).into_iter().enumerate() {
        let m = &a.models[i];
        let (col, row) = (n / rows, n % rows);
        let mid = Vec3::new(3.0, 2.55 - 0.2 * row as f32, -0.85 + 1.75 * col as f32);
        // Weapon -Z (muzzle) -> world +Z; weapon +X (right side) -> world -X (toward the spawn).
        let rot = Quat::from_rotation_y(std::f32::consts::PI);
        let origin = sp.player + mid - rot * Vec3::new(0.0, 0.0, -m.spec.length * 0.5);
        let e = spawn_item(&mut commands, &a, &mut mats, i, false, look, draw);
        commands.entity(e).insert((work::Shown(open), Transform { translation: origin, rotation: rot, ..default() }, Visibility::Inherited));
        eprintln!("[char3] rack col {col} row {row}: {} ({:?}, {:.2} m) look {look}", m.id, m.spec.family, m.spec.length);
    }
    tel.set("char3_rack_models", a.models.len() as f64);
}

// --- loadout rules (same as COMBAT / BOTS) ---------------------------------------------

/// The player's 5 slots: mission loadout when it names 5 known weapons, else the era kit
/// (exactly `combat.rs::equip_player`'s rule).
fn player_loadout(level: Option<&LevelInfo>) -> Vec<&'static str> {
    let year = level.map(|l| l.era_year).unwrap_or(1965);
    let from_mission: Option<Vec<&'static str>> = level
        .and_then(|l| co_world::missions::missions().into_iter().find(|m| m.id == l.mission_id))
        .map(|m| m.loadout.iter().filter_map(|n| cc::weapons::by_name(n)).map(|d| d.id).collect::<Vec<_>>())
        .filter(|v| v.len() == 5);
    let mut v = from_mission.unwrap_or_else(|| cc::era_loadout(year).to_vec());
    // Wave 6 (E6): the dart pistol sits where the louder sidearm was (`combat.rs::equip_player`).
    if let (false, Some((gone, _))) = (w6_off("E6"), level.and_then(|l| cc::dart::issue(l.mission_id))) {
        v.iter_mut().filter(|id| **id == gone).for_each(|id| *id = cc::weapons::DART_ID);
    }
    v
}

/// Bot weapon model: bots.rs arms bot `i` (Actor.id = 100 + i) with `bot_weapon(i)`;
/// map its caliber to the era's catalogue silhouette.
fn bot_model_id(actor: &Actor, year: u32) -> &'static str {
    let i = actor.id.0.saturating_sub(100) as usize;
    match co_ai::behaviour::bot_weapon(i).caliber {
        co_core::Caliber::Soviet762x39 => "ar762",
        co_core::Caliber::Para9 => {
            if year >= 1965 {
                "smg9c"
            } else {
                "smg9s"
            }
        }
        co_core::Caliber::Nato556 => {
            if year >= 1995 {
                "cb556"
            } else if year >= 1965 {
                "ar556"
            } else {
                "br762"
            }
        }
        co_core::Caliber::Gauge12 => "sg12p",
        co_core::Caliber::Nato762 => "br762",
        _ => "ar762",
    }
}

// --- systems: Movement ---------------------------------------------------------------------

#[allow(clippy::type_complexity)]
fn attach_gear(
    mut commands: Commands,
    assets: Option<Res<GearAssets>>,
    level: Option<Res<LevelInfo>>,
    q: Query<(Entity, &Actor, Has<Player>, Option<&ProportionsC>, Option<&NeedsRig>, Option<&WeaponGrip>), (Without<Gear>, Without<Unarmed>, Without<RobotState>)>,
    mut cost: ResMut<GearCost>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let t0 = std::time::Instant::now();
    let Some(a) = assets else { return };
    let year = level.as_ref().map(|l| l.era_year).unwrap_or(1965);
    for (e, actor, is_player, pc, nr, seeded) in &q {
        let loadout: Vec<usize> = if is_player {
            player_loadout(level.as_deref()).iter().filter_map(|id| a.id(id)).collect()
        } else {
            match seeded {
                // AI2 seeds bots: name = catalogue display name; "" + !held = unarmed civilian.
                Some(g) if g.name.is_empty() && !g.held => {
                    commands.entity(e).insert(Unarmed);
                    continue;
                }
                Some(g) => a.lookup(&g.name).into_iter().collect(),
                None => a.id(bot_model_id(actor, year)).into_iter().collect(),
            }
        };
        let loadout = if loadout.is_empty() { vec![a.id("ar762").unwrap_or(0)] } else { loadout };
        let props: Proportions = pc.map(|p| p.0).unwrap_or_else(|| {
            let (h, b, cast) = nr.map(|n| (n.height, n.build, n.archetype)).unwrap_or((1.8, 0.5, None));
            Archetype::derive_cast(h, b, cast, actor.id.0, is_player).2
        });
        let s = props.height / 1.8;
        let mut n_long = 0;
        let spots: Vec<CarrySpot> = loadout
            .iter()
            .map(|&m| {
                let sp = cg::carry_spot(&a.models[m].spec, n_long);
                if matches!(sp, CarrySpot::Back | CarrySpot::BackCross) {
                    n_long += 1;
                }
                sp
            })
            .collect();
        // Player starts on slot 2 (COMBAT's `loadout.active = 1`); bots on their only weapon.
        let current = loadout[if is_player { 1.min(loadout.len() - 1) } else { 0 }];
        let hand = spawn_item(&mut commands, &a, &mut mats, current, actor.team != 0, work::look_of(actor.id.0, is_player), work::Draw::Works);
        let carried: Vec<Entity> = if is_player { loadout.iter().map(|&m| spawn_item(&mut commands, &a, &mut mats, m, false, work::look_of(0, true), work::Draw::Whole)).collect() } else { Vec::new() };
        let strap: Vec<Entity> = if is_player {
            (0..STRAP_SEGS)
                .map(|_| commands.spawn((Name::new("GearStrap"), Mesh3d(a.strap_mesh.clone()), MeshMaterial3d(a.strap_mat.clone()), Transform::default(), Visibility::Hidden, StrapPiece)).id())
                .collect()
        } else {
            Vec::new()
        };
        for x in [hand].iter().chain(&carried).chain(&strap) {
            commands.entity(*x).insert(keep::WornBy(e));
        }
        if seeded.is_none() {
            commands.entity(e).insert(WeaponGrip::default());
        }
        commands.entity(e).insert((
            Gear {
                hand,
                carried,
                loadout,
                spots,
                current,
                rest: rest_pose(&props),
                s,
                hip_half: girths(&props).0,
                chest_depth: girths(&props).1,
                belly_depth: girths(&props).2,
                drop: None,
                props,
                strap,
                last_long: None,
                prev_long: None,
                policy: if is_player { cg::carry_policy(level.as_ref().map(|l| l.mission_id).unwrap_or(0)) } else { CarryPolicy::Military },
            },
        ));
    }
    cost.us = t0.elapsed().as_secs_f64() * 1e6;
}

/// (hips half width, chest depth, belly depth) where gear hangs: the wave 5 numbers, or BODY's table where that is wider.
fn girths(p: &Proportions) -> (f32, f32, f32) {
    let (d, g, s, m) = (BodyDims::from(p), Girth::from(p), p.height / 1.8, co_body::bodies::measures(p));
    ((d.hip_half + 0.072 * s * g.torso).max(m.hip_half), (0.122 * s * g.torso).max(m.chest_back.max(m.chest_front)), (0.12 * s * g.torso).max(m.belly_front))
}

/// BODY gives a bot his body after GEAR has met him: hang everything again.
fn refit_gear(mut q: Query<(&mut Gear, &ProportionsC), Changed<ProportionsC>>) {
    for (mut g, p) in &mut q {
        if g.props != p.0 {
            (g.hip_half, g.chest_depth, g.belly_depth) = girths(&p.0);
            (g.s, g.rest, g.props) = (p.0.height / 1.8, rest_pose(&p.0), p.0);
        }
    }
}

fn write_grips(
    assets: Option<Res<GearAssets>>,
    mut q: Query<(&mut Gear, &mut WeaponGrip, Option<&LoadoutView>, Option<&Health>, Option<&PoseC>, Option<&ConditionC>, Has<ground::EmptyHands>)>,
    mut cost: ResMut<GearCost>,
) {
    let t0 = std::time::Instant::now();
    let Some(a) = assets else { return };
    for (mut gear, mut grip, lo, hp, pose, cond, empty) in &mut q {
        if empty {
            grip.held = false;
            continue;
        }
        // Player: COMBAT's LoadoutView; bots: the name AI2 seeded (may change at runtime).
        let wanted = match lo {
            Some(lo) => a.lookup(lo.weapon_name.as_str()),
            None => a.lookup(grip.name.as_str()),
        };
        if let Some(m) = wanted {
            gear.current = m;
        }
        let model = &a.models[gear.current];
        let spec = &model.spec;
        let alive = hp.is_none_or(|h| h.alive) && !pose.is_some_and(|p| p.ragdoll);
        let (phase, prog) = lo.map(|l| (l.switch_phase, l.switch_progress)).unwrap_or((0, 0.0));
        grip.held = alive && cg::held_in_switch(phase, prog) && !is_held(cond);
        grip.two_handed = spec.two_handed;
        grip.length_m = spec.length;
        grip.grip_from_butt = spec.grip_from_butt;
        grip.foregrip_from_butt = spec.foregrip_from_butt;
        // Name = catalogue display name (same convention as AI2's bot seeding).
        if lo.is_some() || grip.name.is_empty() {
            let name = a.names[gear.current];
            if grip.name != name {
                grip.name.clear();
                grip.name.push_str(name);
            }
        }
    }
    cost.us += t0.elapsed().as_secs_f64() * 1e6;
}

// --- systems: Rig -------------------------------------------------------------------------

/// Somebody holds this man (row E1): his hands are off his gun.
fn is_held(c: Option<&ConditionC>) -> bool {
    c.is_some_and(|c| c.kind == CondKind::Held)
}

fn frame_rot(f: &BodyFrame) -> Quat {
    Quat::from_mat3(&Mat3::from_cols(f.right, f.up, -f.fwd)).normalize()
}

fn to_world(frame: (Vec3, Quat), local: (Vec3, Quat)) -> (Vec3, Quat) {
    (frame.0 + frame.1 * local.0, (frame.1 * local.1).normalize())
}

/// Flat strap segment (unit cube) from `a` to `b`, `w` wide in the body surface (perpendicular to
/// the strap and to `normal`), `t` thick.
fn strap_tf(a: Vec3, b: Vec3, normal: Vec3, w: f32, t: f32) -> Transform {
    let d = b - a;
    let len = d.length();
    let y = if len > 1e-6 { d / len } else { Vec3::Y };
    let mut x = y.cross(normal);
    if x.length_squared() < 1e-8 {
        x = y.any_orthonormal_vector();
    }
    let x = x.normalize();
    let z = x.cross(y);
    Transform { translation: (a + b) * 0.5, rotation: Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize(), scale: Vec3::new(w, len + t, t) }
}

fn set_model(item: &mut GearItem, model: usize, a: &GearAssets, parts: &mut Query<(&mut Mesh3d, &mut Visibility), (With<GearMesh>, Without<GearItem>)>) {
    if item.model == model {
        return;
    }
    item.model = model;
    item.mag_hidden = false;
    item.work = default();
    let m = &a.models[model];
    for i in 0..N_PARTS {
        let Ok((mut mesh, mut vis)) = parts.get_mut(item.parts[i]) else { continue };
        match part_for(m, i, item.look, item.draw) {
            Some(h) => {
                mesh.0 = h;
                *vis = Visibility::Inherited;
            }
            None => *vis = Visibility::Hidden,
        }
    }
}

#[allow(clippy::type_complexity)]
fn place_gear(
    time: Res<Time>,
    assets: Option<Res<GearAssets>>,
    solids: Res<WorldSolids>,
    mut actors: Query<(&Transform, &mut Gear, &mut WeaponGrip, Option<&PoseC>, Option<&AimState>, Option<&LoadoutView>, Option<&Health>, Has<Player>, Option<&Kinematics>, Option<&ConditionC>, Has<ground::EmptyHands>), Without<GearItem>>,
    mut items: Query<(&mut Transform, &mut GearItem, &mut Visibility), (Without<Gear>, Without<GearMesh>)>,
    mut parts: Query<(&mut Mesh3d, &mut Visibility), (With<GearMesh>, Without<GearItem>)>,
    mut straps: Query<(&mut Transform, &mut Visibility), (With<StrapPiece>, Without<GearItem>, Without<Gear>, Without<GearMesh>)>,
    cost: Res<GearCost>,
    mut tel: ResMut<Telemetry>,
    mut test_drop: Local<Option<Option<f32>>>,
    mut hb_buf: Local<Vec<(co_core::BodyPart, co_core::Capsule)>>,
) {
    let t0 = std::time::Instant::now();
    let Some(a) = assets else { return };
    let dt = time.delta_secs();
    let test_drop_at = *test_drop.get_or_insert_with(|| std::env::var("CO_GEAR_TEST_DROP").ok().and_then(|v| v.parse::<f32>().ok()));
    let (mut n_items, mut n_held, mut n_drop) = (0u32, 0u32, 0u32);
    // CHAR4 (H7 "AK support hand"): bots' left palm vs their long gun's fore-grip (max / mean over bots).
    let (mut bot_fore_max, mut bot_fore_sum, mut n_bot_long, mut bot_worst_gait) = (0.0f32, 0.0f32, 0u32, -1.0f32);
    for (tf, mut gear, mut grip, pose_c, aim, lo, hp, is_player, kin, cond, empty) in &mut actors {
        // 1. World-space pose (stack copy, no allocation).
        let (src, world) = match pose_c {
            Some(pc) if pose_is_valid(&pc.pose) => (&pc.pose, pc.ragdoll),
            _ => (&gear.rest, false),
        };
        let mut wp = Pose { joints: src.joints, root_offset: Vec3::ZERO };
        if !world {
            let m = tf.compute_matrix();
            for j in wp.joints.iter_mut() {
                *j = m.transform_point3(*j);
            }
        }
        let cf = BodyFrame::chest(&wp);
        let pf = BodyFrame::pelvis(&wp);
        let chest = (wp.get(Joint::Chest), frame_rot(&cf));
        let pelvis = (wp.get(Joint::Pelvis), frame_rot(&pf));
        let (s, hip_half, chest_depth, belly_depth) = (gear.s, gear.hip_half, gear.chest_depth, gear.belly_depth);
        let carry_world = |model: usize, spot: CarrySpot| -> (Vec3, Quat) {
            let spec = &a.models[model].spec;
            match spot {
                CarrySpot::Back | CarrySpot::BackCross | CarrySpot::Stowed => to_world(chest, cg::carry_local(spec, spot, s, hip_half, chest_depth)),
                _ => to_world(pelvis, cg::carry_local(spec, spot, s, hip_half, belly_depth)),
            }
        };
        let cur = gear.current;
        let spec = &a.models[cur].spec;
        let cur_slot = gear.loadout.iter().position(|&x| x == cur);
        // A stowed long gun still travels to / from the back during its switch.
        let cur_spot = match cur_slot.map(|i| gear.spots[i]).unwrap_or_else(|| cg::carry_spot(spec, 0)) {
            CarrySpot::Stowed | CarrySpot::BackCross => CarrySpot::Back,
            sp => sp,
        };

        // 2. Held placement: grip in the right palm, bore along the aim.
        let wrist = wp.get(Joint::WristR);
        let tip = wp.get(Joint::FingerTipR);
        // Contract with MOTION2 (board MOTION2-2/-4): palm = WristR + 0.42 (FingerTipR - WristR) and the
        // hand axis (FingerTipR - WristR) IS the bore (aim at ADS, low-ready at the hip, sprint carry).
        // ONE owner of the pose = MOTION's hands; GEAR follows them. Fallback to the aim when the pose
        // is not MOTION's (rest pose) or the hand axis disagrees with the aim by > 60 deg.
        let palm = wrist + (tip - wrist) * 0.42;
        let mut aim_dir = match aim {
            Some(a) => Quat::from_euler(EulerRot::YXZ, a.yaw, a.pitch, 0.0) * Vec3::NEG_Z,
            None => tf.rotation * Vec3::NEG_Z,
        };
        if let (true, Some(a)) = (is_player, aim) {
            let to_t = a.target_point - palm;
            if a.target_point != Vec3::ZERO && to_t.length() > 2.5 && to_t.normalize().dot(aim_dir) > 0.94 {
                aim_dir = to_t.normalize();
            }
        }
        let hand_dir = (tip - wrist).normalize_or_zero();
        let from_motion = pose_c.is_some_and(|p| pose_is_valid(&p.pose) && !p.ragdoll);
        let (phase, prog) = lo.map(|l| (l.switch_phase, l.switch_progress)).unwrap_or((0, 0.0));
        // MOTION3-1: their hand axis IS the bore (low ready 26-35 deg down, sprint port-arms ~60 deg off the aim).
        let loose = pose_c.is_some_and(|p| p.ragdoll);
        let loose_alive = loose && hp.is_some_and(|h| h.alive);
        let dir = if (from_motion || loose_alive) && hand_dir != Vec3::ZERO { hand_dir } else { aim_dir };
        // The butt lands in the shoulder pocket by MOTION2's construction (their grip_targets).
        let held = cg::held_transform(spec, palm, dir, Vec3::Y, 0.0);
        // Transit control point outside the torso: over the right shoulder (slings), beside the hip (holster/belt).
        let via = match cur_spot {
            CarrySpot::Back | CarrySpot::BackCross | CarrySpot::Stowed => wp.get(Joint::ShoulderR) + cf.right * (0.3 * s) + Vec3::Y * (0.22 * s),
            CarrySpot::HipR => pelvis.0 + pf.right * (hip_half + 0.2 * s) + pf.fwd * (0.12 * s) + Vec3::Y * (0.15 * s),
            CarrySpot::Belt => pelvis.0 - pf.right * (hip_half + 0.15 * s) + pf.fwd * (0.15 * s),
        };
        let half_len = spec.length * 0.5;
        // MOTION2 keeps the hands on the gun while `held` (first half of the holster phase, second half of
        // the draw) and reaches for the carry spot otherwise: the gun rides the palm, then is handed over.
        let mut place = match phase {
            1 => cg::blend_via(held, carry_world(cur, cur_spot), (prog - 0.5) * 2.0, via, half_len),
            2 => cg::blend_via(carry_world(cur, cur_spot), held, prog * 2.0, via, half_len),
            _ => held,
        };
        // Wave 6 (E1): a hostage's gun hangs across his CHEST; on his back it would stand in the agent holding him.
        if is_held(cond) {
            place = to_world(chest, cg::chest_sling_local(spec, s, chest_depth));
        }

        // 3. Death: the weapon leaves the hands, falls, bounces, rests on its side.
        // QA hook: `CO_GEAR_TEST_DROP=<s>` drops the player's weapon after s seconds (visual test only).
        let test_drop = is_player && test_drop_at.is_some_and(|t| time.elapsed_secs() >= t);
        // Thrown alive (row B3) he keeps it: a rifle that flies off would jump back into his hands when he gets up (MOTION2).
        let dead = hp.map_or(loose, |h| !h.alive) || test_drop;
        if dead {
            if gear.drop.is_none() {
                let prev = items.get(gear.hand).map(|(t, _, _)| (t.translation, t.rotation)).unwrap_or(place);
                let centre = prev.0 + prev.1 * Vec3::new(0.0, 0.0, -half_len);
                let side = tf.rotation * Vec3::X;
                gear.drop = Some(DropBody::new(centre, prev.1, side * 0.9 + Vec3::Y * 0.8, side * 4.0 + Vec3::Y * 1.5));
            }
            if let Some(d) = gear.drop.as_mut() {
                let ground = solids.ground_height(d.pos.x, d.pos.z, d.pos.y + 0.05);
                d.step(dt, ground, 0.025);
                place = (d.pos - d.rot * Vec3::new(0.0, 0.0, -half_len), d.rot);
                for (k, v) in [("gear_drop_x", d.pos.x), ("gear_drop_y", d.pos.y), ("gear_drop_z", d.pos.z), ("gear_drop_ground", ground), ("gear_drop_rest", d.resting as u8 as f32)] {
                    tel.set(k, v as f64);
                }
            }
            n_drop += 1;
        } else if gear.drop.is_some() {
            gear.drop = None;
        }

        // 4. Hand item.
        // G1: a weapon whose carry spot is not shown on this body (long gun in the bag on a covert
        // mission, pistol in the clutch under a dress) appears in the hands at the hand-over instead
        // of flying out of an invisible sling.
        let cur_spot_raw = cur_slot.map(|i| gear.spots[i]).unwrap_or(cur_spot);
        let spot_hidden = !matches!(cur_spot_raw, CarrySpot::Stowed) && !cg::body_shows(gear.policy, cur_spot_raw, false)
            || matches!(cur_spot_raw, CarrySpot::Stowed) && gear.policy != CarryPolicy::Military;
        // Wave 6 (E1): while the knife is in the right palm the gun is not.
        let hand_shown = (dead || phase == 0 || grip.held || !spot_hidden) && !(is_player && !dead && knife::hands_busy(&tel)) && !empty;
        if let Ok((mut t, mut item, mut vis)) = items.get_mut(gear.hand) {
            set_model(&mut item, cur, &a, &mut parts);
            t.translation = place.0;
            t.rotation = place.1;
            *vis = if hand_shown { Visibility::Inherited } else { Visibility::Hidden };
            n_items += hand_shown as u32;
        }
        grip.muzzle_world = place.0 + place.1 * spec.muzzle();
        if grip.held {
            n_held += 1;
        }
        if is_player {
            let fore = held.0 + held.1 * spec.foregrip_point();
            let palm_l = wp.get(Joint::WristL) + (wp.get(Joint::FingerTipL) - wp.get(Joint::WristL)) * 0.42;
            tel.set("gear_foregrip_gap_cm", ((palm_l - fore).length() * 100.0) as f64);
            tel.set("gear_bore_aim_deg", dir.dot(aim_dir).clamp(-1.0, 1.0).acos().to_degrees() as f64);
            tel.set("gear_butt_shoulder_cm", ((held.0 - wp.get(Joint::ShoulderR)).length() * 100.0) as f64);
            // Gun grip vs MOTION's right palm in the FINAL placement (non-zero only mid-switch / dropped).
            let gap = ((place.0 + place.1 * spec.grip_point() - palm).length() * 100.0) as f64;
            tel.set("gear_palm_gap_cm", gap);
            // Max gun-to-palm gap while the hands still hold the gun mid-switch (should stay ~0).
            if phase != 0 && grip.held {
                let m = tel.counters.get("gear_switch_held_gap_max_cm").copied().unwrap_or(0.0);
                tel.set("gear_switch_held_gap_max_cm", m.max(gap));
            }
            for (k, v) in [("gear_muzzle_x", grip.muzzle_world.x), ("gear_muzzle_y", grip.muzzle_world.y), ("gear_muzzle_z", grip.muzzle_world.z), ("gear_butt_x", place.0.x), ("gear_butt_y", place.0.y), ("gear_butt_z", place.0.z)] {
                tel.set(k, v as f64);
            }
            tel.set("gear_player_model", cur as f64);
        }

        if !is_player && grip.held && !dead && spec.two_handed && spec.long_gun && from_motion {
            // Gap to the handguard SURFACE: palm vs a 16 cm stretch of the bore around the fore-grip, minus the
            // handguard radius (3 cm) and the palm's half thickness (2.5 cm): 0 = the hand is on the handguard.
            let fore = held.0 + held.1 * spec.foregrip_point();
            let ax = held.1 * Vec3::NEG_Z;
            let palm_l = wp.get(Joint::WristL) + (wp.get(Joint::FingerTipL) - wp.get(Joint::WristL)) * 0.42;
            let t = (palm_l - fore).dot(ax).clamp(-0.08, 0.08);
            let gap = ((palm_l - (fore + ax * t)).length() - 0.055).max(0.0) * 100.0;
            if gap > bot_fore_max {
                bot_worst_gait = kin.map(|k| k.gait as u8 as f32).unwrap_or(-1.0);
            }
            bot_fore_max = bot_fore_max.max(gap);
            bot_fore_sum += gap;
            n_bot_long += 1;
        }

        // 5. The other slots ride on the body (skip the one shown in the hand). At most ONE long gun
        // on the back (F8): the last long gun held (or the previous one while a long gun is in the
        // hands), pushed off the torso capsules by `sling_clear`, with a strap across the chest.
        let n_slots = gear.carried.len().min(gear.spots.len());
        let is_long = |sp: CarrySpot| matches!(sp, CarrySpot::Back | CarrySpot::BackCross | CarrySpot::Stowed);
        if let Some(cs) = cur_slot.filter(|&i| i < n_slots && is_long(gear.spots[i])) {
            if gear.last_long != Some(cs) {
                gear.prev_long = gear.last_long;
                gear.last_long = Some(cs);
            }
        }
        let cur_long = cur_slot.is_some_and(|i| i < n_slots && is_long(gear.spots[i]));
        let policy = gear.policy;
        let back_slot = if cur_long || !cg::body_shows(policy, CarrySpot::Back, false) {
            // G1: never two long guns on one body (a long gun in the hands, or on its way to the back),
            // and no slung long gun at all on covert / dress missions.
            None
        } else {
            let pref = if cur_long { gear.prev_long } else { gear.last_long };
            pref.filter(|&i| Some(i) != cur_slot).or_else(|| (0..n_slots).find(|&i| is_long(gear.spots[i]) && Some(i) != cur_slot))
        };
        let mut back_place: Option<(usize, (Vec3, Quat))> = None;
        if let Some(bs) = back_slot.filter(|_| !gear.carried.is_empty()) {
            let m = gear.loadout[bs];
            let place = carry_world(m, CarrySpot::Back);
            hitboxes_into(&wp, &gear.props, &mut hb_buf);
            let mut caps = [co_core::Capsule::new(Vec3::ZERO, Vec3::ZERO, 0.0); 13];
            let mut nc = 0;
            for (bp, c) in hb_buf.iter() {
                if nc < 11 && cg::SLING_TORSO.contains(bp) {
                    caps[nc] = *c;
                    nc += 1;
                }
            }
            // CHAR4 (H7, J24 #6 grip_front_3 "sling and rifle clip into the shoulder"): the rig draws a
            // deltoid ball (r 0.07 x s) bigger than the shoulder hit capsule; keep the slung gun clear of it.
            for sh in [Joint::ShoulderL, Joint::ShoulderR] {
                caps[nc] = co_core::Capsule::new(wp.get(sh), wp.get(sh), DELTOID_R * s);
                nc += 1;
            }
            let (cleared, push) = cg::sling_clear(&a.models[m].spec, place, &caps[..nc], -cf.fwd, 0.01 * s);
            if is_player {
                tel.set("gear_sling_push_cm", (push * 100.0) as f64);
                tel.set("gear_sling_clip_cm", (cg::sling_penetration(&a.models[m].spec, cleared, &caps[..nc], 0.0).max(0.0) * 100.0) as f64);
            }
            back_place = Some((bs, cleared));
        }
        let mut skipped = false;
        let mut n_back = 0u32;
        for i in 0..n_slots {
            let m = gear.loadout[i];
            let Ok((mut t, _, mut vis)) = items.get_mut(gear.carried[i]) else { continue };
            if m == cur && !skipped {
                skipped = true;
                *vis = Visibility::Hidden;
                continue;
            }
            let (p, r) = if is_long(gear.spots[i]) {
                match back_place {
                    Some((bs, pl)) if bs == i => pl,
                    _ => {
                        *vis = Visibility::Hidden;
                        continue;
                    }
                }
            } else if !cg::body_shows(policy, gear.spots[i], cur_long) {
                *vis = Visibility::Hidden;
                continue;
            } else {
                carry_world(m, gear.spots[i])
            };
            if is_long(gear.spots[i]) {
                n_back += 1;
            }
            t.translation = p;
            t.rotation = r;
            *vis = Visibility::Inherited;
            n_items += 1;
        }
        // Strap: front swivel -> over the left shoulder -> across the chest -> right hip -> butt swivel.
        if !gear.strap.is_empty() {
            let shown = back_place.filter(|_| n_back > 0);
            let pts = shown.map(|(bs, (o, r))| {
                let (fs, rs) = cg::sling_swivels(&a.models[gear.loadout[bs]].spec);
                let up = cf.up;
                // CHAR4 (H7): the strap rides the trapezius between the neck and the drawn deltoid ball (was on
                // top of the ball and cut through it) and stands 1.8 cm proud of the chest (pockets, pose bend).
                [
                    o + r * fs,
                    wp.get(Joint::ShoulderL) + cf.right * (0.045 * s) + up * (0.08 * s) - cf.fwd * (0.01 * s),
                    chest.0 + up * (0.11 * s) - cf.right * (0.07 * s) + cf.fwd * (chest_depth + 0.018 * s),
                    chest.0 - up * (0.03 * s) + cf.right * (0.05 * s) + cf.fwd * (chest_depth + 0.018 * s),
                    pelvis.0 + pf.right * (hip_half + 0.012 * s) + pf.fwd * (0.02 * s) + Vec3::Y * (0.03 * s),
                    o + r * rs,
                ]
            });
            if let (true, Some(p)) = (is_player, pts) {
                // Deepest strap entry into a drawn deltoid ball (cm, 0 = clear), sampled along each segment.
                let mut pen = 0.0f32;
                for sh in [Joint::ShoulderL, Joint::ShoulderR] {
                    let c = wp.get(sh);
                    for k in 1..4 {
                        let (a, b) = (p[k], p[k + 1]);
                        let ab = b - a;
                        let t = ((c - a).dot(ab) / ab.length_squared().max(1e-8)).clamp(0.0, 1.0);
                        pen = pen.max(DELTOID_R * s * 0.9 - (a + ab * t - c).length());
                    }
                }
                tel.set("gear_strap_deltoid_cm", (pen.max(0.0) * 100.0) as f64);
            }
            for (k, e) in gear.strap.iter().enumerate() {
                let Ok((mut t, mut vis)) = straps.get_mut(*e) else { continue };
                match pts {
                    Some(p) => {
                        *t = strap_tf(p[k], p[k + 1], cf.fwd, 0.034 * s, 0.006 * s);
                        *vis = Visibility::Inherited;
                    }
                    None => *vis = Visibility::Hidden,
                }
            }
            if is_player {
                // G1 closure: long guns drawn on the body incl. the hands (must stay <= 1) and the policy.
                let hand_long = hand_shown && cur_long;
                tel.set("gear_body_long", (n_back + hand_long as u32) as f64);
                tel.set("gear_long_on_body", (n_back + hand_long as u32) as f64); // VERIFY's name
                tel.set("gear_policy", policy as u8 as f64);
                tel.set("gear_slung", n_back as f64);
                tel.set("gear_strap_segs", if pts.is_some() { STRAP_SEGS as f64 } else { 0.0 });
            }
        }
        // CAMERA3 R1 (G7): when the lens is pushed into the agent, camera.rs hides the player's rig root;
        // the gear items and strap are not its children, so they hide here with it (previous frame's flag).
        if is_player && tel.counters.get("camera_player_hidden").is_some_and(|v| *v > 0.5) {
            for e in std::iter::once(gear.hand).chain(gear.carried.iter().copied()) {
                if let Ok((_, _, mut v)) = items.get_mut(e) {
                    *v = Visibility::Hidden;
                }
            }
            for e in gear.strap.iter() {
                if let Ok((_, mut v)) = straps.get_mut(*e) {
                    *v = Visibility::Hidden;
                }
            }
            tel.set("gear_hidden_with_rig", 1.0);
        } else if is_player {
            tel.set("gear_hidden_with_rig", 0.0);
        }
    }
    let us = cost.us + t0.elapsed().as_secs_f64() * 1e6;
    tel.set("gear_us", us);
    tel.set("gear_items", n_items as f64);
    tel.set("gear_held", n_held as f64);
    tel.set("gear_dropped", n_drop as f64);
    tel.set("gear_bot_fore_gap_max_cm", bot_fore_max as f64);
    tel.set("gear_bot_fore_gap_mean_cm", if n_bot_long > 0 { (bot_fore_sum / n_bot_long as f32) as f64 } else { 0.0 });
    tel.set("gear_bot_long_n", n_bot_long as f64);
    tel.set("gear_bot_fore_worst_gait", bot_worst_gait as f64);
}

// --- CHAR5 (wave 5): barrel glow (B4) + dropped magazines (B3) ------------------------------------------

fn char5_off() -> bool {
    std::env::var("CO_CHAR5_OFF").is_ok_and(|v| v == "1")
}

/// B4: the held gun's barrel glows from `WeaponHeat.heat01` (ARMS): dark below 0.25, cherry red -> red -> orange
/// -> yellow-orange at over-heat (`co_body::gear::barrel_glow`). One unlit sleeve child per item, recoloured only
/// when the heat step (1/32) changes. QA: `CO_CHAR5_HEAT=<0..1.2>` forces the player's heat, `CO_CHAR5_HEAT=ramp`
/// ramps 0 -> 1.1 over 10 s and back (visual test without firing). Telemetry `gear_glow_heat`, `gear_glow_on`,
/// `gear_glow_r/g/b` (player), `gear_glow_items` (glowing guns this frame).
#[allow(clippy::type_complexity)]
fn barrel_glow(
    time: Res<Time>,
    assets: Option<Res<GearAssets>>,
    actors: Query<(&Gear, Option<&WeaponHeat>, Has<Player>)>,
    mut items: Query<(&mut GearItem, &Visibility), Without<GlowMesh>>,
    mut glows: Query<(&mut Mesh3d, &mut Visibility), (With<GlowMesh>, Without<GearItem>)>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut tel: ResMut<Telemetry>,
    mut force: Local<Option<Option<String>>>,
) {
    let Some(a) = assets else { return };
    let off = char5_off();
    let force = force.get_or_insert_with(|| std::env::var("CO_CHAR5_HEAT").ok()).clone();
    let mut n_on = 0u32;
    for (gear, heat, is_player) in &actors {
        let mut h = heat.map_or(0.0, |w| w.heat01);
        if is_player {
            match force.as_deref() {
                Some("ramp") => {
                    let t = time.elapsed_secs() % 20.0;
                    h = if t < 10.0 { t / 10.0 * 1.1 } else { (20.0 - t) / 10.0 * 1.1 };
                }
                Some(v) => h = v.parse::<f32>().unwrap_or(h),
                None => {}
            }
        }
        let Ok((mut item, vis)) = items.get_mut(gear.hand) else { continue };
        let model = item.model;
        let Ok((mut mesh, mut gvis)) = glows.get_mut(item.glow) else { continue };
        if item.glow_model != model {
            item.glow_model = model;
            mesh.0 = a.models[model].glow.clone().unwrap_or_else(|| a.empty.clone());
        }
        let glow = if off || a.models[model].glow.is_none() || *vis == Visibility::Hidden { None } else { cg::barrel_glow(h) };
        match glow {
            Some((c, gain)) => {
                let step = (h.clamp(0.0, 1.2) * 32.0).round() as u8;
                if step != item.glow_step {
                    item.glow_step = step;
                    if let Some(m) = mats.get_mut(&item.glow_mat) {
                        m.base_color = Color::linear_rgb(c[0], c[1], c[2]);
                        m.emissive = LinearRgba::rgb(c[0] * gain, c[1] * gain, c[2] * gain);
                    }
                }
                *gvis = Visibility::Inherited;
                n_on += 1;
                if is_player {
                    tel.set("gear_glow_r", c[0] as f64);
                    tel.set("gear_glow_g", c[1] as f64);
                    tel.set("gear_glow_b", c[2] as f64);
                }
            }
            None => {
                *gvis = Visibility::Hidden;
                if is_player {
                    for k in ["gear_glow_r", "gear_glow_g", "gear_glow_b"] {
                        tel.set(k, 0.0);
                    }
                }
            }
        }
        if is_player {
            tel.set("gear_glow_heat", h as f64);
            tel.set("gear_glow_on", glow.is_some() as u8 as f64);
        }
    }
    tel.set("gear_glow_items", n_on as f64);
}

/// B3: on the player's reload (the reload press or an empty-gun trigger pull, with rounds in reserve, mag not full)
/// the magazine leaves the held gun `CO_CHAR5_MAG_DELAY` s later (default 0.35 s, MOTION6's "mag out" beat), falls
/// with `DropBody` (bounce, settle on its side) and STAYS on the ground (oldest removed past 30). Guns without a
/// detachable magazine drop nothing; the launcher drops its spent 40 mm case. QA: `CO_CHAR5_MAG_TEST=<s>` drops one
/// every s seconds. Telemetry `gear_mag_drops` (total), `gear_mags_ground`, `gear_mag_rest`, `gear_mag_last_y`.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn mag_drops(
    mut commands: Commands,
    time: Res<Time>,
    assets: Option<Res<GearAssets>>,
    solids: Res<WorldSolids>,
    intent: Option<Res<PlayerIntent>>,
    mut st: ResMut<MagDrops>,
    player: Query<(&Gear, &Transform, Option<&LoadoutView>), With<Player>>,
    mut items: Query<(&Transform, &mut GearItem), (Without<DroppedMag>, Without<Player>)>,
    mut mags: Query<&mut Transform, (With<DroppedMag>, Without<GearItem>, Without<Player>)>,
    mut parts: Query<&mut Mesh3d, (With<GearMesh>, Without<GearItem>, Without<DroppedMag>)>,
    mut tel: ResMut<Telemetry>,
    mut cfg: Local<Option<(f32, Option<f32>)>>,
    mut m6_seen: Local<f64>,
) {
    let Some(a) = assets else { return };
    if char5_off() {
        return;
    }
    let (delay, test_every) = *cfg.get_or_insert_with(|| {
        let f = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<f32>().ok());
        (f("CO_CHAR5_MAG_DELAY").unwrap_or(0.35), f("CO_CHAR5_MAG_TEST"))
    });
    let now = time.elapsed_secs();
    let dt = time.delta_secs();
    if let Ok((gear, ptf, lo)) = player.single() {
        let model = gear.current;
        let has_mag = a.models[model].mag.is_some();
        let cap = cc::weapons::by_id(a.models[model].id).map_or(0, |d| d.mag);
        // MOTION6's reload animation (board MOTION6-2) publishes the drop beat: `motion6.mag_drops` increments at the
        // drop with the world point `motion6.mag_drop_{x,y,z}`; `motion6.mag_in` == 0 while the magazine is out of the
        // gun. When those counters exist they drive everything; else the intent rule below (COMBAT's reload trigger).
        // MOTION6 is live as soon as it publishes `motion6.mag_in` (from the first frame); `motion6.mag_drops` only appears
        // WITH the first drop, so a missing count = 0 (MOTION6-review: the first drop was missed / doubled otherwise).
        let m6_drops = tel.counters.get("motion6.mag_in").map(|_| tel.counters.get("motion6.mag_drops").copied().unwrap_or(0.0));
        let m6_at = match (tel.counters.get("motion6.mag_drop_x"), tel.counters.get("motion6.mag_drop_y"), tel.counters.get("motion6.mag_drop_z")) {
            (Some(x), Some(y), Some(z)) => Some(Vec3::new(*x as f32, *y as f32, *z as f32)),
            _ => None,
        };
        let mag_out = tel.counters.get("motion6.mag_in").is_some_and(|v| *v < 0.5);
        let mut drop_now: Option<(usize, Option<Vec3>)> = None;
        if let Some(n) = m6_drops {
            // A missing key = 0 drops (the key appears WITH the first drop); a count that goes down (new run) re-seeds.
            if n > *m6_seen && has_mag {
                drop_now = Some((model, m6_at));
            }
            *m6_seen = n;
        } else {
            let wants = intent.as_ref().is_some_and(|i| i.reload_pressed || (i.fire_pressed && lo.is_some_and(|l| l.ammo_in_mag == 0)));
            let can = lo.is_some_and(|l| l.ammo_reserve > 0 && l.ammo_in_mag < cap && l.switch_phase == 0);
            if st.pending.is_none() && now >= st.next_ok && has_mag && wants && can {
                st.pending = Some((now + delay, model));
                st.next_ok = now + delay + 0.6;
            }
        }
        if test_every.is_some_and(|e| now >= st.next_ok && now > e) && st.pending.is_none() && has_mag {
            st.pending = Some((now + delay, model));
            st.next_ok = now + test_every.unwrap_or(1.0).max(delay + 0.1);
        }
        if let Some((at, m)) = st.pending {
            if now >= at {
                st.pending = None;
                drop_now = Some((m, None));
            }
        }
        // Magazine-less gun while the magazine is out (MOTION6) or between our own trigger and the drop.
        if let Ok((_, mut item)) = items.get_mut(gear.hand) {
            let hide = !char5_off() && has_mag && (mag_out || st.pending.is_some_and(|(_, m)| m == model) && m6_drops.is_none());
            if !a.models[model].looks.is_empty() {
                // Wave 8: the magazine is a part of its own; `work_guns` hides it.
                item.mag_hidden = hide && item.model == model;
            } else if hide != item.mag_hidden && item.model == model {
                if let (Some(nm), Ok(mut mesh)) = (a.models[model].metal_nomag.as_ref(), parts.get_mut(item.parts[0])) {
                    mesh.0 = if hide { nm.clone() } else { a.models[model].meshes[0].clone().unwrap_or_else(|| a.empty.clone()) };
                    item.mag_hidden = hide;
                }
            }
            tel.set("gear_mag_hidden", item.mag_hidden as u8 as f64);
        }
        if let Some((m, at)) = drop_now {
            {
                if let (Some((mesh, centre, half)), Ok((itf, _))) = (a.models[m].mag.as_ref(), items.get(gear.hand)) {
                    let pos = at.unwrap_or(itf.translation + itf.rotation * *centre);
                    let side = ptf.rotation * Vec3::X;
                    let k = st.total as f32;
                    let body = DropBody::new(pos, itf.rotation, side * 0.35 + Vec3::Y * 0.2, Vec3::new(2.0 + (k * 1.3).sin(), 1.0, 1.5 * (k * 0.7).cos()));
                    let e = commands
                        .spawn((Name::new("DroppedMag"), Mesh3d(mesh.clone()), MeshMaterial3d(if a.models[m].looks.last().is_some_and(|l| l.mag.is_some()) { a.paint.clone() } else { a.metal.clone() }), Transform::from_translation(pos).with_rotation(itf.rotation), Visibility::Inherited, DroppedMag))
                        .id();
                    st.list.push((e, body, *half));
                    st.total += 1;
                    if st.list.len() > MAG_KEEP {
                        let (old, _, _) = st.list.remove(0);
                        commands.entity(old).despawn();
                    }
                }
            }
        }
    }
    let mut resting = 0u32;
    let mut last_y = 0.0f32;
    for (e, body, half) in st.list.iter_mut() {
        if !body.resting {
            let ground = solids.ground_height(body.pos.x, body.pos.z, body.pos.y + 0.05);
            body.step(dt, ground, *half);
        }
        resting += body.resting as u32;
        last_y = body.pos.y;
        if let Ok(mut t) = mags.get_mut(*e) {
            t.translation = body.pos;
            t.rotation = body.rot;
        }
    }
    tel.set("gear_mag_drops", st.total as f64);
    tel.set("gear_mags_ground", st.list.len() as f64);
    tel.set("gear_mag_rest", resting as f64);
    tel.set("gear_mag_last_y", last_y as f64);
}
