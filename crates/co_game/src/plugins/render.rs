//! RENDER lane (graphic specialist + artist #1, inks & tones).
//!
//! Comic / manga / bande-dessinée look on top of Bevy 0.16:
//! * Cel shading: every lit `StandardMaterial` mesh is swapped (on `Added`) for a
//!   `CelMaterial = ExtendedMaterial<StandardMaterial, CelExt>` that re-quantises
//!   the light Bevy computed (shadows kept) into 3-4 flat tones + specular stamp +
//!   rim line (`assets/shaders/render/cel.wgsl`). Water solids get bands + foam.
//! * Ink pass: a render-graph node after tonemapping (`ink_post.wgsl`) reading the
//!   depth + normal prepass: outlines, halftone, hatching, paper, palette tint,
//!   suppression, flash, thermal, night vision. All screen-space.
//! * Retina adaptation: CPU ray-cast light at the camera -> `CameraFx.eye_target`,
//!   integrated into `CameraFx.eye_adaptation` (dark adaptation slower than light
//!   adaptation) -> camera `Exposure` + scotopic shift in the ink pass.
//! * Night volumetrics: `VolumetricFog` (camera) + `VolumetricLight` (lamps, moon)
//!   + one `FogVolume` box over the level (ray-marched, Bevy built-in).
//!
//! Debug keys: F5 thermal, F6 night vision, F7 cycles post modes. Env switches:
//! `CO_RENDER_TEST_FLASH=1`, `CO_RENDER_MODE=0..4`, `CO_RENDER_CEL=0`,
//! `CO_RENDER_VOLUMETRIC=0`, `CO_RENDER_THERMAL=1`, `CO_RENDER_NV=1`; perf A/B only:
//! `CO_RENDER_PREPASS=0`, `CO_RENDER_POST_REPEAT=N`, `CO_RENDER_VOL_STEPS`, `CO_RENDER_VOL_LIGHTS`.
use crate::state::*;
use bevy::core_pipeline::core_3d::graph::{Core3d, Node3d};
use bevy::core_pipeline::fullscreen_vertex_shader::fullscreen_shader_vertex_state;
use bevy::core_pipeline::prepass::{DepthPrepass, NormalPrepass, ViewPrepassTextures};
use bevy::ecs::query::QueryItem;
use bevy::pbr::{ExtendedMaterial, FogVolume, MaterialExtension, VolumetricFog, VolumetricLight};
use bevy::prelude::*;
use bevy::render::camera::Exposure;
use bevy::render::mesh::MeshAabb;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::render_graph::{NodeRunError, RenderGraphApp, RenderGraphContext, RenderLabel, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice};
use bevy::render::view::ViewTarget;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::RenderApp;
use std::collections::HashMap;

const CEL_SHADER: &str = "shaders/render/cel.wgsl";
const POST_SHADER: &str = "shaders/render/ink_post.wgsl";

/// Day exposure (Bevy default "Blender" EV100) and how many EV a fully
/// night-adapted eye gains. Game-tuned, not physiological (real: ~20 EV, minutes).
pub const BASE_EV100: f32 = 10.2;
pub const EYE_EV_GAIN: f32 = 5.0;
/// Time constants (s). Dark adaptation (eye -> 1) is SLOWER than light adaptation.
pub const TAU_DARK: f32 = 2.6;
pub const TAU_LIGHT: f32 = 0.9;

/// Volumetric budget (measured: 4 lamps x 40 steps cost ~20 ms at 3200x1800).
pub const VOL_STEPS: u32 = 16;
pub const VOL_POINT_LIGHTS: u32 = 2;

pub type CelMaterial = ExtendedMaterial<StandardMaterial, CelExt>;

/// GPU-side uniform structs. Private module so the `check` fns that encase's
/// `ShaderType` derive emits do not raise dead-code warnings.
mod gpu {
    #![allow(dead_code)]
    use bevy::prelude::*;
    use bevy::render::extract_component::ExtractComponent;
    use bevy::render::render_resource::ShaderType;

    #[derive(Clone, Copy, Debug, Default, Reflect, ShaderType)]
    pub struct CelParams {
        /// x bands, y specular stamp, z rim, w kind (0 solid, 1 water)
        pub p0: Vec4,
        /// x heat 0..1, y thermal view on, z foam width (m), w night
        pub p1: Vec4,
        pub bmin: Vec4,
        pub bmax: Vec4,
    }

