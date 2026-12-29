//! WORLD lane (MAPS). Level construction from `co_world::maps::level(args.mission)`
//! (fallback: level 0, the Proving Ground): solids (render mesh + `WorldSolids`
//! collider), interactives (`InteractiveC` + mesh), lamps (point/spot, few shadow
//! casters), sun/ambient/fog/sky from the level's time of day + weather, `Palette`,
//! `LevelInfo`, `SpawnPoints`, `WorldLights`.
//! Meshes are cached per size and materials per (material, colour): ~400 solids
//! cost a few dozen material assets. Materials are SHARED — clone before mutating.
use crate::cli::Args;
use crate::state::*;
use bevy::pbr::{CascadeShadowConfigBuilder, DistanceFog, FogFalloff, NotShadowCaster};
use bevy::prelude::*;
use co_core::{Aabb, MaterialId};
use co_world::{InteractiveKind, LevelDef, TimeOfDay, CANON};
use std::collections::HashMap;

mod trim;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        // Before any `maps::level()`: those are read from Startup on.
        co_world::maps::sets82::switch_rows_off(w8_off("F1"), w8_off("S2"));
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
        self.solids.solids.push(Solid { aabb: Aabb::from_center_half(center, size * 0.5), material: m, chunk: idx, alive: true, entity: Some(e), surface: co_core::Surface::of(m, &name.to_lowercase()) });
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

/// The rectangle `[x0, z0, x1, z1]` minus the holes, as rectangles that share their full edges (no cracks).
fn ground_strips(r: [f32; 4], holes: &[co_core::GroundHole]) -> Vec<[f32; 4]> {
    let cuts = |lo: f32, hi: f32, k: usize| {
        let mut v = vec![lo, hi];
        v.extend(holes.iter().flat_map(|h| [h.min[k], h.max[k]]).filter(|c| *c > lo && *c < hi));
        v.sort_by(f32::total_cmp);
        v.dedup();
        v
    };
    let (xs, zs) = (cuts(r[0], r[2], 0), cuts(r[1], r[3], 1));
    let mut out = Vec::new();
    for z in zs.windows(2) {
        for x in xs.windows(2) {
            let (cx, cz) = ((x[0] + x[1]) * 0.5, (z[0] + z[1]) * 0.5);
            if !holes.iter().any(|h| h.contains(cx, cz)) {
                out.push([x[0], z[0], x[1], z[1]]);
            }
        }
    }
    out
}

/// Two triangles a-b-c, a-c-d.
fn quad(t: &mut Vec<Vec3>, [a, b, c, d]: [Vec3; 4]) {
    t.extend([a, b, c, a, c, d]);
}

/// Vertical sides of a patch from its raised rim down to the plane.
fn patch_skirt(p: &co_core::HeightPatch, t: &mut Vec<Vec3>) {
    let mut side = |a: Vec3, b: Vec3| {
        if a.y > 0.01 || b.y > 0.01 {
            quad(t, [b, a, a.with_y(0.0), b.with_y(0.0)]);
        }
    };
    for i in 0..p.nx - 1 {
        side(p.point(i + 1, 0), p.point(i, 0));
        side(p.point(i, p.nz - 1), p.point(i + 1, p.nz - 1));
    }
    for i in 0..p.nz - 1 {
        side(p.point(0, i), p.point(0, i + 1));
        side(p.point(p.nx - 1, i + 1), p.point(p.nx - 1, i));
    }
}

/// Flat-shaded mesh from a triangle list.
fn flat_mesh(tris: &[Vec3]) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let normals: Vec<[f32; 3]> = tris.chunks_exact(3).flat_map(|t| [(t[1] - t[0]).cross(t[2] - t[0]).normalize_or(Vec3::Y).to_array(); 3]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, tris.iter().map(|p| p.to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, tris.iter().map(|p| [p.x, p.z]).collect::<Vec<_>>())
        .with_inserted_indices(Indices::U32((0..tris.len() as u32).collect()))
}

/// Above this sun the lamps do not matter: no cones, no conversion, no lamp shadows.
const DAYLIGHT_LUX: f32 = 5000.0;
/// How far a lamp head hangs beside the solid post that would block its own light.
const LAMP_ARM_M: f32 = 0.9;

