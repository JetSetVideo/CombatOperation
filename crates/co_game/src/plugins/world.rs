//! WORLD lane (MAPS). Level construction from `co_world::maps::level(args.mission)`
//! (fallback: level 0, the Proving Ground): solids (render mesh + `WorldSolids`
//! collider), interactives (`InteractiveC` + mesh), lamps (point/spot, few shadow
//! casters), sun/ambient/fog/sky from the level's time of day + weather, `Palette`,
//! `LevelInfo`, `SpawnPoints`, `WorldLights`.
//! Meshes are cached per size and materials per (material, colour): ~400 solids
//! cost a few dozen material assets. Materials are SHARED — clone before mutating.
use crate::cli::Args;
use crate::state::*;
use bevy::pbr::{CascadeShadowConfigBuilder, DistanceFog, FogFalloff};
use bevy::prelude::*;
use co_core::{Aabb, MaterialId};
use co_world::{InteractiveKind, LevelDef, TimeOfDay, CANON};
use std::collections::HashMap;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpawnPoints>()
            .init_resource::<LevelInfo>()
            .add_systems(PreStartup, build_level)
            .add_systems(Update, (tick_level, apply_fog).in_set(CoSet::Movement));
    }
}

/// The running level definition (read-only after load). Writer: WORLD.
#[derive(Resource, Clone, Debug)]
pub struct CurrentLevel(pub LevelDef);

/// Comic "clear line" flat colours per material.
pub fn material_color(m: MaterialId) -> Color {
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

fn pbr(m: MaterialId, color: Color) -> StandardMaterial {
    let alpha = color.alpha() < 0.99;
    StandardMaterial {
        base_color: color,
        perceptual_roughness: if matches!(m, MaterialId::Steel | MaterialId::Glass) { 0.35 } else { 0.9 },
        metallic: if matches!(m, MaterialId::Steel | MaterialId::SheetMetal) { 0.6 } else { 0.0 },
        alpha_mode: if alpha { AlphaMode::Blend } else { AlphaMode::Opaque },
        ..default()
    }
}

pub struct Builder<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>,
    pub meshes: &'a mut Assets<Mesh>,
    pub mats: &'a mut Assets<StandardMaterial>,
    pub solids: &'a mut WorldSolids,
}

impl Builder<'_, '_, '_> {
    /// Axis-aligned solid block: render mesh + ballistic/LOS collider (kept for other lanes' props).
    #[allow(dead_code)]
    pub fn block(&mut self, center: Vec3, size: Vec3, m: MaterialId) -> Entity {
        let mat = self.mats.add(pbr(m, material_color(m)));
        let mesh = self.meshes.add(Cuboid::new(size.x, size.y, size.z));
        self.block_with(center, size, m, mesh, mat, &format!("{m:?}"))
    }

    pub fn block_with(&mut self, center: Vec3, size: Vec3, m: MaterialId, mesh: Handle<Mesh>, mat: Handle<StandardMaterial>, name: &str) -> Entity {
        let e = self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(center), Name::new(name.to_string()))).id();
        let idx = self.solids.solids.len() as u32;
        self.solids.solids.push(Solid { aabb: Aabb::from_center_half(center, size * 0.5), material: m, chunk: idx, alive: true, entity: Some(e) });
        e
    }
}

fn lin(c: [f32; 3]) -> Color {
    Color::linear_rgb(c[0], c[1], c[2])
}

/// Display colour of an interactive by kind (sRGB).
fn interactive_color(k: InteractiveKind) -> Color {
    use InteractiveKind::*;
    match k {
        Door => Color::srgb(0.55, 0.35, 0.20),
        Window => Color::srgba(0.65, 0.85, 0.95, 0.3),
        Lamp => Color::srgb(1.0, 0.92, 0.70),
        LightSwitch => Color::srgb(0.95, 0.95, 0.90),
        Generator => Color::srgb(0.85, 0.65, 0.10),
        ExplosiveBarrel => Color::srgb(0.85, 0.15, 0.10),
        GasCanister => Color::srgb(0.20, 0.45, 0.80),
        Alarm => Color::srgb(0.95, 0.10, 0.10),
        Ladder => Color::srgb(0.40, 0.42, 0.45),
        Zipline | ElectricCable => Color::srgb(0.08, 0.08, 0.08),
        Water => Color::srgba(0.20, 0.45, 0.70, 0.75),
        Radio => Color::srgb(0.30, 0.35, 0.25),
        Document => Color::srgb(0.98, 0.96, 0.85),
        Safe => Color::srgb(0.25, 0.28, 0.30),
        Vehicle => Color::srgb(0.30, 0.30, 0.34),
        Curtain => Color::srgb(0.70, 0.18, 0.20),
    }
}