    /// Camera-side settings for the ink pass (extracted to the render world).
    #[derive(Component, Clone, Copy, Default, ExtractComponent, ShaderType)]
    pub struct InkPostSettings {
        pub a: Vec4,
        pub b: Vec4,
        pub c: Vec4,
        pub d: Vec4,
        pub paper: Vec4,
        pub ink: Vec4,
        pub tint: Vec4,
        pub e: Vec4,
    }
}
pub use gpu::{CelParams, InkPostSettings};

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct CelExt {
    #[uniform(100)]
    pub params: CelParams,
}

impl MaterialExtension for CelExt {
    fn fragment_shader() -> ShaderRef {
        CEL_SHADER.into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        CEL_SHADER.into()
    }
}

/// Post modes cycled by F7.
pub const MODE_NAMES: [&str; 5] = ["full", "outline", "halftone", "hatching", "off"];

#[derive(Resource)]
pub struct RenderLook {
    pub mode: u32,
    pub cel_enabled: bool,
    pub volumetric: bool,
    pub test_flash: bool,
    pub test_flash_val: f32,
    pub test_flash_done: bool,
    pub night: bool,
    pub thermal_applied: bool,
    pub eye_init: bool,
    pub scene_light: f32,
    /// (std material id, kind, heat bits) -> cel handle; water keyed per entity.
    cache: HashMap<(AssetId<StandardMaterial>, u32, u32), Handle<CelMaterial>>,
    /// std material id -> cel handles built from it (to mirror later edits).
    mirrors: HashMap<AssetId<StandardMaterial>, Vec<Handle<CelMaterial>>>,
    pub swapped: u32,
}

fn env_flag(k: &str) -> Option<bool> {
    std::env::var(k).ok().map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
}

pub struct RenderPlugin;

impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        let mode = std::env::var("CO_RENDER_MODE").ok().and_then(|v| v.parse().ok()).unwrap_or(0u32).min(4);
        app.add_plugins(MaterialPlugin::<CelMaterial>::default())
            .add_plugins((ExtractComponentPlugin::<InkPostSettings>::default(), UniformComponentPlugin::<InkPostSettings>::default()))
            .insert_resource(RenderLook {
                mode,
                cel_enabled: env_flag("CO_RENDER_CEL").unwrap_or(true),
                volumetric: env_flag("CO_RENDER_VOLUMETRIC").unwrap_or(true),
                test_flash: env_flag("CO_RENDER_TEST_FLASH").unwrap_or(false),
                test_flash_val: 0.0,
                test_flash_done: false,
                night: false,
                thermal_applied: false,
                eye_init: false,
                scene_light: 1.0,
                cache: HashMap::new(),
                mirrors: HashMap::new(),
                swapped: 0,
            })
            .add_systems(PostStartup, (detect_night, spawn_fog_volume).chain())
            .add_systems(Update, (setup_camera, swap_materials, mirror_material_edits, mark_volumetric_lights, debug_keys).in_set(CoSet::Camera))
            .add_systems(Update, (eye_adaptation, update_post_settings, sync_thermal_materials).chain().after(CoSet::Camera).before(CoSet::Hud));

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_render_graph_node::<ViewNodeRunner<InkPostNode>>(Core3d, InkPostLabel)
            .add_render_graph_edges(Core3d, (Node3d::Tonemapping, InkPostLabel, Node3d::EndMainPassPostProcessing));
    }

    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.init_resource::<InkPostPipeline>();
    }
}

// ============================================================================
// Pure rules (unit tested below)
// ============================================================================

/// Tone ladder of the cel shader (mirror of `cel_tone` in cel.wgsl, without the
/// AA band): light ratio `t` (received / full sun+sky key) -> flat tone.
#[cfg_attr(not(test), allow(dead_code))]
pub fn cel_tone(t: f32, bands: u32) -> f32 {
    let st = |e: f32| if t >= e { 1.0 } else { 0.0 };
    let tone = 0.08 + 0.22 * st(0.05) + 0.25 * st(0.30) + 0.45 * st(0.62);
    if bands >= 4 && t >= 1.35 {
        t.max(1.0)
    } else {
        tone
    }
}

/// Scene light 0..~ at the eye -> adaptation target (0 = day-adapted, 1 = fully
/// night-adapted). Log mapping: >= 0.6 -> 0, <= 0.03 -> 1.
pub fn eye_target_from_light(l: f32) -> f32 {
    let hi = 0.6f32.log2();
    let lo = 0.03f32.log2();
    ((hi - l.max(1e-4).log2()) / (hi - lo)).clamp(0.0, 1.0)
}

/// One integration step of the retina. Going darker (target > current) uses the
/// slow dark-adaptation constant, going brighter the fast light constant.
pub fn adapt_step(current: f32, target: f32, dt: f32) -> f32 {
    let tau = if target > current { TAU_DARK } else { TAU_LIGHT };
    current + (target - current) * (1.0 - (-dt / tau).exp())
}