/// F2: every white or amber lamp under the open sky, 3.9 to 12 m over the floor, shines DOWN in a cone instead of all
/// round (house lanterns hang lower: they light their wall). Its shade sends the upper half of the light down too: x 2. A head that stood on a solid post moves out on an arm with its lantern, else the post would shade its own pool.
/// Neon, signal lights and rooms keep their omni light. Data with a `spot_dir` is left alone. Returns the number changed.
fn hang_street_lamps(def: &mut LevelDef) -> usize {
    let mut n = 0;
    let centre = def.bounds.center();
    for i in 0..def.lights.len() {
        let l = def.lights[i].clone();
        if l.spot_dir.is_some() || l.intensity < 25_000.0 || l.color[0] < 0.3 || l.color[1] < 0.3 {
            continue;
        }
        let boxes = || def.solids.iter().map(|s| (Aabb::from_center_half(s.center, s.size * 0.5), s.size));
        let up = co_core::Ray::new(l.pos, Vec3::Y);
        if boxes().any(|(b, _)| b.contains(l.pos) || b.ray(&up, 40.0).is_some()) {
            continue; // indoors
        }
        let down = co_core::Ray::new(l.pos, Vec3::NEG_Y);
        let thin = |s: Vec3| s.x < 0.6 && s.z < 0.6;
        let post = boxes().any(|(b, s)| thin(s) && b.ray(&down, 1.0).is_some());
        let floor = boxes().filter(|(_, s)| !thin(*s)).filter_map(|(b, _)| b.ray(&down, 60.0).map(|h| h.t_enter)).fold(l.pos.y, f32::min);
        if !(3.9..=12.0).contains(&floor) {
            continue;
        }
        if post {
            let to = centre - l.pos;
            let out = if to.x.abs() > to.z.abs() { Vec3::X * to.x.signum() } else { Vec3::Z * to.z.signum() } * LAMP_ARM_M;
            for p in def.props.iter_mut().filter(|p| p.center.distance(l.pos) < 0.7) {
                p.center += out;
            }
            for it in def.interactives.iter_mut().filter(|it| Some(it.id) == l.powered_by) {
                it.center += out;
            }
            let size = out.abs().max(Vec3::splat(0.07));
            def.props.push(co_world::PropDef { shape: co_world::PropShape::Box, center: l.pos + out * 0.5 + Vec3::Y * 0.12, size, rot: Vec3::ZERO, color: [0.012, 0.012, 0.015], material: MaterialId::Steel, emissive: 0.0, tag: "lamp arm".into() });
            def.lights[i].pos += out;
        }
        def.lights[i].spot_dir = Some(Vec3::NEG_Y);
        def.lights[i].cone_deg = if floor < 6.0 { 50.0 } else { 45.0 };
        def.lights[i].intensity *= 2.0;
        n += 1;
    }
    n
}

/// Part of a spot lamp's own fixture: it must not shade the lamp's own cone.
fn is_fixture(lights: &[co_world::LightDef], p: Vec3, tag: &str) -> bool {
    lights.iter().filter(|l| l.spot_dir.is_some()).any(|l| p.distance(l.pos) < 0.9 || tag.contains("post") && (p - l.pos).with_y(0.0).length() < 0.4 && p.y < l.pos.y)
}

