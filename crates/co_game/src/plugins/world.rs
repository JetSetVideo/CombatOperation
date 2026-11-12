//! WORLD lane. Level construction: geometry, materials, lights, zones, spawns.
//! Wave 0: the "Proving Ground" test range used by every scenario until the
//! ten missions from `co_world` land.
use crate::cli::Args;
use crate::state::*;
use bevy::pbr::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use co_core::{Aabb, MaterialId};

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpawnPoints>().init_resource::<LevelInfo>().add_systems(PreStartup, build_level).add_systems(Update, tick_level.in_set(CoSet::Movement));
    }
}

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

pub struct Builder<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>,
    pub meshes: &'a mut Assets<Mesh>,
    pub mats: &'a mut Assets<StandardMaterial>,
    pub solids: &'a mut WorldSolids,
}

impl Builder<'_, '_, '_> {
    /// Axis-aligned solid block: render mesh + ballistic/LOS collider.
    pub fn block(&mut self, center: Vec3, size: Vec3, m: MaterialId) -> Entity {
        let color = material_color(m);
        let alpha = color.alpha() < 0.99;
        let mat = self.mats.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: if matches!(m, MaterialId::Steel | MaterialId::Glass) { 0.35 } else { 0.9 },
            metallic: if matches!(m, MaterialId::Steel | MaterialId::SheetMetal) { 0.6 } else { 0.0 },
            alpha_mode: if alpha { AlphaMode::Blend } else { AlphaMode::Opaque },
            ..default()
        });
        let e = self
            .commands
            .spawn((Mesh3d(self.meshes.add(Cuboid::new(size.x, size.y, size.z))), MeshMaterial3d(mat), Transform::from_translation(center), Name::new(format!("{m:?}"))))
            .id();
        let idx = self.solids.solids.len() as u32;
        self.solids.solids.push(Solid { aabb: Aabb::from_center_half(center, size * 0.5), material: m, chunk: idx, alive: true, entity: Some(e) });
        e
    }
}