/// Exposure the camera uses for a given adaptation state.
pub fn ev100_for(eye: f32) -> f32 {
    BASE_EV100 - EYE_EV_GAIN * eye.clamp(0.0, 1.0)
}

/// Contribution of one lamp at distance `d` (quadratic falloff to 0 at range),
/// multiplied by `vis` (1 visible, small when a solid blocks the CPU ray).
pub fn lamp_light(intensity: f32, d: f32, range: f32, vis: f32) -> f32 {
    if range <= 0.0 || d >= range {
        return 0.0;
    }
    let k = 1.0 - d / range;
    intensity * k * k * vis
}

/// Heat ramp used by the thermal pass (mirror of `heat_ramp` in ink_post.wgsl).
#[cfg_attr(not(test), allow(dead_code))]
pub fn heat_ramp(h: f32) -> [f32; 3] {
    let x = h.clamp(0.0, 1.0);
    let stops: [(f32, [f32; 3]); 6] = [
        (0.0, [0.02, 0.01, 0.08]),
        (0.2, [0.30, 0.02, 0.45]),
        (0.45, [0.85, 0.10, 0.12]),
        (0.65, [1.00, 0.55, 0.05]),
        (0.85, [1.00, 0.95, 0.55]),
        (1.0, [1.00, 1.00, 1.00]),
    ];
    for w in stops.windows(2) {
        let (a, ca) = w[0];
        let (b, cb) = w[1];
        if x <= b {
            let f = (x - a) / (b - a);
            return [ca[0] + (cb[0] - ca[0]) * f, ca[1] + (cb[1] - ca[1]) * f, ca[2] + (cb[2] - ca[2]) * f];
        }
    }
    [1.0, 1.0, 1.0]
}

/// Heat signature per mesh: people hot (skin hottest), everything else ambient.
pub fn heat_for(is_actor: bool, base_lum: f32) -> f32 {
    if is_actor {
        // dark boots/gear read cooler than bare skin
        0.72 + 0.26 * base_lum.clamp(0.0, 1.0).sqrt()
    } else {
        0.0
    }
}

// ============================================================================
// Main-world systems
// ============================================================================

fn detect_night(mut look: ResMut<RenderLook>, level: Res<LevelInfo>, args: Res<crate::cli::Args>) {
    look.night = level.is_night || args.night;
}

/// One fog box over the level: horizontal extent = union of `WorldSolids` (+10 m
/// margin, min 60 m), height = tallest solid + 6 m (min 12 m).
pub fn fog_box(solids: &[(Vec3, Vec3)]) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (a, b) in solids {
        lo = lo.min(*a);
        hi = hi.max(*b);
    }
    if solids.is_empty() {
        lo = Vec3::new(-40.0, 0.0, -40.0);
        hi = Vec3::new(40.0, 10.0, 40.0);
    }
    let c = Vec3::new((lo.x + hi.x) * 0.5, 0.0, (lo.z + hi.z) * 0.5);
    let size = Vec3::new((hi.x - lo.x + 20.0).max(60.0), (hi.y.max(0.0) + 6.0).max(12.0), (hi.z - lo.z + 20.0).max(60.0));
    (Vec3::new(c.x, size.y * 0.5 - 0.5, c.z), size)
}

fn spawn_fog_volume(mut commands: Commands, look: Res<RenderLook>, solids: Res<WorldSolids>, mut tel: ResMut<Telemetry>) {
    if !(look.night && look.volumetric) {
        return;
    }
    let boxes: Vec<(Vec3, Vec3)> = solids.solids.iter().map(|s| (s.aabb.min, s.aabb.max)).collect();
    let (center, size) = fog_box(&boxes);
    tel.set("render.fog_volume_x", size.x as f64);
    tel.set("render.fog_volume_z", size.z as f64);
    commands.spawn((
        Name::new("RenderFogVolume"),
        FogVolume {
            fog_color: Color::srgb(0.55, 0.62, 0.80),
            density_factor: 0.035,
            absorption: 0.25,
            scattering: 0.35,
            scattering_asymmetry: 0.6,
            light_intensity: 1.0,
            ..default()
        },
        Transform::from_translation(center).with_scale(size),
    ));
}

fn setup_camera(mut commands: Commands, look: Res<RenderLook>, cams: Query<Entity, Added<MainCamera>>) {
    for e in &cams {
        let mut ec = commands.entity(e);
        ec.insert((Msaa::Off, InkPostSettings::default(), Exposure { ev100: BASE_EV100 }));
        // CO_RENDER_PREPASS=0 (perf A/B only): no prepass -> the ink node skips itself.
        if env_flag("CO_RENDER_PREPASS") != Some(false) {
            ec.insert((DepthPrepass, NormalPrepass));
        }
        if look.night && look.volumetric {
            let steps = std::env::var("CO_RENDER_VOL_STEPS").ok().and_then(|v| v.parse().ok()).unwrap_or(VOL_STEPS);
            ec.insert(VolumetricFog { ambient_color: Color::srgb(0.4, 0.5, 0.8), ambient_intensity: 0.02, jitter: 0.5, step_count: steps });
        }
    }
}