fn interactive_hp(k: InteractiveKind) -> f32 {
    use InteractiveKind::*;
    match k {
        Door => 150.0,
        Window => 20.0,
        Lamp | Document => 5.0,
        LightSwitch | Curtain => 10.0,
        Generator => 300.0,
        ExplosiveBarrel => 40.0,
        GasCanister => 25.0,
        Alarm | Radio => 15.0,
        Ladder => 200.0,
        Zipline => 100.0,
        ElectricCable => 30.0,
        Water => 1.0e9,
        Safe => 2000.0,
        Vehicle => 800.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_level(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut solids: ResMut<WorldSolids>,
    mut spawns: ResMut<SpawnPoints>,
    mut level: ResMut<LevelInfo>,
    mut lights: ResMut<WorldLights>,
    mut palette: ResMut<Palette>,
    mut telemetry: ResMut<Telemetry>,
    args: Res<Args>,
) {
    let t0 = std::time::Instant::now();
    let def = co_world::maps::level(args.mission).or_else(|| co_world::maps::level(0)).expect("level 0 always exists");
    let canon = CANON.iter().find(|c| c.0 == def.mission_id);
    let canon_night = canon.is_some_and(|c| c.6 == TimeOfDay::Night);
    let night = canon_night || args.night;
    *level = LevelInfo {
        mission_id: def.mission_id,
        name: def.name.clone(),
        era_year: canon.map(|c| c.1).unwrap_or(1965),
        is_night: night,
        start_zone: def.start_zone,
        end_zone: def.end_zone,
        elapsed: 0.0,
    };
    *palette = Palette { paper: lin(def.paper), ink: lin(def.ink), accents: [lin(def.accents[0]), lin(def.accents[1]), lin(def.accents[2])] };

    // --- ground (rendered plane; the collider floor is y = 0 implicitly)
    let size = def.bounds.max - def.bounds.min;
    let gc = def.bounds.center();
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size.x + 80.0, size.z + 80.0))),
        MeshMaterial3d(mats.add(StandardMaterial { base_color: lin(def.ground_color), perceptual_roughness: 1.0, ..default() })),
        Transform::from_xyz(gc.x, 0.0, gc.z),
        Name::new("Ground"),
    ));

    // --- solids (cached meshes per size, materials per (material, colour))
    let mut mesh_cache: HashMap<[i32; 3], Handle<Mesh>> = HashMap::new();
    let mut mat_cache: HashMap<(u8, [u32; 3]), Handle<StandardMaterial>> = HashMap::new();
    {
        let mut b = Builder { commands: &mut commands, meshes: &mut meshes, mats: &mut mats, solids: &mut solids };
        for s in &def.solids {
            let key = [(s.size.x * 1000.0) as i32, (s.size.y * 1000.0) as i32, (s.size.z * 1000.0) as i32];
            let mesh = mesh_cache.entry(key).or_insert_with(|| b.meshes.add(Cuboid::new(s.size.x, s.size.y, s.size.z))).clone();
            let ck = s.color.map(|c| [c[0].to_bits(), c[1].to_bits(), c[2].to_bits()]).unwrap_or([0; 3]);
            let mat = mat_cache
                .entry((s.material as u8, ck))
                .or_insert_with(|| {
                    let mut col = material_color(s.material);
                    if let Some(c) = s.color {
                        col = Color::linear_rgba(c[0], c[1], c[2], col.alpha());
                    }
                    b.mats.add(pbr(s.material, col))
                })
                .clone();
            b.block_with(s.center, s.size, s.material, mesh, mat, &format!("{:?} {}", s.material, s.tag));
        }
    }

    // --- props: decorative set dressing (no collider). One unit mesh per shape, scaled per prop.
    {
        use co_world::PropShape;
        let mut shape_mesh: HashMap<u8, Handle<Mesh>> = HashMap::new();
        let mut prop_mats: HashMap<([u32; 3], u32, u8), Handle<StandardMaterial>> = HashMap::new();
        for p in &def.props {
            let mesh = shape_mesh
                .entry(p.shape as u8)
                .or_insert_with(|| match p.shape {
                    PropShape::Box => meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
                    PropShape::Cylinder => meshes.add(Cylinder::new(0.5, 1.0)),
                    PropShape::Cone => meshes.add(Cone { radius: 0.5, height: 1.0 }),
                    PropShape::Sphere => meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap()),
                    PropShape::Capsule => meshes.add(Capsule3d::new(0.25, 0.5)),
                    PropShape::Wedge => meshes.add(Extrusion::new(Triangle2d::new(Vec2::new(-0.5, -0.5), Vec2::new(0.5, -0.5), Vec2::new(-0.5, 0.5)), 1.0)),
                    PropShape::Torus => meshes.add(Torus { minor_radius: 0.1, major_radius: 0.4 }),
                })
                .clone();
            let key = ([p.color[0].to_bits(), p.color[1].to_bits(), p.color[2].to_bits()], p.emissive.to_bits(), p.material as u8);
            let mat = prop_mats
                .entry(key)
                .or_insert_with(|| {
                    let col = Color::linear_rgb(p.color[0], p.color[1], p.color[2]);
                    let mut m = pbr(p.material, col);
                    if p.emissive > 0.0 {
                        // unlit draws base_color only: push it into HDR so glows (windows, lanterns, neon) read
                        // brighter than any lit surface after tonemapping.
                        let g = p.emissive.clamp(1.0, 6.0);
                        m.base_color = Color::linear_rgb(p.color[0] * g, p.color[1] * g, p.color[2] * g);
                        m.unlit = true;
                        m.emissive = LinearRgba::rgb(p.color[0] * p.emissive, p.color[1] * p.emissive, p.color[2] * p.emissive);
                    }
                    mats.add(m)
                })
                .clone();
            let rot = Quat::from_euler(EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z);
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                Transform { translation: p.center, rotation: rot, scale: p.size.max(Vec3::splat(0.001)) },
                Name::new(format!("Prop {:?} {}", p.shape, p.tag)),
            ));
        }
        telemetry.set("world_props", def.props.len() as f64);
    }

    // --- interactives: InteractiveC + mesh (glass panes / car bodies already render as solids)
    let mut kind_mats: HashMap<u8, Handle<StandardMaterial>> = HashMap::new();
    for i in &def.interactives {
        let ic = InteractiveC { id: i.id, kind: i.kind, on: true, hp: interactive_hp(i.kind), links: i.links.clone() };
        let name = Name::new(format!("{:?}#{}", i.kind, i.id));
        let covered = def.solids.iter().any(|s| (i.center - s.center).abs().cmple(s.size * 0.5).all());
        let draw = match i.kind {
            InteractiveKind::Window | InteractiveKind::Ladder => false,
            InteractiveKind::Vehicle => !covered,
            _ => true,
        };
        if !draw {
            commands.spawn((ic, Transform::from_translation(i.center), Visibility::Hidden, name));
            continue;
        }
        let mut sz = i.size.max(Vec3::splat(0.02));
        if i.kind == InteractiveKind::Water {
            sz.y = 0.05; // surface sheet at the top of the volume
        }
        let center = if i.kind == InteractiveKind::Water { i.center + Vec3::Y * (i.size.y * 0.5 - 0.025) } else { i.center };
        let mat = kind_mats
            .entry(i.kind as u8)
            .or_insert_with(|| {
                let col = interactive_color(i.kind);
                let mut m = pbr(i.material, col);
                if i.kind == InteractiveKind::Lamp {
                    m.unlit = true;
                    m.emissive = LinearRgba::rgb(4.0, 3.4, 2.2);
                }
                mats.add(m)
            })
            .clone();
        let key = [(sz.x * 1000.0) as i32, (sz.y * 1000.0) as i32, (sz.z * 1000.0) as i32];
        let mesh = mesh_cache.entry(key).or_insert_with(|| meshes.add(Cuboid::new(sz.x, sz.y, sz.z))).clone();
        commands.spawn((ic, Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(center), name));
    }

    // --- lights: point / spot; shadows only where flagged, max 1 point + 1 spot caster,
    // and never on lamps in full daylight (cost without visible benefit).
    let daylight = def.sun_lux > 5000.0 && !args.night;
    // Shadow budget. Measured on maps_overview_8 (debug): 1 point caster p50 72.5 ms, 0 point + 1 spot
    // 24.6 ms, none 19.0 ms -> point-light cube shadows are off by default (opt in with
    // CO_MAX_POINT_SHADOWS=1), at most one spot caster (CO_MAX_SPOT_SHADOWS).
    let cap = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(d);
    let (max_point, max_spot) = (cap("CO_MAX_POINT_SHADOWS", 0), cap("CO_MAX_SPOT_SHADOWS", 1));
    let (mut point_shadows, mut spot_shadows) = (0, 0);
    lights.lights.clear();
    for l in &def.lights {
        let col = lin(l.color);
        let tag = format!("{}#{}", if l.volumetric { "LampVol" } else { "Lamp" }, l.powered_by.unwrap_or(0));
        match l.spot_dir {
            Some(dir) => {
                let shadows = l.shadows && !daylight && spot_shadows < max_spot;
                spot_shadows += shadows as u32;
                commands.spawn((
                    SpotLight { intensity: l.intensity, range: l.range, color: col, shadows_enabled: shadows, outer_angle: 0.5, inner_angle: 0.3, ..default() },
                    Transform::from_translation(l.pos).looking_to(dir, if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y }),
                    Name::new(tag),
                ));
            }
            None => {
                let shadows = l.shadows && !daylight && point_shadows < max_point;
                point_shadows += shadows as u32;
                commands.spawn((PointLight { intensity: l.intensity, range: l.range, color: col, shadows_enabled: shadows, ..default() }, Transform::from_translation(l.pos), Name::new(tag)));
            }
        }
        lights.lights.push((l.pos, (l.intensity / 150_000.0).min(1.0), l.range, true, l.powered_by));
    }

    // --- sun / moon, ambient, sky colour
    let (sun_lux, sun_col, amb, amb_col) = if args.night && !canon_night {
        (1.5, Color::srgb(0.55, 0.65, 1.0), 35.0, Color::srgb(0.35, 0.42, 0.7))
    } else {
        (def.sun_lux, lin(def.sun_color), def.ambient, lin(def.ambient_color))
    };
    lights.sky = (sun_lux / 11000.0).sqrt().clamp(0.05, 1.0);
    commands.insert_resource(AmbientLight { color: amb_col, brightness: amb, ..default() });
    let fog_col = if args.night && !canon_night { Color::srgb(0.05, 0.06, 0.11) } else { lin(def.fog_color) };
    commands.insert_resource(ClearColor(fog_col));
    let sun_dir = def.sun_dir.normalize_or(Vec3::NEG_Y);
    commands.spawn((
        DirectionalLight { illuminance: sun_lux, color: sun_col, shadows_enabled: true, ..default() },
        Transform::from_translation(-sun_dir * 60.0).looking_to(sun_dir, Vec3::Y),
        CascadeShadowConfigBuilder { maximum_distance: 90.0, first_cascade_far_bound: 12.0, ..default() }.build(),
        Name::new("Sun"),
    ));

    // --- spawns
    spawns.player = def.player_spawn;
    spawns.player_yaw = def.player_yaw;
    spawns.bots = def.bots.iter().map(|b| (b.pos, b.yaw, b.patrol.clone())).collect();
    let c = def.bounds.center();
    for i in 0..args.stress {
        let a = i as f32 * 2.399;
        let r = 10.0 + (i % 7) as f32 * 4.0;
        let (x, z) = (c.x + a.cos() * r, c.z + a.sin() * r);
        let y = solids.ground_height(x, z, 50.0);
        spawns.bots.push((Vec3::new(x, y, z), a, vec![]));
    }
    telemetry.set("world_solids", def.solids.len() as f64);
    telemetry.set("world_interactives", def.interactives.len() as f64);
    telemetry.set("world_lights", def.lights.len() as f64);
    telemetry.set("world_shadow_casters", (point_shadows + spot_shadows + 1) as f64);
    telemetry.set("world_materials", (mat_cache.len() + kind_mats.len()) as f64);
    telemetry.set("world_build_ms", t0.elapsed().as_secs_f64() * 1000.0);
    commands.insert_resource(CurrentLevel(def));
}

/// Fog per weather/time on the camera (once, when it appears).
fn apply_fog(level: Option<Res<CurrentLevel>>, args: Res<Args>, info: Res<LevelInfo>, mut cams: Query<&mut DistanceFog, Added<MainCamera>>) {
    let Some(level) = level else { return };
    let l = &level.0;
    for mut fog in &mut cams {
        if args.night && !info.is_night {
            continue;
        }
        let forced_night = args.night && !CANON.iter().any(|c| c.0 == l.mission_id && c.6 == TimeOfDay::Night);
        if forced_night {
            continue;
        }
        fog.color = lin(l.fog_color);
        fog.falloff = FogFalloff::Linear { start: l.fog_start, end: l.fog_end };
    }
}

fn tick_level(mut level: ResMut<LevelInfo>, time: Res<Time>) {
    level.elapsed += time.delta_secs();
}