/// Vertex-coloured mesh of `co_world::grown`.
fn grown_mesh(m: co_world::grown::GrownMesh) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let uv: Vec<[f32; 2]> = m.pos.iter().map(|p| [p[0] + p[2], p[1]]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, bevy::render::render_asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.rgba)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(m.idx))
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
    mut env: ResMut<Environment>,
    args: Res<Args>,
) {
    let t0 = std::time::Instant::now();
    let mut def = co_world::maps::level(args.mission).or_else(|| co_world::maps::level(0)).expect("level 0 always exists");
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

    *env = Environment::of_level(&def, canon.map_or(co_world::Weather::Clear, |c| c.7), night);
    (solids.terrain, solids.ground_surface, solids.ground_material) = (def.terrain(), env.surface, Some(def.ground));

    // Street lamps become spots with a drawn cone (F2), before anything reads the level: page, guards and props see one lamp.
    let lamps_lit = night || def.sun_lux <= DAYLIGHT_LUX;
    let hung = if lamps_lit && !w6_off("F2") { hang_street_lamps(&mut def) } else { 0 };
    telemetry.set("world_lamps_hung", hung as f64);
    for l in def.lights.iter().filter(|l| l.spot_dir.is_some()) {
        info!("lamp cone at {:.1} {:.0} lm {:.0} deg", l.pos, l.intensity, l.cone_deg);
    }

    // --- ground (rendered plane; the collider floor is y = 0 implicitly)
    let size = def.bounds.max - def.bounds.min;
    let gc = def.bounds.center();
    let ground_mat = mats.add(StandardMaterial { base_color: lin(def.ground_color), perceptual_roughness: 1.0, ..default() });
    let outer = [gc.x - size.x * 0.5 - 40.0, gc.z - size.z * 0.5 - 40.0, gc.x + size.x * 0.5 + 40.0, gc.z + size.z * 0.5 + 40.0];
    if def.ground_holes.is_empty() {
        commands.spawn((Mesh3d(meshes.add(Plane3d::default().mesh().size(size.x + 80.0, size.z + 80.0))), MeshMaterial3d(ground_mat.clone()), Transform::from_xyz(gc.x, 0.0, gc.z), Name::new("Ground")));
    } else {
        // Same plane with the holes cut out, plus the walls of the holes.
        let mut tris = Vec::new();
        for [x0, z0, x1, z1] in ground_strips(outer, &def.ground_holes) {
            quad(&mut tris, [Vec3::new(x0, 0.0, z0), Vec3::new(x0, 0.0, z1), Vec3::new(x1, 0.0, z1), Vec3::new(x1, 0.0, z0)]);
        }
        commands.spawn((Mesh3d(meshes.add(flat_mesh(&tris))), MeshMaterial3d(ground_mat.clone()), Transform::default(), Name::new("Ground")));
        let mut walls = Vec::new();
        for h in &def.ground_holes {
            let (y, [x0, z0], [x1, z1]) = (co_core::terrain::HOLE_FLOOR_Y, h.min, h.max);
            let c = [Vec3::new(x0, 0.0, z0), Vec3::new(x1, 0.0, z0), Vec3::new(x1, 0.0, z1), Vec3::new(x0, 0.0, z1)];
            for i in 0..4 {
                let (a, b) = (c[i], c[(i + 1) % 4]);
                quad(&mut walls, [a, b, b.with_y(y), a.with_y(y)]);
            }
        }
        let wall_mat = mats.add(StandardMaterial { base_color: lin(def.ground_color.map(|v| v * 0.6)), perceptual_roughness: 1.0, double_sided: true, cull_mode: None, ..default() });
        commands.spawn((Mesh3d(meshes.add(flat_mesh(&walls))), MeshMaterial3d(wall_mat), Transform::default(), Name::new("GroundHoleWalls")));
    }
    for p in &def.height_patches {
        let mut tris: Vec<Vec3> = p.triangles().into_iter().flatten().collect();
        patch_skirt(p, &mut tris);
        let mat = p.color.map_or_else(|| ground_mat.clone(), |c| mats.add(pbr(p.material, lin(c))));
        commands.spawn((Mesh3d(meshes.add(flat_mesh(&tris))), MeshMaterial3d(mat), Transform::default(), Name::new(format!("GroundPatch {:?}", p.material))));
    }

    // --- solids (cached meshes per size, materials per (material, colour))
    let mut mesh_cache: HashMap<[i32; 3], Handle<Mesh>> = HashMap::new();
    let mut mat_cache: HashMap<(u8, [u32; 3]), Handle<StandardMaterial>> = HashMap::new();
    let first_solid = solids.solids.len();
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

    // One inert entry per height patch: rays that end on it return this index (material lookup).
    solids.patch_solid.clear();
    for p in &def.height_patches {
        let (lo, hi) = (p.h.iter().copied().fold(f32::INFINITY, f32::min), p.h.iter().copied().fold(f32::NEG_INFINITY, f32::max));
        let aabb = Aabb::new(Vec3::new(p.min[0], lo, p.min[1]), Vec3::new(p.max()[0], hi, p.max()[1]));
        let i = solids.solids.len();
        solids.patch_solid.push(i);
        solids.solids.push(Solid { aabb, material: p.material, chunk: u32::MAX, alive: false, entity: None, surface: co_core::Surface::of(p.material, "") });
    }

    let rows = trim::rows();
    if rows.f1 {
        telemetry.set("world_stripes_cut", co_world::maps::kit_f::cut_at_doors(&mut def) as f64);
    }
    // --- props: decorative set dressing (no collider). One unit mesh per shape, scaled per prop.
    {
        use co_world::PropShape;
        let mut shape_mesh: HashMap<u8, Handle<Mesh>> = HashMap::new();
        let mut prop_mats: HashMap<([u32; 3], u32, u8), Handle<StandardMaterial>> = HashMap::new();
        let water_draws = !w8_off("R3");
        for p in def.props.iter().filter(|p| !(water_draws && super::water::shape::is_painted(p))) {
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
            let mut ec = commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat),
                Transform { translation: p.center, rotation: rot, scale: p.size.max(Vec3::splat(0.001)) },
                Name::new(format!("Prop {:?} {}", p.shape, p.tag)),
            ));
            if is_fixture(&def.lights, p.center, &p.tag) {
                ec.insert(NotShadowCaster);
            }
        }
        telemetry.set("world_props", def.props.len() as f64);
    }

    // --- frames, junctions, crate boards (wave 8, F1 F2 F3)
    let mut finishes = trim::Finishes::default();
    trim::spawn(&mut def, rows, first_solid, &solids, &mut commands, &mut meshes, &mut mats, &mut finishes, &mut telemetry);

    // --- grown things (wave 6, I1 far ring, I2 boats, I3 plants): one mesh per kind, one white material, colours in the vertices
    if !def.grown.is_empty() {
        let mut m = pbr(co_core::MaterialId::Wood, Color::WHITE);
        // Leaves carry the normal of the crown they sit on: draw both sides, never flip.
        (m.cull_mode, m.double_sided) = (None, false);
        let mat = mats.add(m);
        // The far landscape (I1): flat paper tones, no fog, no shadow.
        let far = mats.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, cull_mode: None, ..default() });
        let mut kinds: HashMap<co_world::grown::Grown, Handle<Mesh>> = HashMap::new();
        for g in &def.grown {
            let mesh = kinds.entry(g.what).or_insert_with(|| meshes.add(grown_mesh(g.what.mesh()))).clone();
            let ring = matches!(g.what, co_world::grown::Grown::Ring(_));
            let mut e = commands.spawn((Mesh3d(mesh), MeshMaterial3d(if ring { far.clone() } else { mat.clone() }), Transform { translation: g.pos, rotation: g.quat(), scale: Vec3::splat(g.scale) }, Name::new(format!("Grown {:?}", g.what))));
            if ring {
                e.insert(bevy::pbr::NotShadowCaster);
            }
        }
        telemetry.set("world_grown", def.grown.len() as f64);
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
        let (mesh, mat) = if i.kind == InteractiveKind::Door && rows.f1 {
            // F1: the leaf sits on the door's own entity, so whoever turns the door turns all of it
            (meshes.add(trim::leaf_mesh(&co_world::maps::kit_f::leaf(&def, i.id, rows), i.size)), trim::leaf_finish(&mut finishes, &mut mats))
        } else {
            (mesh_cache.entry(key).or_insert_with(|| meshes.add(Cuboid::new(sz.x, sz.y, sz.z))).clone(), mat)
        };
        let mut ec = commands.spawn((ic, Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(center), name));
        if i.kind == InteractiveKind::Lamp {
            ec.insert(NotShadowCaster); // the bulb sits on its own light
        }
    }

    // --- lights: point / spot. RENDER decides every 0.3 s which one or two spots cast (`render/lamps.rs`), the others
    // draw an ink shadow. Point lights never cast: a shadow cube cost p50 72.5 ms against 24.6 for a spot (debug build).
    lights.lights.clear();
    for l in &def.lights {
        let col = lin(l.color);
        let mut wl = WorldLight::new(l.pos, (l.intensity / 150_000.0).min(1.0), l.range, l.powered_by);
        let tag = format!("{}#{}", if l.volumetric { "LampVol" } else { "Lamp" }, l.powered_by.unwrap_or(0));
        match l.spot_dir {
            Some(dir) => {
                let (inner, outer) = l.cone_rad();
                wl.cone = Some(co_ai::Cone { dir: dir.normalize_or(Vec3::NEG_Y), inner, outer });
                // F2 off = gate 6.0: the first flagged spot casts, for good
                let old_caster = w6_off("F2") && l.shadows && lamps_lit && !lights.lights.iter().any(|w| w.draws_shadow == LampShadow::Map);
                if old_caster {
                    wl.draws_shadow = LampShadow::Map;
                }
                commands.spawn((
                    SpotLight { intensity: l.intensity, range: l.range, color: col, shadows_enabled: old_caster, outer_angle: outer, inner_angle: inner, ..default() },
                    Transform::from_translation(l.pos).looking_to(dir, if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y }),
                    Name::new(tag),
                ));
            }
            None => {
                commands.spawn((PointLight { intensity: l.intensity, range: l.range, color: col, shadows_enabled: false, ..default() }, Transform::from_translation(l.pos), Name::new(tag)));
            }
        }
        lights.lights.push(wl);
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
    lights.sun_dir = sun_dir;
    commands.spawn((
        DirectionalLight { illuminance: sun_lux, color: sun_col, shadows_enabled: true, ..default() },
        Transform::from_translation(-sun_dir * 60.0).looking_to(sun_dir, Vec3::Y),
        CascadeShadowConfigBuilder { maximum_distance: 90.0, first_cascade_far_bound: 12.0, ..default() }.build(),
        Name::new("Sun"),
    ));

    // --- spawns (`CO_LIGHT_SPAWN=x,y,z[,yaw deg]`: the agent starts under a lamp or before a wall, for captures)
    let at: Vec<f32> = std::env::var("CO_LIGHT_SPAWN").unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect();
    spawns.player = if let [x, y, z, ..] = at[..] { Vec3::new(x, y, z) } else { def.player_spawn };
    spawns.player_yaw = at.get(3).map_or(def.player_yaw, |d| d.to_radians());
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
    telemetry.set("world_shadow_casters", 1.0); // the sun; lamps: `spot_casters`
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