fn mark_volumetric_lights(
    mut commands: Commands,
    look: Res<RenderLook>,
    points: Query<(Entity, Option<&Name>), Or<(Added<PointLight>, Added<SpotLight>)>>,
    dirs: Query<Entity, Added<DirectionalLight>>,
    mut n: Local<u32>,
) {
    if !(look.night && look.volumetric) {
        return;
    }
    let cap = std::env::var("CO_RENDER_VOL_LIGHTS").ok().and_then(|v| v.parse().ok()).unwrap_or(VOL_POINT_LIGHTS);
    // MAPS names lights flagged `LightDef.volumetric` "LampVol#<id>": those first;
    // any other lamp only while under the cap. Each volumetric light = one more
    // full-screen ray-march (measured ~6 ms per 40-step lamp at 3200x1800).
    let mut ordered: Vec<(Entity, bool)> = points.iter().map(|(e, nm)| (e, nm.is_some_and(|n| n.as_str().starts_with("LampVol")))).collect();
    ordered.sort_by_key(|(_, vol)| !*vol);
    for (e, _) in ordered {
        if *n < cap {
            commands.entity(e).insert(VolumetricLight);
            *n += 1;
        }
    }
    for e in &dirs {
        commands.entity(e).insert(VolumetricLight);
    }
}