fn build_level(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut solids: ResMut<WorldSolids>,
    mut spawns: ResMut<SpawnPoints>,
    mut level: ResMut<LevelInfo>,
    args: Res<Args>,
) {
    let night = args.night;
    *level = LevelInfo {
        mission_id: 0,
        name: "Proving Ground".into(),
        era_year: 1965,
        is_night: night,
        start_zone: Aabb::from_center_half(Vec3::new(0.0, 1.0, 22.0), Vec3::new(4.0, 1.0, 4.0)),
        end_zone: Aabb::from_center_half(Vec3::new(0.0, 1.0, -62.0), Vec3::new(4.0, 1.0, 4.0)),
        elapsed: 0.0,
    };
    // Ground (rendered plane; the collider floor is y = 0 implicitly).
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(220.0, 220.0))),
        MeshMaterial3d(mats.add(StandardMaterial { base_color: Color::srgb(0.62, 0.58, 0.42), perceptual_roughness: 1.0, ..default() })),
        Name::new("Ground"),
    ));
    let mut b = Builder { commands: &mut commands, meshes: &mut meshes, mats: &mut mats, solids: &mut solids };
    use MaterialId::*;
    // Crate cluster (wood) near the start.
    for (x, z, h) in [(-4.0, 12.0, 1.0), (-3.0, 12.0, 1.0), (-3.5, 12.0, 2.0), (5.0, 9.0, 1.2), (6.2, 9.0, 1.2)] {
        b.block(Vec3::new(x, h * 0.5 + if h > 1.5 { 0.5 } else { 0.0 }, z), Vec3::splat(1.0), Wood);
    }
    // Concrete wall with a gap, the first cover line.
    b.block(Vec3::new(-7.0, 1.1, 2.0), Vec3::new(10.0, 2.2, 0.3), Concrete);
    b.block(Vec3::new(8.0, 1.1, 2.0), Vec3::new(10.0, 2.2, 0.3), Concrete);
    // Plywood fence, thin, shoot-through.
    b.block(Vec3::new(0.0, 0.9, -6.0), Vec3::new(6.0, 1.8, 0.04), Plywood);
    // Steel plates and glass panes.
    b.block(Vec3::new(-10.0, 1.0, -8.0), Vec3::new(2.0, 2.0, 0.02), SheetMetal);
    b.block(Vec3::new(10.0, 1.2, -8.0), Vec3::new(3.0, 1.6, 0.02), Glass);
    // Brick house with door gap and flat concrete roof (height + interior).
    let (hx, hz) = (-14.0, -22.0);
    b.block(Vec3::new(hx, 1.6, hz - 4.0), Vec3::new(8.0, 3.2, 0.3), Brick);
    b.block(Vec3::new(hx - 4.0, 1.6, hz), Vec3::new(0.3, 3.2, 8.0), Brick);
    b.block(Vec3::new(hx + 4.0, 1.6, hz - 2.5), Vec3::new(0.3, 3.2, 3.0), Brick);
    b.block(Vec3::new(hx + 4.0, 1.6, hz + 2.5), Vec3::new(0.3, 3.2, 3.0), Brick);
    b.block(Vec3::new(hx, 1.6, hz + 4.0), Vec3::new(8.0, 3.2, 0.3), Brick);
    b.block(Vec3::new(hx, 3.35, hz), Vec3::new(8.6, 0.3, 8.6), ReinforcedConcrete);
    b.block(Vec3::new(hx + 1.5, 0.05, hz - 1.0), Vec3::new(0.6, 0.1, 3.0), Fabric);
    // Raised platform with steps (heights / overwatch).
    b.block(Vec3::new(14.0, 1.0, -24.0), Vec3::new(8.0, 2.0, 8.0), Concrete);
    for i in 0..4 {
        let h = 0.5 * (i + 1) as f32;
        b.block(Vec3::new(6.5 + i as f32, h * 0.5, -24.0), Vec3::new(1.0, h, 2.0), Concrete);
    }
    // Watchtower (wood legs, steel cabin) far end.
    for (dx, dz) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
        b.block(Vec3::new(4.0 + dx, 3.0, -46.0 + dz), Vec3::new(0.25, 6.0, 0.25), Wood);
    }
    b.block(Vec3::new(4.0, 6.1, -46.0), Vec3::new(3.0, 0.2, 3.0), Wood);
    b.block(Vec3::new(4.0, 6.8, -47.4), Vec3::new(3.0, 1.2, 0.1), SheetMetal);
    // Sandbag line and a water trough.
    for i in 0..6 {
        b.block(Vec3::new(-6.0 + i as f32 * 1.1, 0.35, -34.0), Vec3::new(1.0, 0.7, 0.6), Sand);
    }
    b.block(Vec3::new(-2.0, 0.4, -14.0), Vec3::new(3.0, 0.8, 1.0), Water);

    spawns.player = Vec3::new(0.0, 0.0, 22.0);
    spawns.player_yaw = 0.0;
    spawns.bots = vec![
        (Vec3::new(0.0, 0.0, -12.0), std::f32::consts::PI, vec![Vec3::new(0.0, 0.0, -12.0), Vec3::new(6.0, 0.0, -12.0)]),
        (Vec3::new(-14.0, 0.0, -22.0), std::f32::consts::PI, vec![]),
        (Vec3::new(14.0, 2.0, -24.0), std::f32::consts::PI, vec![Vec3::new(12.0, 2.0, -26.0), Vec3::new(16.0, 2.0, -22.0)]),
        (Vec3::new(4.0, 6.2, -46.0), std::f32::consts::PI, vec![]),
        (Vec3::new(-3.0, 0.0, -38.0), std::f32::consts::PI * 0.8, vec![Vec3::new(-3.0, 0.0, -38.0), Vec3::new(3.0, 0.0, -38.0)]),
    ];
    for i in 0..args.stress {
        let a = i as f32 * 2.399;
        let r = 10.0 + (i % 7) as f32 * 4.0;
        spawns.bots.push((Vec3::new(a.cos() * r, 0.0, -20.0 + a.sin() * r), a, vec![]));
    }

    // Lighting: day sun or night moon + lamps.
    let (sun_lux, sun_col, amb) = if night { (0.6, Color::srgb(0.55, 0.65, 1.0), 25.0) } else { (11000.0, Color::srgb(1.0, 0.95, 0.85), 450.0) };
    commands.insert_resource(AmbientLight { color: if night { Color::srgb(0.35, 0.42, 0.7) } else { Color::srgb(0.9, 0.92, 1.0) }, brightness: amb, ..default() });
    commands.spawn((
        DirectionalLight { illuminance: sun_lux, color: sun_col, shadows_enabled: true, ..default() },
        Transform::from_xyz(30.0, 50.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { maximum_distance: 90.0, first_cascade_far_bound: 12.0, ..default() }.build(),
        Name::new("Sun"),
    ));
    if night {
        for p in [Vec3::new(-14.0, 3.0, -17.5), Vec3::new(8.0, 3.5, -10.0), Vec3::new(4.0, 7.6, -45.0), Vec3::new(0.0, 3.0, 4.0)] {
            commands.spawn((
                PointLight { intensity: 120_000.0, range: 18.0, color: Color::srgb(1.0, 0.78, 0.45), shadows_enabled: true, ..default() },
                Transform::from_translation(p),
                Name::new("Lamp"),
            ));
        }
    }
}

fn tick_level(mut level: ResMut<LevelInfo>, time: Res<Time>) {
    level.elapsed += time.delta_secs();
}