fn tick_level(mut level: ResMut<LevelInfo>, mut env: ResMut<Environment>, time: Res<Time>) {
    level.elapsed += time.delta_secs();
    env.now = time.elapsed_secs();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_cover_the_ground_except_the_holes() {
        let h = |a: [f32; 2], b: [f32; 2]| co_core::GroundHole { min: a, max: b, water_y: None };
        let holes = [h([-5.0, 2.0], [5.0, 20.0]), h([-20.0, -20.0], [-3.0, -8.0])];
        let s = ground_strips([-10.0, -10.0, 10.0, 10.0], &holes);
        let area: f32 = s.iter().map(|r| (r[2] - r[0]) * (r[3] - r[1])).sum();
        assert!((area - (400.0 - 80.0 - 14.0)).abs() < 1e-3, "{area}");
        for i in 0..400 {
            let (x, z) = (-9.95 + (i % 20) as f32, -9.95 + (i / 20) as f32);
            let n = s.iter().filter(|r| x > r[0] && x < r[2] && z > r[1] && z < r[3]).count();
            assert_eq!(n, usize::from(!holes.iter().any(|h| h.contains(x, z))), "{x} {z}");
        }
    }

    /// A raised patch: feet, bullets and sight stop at the same height, and a ray returns an index that carries the material.
    #[test]
    fn a_raised_patch_is_one_surface_for_feet_bullets_and_sight() {
        let ramp = co_core::HeightPatch::ramp([-2.0, -12.0], [2.0, 0.0], [2.4, 2.4, 0.0, 0.0], MaterialId::Wood);
        let mut w = WorldSolids { terrain: co_core::Terrain { holes: vec![], patches: vec![ramp] }, ..Default::default() };
        w.solids.push(Solid { aabb: Aabb::from_center_half(Vec3::ZERO, Vec3::ONE), material: MaterialId::Wood, chunk: u32::MAX, alive: false, entity: None, surface: co_core::Surface::Wood });
        w.patch_solid.push(0);
        for i in 0..200 {
            let (x, z) = (-1.9 + 3.8 * (i % 20) as f32 / 19.0, -11.9 + 11.8 * (i / 20) as f32 / 9.0);
            let down = co_core::Ray::new(Vec3::new(x, 6.0, z), Vec3::NEG_Y);
            let feet = w.ground_height(x, z, 6.0);
            let (m, bullet) = w.ground_ray(&down, 20.0).unwrap();
            let (idx, sight) = w.raycast(&down, 20.0).unwrap();
            assert!((6.0 - bullet.t_enter - feet).abs() < 1e-3 && (sight.t_enter - bullet.t_enter).abs() < 1e-4, "{x} {z}");
            assert_eq!((m, w.solids[idx].material, w.surface_at(x, z, 6.0)), (MaterialId::Wood, MaterialId::Wood, co_core::Surface::Wood));
        }
        assert!(w.raycast(&co_core::Ray::new(Vec3::new(8.0, 3.0, 0.0), Vec3::NEG_Y), 20.0).is_none(), "the plane stays out");
    }

    /// Which lamps become cones, and that a head on a solid post moves off it together with its lantern and switch node.
    #[test]
    fn street_lamps_shine_down_lanterns_and_neon_do_not() {
        let count = [(1, 2), (4, 8), (8, 4), (11, 4)];
        for (id, want) in count {
            let old = co_world::maps::level(id).unwrap();
            let mut d = old.clone();
            assert_eq!(hang_street_lamps(&mut d), want, "M{id}");
            assert_eq!(d.lights.len(), old.lights.len());
            for (a, b) in old.lights.iter().zip(&d.lights) {
                if a == b {
                    continue;
                }
                assert!(b.spot_dir == Some(Vec3::NEG_Y) && a.color[1] > 0.3 && a.pos.distance(b.pos) < 1.0, "M{id} {:?}", a.pos);
                // PROPS matches the lamp's node, its light and the registry by place
                let node = d.interactives.iter().find(|i| Some(i.id) == b.powered_by).unwrap();
                assert!(node.center.distance(b.pos) < 0.01, "M{id} {:?} {:?}", node.center, b.pos);
                let down = co_core::Ray::new(b.pos, Vec3::NEG_Y);
                assert!(d.solids.iter().all(|s| Aabb::from_center_half(s.center, s.size * 0.5).ray(&down, 2.0).is_none()), "M{id}: shaded by its own post at {:?}", b.pos);
            }
        }
        assert_eq!(hang_street_lamps(&mut co_world::maps::level(10).unwrap()), 0, "medina lanterns are omni");
    }

    /// M11 shows water and a bullet there reports Water; feet, navigation and bullets agree on the bed.
    #[test]
    fn m11_water_is_one_truth() {
        let def = co_world::maps::level(11).unwrap();
        let w = WorldSolids { terrain: def.terrain(), ..Default::default() };
        let down = |x: f32, z: f32| w.ground_ray(&co_core::Ray::new(Vec3::new(x, 3.0, z), Vec3::NEG_Y), 20.0).unwrap();
        for (x, z) in [(0.0, 67.5), (-30.0, -67.0), (30.0, -67.0)] {
            let (m, h) = down(x, z);
            let y = 3.0 - h.t_enter;
            assert!(m == MaterialId::Water && y < -0.1 && w.ground_height(x, z, 0.0) < y - 0.3, "{x} {z}: {m:?} at {y}");
            assert_eq!(w.surface_at(x, z, 0.0), co_core::Surface::Water);
        }
        assert_eq!((down(0.0, 58.0).0, w.ground_height(0.0, -66.0, 0.0)), (MaterialId::Dirt, 0.0));
    }
}