fn is_actor_mesh(mut e: Entity, parents: &Query<&ChildOf>, actors: &Query<(), With<Actor>>) -> bool {
    for _ in 0..5 {
        if actors.get(e).is_ok() {
            return true;
        }
        match parents.get(e) {
            Ok(p) => e = p.parent(),
            Err(_) => return false,
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn swap_materials(
    mut commands: Commands,
    mut look: ResMut<RenderLook>,
    fx: Res<CameraFx>,
    solids: Res<WorldSolids>,
    std_mats: Res<Assets<StandardMaterial>>,
    mut cel_mats: ResMut<Assets<CelMaterial>>,
    added: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Added<MeshMaterial3d<StandardMaterial>>>,
    parents: Query<&ChildOf>,
    actors: Query<(), With<Actor>>,
    inter: Query<(&InteractiveC, &Mesh3d, &Transform)>,
    meshes: Res<Assets<Mesh>>,
    mut tel: ResMut<Telemetry>,
) {
    if !look.cel_enabled || added.is_empty() {
        return;
    }
    let night = look.night;
    // Water: level-0 style Water solids + MAPS' `InteractiveKind::Water` surface sheets.
    // Built once per batch of new meshes (O(solids)), then O(1) per mesh.
    let water_solids: HashMap<Entity, (Vec3, Vec3)> = solids
        .solids
        .iter()
        .filter(|s| s.material == co_core::MaterialId::Water)
        .filter_map(|s| s.entity.map(|e| (e, (s.aabb.min, s.aabb.max))))
        .collect();
    let water_box = |e: Entity| -> Option<(Vec3, Vec3)> {
        if let Some(b) = water_solids.get(&e) {
            return Some(*b);
        }
        let (ic, mesh, tf) = inter.get(e).ok()?;
        if ic.kind != co_world::InteractiveKind::Water {
            return None;
        }
        let half = meshes.get(&mesh.0).and_then(|m| m.compute_aabb()).map(|a| Vec3::from(a.half_extents) * tf.scale).unwrap_or(Vec3::splat(0.5));
        Some((tf.translation - half, tf.translation + half))
    };
    for (e, h) in &added {
        let Some(base) = std_mats.get(&h.0) else { continue };
        // Unlit FX (tracers, ink stars, decals) stay untouched.
        if base.unlit {
            continue;
        }
        let water = water_box(e);
        let actor = is_actor_mesh(e, &parents, &actors);
        let lin = base.base_color.to_linear();
        let heat = heat_for(actor, 0.2126 * lin.red + 0.7152 * lin.green + 0.0722 * lin.blue);
        let kind = if water.is_some() { 1u32 } else { 0 };
        let key = (h.0.id(), if kind == 1 { 1000 + e.index() } else { 0 }, heat.to_bits());
        let handle = if let Some(c) = look.cache.get(&key) {
            c.clone()
        } else {
            // bmin.w = wave scale: 1 for a trough, down to 0.25 for a harbour (longer waves)
            let (bmin, bmax) = water
                .map(|(a, b)| {
                    let ext = (b.x - a.x).min(b.z - a.z).max(0.5);
                    (a.extend((4.0 / ext).clamp(0.25, 1.0)), b.extend(0.0))
                })
                .unwrap_or((Vec4::ZERO, Vec4::ZERO));
            let params = CelParams {
                // 4th (hot, continuous) band only at night for lamp pools; day = 3 flat bands + deep
                p0: Vec4::new(if kind == 0 && night { 4.0 } else { 3.0 }, if actor { 0.6 } else { 1.0 }, 1.0, kind as f32),
                p1: Vec4::new(heat, if fx.thermal { 1.0 } else { 0.0 }, 0.12, if night { 1.0 } else { 0.0 }),
                bmin,
                bmax,
            };
            let c = cel_mats.add(CelMaterial { base: base.clone(), extension: CelExt { params } });
            look.cache.insert(key, c.clone());
            look.mirrors.entry(h.0.id()).or_default().push(c.clone());
            c
        };
        commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert(MeshMaterial3d(handle));
        look.swapped += 1;
    }
    tel.set("render.cel_swapped", look.swapped as f64);
    tel.set("render.cel_materials", look.cache.len() as f64);
}

/// If another lane edits a StandardMaterial asset after the swap (scorch,
/// fading), copy the edit into the cel materials built from it.
fn mirror_material_edits(look: Res<RenderLook>, mut ev: EventReader<AssetEvent<StandardMaterial>>, std_mats: Res<Assets<StandardMaterial>>, mut cel_mats: ResMut<Assets<CelMaterial>>) {
    for e in ev.read() {
        if let AssetEvent::Modified { id } = e {
            let (Some(list), Some(src)) = (look.mirrors.get(id), std_mats.get(*id)) else { continue };
            for h in list {
                if let Some(m) = cel_mats.get_mut(h) {
                    m.base = src.clone();
                }
            }
        }
    }
}

fn debug_keys(keys: Option<Res<ButtonInput<KeyCode>>>, intent: Res<PlayerIntent>, mut fx: ResMut<CameraFx>, mut look: ResMut<RenderLook>, mut init: Local<bool>) {
    if !*init {
        *init = true;
        if env_flag("CO_RENDER_THERMAL") == Some(true) {
            fx.thermal = true;
        }
        if env_flag("CO_RENDER_NV") == Some(true) {
            fx.night_vision = true;
        }
    }
    let (f5, f6, f7) = keys.map_or((false, false, false), |k| (k.just_pressed(KeyCode::F5), k.just_pressed(KeyCode::F6), k.just_pressed(KeyCode::F7)));
    if f5 || intent.thermal_toggle {
        fx.thermal = !fx.thermal;
        if fx.thermal {
            fx.night_vision = false;
        }
    }
    if f6 || intent.night_vision_toggle {
        fx.night_vision = !fx.night_vision;
        if fx.night_vision {
            fx.thermal = false;
        }
    }
    if f7 {
        look.mode = (look.mode + 1) % 4;
        info!("render post mode -> {}", MODE_NAMES[look.mode as usize]);
    }
}

/// Mirror the thermal flag into every cel material when it flips (rare event).
fn sync_thermal_materials(fx: Res<CameraFx>, mut look: ResMut<RenderLook>, mut cel_mats: ResMut<Assets<CelMaterial>>) {
    if fx.thermal == look.thermal_applied {
        return;
    }
    look.thermal_applied = fx.thermal;
    let v = if fx.thermal { 1.0 } else { 0.0 };
    for (_, m) in cel_mats.iter_mut() {
        m.extension.params.p1.y = v;
    }
}

/// Retina adaptation: light at the eye from sky + lamps (CPU ray-cast against
/// `WorldSolids` for occlusion), integrated with asymmetric time constants.
#[allow(clippy::too_many_arguments)]
fn eye_adaptation(
    time: Res<Time>,
    mut fx: ResMut<CameraFx>,
    mut look: ResMut<RenderLook>,
    wl: Res<WorldLights>,
    solids: Res<WorldSolids>,
    lamps: Query<(&GlobalTransform, &PointLight)>,
    mut cam: Query<(&GlobalTransform, &mut Exposure), With<MainCamera>>,
    mut tel: ResMut<Telemetry>,
    mut clock: Local<(u64, f32)>,
) {
    let dt = time.delta_secs();
    // Same clock as the harness: starts after 30 boot frames (shader compiles).
    clock.0 += 1;
    if clock.0 > 30 {
        clock.1 += dt;
    }
    // test flash (screenshots): harness t = 3 s, decays over ~1.5 s
    if look.test_flash && !look.test_flash_done && clock.1 >= 3.0 {
        look.test_flash_done = true;
        look.test_flash_val = 1.0;
    }
    if look.test_flash_val > 0.0 {
        look.test_flash_val = (look.test_flash_val - dt / 1.5).max(0.0);
        fx.flash = fx.flash.max(look.test_flash_val);
    }
    let Ok((ctf, mut exposure)) = cam.single_mut() else { return };
    let eye = ctf.translation();
    // Sky: WORLD's value if set, else from the night flag.
    let mut sky = if wl.sky > 0.0 { wl.sky } else if look.night { 0.05 } else { 1.0 };
    // Roof overhead (CPU ray straight up) -> indoors, sky mostly blocked.
    if solids.raycast(&co_core::Ray::new(eye, Vec3::Y), 40.0).is_some() {
        sky *= 0.3;
    }
    let mut l = sky;
    let vis = |p: Vec3| -> f32 {
        let d = p - eye;
        let len = d.length();
        match solids.raycast(&co_core::Ray::new(eye, d), (len - 0.2).max(0.0)) {
            Some(_) => 0.15,
            None => 1.0,
        }
    };
    if !wl.lights.is_empty() {
        for (p, i, r, on, _) in &wl.lights {
            if *on {
                let d = p.distance(eye);
                if d < *r {
                    l += lamp_light(*i, d, *r, vis(*p));
                }
            }
        }
    } else {
        for (tf, pl) in &lamps {
            let p = tf.translation();
            let d = p.distance(eye);
            if d < pl.range {
                l += lamp_light((pl.intensity / 120_000.0).min(1.0), d, pl.range, vis(p));
            }
        }
    }
    // A flash floods the retina: strong light-adaptation push.
    l += fx.flash * 3.0;
    look.scene_light = l;
    fx.eye_target = eye_target_from_light(l);
    if !look.eye_init {
        look.eye_init = true;
        fx.eye_adaptation = fx.eye_target;
    } else {
        fx.eye_adaptation = adapt_step(fx.eye_adaptation, fx.eye_target, dt);
    }
    exposure.ev100 = ev100_for(fx.eye_adaptation);
    tel.set("render.scene_light", l as f64);
    tel.set("render.eye_target", fx.eye_target as f64);
    tel.set("render.eye_adaptation", fx.eye_adaptation as f64);
    tel.set("render.ev100", exposure.ev100 as f64);
    tel.set("render.mode", look.mode as f64);
    tel.set("render.thermal", if fx.thermal { 1.0 } else { 0.0 });
    tel.set("render.night_vision", if fx.night_vision { 1.0 } else { 0.0 });
}

fn lin_lum(c: Color) -> f32 {
    let l = c.to_linear();
    0.2126 * l.red + 0.7152 * l.green + 0.0722 * l.blue
}

fn lin4(c: Color) -> Vec4 {
    let l = c.to_linear();
    Vec4::new(l.red, l.green, l.blue, 1.0)
}

/// Bevy's exposure factor for an EV100 (same formula as `Exposure::exposure`).
pub fn exposure_of(ev100: f32) -> f32 {
    1.0 / (2f32.powf(ev100) * 1.2)
}

fn update_post_settings(
    time: Res<Time>,
    fx: Res<CameraFx>,
    look: Res<RenderLook>,
    palette: Res<Palette>,
    tel: Res<Telemetry>,
    ambient: Option<Res<AmbientLight>>,
    suns: Query<&DirectionalLight>,
    mut cam: Query<(&GlobalTransform, &Projection, &Exposure, &mut InkPostSettings), With<MainCamera>>,
) {
    let Ok((tf, proj, exposure, mut s)) = cam.single_mut() else { return };
    // Key light (same as cel.wgsl): ambient + first sun/moon / pi, at current exposure.
    let amb = ambient.map_or(0.0, |a| a.brightness * lin_lum(a.color));
    let sun = suns.iter().next().map_or(0.0, |d| d.illuminance * lin_lum(d.color) / std::f32::consts::PI);
    let key = (amb + sun) * exposure_of(exposure.ev100);
    let near = match proj {
        Projection::Perspective(p) => p.near,
        _ => 0.1,
    };
    let fwd = tf.forward();
    let tint = lin4(palette.accents[2]);
    *s = InkPostSettings {
        a: Vec4::new(time.elapsed_secs() % 1000.0, near, look.mode as f32, 2.0),
        b: Vec4::new(fx.flash.clamp(0.0, 1.0), fx.suppression.clamp(0.0, 1.0), fx.eye_adaptation, if look.night { 1.0 } else { 0.0 }),
        c: Vec4::new(if fx.thermal { 1.0 } else { 0.0 }, if fx.night_vision { 1.0 } else { 0.0 }, 9.0, 0.12),
        d: Vec4::new(fwd.x, fwd.y, fwd.z, 6.0),
        paper: lin4(palette.paper),
        ink: lin4(palette.ink),
        tint: Vec4::new(tint.x, tint.y, tint.z, 0.35),
        // z: COMBAT's colour drain under sustained fire (Telemetry until CameraFx.desaturation lands)
        e: Vec4::new(key * 0.25, exposure_of(exposure.ev100) / exposure_of(BASE_EV100), tel.counters.get("fx_desaturation").copied().unwrap_or(0.0) as f32, 0.0),
    };
}

// ============================================================================
// Render world: the ink post node
// ============================================================================

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct InkPostLabel;

#[derive(Default)]
struct InkPostNode;

impl ViewNode for InkPostNode {
    type ViewQuery = (&'static ViewTarget, &'static ViewPrepassTextures, &'static InkPostSettings, &'static DynamicUniformIndex<InkPostSettings>);

    fn run(
        &self,
        _graph: &mut RenderGraphContext,
        render_context: &mut RenderContext,
        (view_target, prepass, _settings, index): QueryItem<Self::ViewQuery>,
        world: &World,
    ) -> Result<(), NodeRunError> {
        let pipe = world.resource::<InkPostPipeline>();
        let cache = world.resource::<PipelineCache>();
        let id = if view_target.is_hdr() { pipe.pipeline_hdr } else { pipe.pipeline_sdr };
        let Some(pipeline) = cache.get_render_pipeline(id) else { return Ok(()) };
        let (Some(depth), Some(normal)) = (prepass.depth_view(), prepass.normal_view()) else { return Ok(()) };
        let uniforms = world.resource::<ComponentUniforms<InkPostSettings>>();
        let Some(binding) = uniforms.uniforms().binding() else { return Ok(()) };
        let diagnostics = render_context.diagnostic_recorder();
        // `repeat` > 1 only for GPU cost measurement (CO_RENDER_POST_REPEAT=N):
        // the pass then runs N times per frame, so frame-time delta / (N-1) = cost of one pass.
        for _ in 0..pipe.repeat {
            let post = view_target.post_process_write();
            let bind_group = render_context.render_device().create_bind_group(
                "ink_post_bind_group",
                &pipe.layout,
                &BindGroupEntries::sequential((post.source, &pipe.sampler, depth, normal, binding.clone())),
            );
            let mut pass = render_context.begin_tracked_render_pass(RenderPassDescriptor {
                label: Some("ink_post_pass"),
                color_attachments: &[Some(RenderPassColorAttachment { view: post.destination, resolve_target: None, ops: Operations::default() })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let span = diagnostics.pass_span(&mut pass, "ink_post");
            pass.set_render_pipeline(pipeline);
            pass.set_bind_group(0, &bind_group, &[index.index()]);
            pass.draw(0..3, 0..1);
            span.end(&mut pass);
        }
        Ok(())
    }
}

#[derive(Resource)]
struct InkPostPipeline {
    layout: BindGroupLayout,
    sampler: Sampler,
    pipeline_hdr: CachedRenderPipelineId,
    pipeline_sdr: CachedRenderPipelineId,
    repeat: u32,
}

impl FromWorld for InkPostPipeline {
    fn from_world(world: &mut World) -> Self {
        let device = world.resource::<RenderDevice>();
        let layout = device.create_bind_group_layout(
            "ink_post_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    texture_depth_2d(),
                    texture_2d(TextureSampleType::Float { filterable: false }),
                    uniform_buffer::<InkPostSettings>(true),
                ),
            ),
        );
        let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
        let shader = world.load_asset(POST_SHADER);
        let mut make = |format: TextureFormat, label: &'static str| {
            world.resource_mut::<PipelineCache>().queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(label.into()),
                layout: vec![layout.clone()],
                vertex: fullscreen_shader_vertex_state(),
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    shader_defs: vec![],
                    entry_point: "fragment".into(),
                    targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                }),
                primitive: PrimitiveState::default(),
                depth_stencil: None,
                multisample: MultisampleState::default(),
                push_constant_ranges: vec![],
                zero_initialize_workgroup_memory: false,
            })
        };
        let pipeline_hdr = make(ViewTarget::TEXTURE_FORMAT_HDR, "ink_post_hdr");
        let pipeline_sdr = make(TextureFormat::bevy_default(), "ink_post_sdr");
        let repeat = std::env::var("CO_RENDER_POST_REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(1u32).clamp(1, 64);
        Self { layout, sampler, pipeline_hdr, pipeline_sdr, repeat }
    }
}

// ============================================================================
// Tests (pure rules)
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cel_has_three_flat_bands_plus_deep() {
        // shadow (ambient only, ~0.11), mid (NdotL ~0.45), lit (1.0)
        let s = cel_tone(0.11, 3);
        let m = cel_tone(0.45, 3);
        let l = cel_tone(1.0, 3);
        assert!(s < m && m < l, "{s} {m} {l}");
        // flat inside a band: hard terminator, no gradient
        assert_eq!(cel_tone(0.35, 3), cel_tone(0.55, 3));
        assert_eq!(cel_tone(0.7, 3), cel_tone(1.3, 3));
        // distinct tone count over a sweep = 4 (deep, shadow, mid, lit)
        let mut tones: Vec<u32> = (0..200).map(|i| (cel_tone(i as f32 * 0.01, 3) * 1000.0) as u32).collect();
        tones.dedup();
        assert_eq!(tones.len(), 4);
    }

    #[test]
    fn fourth_band_keeps_hot_light() {
        assert_eq!(cel_tone(1.2, 4), 1.0);
        assert!(cel_tone(3.0, 4) >= 3.0);
        assert_eq!(cel_tone(3.0, 3), 1.0);
    }

    #[test]
    fn eye_target_monotone_and_bounded() {
        assert_eq!(eye_target_from_light(1.0), 0.0);
        assert_eq!(eye_target_from_light(0.01), 1.0);
        let mut prev = -1.0;
        for i in (1..100).rev() {
            let t = eye_target_from_light(i as f32 * 0.01);
            assert!(t >= prev);
            prev = t;
        }
    }

    #[test]
    fn dark_adaptation_slower_than_light_adaptation() {
        let dt = 1.0 / 60.0;
        let (mut dark, mut light) = (0.0f32, 1.0f32);
        let mut t_dark = 0.0;
        let mut t_light = 0.0;
        while dark < 0.9 {
            dark = adapt_step(dark, 1.0, dt);
            t_dark += dt;
        }
        while light > 0.1 {
            light = adapt_step(light, 0.0, dt);
            t_light += dt;
        }
        assert!(t_dark > t_light * 2.0, "dark {t_dark} light {t_light}");
        // time constants inside the brief's 1-3 s window (63 % of the swing)
        assert!(TAU_DARK <= 3.0 && TAU_LIGHT >= 0.5);
        assert!((5.0..7.0).contains(&t_dark), "t90 dark {t_dark}");
    }

    #[test]
    fn exposure_gains_when_night_adapted() {
        assert_eq!(ev100_for(0.0), BASE_EV100);
        assert!((ev100_for(1.0) - (BASE_EV100 - EYE_EV_GAIN)).abs() < 1e-6);
        // lower EV100 = brighter image: 2^gain times
        let gain = 2f32.powf(ev100_for(0.0) - ev100_for(1.0));
        assert!((gain - 32.0).abs() < 0.01);
    }

    #[test]
    fn fog_box_covers_level_with_margin() {
        let (c, sz) = fog_box(&[(Vec3::new(-50.0, 0.0, -10.0), Vec3::new(30.0, 25.0, 90.0))]);
        assert_eq!(sz.x, 100.0);
        assert_eq!(sz.z, 120.0);
        assert_eq!(sz.y, 31.0);
        assert_eq!((c.x, c.z), (-10.0, 40.0));
        // empty level -> default box, min sizes respected
        let (_, s0) = fog_box(&[]);
        assert!(s0.x >= 60.0 && s0.y >= 12.0);
    }

    #[test]
    fn lamp_falloff_and_occlusion() {
        assert_eq!(lamp_light(1.0, 20.0, 18.0, 1.0), 0.0);
        assert!((lamp_light(1.0, 0.0, 18.0, 1.0) - 1.0).abs() < 1e-6);
        assert!((lamp_light(1.0, 9.0, 18.0, 1.0) - 0.25).abs() < 1e-6);
        assert!(lamp_light(1.0, 9.0, 18.0, 0.15) < lamp_light(1.0, 9.0, 18.0, 1.0));
    }

    #[test]
    fn heat_ramp_is_monotone_in_brightness_and_people_are_hot() {
        let mut prev = -1.0;
        for i in 0..=100 {
            let c = heat_ramp(i as f32 / 100.0);
            let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
            assert!(y >= prev - 1e-4, "i {i} y {y} prev {prev}");
            prev = y;
        }
        assert!(heat_for(true, 0.05) > 0.7);
        assert!(heat_for(true, 0.6) > heat_for(true, 0.05));
        assert_eq!(heat_for(false, 0.9), 0.0);
    }
}
