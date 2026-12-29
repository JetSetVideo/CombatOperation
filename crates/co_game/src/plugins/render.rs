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
//! `CO_RENDER_TEST_FLASH=1`, `CO_RENDER_MODE=0..4` (5/6 = INK4 debug decodes), `CO_RENDER_CEL=0`,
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
use super::letter_pass::{LetterLabel, LetterNode};
use bevy::render::render_graph::{NodeRunError, RenderGraphApp, RenderGraphContext, RenderLabel, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice};
use bevy::render::view::ViewTarget;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::view::{ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::{Render, RenderApp, RenderSet};
use bevy::core_pipeline::fxaa::{Fxaa, Sensitivity};
use bevy::core_pipeline::smaa::Smaa;
use std::collections::HashMap;

mod beast;
mod echo;
mod hand;
mod lamps;
mod muzzle;
mod scale;
mod smoke;
pub use muzzle::air_of;
use muzzle::{muzzle_lights, spawn_muzzle_lights, MuzzleLight, MuzzleLights};

const CEL_SHADER: &str = "shaders/render/cel.wgsl";
const POST_SHADER: &str = "shaders/render/ink_post.wgsl";
const PRE_SHADER: &str = "shaders/render/ink_pre.wgsl";
const GRADE_SHADER: &str = "shaders/render/grade.wgsl";
const FLASH_SHADER: &str = "shaders/render/flash.wgsl";

/// At most this many lamps are lit on the page, nearest to the camera first. Gate 6.1: high enough for EVERY level (test
/// `the_page_shows_every_lamp_the_guards_count`), because a guard counts them all: page and guards see the same lamps.
pub const MAX_ACTIVE_LAMPS: usize = 32;
/// Lamps that get a screen-space halo in the grade pass (nearest, in front of the camera).
pub const MAX_HALOS: usize = 8;
/// Muzzle light pool (warm point lights pulsed at `WeaponGrip.muzzle_world` on `ShotFired`).
pub const MUZZLE_LIGHTS: usize = 4;
pub const MUZZLE_PULSE_S: f32 = 0.07;
/// Test flash (CO_RENDER_TEST_FLASH=1): fires at harness t = 3.0 s, HOLDS the peak, then decays.
pub const TEST_FLASH_AT: f32 = 3.0;
pub const TEST_FLASH_HOLD: f32 = 0.45;
pub const TEST_FLASH_DECAY: f32 = 1.6;
/// H6 (J25 #4: 68.9 % of the frame still > 240 luma 0.9 s after the burst): the DRAWN flash (ink white-out, burst,
/// rays, retina push) follows its own curve — full white-out for `FLASH_VIS_HOLD` s from the peak, then an ease-out
/// to 0 at `FLASH_VIS_END` s — whatever `CameraFx.flash` (COMBAT's gameplay blindness, -0.5/s) still says.
pub const FLASH_VIS_HOLD: f32 = 0.22;
pub const FLASH_VIS_END: f32 = 0.5;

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
        /// x actor (0/1), y night actor floor (display), z night rim strength, w lamp-pool bands (0/1)
        pub p2: Vec4,
        /// rgb night rim / inner-line colour (display linear; enemies: the level's enemy rim), a INK3 foliage flag
        pub rim: Vec4,
        /// RENDER3 (G4): x enemy actor (0/1), y enemy rim strength outside night (0..1),
        /// z lamp-pool halftone edge dot cell (cm, world-anchored; 0 = off),
        /// w RENDER4 (H8): enemy distance-contrast strength (rim widens into a flat enemy-hue fill with distance; 0 = off)
        pub p3: Vec4,
        /// Wave 6 (F1): x breakup of the specular stamp, y wet film on faces that look up, z night sky dome;
        /// wave 8 (P1): w half tone of the level at a pool's edge (0 dots, 1 hatch, 2 wash, 3 empty)
        pub p4: Vec4,
    }

    /// RENDER2 grade + flash passes (layout mirrored in grade.wgsl / flash.wgsl).
    #[derive(Component, Clone, Copy, Default, ExtractComponent, ShaderType)]
    pub struct GradeSettings {
        pub sky_top: Vec4,
        pub sky_hor: Vec4,
        pub fog: Vec4,
        pub fog2: Vec4,
        pub moon: Vec4,
        pub moon_col: Vec4,
        pub stars: Vec4,
        pub snow: Vec4,
        pub grade: Vec4,
        pub shadow_tint: Vec4,
        pub light_tint: Vec4,
        pub misc: Vec4,
        pub flash: Vec4,
        pub paper: Vec4,
        pub ink: Vec4,
        pub lamps: [Vec4; 8],
        pub lamp_cols: [Vec4; 8],
        /// RENDER3 (G4): x day colour script on (0/1), y day shadow-band colour strength, z explicit day sky
        /// (sky_top/sky_hor = zenith/horizon colours, 3 flat bands), w night pool cap (display-linear luma, 0 = off)
        pub look: Vec4,
        /// RENDER3 (G4): muzzle spill lights (xyz world pos, w pulse 0..1.5) for the screen-space warm spill
        pub muzzles: [Vec4; 4],
        /// rgb muzzle spill colour (display linear), a radius (m)
        pub muzzle_col: Vec4,
        /// RENDER4 (H6): x night shadow-mass strength (moon-shadow / unlit bands go to near-black, the lift stays on the
        /// moonlit band; 0 = wave-3 look), y lamp halo style (0 wave-3 3 translucent rings, 1 flat core + one ring),
        /// z rain/snow min stroke width px @1080 (AA), w unused. Appended: older shaders ignore it.
        pub h6: Vec4,
        /// Wave 6 seat (gate 6.0, LIGHT-8): spill colour per muzzle, rgb display linear, a = radius (m). Same order as
        /// `muzzles`. Filled with `muzzle_col` until lane LIGHT colours each weapon; no shader reads it yet.
        pub muzzle_cols: [Vec4; 4],
        /// Wave 6 (F2, STEALTH-7): ink shadows, see `lamps::InkShadows`. x = pairs drawn, yzw reserved
        pub ink_n: Vec4,
        pub ink_pairs: [Vec4; 12],
        pub ink_balls: [Vec4; 2],
        /// two actors x 32 capsules
        pub ink_caps: [[Vec4; 32]; 4],
        /// Wave 6 (I1): x cover, y decks, zw drift of the low deck
        pub clouds: Vec4,
        /// Wave 6 (F2): a = 1: the night sky keeps beams and smoke drawn in front of it; rgb reserved
        pub clear: Vec4,
        /// Wave 8 (R1): volumes under a roof, min and max by turns; dry[0].w = how many
        pub dry: [Vec4; 12],
        /// Wave 8 (P1): x camera inside 0..1, y light a corner loses, z its reach (m), w lean of lamp pools to warm light
        pub room: Vec4,
        /// Wave 8 (P1): rgb temperature of the page (luminance 1), a on
        pub mood: Vec4,
        /// rgb direction of the accent's hue, a danger 0..1
        pub accent: Vec4,
        /// x saturation the page loses in alarm, y the accent gains, z searchlights drawn, w reserved
        pub script: Vec4,
        /// Wave 8 (P2): x core, y rim stroke, z strokes, w dust
        pub beam_law: Vec4,
        /// per searchlight: lens + length | axis + tan outer | inner share, strength, dwell, seed
        pub beams: [Vec4; 12],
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
        /// INK2: xyz world direction TO the key light (sun/moon), w sun share of the key (0..1)
        pub f: Vec4,
        /// INK2: x spotted-black strength (0 day .. 1 night; RENDER2 may tune per level), y tone (halftone+hatch)
        /// strength, z ink line weight multiplier, w reserved
        pub g: Vec4,
        /// RENDER3 (G4): rgb enemy rim colour of the level (display linear), a = enemy silhouette alpha marker (0.17;
        /// player/other silhouettes 0.2) — for INK3's night contour tint. Appended: old shaders ignore it.
        pub h: Vec4,
        /// FX6 (E2/E3): x impact-frame ink inversion 0..1, y heat shimmer 0..1, zw impact point (uv). Writer FX6 via Telemetry.
        pub i: Vec4,
        /// Wave 6 seat (gate 6.0, LETTER-16): x hand-drawn accidents 0 clean, 1 hand, 1.4 lavish; yzw reserved. 0 until
        /// lane FX draws them. Appended: older shaders ignore it.
        pub j: Vec4,
        /// Wave 8 (P1): brush of the level: x half width of a shadow border px @1800 (0 = none), y taper, z dryness, w opacity
        pub k: Vec4,
        /// x wobble px, y half tone (0 dots, 1 hatch, 2 wash, 3 empty), zw reserved
        pub l: Vec4,
    }
}
pub use gpu::{CelParams, GradeSettings, InkPostSettings};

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
    /// H6: drawn flash 0..1 (see `flash_visual`), sent to the ink / flash passes instead of `CameraFx.flash`
    pub flash_vis: f32,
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
        let mode = std::env::var("CO_RENDER_MODE").ok().and_then(|v| v.parse().ok()).unwrap_or(0u32).min(6);
        app.add_plugins((MaterialPlugin::<CelMaterial>::default(), lamps::LampPlugin, smoke::SmokePlugin))
            .add_plugins((ExtractComponentPlugin::<InkPostSettings>::default(), UniformComponentPlugin::<InkPostSettings>::default()))
            .add_plugins((ExtractComponentPlugin::<GradeSettings>::default(), UniformComponentPlugin::<GradeSettings>::default()))
            .init_resource::<NightScript>()
            .init_resource::<MuzzleLights>()
            .insert_resource(RenderLook {
                mode,
                cel_enabled: env_flag("CO_RENDER_CEL").unwrap_or(true),
                volumetric: env_flag("CO_RENDER_VOLUMETRIC").unwrap_or(false),
                test_flash: env_flag("CO_RENDER_TEST_FLASH").unwrap_or(false),
                test_flash_val: 0.0,
                test_flash_done: false,
                night: false,
                thermal_applied: false,
                eye_init: false,
                scene_light: 1.0,
                flash_vis: 0.0,
                cache: HashMap::new(),
                mirrors: HashMap::new(),
                swapped: 0,
            })
            .add_systems(PostStartup, (detect_night, pick_night_script, spawn_fog_volume, spawn_muzzle_lights).chain())
            .add_systems(Update, (setup_camera, swap_materials, mirror_material_edits, mark_volumetric_lights, debug_keys, boost_lamps, lamp_prop_lights).in_set(CoSet::Camera))
            .add_systems(Update, (eye_adaptation, update_post_settings, sync_thermal_materials).chain().after(CoSet::Camera).before(CoSet::Hud))
            .add_systems(Update, (scale::redirect_camera, scale::follow_window).chain().in_set(CoSet::Camera))
            .init_resource::<beast::Known>()
            // P3 (wave 8): after-images and wind-up; `fx.rs` registers the rest of comic.rs
            .add_systems(Startup, echo::setup_echo)
            .add_systems(PostUpdate, echo::blow_to_ink)
            .add_systems(Update, echo::leg_echo.after(CoSet::Camera).before(CoSet::Hud))
            .add_systems(PostUpdate, (beast::attach, beast::place).chain().before(bevy::transform::TransformSystem::TransformPropagate))
            .add_systems(PostUpdate, muzzle_lights.before(bevy::transform::TransformSystem::TransformPropagate))
            .add_systems(PostUpdate, (cap_lamps, update_grade_settings, player_screen_box, enemy_screen_box).chain().after(bevy::transform::TransformSystem::TransformPropagate));

        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_render_graph_node::<ViewNodeRunner<GradeNode>>(Core3d, GradeLabel)
            .add_render_graph_node::<ViewNodeRunner<InkPostNode>>(Core3d, InkPostLabel)
            .add_render_graph_node::<ViewNodeRunner<LetterNode>>(Core3d, LetterLabel)
            .add_render_graph_node::<ViewNodeRunner<FlashNode>>(Core3d, FlashLabel)
            .add_render_graph_edges(Core3d, (Node3d::Tonemapping, GradeLabel, InkPostLabel, LetterLabel, FlashLabel, Node3d::Fxaa, Node3d::EndMainPassPostProcessing))
            .add_render_graph_edges(Core3d, (FlashLabel, Node3d::Smaa, Node3d::EndMainPassPostProcessing));
    }

    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.init_resource::<InkPostPipeline>();
        render_app.add_systems(Render, prepare_ink_pre.in_set(RenderSet::PrepareResources));
        render_app.init_resource::<GradePipeline>();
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
    if bands >= 4 {
        // night lamp pools: flat concentric rings on a geometric ladder 1.35 x 1.8^k, k = 0..6 (RENDER2, F1)
        let mut hot = tone;
        // G4 (RENDER3): 3 flat rings only (thresholds 1.35 / 2.43 / 4.37) — the pool core is capped well below paper
        // white (the grade pass soft-caps the display luma at NightScript.pool_cap)
        // H6 (RENDER4): each ring PRINTS at `POOL_LEVELS` (2 / 3.6 / 6.5) x the moonlit value (V3: 1.35-4.37 x = sRGB 52-93 on a 45
        // night ground, J25 "no lamp pools" on M5), so a pool is a hard-edged lit shape 2-3 value steps above the night
        let mut e = 1.35f32;
        for lvl in POOL_LEVELS {
            if t >= e {
                hot = lvl;
            }
            e *= 1.8;
        }
        hot
    } else {
        tone
    }
}

/// Number of flat hot rings of a night lamp pool (mirror: cel.wgsl `cel_tone`).
pub const POOL_RINGS: u32 = 3;
/// H6: printed value of each ring (x the lit band) — mirror: cel.wgsl `cel_tone`.
pub const POOL_LEVELS: [f32; POOL_RINGS as usize] = [2.0, 3.6, 6.5];
/// Lamp-pool halftone edge band: dots of the 2nd ring's colour grow from 0 % at the 1st ring (t = 1.35) to
/// 100 % at the 2nd ring (t = 2.43) on top of the 1st ring's flat colour — a printed falloff instead of a soft gradient (mirror: cel.wgsl `pool_cov`).
pub fn pool_dot_coverage(t: f32) -> f32 {
    let (a, b) = (1.35f32, 1.35 * 1.8);
    if t <= a {
        0.0
    } else {
        ((t / a).log2() / (b / a).log2()).clamp(0.0, 1.0)
    }
}

/// Display-referred soft cap (mirror: grade.wgsl `soft_cap`): luminance above 75 % of `cap` is compressed
/// exponentially so it never exceeds `cap` (lamp pools / moonlit snow stay below paper white, hue kept).
pub fn soft_cap(l: f32, cap: f32) -> f32 {
    if cap <= 0.0 {
        return l;
    }
    let k0 = 0.75 * cap;
    if l <= k0 {
        l
    } else {
        k0 + (cap - k0) * (1.0 - (-(l - k0) / (cap - k0)).exp())
    }
}

/// Band input of the cel ladder (mirror of `tb` in cel.wgsl): direct-light share + 55 % of the
/// ambient share, so an ambient-only (cast-shadow) surface leaves the lit band.
#[cfg_attr(not(test), allow(dead_code))]
pub fn band_input(t: f32, amb_share: f32) -> f32 {
    // H6: clamp 0.995 (was 0.95) — on nights the moon is 1-2 % of the key (M1 0.98, M5 0.99), so a 0.95 clamp put every
    // moon-SHADOWED surface back in the lit band (no cast shadows, no shadow masses at night: J25 M5 / night_1)
    let a = amb_share.clamp(0.0, 0.995);
    0.55 * a + (t - a).max(0.0) / (1.0 - a)
}

/// Night band input (mirror of the night branch in cel.wgsl, LIGHT-18). `direct` = light received beyond the ambient the
/// material really got, as a share of the key. Shadow 0.20 (shadow band), full moon 0.60 (mid band), a lamp climbs the pool
/// rings from 0.35 of the key on. Strictly rising: more light can never print darker.
#[cfg_attr(not(test), allow(dead_code))]
pub fn night_band(direct: f32, amb_share: f32) -> f32 {
    let a = amb_share.clamp(0.0, 0.995);
    let d = direct.max(0.0);
    (0.20 + 0.40 * (d / (1.0 - a)).min(1.0)).max(1.35 * (d.max(1e-6) / 0.35).powf(3.5))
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

/// What one lamp of the registry adds at the eye before walls: 0 when it is off, broken, out of range or when the eye stands
/// outside a spot's cone (gate 6.1: standing BESIDE a cone no longer closes the retina).
pub fn lamp_at_eye(w: &WorldLight, eye: Vec3) -> f32 {
    if !w.src().on {
        return 0.0;
    }
    lamp_light(w.intensity, w.pos.distance(eye), w.range, w.cone.map_or(1.0, |c| c.factor(w.pos, eye)))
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

fn setup_camera(mut commands: Commands, look: Res<RenderLook>, cams: Query<Entity, Added<MainCamera>>, mut tel: ResMut<Telemetry>) {
    for e in &cams {
        let mut ec = commands.entity(e);
        ec.insert((Msaa::Off, InkPostSettings::default(), GradeSettings::default(), Exposure { ev100: BASE_EV100 }));
        // F14: anti-aliasing AFTER the ink pass (graph: ink -> flash -> FXAA/SMAA). CO_RENDER_AA=fxaa|smaa|off.
        match std::env::var("CO_RENDER_AA").unwrap_or_default().as_str() {
            "off" | "0" => tel.set("render.aa", 0.0),
            "smaa" => {
                ec.insert(Smaa::default());
                tel.set("render.aa", 2.0);
            }
            _ => {
                // G4 (J15 stair-steps): Ultra thresholds — FXAA also treats the ink lines' lower-contrast edges
                ec.insert(Fxaa { enabled: true, edge_threshold: Sensitivity::Ultra, edge_threshold_min: Sensitivity::Ultra });
                tel.set("render.aa", 1.0);
            }
        }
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

/// Actor meshes: descendants (<= 5 levels) of an `Actor`, plus the GEAR weapon/strap meshes
/// (separate roots named "GearItem" / "GearItemFoe" / "GearStrap" / "DogSkin"; matched by name, plugins never import each other).
/// Returns the root found (the Actor entity, or the gear root).
fn actor_root(mut e: Entity, parents: &Query<&ChildOf>, actors: &Query<&Actor>, names: &Query<&Name>) -> Option<Entity> {
    for _ in 0..5 {
        if actors.get(e).is_ok() {
            return Some(e);
        }
        if names.get(e).is_ok_and(|n| matches!(n.as_str(), "GearItem" | "GearItemFoe" | "GearStrap" | "DogSkin")) {
            return Some(e);
        }
        match parents.get(e) {
            Ok(p) => e = p.parent(),
            Err(_) => return None,
        }
    }
    None
}

/// Roots without an `Actor` that belong to the other side: a guard's gun, what he holds, his dog.
fn foe_root(name: &str) -> bool {
    matches!(name, "GearItemFoe" | "DogSkin")
}

/// INK3: foliage meshes (props/solids named by their kit tag) -> cel alpha + 2 for the ink pass's leaf contours.
fn is_foliage_mesh(e: Entity, names: &Query<&Name>) -> bool {
    let Ok(n) = names.get(e) else { return false };
    let n = n.as_str();
    if n.contains("trunk") || n.contains("snow") || n.contains("hedgehog") || n.starts_with("Steel") {
        return false;
    }
    ["frond", "crown", "cypress", "bush", "undergrowth", "vine", "foliage", "hedge", "leaf", "fern", "shrub"]
        .iter()
        .any(|w| n.contains(w))
}

#[allow(clippy::too_many_arguments)]
fn swap_materials(
    mut commands: Commands,
    mut look: ResMut<RenderLook>,
    script: Res<NightScript>,
    (fx, env): (Res<CameraFx>, Res<Environment>),
    solids: Res<WorldSolids>,
    std_mats: Res<Assets<StandardMaterial>>,
    mut cel_mats: ResMut<Assets<CelMaterial>>,
    added: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Added<MeshMaterial3d<StandardMaterial>>>,
    parents: Query<&ChildOf>,
    actors: Query<&Actor>,
    names: Query<&Name>,
    inter: Query<(&InteractiveC, &Mesh3d, &Transform)>,
    (meshes, level): (Res<Assets<Mesh>>, Res<LevelInfo>),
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
        let root = actor_root(e, &parents, &actors, &names);
        let actor = root.is_some();
        // G4: everybody of the other side (guards, GOLIATH, the dog, whose skin is a root of its own) gets the level's enemy rim hue
        let enemy = root.is_some_and(|r| actors.get(r).map_or_else(|_| names.get(r).is_ok_and(|n| foe_root(n.as_str())), |a| a.team != 0));
        let foliage = !actor && water.is_none() && is_foliage_mesh(e, &names);
        let lin = base.base_color.to_linear();
        let heat = heat_for(actor, 0.2126 * lin.red + 0.7152 * lin.green + 0.0722 * lin.blue);
        let kind = if water.is_some() { 1u32 } else { 0 };
        // F1: solids of one material may be stone here and something else there, so the skin is part of the key
        let skin = names.get(e).map_or(Skin::Other, |n| skin_of(n.as_str()));
        let key = (h.0.id(), if kind == 1 { 1000 + e.index() } else if foliage { 1 } else if enemy { 2 } else if w6_off("F1") { 0 } else { 3 + skin as u32 }, heat.to_bits());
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
                p2: Vec4::new(if actor { 1.0 } else { 0.0 }, script.actor_floor, script.rim_strength, if night { 1.0 } else { 0.0 }),
                rim: if enemy { script.enemy_rim } else { script.rim_col }.extend(if foliage { 1.0 } else { 0.0 }),
                p3: Vec4::new(
                    if enemy { 1.0 } else { 0.0 },
                    script.enemy_rim_day,
                    if kind == 0 && night { script.pool_dots } else { 0.0 },
                    if enemy { script.enemy_far } else { 0.0 },
                ),
                p4: {
                    let b = if actor || w6_off("F1") || kind == 1 { Vec2::ZERO } else { stamp_breakup(base.perceptual_roughness, base.metallic, skin == Skin::Ice, env.wet01, skin == Skin::Stone) };
                    Vec4::new(b.x, b.y, script.sky_dome, hand::tone_code(level.mission_id))
                },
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
    if intent.goggles_cycle {
        (fx.night_vision, fx.thermal) = match (fx.night_vision, fx.thermal) {
            (false, false) => (true, false),
            (true, _) => (false, true),
            (false, true) => (false, false),
        };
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
    (solids, enc): (Res<WorldSolids>, Res<Enclosure>),
    lamps: Query<(&GlobalTransform, &PointLight)>,
    mut cam: Query<(&GlobalTransform, &mut Exposure), With<MainCamera>>,
    mut tel: ResMut<Telemetry>,
    mut clock: Local<(u64, f32)>,
    harness: Option<Res<crate::harness::HarnessState>>,
    mut flash_t0: Local<Option<f32>>,
    script: Res<NightScript>,
    mut vis: Local<(f32, f32, f32, bool)>,
) {
    let dt = time.delta_secs();
    // Same clock as the harness: starts after 30 boot frames (shader compiles).
    clock.0 += 1;
    if clock.0 > 30 {
        clock.1 += dt;
    }
    // Test flash (screenshots, F6/F13): keyed on the HARNESS clock (real time, the one `shots_at`
    // uses) — the sim clock pauses under the briefing, which is why jury V1 never saw the flash.
    // The peak is held TEST_FLASH_HOLD s so a screenshot always lands on it.
    let tnow = harness.as_ref().map(|h| h.t).unwrap_or(clock.1);
    if look.test_flash && !look.test_flash_done && tnow >= TEST_FLASH_AT {
        look.test_flash_done = true;
        *flash_t0 = Some(tnow);
    }
    if let Some(t0) = *flash_t0 {
        look.test_flash_val = test_flash_value(tnow - t0);
        fx.flash = fx.flash.max(look.test_flash_val);
        if look.test_flash_val <= 0.0 {
            *flash_t0 = None;
        }
    }
    tel.set("render.flash", fx.flash as f64);
    // H6: drawn flash. vis = (previous CameraFx.flash, peak, peak time, active). A new peak = the gameplay flash RISES
    // above both its previous value and the running peak (COMBAT decays it by 0.5/s; the test flash re-maxes it).
    {
        let (prev, peak, t_peak, active) = *vis;
        let f = fx.flash.clamp(0.0, 1.0);
        let rising = f > prev + 0.02;
        if rising && (!active || f > peak + 0.02 || tnow - t_peak > 0.6) {
            *vis = (f, f, tnow, true);
        } else {
            vis.0 = f;
        }
        let (_, peak, t_peak, active) = *vis;
        look.flash_vis = if active { peak * flash_visual(tnow - t_peak) } else { 0.0 };
        if active && tnow - t_peak >= FLASH_VIS_END {
            vis.3 = false;
        }
    }
    tel.set("render.flash_vis", look.flash_vis as f64);
    let Ok((ctf, mut exposure)) = cam.single_mut() else { return };
    let eye = ctf.translation();
    // Sky: WORLD's value if set, else from the night flag.
    let mut sky = if wl.sky > 0.0 { wl.sky } else if look.night { 0.05 } else { 1.0 };
    // Roof overhead -> indoors, sky mostly blocked. R1: eased through the doorway instead of a single ray straight up.
    if !w8_off("R1") {
        sky *= 1.0 - 0.7 * enc.camera;
    } else if solids.raycast(&co_core::Ray::new(eye, Vec3::Y), 40.0).is_some() {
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
    if wl.lights.iter().any(|w| w.eye) {
        for w in wl.lights.iter().filter(|w| w.eye) {
            let k = lamp_at_eye(w, eye);
            if k > 0.0 {
                l += k * vis(w.pos);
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
    // H6: NO light-adaptation push from the flash any more: even x0.6 over the 0.5 s drawn flash dropped the eye 0.82 -> 0.54
    // (+1.4 EV) and left the night page at mean luma 14 (from 29) for > 1 s — a second blackout after the white-out
    // (J25 #4 wants the scene back fast). The drawn white page + burst carry the flash.
    look.scene_light = l;
    fx.eye_target = eye_target_from_light(l);
    if !look.eye_init {
        look.eye_init = true;
        fx.eye_adaptation = fx.eye_target;
    } else {
        fx.eye_adaptation = adapt_step(fx.eye_adaptation, fx.eye_target, dt);
    }
    // G4: per-level exposure bias (M7/M9 rainy dawn/dusk mid-key)
    exposure.ev100 = ev100_for(fx.eye_adaptation) - script.ev_bias;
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
    script: Res<NightScript>,
    palette: Res<Palette>,
    tel: Res<Telemetry>,
    ambient: Option<Res<AmbientLight>>,
    suns: Query<(&DirectionalLight, &GlobalTransform)>,
    (level, enc): (Res<LevelInfo>, Res<Enclosure>),
    mut cam: Query<(&GlobalTransform, &Projection, &Exposure, &mut InkPostSettings), With<MainCamera>>,
) {
    let Ok((tf, proj, exposure, mut s)) = cam.single_mut() else { return };
    // Key light (same as cel.wgsl): ambient + first sun/moon / pi, at current exposure.
    let amb = ambient.map_or(0.0, |a| a.brightness * lin_lum(a.color));
    let sun_l = suns.iter().next();
    let sun = sun_l.map_or(0.0, |(d, _)| d.illuminance * lin_lum(d.color) / std::f32::consts::PI);
    let to_light = sun_l.map_or(Vec3::Y, |(_, t)| -t.forward().as_vec3());
    let sun_share = if amb + sun > 1e-6 { sun / (amb + sun) } else { 0.0 };
    let key = (amb + sun) * exposure_of(exposure.ev100);
    let near = match proj {
        Projection::Perspective(p) => p.near,
        _ => 0.1,
    };
    let fwd = tf.forward();
    let tint = lin4(palette.accents[2]);
    let [k, l] = hand::brush_uniform(level.mission_id);
    *s = InkPostSettings {
        a: Vec4::new(time.elapsed_secs() % 1000.0, near, look.mode as f32, 2.0),
        // H6: the DRAWN flash (<= 0.5 s), not COMBAT's 2 s gameplay value
        b: Vec4::new(look.flash_vis.clamp(0.0, 1.0), fx.suppression.clamp(0.0, 1.0), fx.eye_adaptation, if look.night { 1.0 } else { 0.0 }),
        c: Vec4::new(if fx.thermal { 1.0 } else { 0.0 }, if fx.night_vision { 1.0 } else { 0.0 }, 9.0 * hand::tone_scale(level.mission_id, &enc), 0.12),
        d: Vec4::new(fwd.x, fwd.y, fwd.z, 6.0),
        paper: lin4(palette.paper),
        // H6: night pages print a denser black (NightScript.ink_value, hue kept)
        ink: (lin4(palette.ink).truncate() * script.ink_value).extend(1.0),
        tint: Vec4::new(tint.x, tint.y, tint.z, 0.35),
        // z: COMBAT's colour drain under sustained fire (Telemetry until CameraFx.desaturation lands)
        e: Vec4::new(key * 0.25, exposure_of(exposure.ev100) / exposure_of(BASE_EV100), fx.desaturation, script.scotopic),
        f: Vec4::new(to_light.x, to_light.y, to_light.z, sun_share),
        // w: INK2 retina contrast-flattening gate (RENDER2-6): off on scripted night levels
        // w: INK2 retina contrast-flattening gate (RENDER2-6). H6 (J25 #7): OFF on every night — at eye 0.77 it pulled
        // black up to ~sRGB 44 (the generic --night frames read p5 55 / 0 % below 16)
        g: Vec4::new(if look.night { script.spotted_black } else { 0.0 }, 1.0, 1.0, if look.night { 0.0 } else { 1.0 }),
        h: script.enemy_rim.extend(0.17),
        i: {
            let t = |k: &str, d: f64| tel.counters.get(k).copied().unwrap_or(d) as f32;
            Vec4::new(t("fx_post_invert", 0.0), t("fx_post_shimmer", 0.0), t("fx_post_cx", 0.5), t("fx_post_cy", 0.5))
        },
        j: Vec4::ZERO,
        k,
        l,
    };
}

// ============================================================================
// RENDER2: per-level night colour script, light budget, muzzle lights, grade/flash passes
// ============================================================================

fn srgb3(r: f32, g: f32, b: f32) -> Vec3 {
    let l = Color::srgb(r, g, b).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// Colour script of the current level (display-referred linear colours: the grade pass runs
/// after tonemapping). One distinct script per night level (F1); day levels get the sky dither,
/// a zenith-deepened sky and a light height haze in the level's clear colour (F14).
#[derive(Resource, Clone, Debug)]
pub struct NightScript {
    pub name: &'static str,
    pub night: bool,
    /// night: zenith colour; day: zenith multiplier on the clear colour
    pub sky_top: Vec3,
    pub sky_hor: Vec3,
    pub fog: Vec3,
    /// fog density (1/m) at `fog_base` height, height falloff (1/m), max amount, start distance (m)
    pub fog_density: f32,
    pub fog_falloff: f32,
    pub fog_base: f32,
    pub fog_max: f32,
    pub fog_start: f32,
    /// moon elevation/azimuth come from the level's moon light; 0 radius = no moon
    pub moon_radius_deg: f32,
    /// optional moon azimuth (world x, z) — e.g. behind the level's landmark — instead of the moon light's
    pub moon_azimuth: Option<Vec2>,
    pub moon_col: Vec3,
    pub moon_halo: f32,
    pub stars: f32,
    pub star_px: f32,
    pub snow: f32,
    /// falling rain streaks 0..1 (from the level's CANON weather; post-ink overlay)
    pub rain: f32,
    /// added luminance (display linear) in the darks, tinted `shadow_tint`
    pub floor: f32,
    /// values below this (display linear) in a shadow band become spotted ink blacks
    pub black_thr: f32,
    pub saturation: f32,
    pub gain: f32,
    pub shadow_tint: Vec3,
    pub shadow_tint_a: f32,
    pub light_tint: Vec3,
    pub light_tint_a: f32,
    pub halo: f32,
    pub halo_radius: f32,
    /// ink pass scotopic (blue) shift strength (`InkPostSettings.e.w`)
    pub scotopic: f32,
    /// night characters (cel.wgsl): value of the unlit silhouette mass (HDR, costume hue) + inner line
    pub actor_floor: f32,
    pub rim_strength: f32,
    pub rim_col: Vec3,
    pub dither: f32,
    /// INK2's deep-band spotted-black strength (`InkPostSettings.g.x`)
    pub spotted_black: f32,
    /// RENDER3 (G4): enemy rim / inner-line colour — a hue distinct from the player's `rim_col`
    pub enemy_rim: Vec3,
    /// enemy rim strength outside night levels (dusk/dawn/shade: a coloured rim on the shadowed side)
    pub enemy_rim_day: f32,
    /// exposure bias in EV (+1 = twice as bright) on top of the retina adaptation (M7/M9 mid-key)
    pub ev_bias: f32,
    /// day colour script in the grade pass (lift/gain/saturation/highlight tint/shadow-band colour)
    pub day_grade: bool,
    /// day: strength of the shadow-band colour (`shadow_tint` used as a MULTIPLY colour on the cel shadow bands)
    pub shadow_band: f32,
    /// day: explicit sky (sky_top/sky_hor are absolute colours, 3 flat BD bands) instead of the clear colour
    pub sky_override: bool,
    /// night: lamp-pool / highlight cap (8-bit display luma; 0 = off)
    pub pool_cap: f32,
    /// night: lamp-pool halftone edge band, world-anchored dot cell in cm (0 = flat rings only)
    pub pool_dots: f32,
    /// RENDER4 (H6): night lamp intensity multiplier (level lamps named `Lamp*`): pools reach the flat hot rings
    pub lamp_gain: f32,
    /// RENDER4 (H6): night shadow masses (moon shadow / unlit bands) toward ink black, 0..1 (grade `h6.x`)
    pub shadow_mass: f32,
    /// Gate 6.0 (LIGHT-18): share of the shadow hue (`shadow_tint_a`) the MOONLIT band keeps, 0..1 (grade `h6.w` at night): the lit
    /// ground is a page of the level's colour, not grey. Low where dim lamp pools must stay warm (M5).
    pub moon_tint: f32,
    /// Gate 6.1 (M11): how much a night surface's value follows the share of sky it sees, 0..1 (cel p4.z).
    pub sky_dome: f32,
    /// RENDER4 (H8): enemy distance contrast — the enemy rim widens into a flat enemy-hue fill with distance (cel p3.w)
    pub enemy_far: f32,
    /// RENDER4 (H6 M9 "Golden"): day colour script — the LIT cel band takes the light tint's hue at its own value
    /// (hue replace, 0..1; grade `h6.w`): warm-lit planes over the cool shadow band
    pub key_tint: f32,
    /// RENDER4 (H6): value of the era ink on this level's page (x palette ink, hue kept). Night pages print a denser
    /// black: the era inks are sepia/brown at sRGB luma 19-28 (1954: 26, 1972: 28), so no night pixel could go below
    /// luma ~26 (V3: 0 % below 16 on M1/M5). Ink pass + grade spotted blacks.
    pub ink_value: f32,
    /// RENDER4 (H6 M5): lumens of a pool light added under every drawn `sodium lamp` glow prop (>= 4 m up) that has no
    /// level light within 2.5 m (M5: 4 of the 8 yard lamps + the wall lamps were drawn without a light). 0 = off.
    pub lamp_props: f32,
}

impl Default for NightScript {
    fn default() -> Self {
        script_for(0, false)
    }
}

/// The colour script for a mission (pure; unit tested).
pub fn script_for(mission: u32, night: bool) -> NightScript {
    let day = NightScript {
        name: "day",
        night: false,
        sky_top: Vec3::new(0.80, 0.88, 1.04),
        sky_hor: Vec3::ONE,
        fog: Vec3::splat(0.8),
        fog_density: 0.004,
        fog_falloff: 0.15,
        fog_base: 0.0,
        fog_max: 0.30,
        fog_start: 12.0,
        moon_radius_deg: 0.0,
        moon_azimuth: None,
        moon_col: Vec3::ONE,
        moon_halo: 0.0,
        stars: 0.0,
        star_px: 0.0,
        snow: 0.0,
        rain: 0.0,
        floor: 0.0,
        black_thr: 0.0,
        saturation: 1.0,
        gain: 1.0,
        shadow_tint: Vec3::ONE,
        shadow_tint_a: 0.0,
        light_tint: Vec3::ONE,
        light_tint_a: 0.0,
        halo: 0.35,
        halo_radius: 1.6,
        scotopic: 0.0,
        actor_floor: 0.0,
        rim_strength: 0.0,
        rim_col: Vec3::ONE,
        dither: 1.0,
        spotted_black: 0.0,
        enemy_rim: srgb3(1.0, 0.42, 0.26),
        enemy_rim_day: 0.85,
        ev_bias: 0.0,
        day_grade: false,
        shadow_band: 0.0,
        sky_override: false,
        pool_cap: 0.0,
        pool_dots: 0.0,
        lamp_gain: 1.0,
        shadow_mass: 0.0,
        moon_tint: 0.0,
        sky_dome: 0.0,
        enemy_far: 1.0,
        key_tint: 0.0,
        ink_value: 1.0,
        lamp_props: 0.0,
    };
    if !night {
        return match mission {
            // Kingfisher Cay 1963, noon: the cream sand washed the planes together (J12) -> one saturated
            // violet-blue shadow band on sand/structures, a deep cobalt sky in 3 flat bands, highlights held back.
            3 => NightScript {
                name: "M3 cobalt noon",
                sky_top: srgb3(0.16, 0.38, 0.80),
                sky_hor: srgb3(0.60, 0.86, 0.92),
                day_grade: true,
                sky_override: true,
                shadow_tint: srgb3(0.60, 0.55, 0.98),
                shadow_band: 0.6,
                saturation: 1.1,
                gain: 0.88,
                ..day
            },
            // La Joliette 1977, 17:40 autumn: low sun under the overcast -> ochre stone + rust, slate-teal
            // shadows, amber horizon under a slate sky (French Connection grit). Signature: ochre/teal.
            6 => NightScript {
                name: "M6 ochre dusk-light",
                sky_top: srgb3(0.30, 0.40, 0.56),
                sky_hor: srgb3(0.95, 0.72, 0.46),
                day_grade: true,
                sky_override: true,
                shadow_tint: srgb3(0.48, 0.70, 0.80),
                shadow_band: 0.5,
                light_tint: srgb3(1.0, 0.76, 0.46),
                light_tint_a: 0.45,
                saturation: 1.35,
                gain: 1.0,
                ..day
            },
            // Costa Sombra 1985, rainy dawn: +1 EV, teal-grey lifted aplats, pink-amber dawn highlights.
            7 => NightScript {
                name: "M7 rain dawn",
                day_grade: true,
                ev_bias: 2.5,
                pool_cap: 215.0,
                floor: 0.05,
                gain: 1.15,
                shadow_tint: srgb3(0.50, 0.66, 0.68),
                shadow_band: 0.15,
                light_tint: srgb3(1.0, 0.80, 0.66),
                light_tint_a: 0.25,
                ..day
            },
            // Golden Harbour 1997, rainy dusk: +1 EV, aplats tinted deep blue-teal (a coloured BD night, J12).
            // H6 (J22 #4 "zero gold"): the name's accent — a gold dusk horizon under a slate rain sky (3 flat bands)
            // and gold-leaning highlights on lit facades / wet ground, over the blue-teal darks.
            9 => NightScript {
                name: "M9 neon rain dusk",
                day_grade: true,
                ev_bias: 2.6,
                pool_cap: 215.0,
                floor: 0.055,
                gain: 1.15,
                sky_override: true,
                sky_top: srgb3(0.20, 0.30, 0.50),
                sky_hor: srgb3(0.98, 0.74, 0.32),
                shadow_tint: srgb3(0.30, 0.52, 0.78),
                shadow_band: 0.3,
                light_tint: srgb3(1.0, 0.86, 0.32),
                light_tint_a: 0.45,
                key_tint: 0.9,
                saturation: 1.1,
                ..day
            },
            _ => day,
        };
    }
    let generic = NightScript {
        name: "night",
        night: true,
        sky_top: srgb3(0.04, 0.06, 0.16),
        sky_hor: srgb3(0.16, 0.22, 0.38),
        // H6 (J25 #7 milky night): darker night haze — distant planes step lighter, never to a milky floor
        fog: srgb3(0.11, 0.14, 0.24),
        fog_density: 0.012,
        fog_falloff: 0.18,
        fog_max: 0.38,
        fog_start: 8.0,
        moon_radius_deg: 1.8,
        moon_col: srgb3(0.96, 0.95, 0.88),
        moon_halo: 0.3,
        stars: 0.25,
        star_px: 1.8,
        // gate 6.0 (LIGHT-18): moon and shadow bands are the right way round now, so shadows are drawn (hatched), not cut out
        floor: 0.014,
        black_thr: 0.006,
        saturation: 1.0,
        gain: 1.15,
        shadow_tint: srgb3(0.25, 0.35, 0.75),
        shadow_tint_a: 0.35,
        light_tint: srgb3(1.0, 0.82, 0.55),
        light_tint_a: 0.3,
        halo: 0.9,
        // H6: smaller flat halos (J25 #5 big translucent circles read as bokeh)
        halo_radius: 1.4,
        scotopic: 0.4,
        actor_floor: 0.012,
        rim_strength: 1.0,
        rim_col: srgb3(0.80, 0.90, 1.0),
        spotted_black: 1.0,
        // G4: lifted silhouette interior (two-tone costume mass, actor_floor 0.006 -> 0.012) + lamp pools
        // capped below paper white
        pool_cap: 200.0,
        pool_dots: 6.0,
        // H6 (J25 #7 "milky night, 0 % below luma 16"): moon-shadow / unlit bands sink to near-black masses; the floor
        // lift stays on the moonlit band only
        shadow_mass: 0.45,
        ink_value: 0.25,
        ..day
    };
    match mission {
        // Werfen 1954: snow-moon. Big cold moon, crisp stars, pale blue snow haze, falling snow.
        1 => NightScript {
            name: "M1 snow-moon",
            sky_top: srgb3(0.04, 0.07, 0.19),
            sky_hor: srgb3(0.20, 0.27, 0.45),
            fog: srgb3(0.24, 0.30, 0.46),
            // light: the Bergfried (137 m from the start, SETS-A) must read through it
            fog_density: 0.004,
            fog_max: 0.35,
            moon_radius_deg: 2.6,
            // north sky, behind/above the Bergfried seen from the start zone (SETS-A-3)
            moon_azimuth: Some(Vec2::new(0.15, -1.0)),
            moon_halo: 0.35,
            stars: 0.35,
            snow: 0.9,
            floor: 0.010,
            black_thr: 0.012,
            gain: 1.0,
            shadow_mass: 0.6,
            moon_tint: 0.3,
            enemy_rim: srgb3(1.0, 0.50, 0.26),
            ..generic
        },
        // Port Hercule 1968: teal harbour, gold quay lamps, a low yellow moon over the sea.
        4 => NightScript {
            name: "M4 teal harbour",
            sky_top: srgb3(0.02, 0.08, 0.11),
            sky_hor: srgb3(0.07, 0.30, 0.33),
            fog: srgb3(0.05, 0.18, 0.21),
            fog_density: 0.010,
            fog_falloff: 0.2,
            moon_radius_deg: 1.7,
            moon_col: srgb3(1.0, 0.92, 0.72),
            stars: 0.22,
            floor: 0.045,
            black_thr: 0.004,
            gain: 0.95,
            moon_tint: 0.6,
            saturation: 1.1,
            shadow_tint: srgb3(0.08, 0.45, 0.48),
            shadow_tint_a: 0.45,
            light_tint: srgb3(1.0, 0.74, 0.32),
            light_tint_a: 0.4,
            halo: 1.0,
            halo_radius: 1.6,
            scotopic: 0.25,
            rim_col: srgb3(0.65, 1.0, 0.95),
            enemy_rim: srgb3(1.0, 0.40, 0.32),
            ..generic
        },
        // East Berlin 1972: sodium fog. H6 (J22 #2, J25 #2): the yard in a COOL slate base, the sodium lamps print
        // hard-edged amber pools (lamps x5 -> 2 flat rings + core), moon shadows kept (lift on the moonlit band only),
        // thinner ochre fog so pools 20-40 m away still read; hazy sodium glow on the horizon.
        5 => NightScript {
            name: "M5 sodium fog",
            sky_top: srgb3(0.05, 0.04, 0.06),
            sky_hor: srgb3(0.40, 0.24, 0.09),
            fog: srgb3(0.26, 0.19, 0.11),
            fog_density: 0.022,
            fog_falloff: 0.08,
            fog_max: 0.5,
            fog_start: 6.0,
            moon_radius_deg: 1.4,
            moon_col: srgb3(0.95, 0.82, 0.60),
            moon_halo: 0.3,
            stars: 0.04,
            // the moonlit ground keeps a slate lift; shadow masses go to ink
            floor: 0.04,
            black_thr: 0.012,
            shadow_mass: 0.75,
            gain: 1.1,
            // cool counter-colour of the sodium album: slate blue-green darks
            shadow_tint: srgb3(0.22, 0.34, 0.38),
            shadow_tint_a: 0.5,
            light_tint: srgb3(1.0, 0.58, 0.18),
            light_tint_a: 0.55,
            halo: 1.1,
            halo_radius: 1.6,
            scotopic: 0.1,
            rim_col: srgb3(1.0, 0.78, 0.45),
            // the cool counter-hue of the sodium album (J12): enemies carry a signal-green rim
            enemy_rim: srgb3(0.40, 1.0, 0.78),
            lamp_gain: 5.0,
            lamp_props: 160_000.0,
            ..generic
        },
        // Halcyon Tower 1988: deep INDIGO night (not violet, J12/G4) with a warm city glow on the horizon,
        // warm office practicals (amber light tint), cyan player rim.
        8 => NightScript {
            name: "M8 indigo office",
            sky_top: srgb3(0.05, 0.06, 0.21),
            sky_hor: srgb3(0.24, 0.24, 0.50),
            fog: srgb3(0.10, 0.12, 0.28),
            fog_density: 0.008,
            fog_falloff: 0.12,
            fog_max: 0.4,
            fog_start: 10.0,
            moon_radius_deg: 0.9,
            moon_col: srgb3(0.9, 0.9, 1.0),
            moon_halo: 0.2,
            stars: 0.03,
            // the plaza is lit by the city glow: a high violet floor so figures cut out against it (H6: on the moonlit
            // band only — shadow masses stay ink)
            // gate 6.0: whole plazas lie in the towers' moon shadow: hatched, never cut out as solid ink (black_thr ~ 0)
            // little lift, much gain: the painted crossing reads against the asphalt by its own colour
            floor: 0.045,
            black_thr: 0.0005,
            shadow_mass: 0.49,
            moon_tint: 0.7,
            saturation: 0.8,
            gain: 4.0,
            shadow_tint: srgb3(0.20, 0.25, 0.62),
            shadow_tint_a: 0.45,
            // warm practicals: lit office windows / lamps / fluorescents lean amber (Die Hard, not Miami Vice)
            light_tint: srgb3(1.0, 0.72, 0.40),
            light_tint_a: 0.7,
            halo: 1.0,
            halo_radius: 1.3,
            scotopic: 0.15,
            rim_col: srgb3(0.90, 0.92, 1.0), // CHAR4-R1: paper-white rim, not a cyan neon piping (J29 #3)
            ..generic
        },
        // The lair 2014, storm night: three planes by VALUE, because one blue wash merged hills, halls and ground (gate 6.0):
        // moonlit rock and concrete stay neutral slate, shadows are blue-black masses, distance steps lighter in rain haze.
        11 => NightScript {
            name: "M11 storm slate",
            sky_top: srgb3(0.04, 0.06, 0.13),
            sky_hor: srgb3(0.17, 0.22, 0.32),
            fog: srgb3(0.20, 0.25, 0.34),
            fog_density: 0.005,
            fog_falloff: 0.05,
            fog_max: 0.25,
            fog_start: 60.0,
            stars: 0.0,
            floor: 0.012,
            black_thr: 0.0008,
            gain: 2.7,
            saturation: 0.85,
            shadow_mass: 0.49,
            moon_tint: 0.12,
            shadow_tint: srgb3(0.24, 0.32, 0.58),
            shadow_tint_a: 0.4,
            sky_dome: 1.0,
            ..generic
        },
        _ => generic,
    }
}

/// Test flash curve: full white for `TEST_FLASH_HOLD` s, then a linear decay.
pub fn test_flash_value(dt: f32) -> f32 {
    if dt < 0.0 {
        0.0
    } else if dt < TEST_FLASH_HOLD {
        1.0
    } else {
        (1.0 - (dt - TEST_FLASH_HOLD) / TEST_FLASH_DECAY).max(0.0)
    }
}

/// H6 drawn-flash curve at `age` s after the flash peak: 1 for `FLASH_VIS_HOLD`, quadratic ease-out to 0 at
/// `FLASH_VIS_END` (the white-out clears from the frame edges inward as the burst radius follows it). Unit tested.
pub fn flash_visual(age: f32) -> f32 {
    if age < 0.0 || age >= FLASH_VIS_END {
        0.0
    } else if age < FLASH_VIS_HOLD {
        1.0
    } else {
        let k = 1.0 - (age - FLASH_VIS_HOLD) / (FLASH_VIS_END - FLASH_VIS_HOLD);
        k * k
    }
}

/// Muzzle light pulse 0..1 at `age` s after the shot (fast attack, quadratic decay).
#[cfg_attr(not(test), allow(dead_code))]
pub fn muzzle_pulse(age: f32) -> f32 {
    muzzle_pulse_len(age, MUZZLE_PULSE_S)
}

/// Pulse with a floor: the first two rendered frames after a shot are always lit (1.0, 0.6), so a shot is
/// never skipped at low frame rates (a 70 ms pulse fits inside one 150 ms swarm frame). Unit tested.
pub fn muzzle_pulse_frames(age: f32, len: f32, frames_lit: u8) -> f32 {
    let floor = match frames_lit {
        0 => 1.0,
        1 => 0.6,
        _ => 0.0,
    };
    if age < 0.0 {
        return 0.0;
    }
    muzzle_pulse_len(age, len).max(floor)
}

fn muzzle_pulse_len(age: f32, len: f32) -> f32 {
    if !(0.0..len).contains(&age) {
        return 0.0;
    }
    let k = 1.0 - age / len;
    k * k
}

/// HSV hue (deg) of a linear colour (telemetry + tests).
pub fn hue_deg(c: Vec3) -> f32 {
    let (mx, mn) = (c.max_element(), c.min_element());
    let d = mx - mn;
    if d < 1e-6 {
        return 0.0;
    }
    let h = if mx == c.x {
        ((c.y - c.z) / d).rem_euclid(6.0)
    } else if mx == c.y {
        (c.z - c.x) / d + 2.0
    } else {
        (c.x - c.y) / d + 4.0
    };
    h * 60.0
}

/// Indices of the `cap` lamps nearest to `eye` (stable for ties).
pub fn nearest_lamps(eye: Vec3, lamps: &[Vec3], cap: usize) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..lamps.len()).collect();
    idx.sort_by(|&a, &b| lamps[a].distance_squared(eye).total_cmp(&lamps[b].distance_squared(eye)).then(a.cmp(&b)));
    idx.truncate(cap);
    idx
}

/// Cloud decks of the weather: cover, number of decks, and how far the low one has drifted (cloud-plane units; the plane is
/// 1100 m up, so 1 unit = 1100 m; drift drawn 12 x faster than life or nobody would see it move).
pub fn cloud_decks(env: &Environment) -> Vec4 {
    use co_world::Weather as W;
    let (decks, hurry) = match env.weather {
        W::Fog => return Vec4::ZERO, // the fog hides them
        W::Storm => (2.0, 4.0),
        W::Clear => (1.0, 1.0),
        _ => (2.0, 1.0),
    };
    let d = env.wind.dir * (env.wind.mean * env.now * 12.0 * hurry / 1100.0);
    // clouds move WITH the wind: the pattern is sampled upwind
    Vec4::new((0.25 + 0.65 * env.cloud_cover).min(0.95), decks, -d.x, -d.z)
}

/// What rain or frost does to a solid's highlight, from its name (`Concrete#12`, `Prop Box wet asphalt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Other,
    Stone,
    Ice,
}

pub fn skin_of(name: &str) -> Skin {
    let n = name.to_lowercase();
    let word = |w: &str| n.split(|c: char| !c.is_alphanumeric()).any(|x| x == w);
    if n.starts_with("ice") || word("ice") {
        Skin::Ice
    } else if ["ground", "concrete", "reinforced", "brick"].iter().any(|p| n.starts_with(p)) || ["asphalt", "cobbles", "paving", "pavement", "kerb", "quay"].iter().any(|w| word(w)) {
        Skin::Stone
    } else {
        Skin::Other
    }
}

/// How much a material's highlight breaks up (F1): wet stone, metal and ice only. (breakup, wet film)
pub fn stamp_breakup(rough: f32, metallic: f32, ice: bool, wet01: f32, outdoor_stone: bool) -> Vec2 {
    if ice || metallic > 0.3 {
        return Vec2::new(0.55, 0.0);
    }
    if wet01 > 0.5 && outdoor_stone && rough > 0.5 {
        return Vec2::new(0.70, wet01);
    }
    Vec2::ZERO
}

/// Moon direction from the level's moon light: same azimuth, elevation clamped to 16..34
/// degrees so the disc sits in a third-person frame instead of at the zenith.
pub fn moon_dir(dir_to_light: Vec3) -> Vec3 {
    let h = Vec2::new(dir_to_light.x, dir_to_light.z);
    let h = if h.length_squared() < 1e-6 { Vec2::new(0.4, 0.9).normalize() } else { h.normalize() };
    let el = dir_to_light.y.clamp(-1.0, 1.0).asin().clamp(16f32.to_radians(), 34f32.to_radians());
    Vec3::new(h.x * el.cos(), el.sin(), h.y * el.cos())
}

fn pick_night_script(mut script: ResMut<NightScript>, look: Res<RenderLook>, level: Res<LevelInfo>, clear: Option<Res<ClearColor>>, mut tel: ResMut<Telemetry>) {
    *script = script_for(level.mission_id, look.night);
    // A/B hooks (VERIFY2 / RENDER4 probes): CO_RENDER_ENEMY_FAR=0 turns the H8 enemy distance fill off,
    // CO_RENDER_SHADOW_MASS=0 the H6 night shadow masses (grade)
    if let Some(v) = std::env::var("CO_RENDER_ENEMY_FAR").ok().and_then(|v| v.parse::<f32>().ok()) {
        script.enemy_far = v.max(0.0);
    }
    if let Some(v) = std::env::var("CO_RENDER_SHADOW_MASS").ok().and_then(|v| v.parse::<f32>().ok()) {
        script.shadow_mass = v.clamp(0.0, 1.0);
    }
    // weather from the mission canon: rain streaks on rainy levels (M7 Costa Sombra dawn, M9 Golden Harbour dusk)
    if co_world::CANON.iter().any(|c| c.0 == level.mission_id && c.7 == co_world::Weather::Rain) {
        script.rain = 0.8;
    }
    if !script.night {
        // day haze in the level's own clear colour (slightly darker, as tonemapped)
        if let Some(c) = clear {
            let l = c.0.to_linear();
            script.fog = Vec3::new(l.red, l.green, l.blue) * 0.85;
        }
    }
    tel.set("render.script_mission", level.mission_id as f64);
    tel.set("render.script_night", if script.night { 1.0 } else { 0.0 });
    tel.set("render.rain", script.rain as f64);
    // G4 closure (VERIFY): player vs enemy rim hue (deg) of this level's script, exposure bias
    tel.set("render.rim_hue_player", hue_deg(script.rim_col) as f64);
    tel.set("render.rim_hue_enemy", hue_deg(script.enemy_rim) as f64);
    tel.set("render.ev_bias", script.ev_bias as f64);
    tel.set("render.day_grade", if script.day_grade { 1.0 } else { 0.0 });
    info!("render2 colour script: {} (mission {})", script.name, level.mission_id);
}

/// F2 light budget: keep only the `MAX_ACTIVE_LAMPS` level lamps nearest to the camera active
/// (others `Visibility::Hidden` => not clustered, not shaded). Re-evaluated every 0.3 s.
fn cap_lamps(
    time: Res<Time<Real>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut lamps: Query<(&Name, &GlobalTransform, &mut Visibility), (Or<(With<PointLight>, With<SpotLight>)>, Without<MuzzleLight>)>,
    mut tel: ResMut<Telemetry>,
    mut last: Local<f32>,
) {
    let t0 = std::time::Instant::now();
    let now = time.elapsed_secs();
    if now - *last < 0.3 {
        return;
    }
    *last = now;
    let Ok(ctf) = cam.single() else { return };
    let eye = ctf.translation();
    let mut ents: Vec<(Vec3, Mut<Visibility>)> = Vec::new();
    for (name, tf, vis) in &mut lamps {
        if name.as_str().starts_with("Lamp") {
            ents.push((tf.translation(), vis));
        }
    }
    let pos: Vec<Vec3> = ents.iter().map(|e| e.0).collect();
    let keep = nearest_lamps(eye, &pos, if w6_off("F2") { 12 } else { MAX_ACTIVE_LAMPS });
    let mut on = vec![false; ents.len()];
    for i in keep {
        on[i] = true;
    }
    for (i, (_, vis)) in ents.iter_mut().enumerate() {
        let want = if on[i] { Visibility::Inherited } else { Visibility::Hidden };
        if **vis != want {
            **vis = want;
        }
    }
    tel.set("render.lamps_total", pos.len() as f64);
    tel.set("render.lamps_active", on.iter().filter(|b| **b).count() as f64);
    tel.set("render2_cap_lamps_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[allow(clippy::too_many_arguments)]
fn update_grade_settings(
    time: Res<Time<Real>>,
    fx: Res<CameraFx>,
    look: Res<RenderLook>,
    script: Res<NightScript>,
    palette: Res<Palette>,
    dirs: Query<&GlobalTransform, With<DirectionalLight>>,
    points: Query<(&GlobalTransform, &PointLight, &InheritedVisibility), Without<MuzzleLight>>,
    spots: Query<(&GlobalTransform, &SpotLight, &InheritedVisibility), Without<MuzzleLight>>,
    muzzles: Res<MuzzleLights>,
    mut cam: Query<(&GlobalTransform, &mut GradeSettings, &mut Camera), With<MainCamera>>,
    mut tel: ResMut<Telemetry>,
    mut dbg: Local<(bool, bool)>,
    (wl, solids, env): (Res<WorldLights>, Res<WorldSolids>, Res<Environment>),
    shadowed: Query<(&Transform, &HitboxSet, Option<&CastShadow>, Option<&Health>, Has<Player>), With<Actor>>,
    (level, enc, dry, beams, mission, mut danger): (Res<LevelInfo>, Res<Enclosure>, Res<crate::plugins::water::DryBoxes>, Res<Beams>, Res<MissionStatus>, Local<(f32, hand::Ab)>),
) {
    let t0 = std::time::Instant::now();
    let (band_debug, band_init) = &mut *dbg;
    if !*band_init {
        *band_init = true;
        *band_debug = env_flag("CO_RENDER_BAND_DEBUG") == Some(true);
    }
    let Ok((ctf, mut gs, mut camera)) = cam.single_mut() else { return };
    let s = &*script;
    let eye = ctf.translation();
    let fwd = ctf.forward().as_vec3();
    // moon on the moon light's azimuth
    let to_light = match s.moon_azimuth {
        Some(az) => Vec3::new(az.x, 0.0, az.y).normalize_or(Vec3::NEG_Z) + Vec3::Y * 0.45,
        None => dirs.iter().next().map(|t| -t.forward().as_vec3()).unwrap_or(Vec3::new(0.3, 0.5, 0.8)),
    };
    let md = moon_dir(to_light);
    // halo lamps: visible lamps in front of (or around) the camera, nearest first
    let mut cands: Vec<(Vec3, Vec3, f32)> = Vec::new();
    for (tf, pl, vis) in &points {
        if vis.get() && pl.intensity > 1000.0 {
            cands.push((tf.translation(), lin3(pl.color), pl.intensity));
        }
    }
    for (tf, sl, vis) in &spots {
        if vis.get() && sl.intensity > 1000.0 {
            cands.push((tf.translation(), lin3(sl.color), sl.intensity));
        }
    }
    cands.retain(|c| (c.0 - eye).dot(fwd) > -2.0 && c.0.distance(eye) < 80.0);
    let pos: Vec<Vec3> = cands.iter().map(|c| c.0).collect();
    let pick = nearest_lamps(eye, &pos, MAX_HALOS);
    let mut lamps = [Vec4::ZERO; 8];
    let mut lamp_cols = [Vec4::ZERO; 8];
    for (k, &i) in pick.iter().enumerate() {
        let (p, c, inten) = cands[i];
        let cn = c / c.max_element().max(1e-3);
        let strength = s.halo * (inten / 150_000.0).clamp(0.3, 1.5) * if s.night { 0.32 } else { 0.10 };
        lamps[k] = p.extend(s.halo_radius);
        lamp_cols[k] = cn.extend(strength);
    }
    let fog_on = s.fog_density > 0.0 && !(fx.thermal || fx.night_vision);
    // G4: screen-space warm muzzle spill (works in daylight too, where a point light vanishes in the lit band)
    // C1: and at night, as a hue replace: the blue night ambient printed a yellow flash violet-grey (LIGHT 5.2)
    let (mut mz, mut mz_cols) = ([Vec4::ZERO; 4], [Vec4::ZERO; 4]);
    let mut n_mz = 0;
    for (at, k, col, radius) in muzzles.spill().take(4) {
        mz[n_mz] = at.extend(k);
        mz_cols[n_mz] = if w6_off("C1") { srgb3(1.0, 0.70, 0.36).extend(3.5) } else { col.extend(radius) };
        n_mz += 1;
    }
    let vision = fx.thermal || fx.night_vision;
    // The page paints its own night sky, so the camera may clear to black: then every pixel without depth that is not black
    // is a beam or a puff. (The clear colour itself comes out of the tonemapper changed and cannot be subtracted.)
    let keep_sky = s.night && !vision && !(w6_off("F2") && w6_off("C2"));
    let black = matches!(camera.clear_color, ClearColorConfig::Custom(_));
    if black != keep_sky {
        camera.clear_color = if keep_sky { ClearColorConfig::Custom(Color::BLACK) } else { ClearColorConfig::Default };
    }
    let of = |want: bool| shadowed.iter().filter(move |a| a.4 == want && a.3.is_none_or(|h| h.hp > 0.0)).map(|a| (a.0.translation, a.1, a.2));
    let ink = lamps::ink_shadows(&wl, &solids, &lamps::shadow_actors(of(true).next(), of(false)));
    *gs = GradeSettings {
        sky_top: s.sky_top.extend(if s.night { 1.0 } else { 0.0 }),
        sky_hor: s.sky_hor.extend(s.dither),
        fog: s.fog.extend(if fog_on { s.fog_density * hand::fog_left(&enc) } else { 0.0 }),
        fog2: Vec4::new(s.fog_falloff, s.fog_base, s.fog_max, s.fog_start),
        moon: md.extend(s.moon_radius_deg.to_radians()),
        moon_col: s.moon_col.extend(s.moon_halo),
        // w: rain amount (overlay pass)
        stars: Vec4::new(s.stars, s.star_px, 1.0, if fx.thermal || fx.night_vision { 0.0 } else { s.rain }),
        snow: Vec4::new(s.snow, 1.1, 2.4, 0.35),
        grade: Vec4::new(s.floor, s.black_thr, s.saturation, s.gain),
        shadow_tint: s.shadow_tint.extend(s.shadow_tint_a),
        light_tint: s.light_tint.extend(s.light_tint_a),
        // halos only at night (day lamps are off-key; saves the overlay pass on day levels)
        misc: Vec4::new(time.elapsed_secs() % 1000.0, if s.night { pick.len() as f32 } else { 0.0 }, fx.eye_adaptation, 0.6),
        flash: Vec4::new(look.flash_vis.clamp(0.0, 1.0), 0.5, 0.47, 44.0),
        paper: lin4(palette.paper),
        ink: (lin4(palette.ink).truncate() * s.ink_value).extend(1.0),
        lamps,
        lamp_cols,
        look: Vec4::new(
            if s.day_grade && !vision { 1.0 } else { 0.0 },
            // CO_RENDER_BAND_DEBUG=1: the grade pass paints the cel band (alpha) as grey (-1 marker)
            if *band_debug { -1.0 } else { s.shadow_band },
            if s.sky_override && !vision { 1.0 } else { 0.0 },
            if s.pool_cap > 0.0 && !vision { srgb3(s.pool_cap / 255.0, 0.0, 0.0).x } else { 0.0 },
        ),
        // night without C1: the muzzle point light prints hot rings (cel band 4), the spill is for day
        muzzles: if vision || s.night && w6_off("C1") { [Vec4::ZERO; 4] } else { mz },
        muzzle_col: srgb3(1.0, 0.70, 0.36).extend(3.5),
        // H6: night shadow masses, flat halos, >= 1 px rain/snow strokes (AA)
        h6: Vec4::new(if s.night && !vision { s.shadow_mass } else { 0.0 }, 1.0, 1.0, if vision { 0.0 } else if s.night { s.moon_tint } else if s.day_grade { s.key_tint } else { 0.0 }),
        muzzle_cols: mz_cols,
        ink_n: Vec4::new(if vision { 0.0 } else { ink.n as f32 }, 0.0, 0.0, 0.0),
        ink_pairs: std::array::from_fn(|i| ink.pairs[i / 3][i % 3]),
        ink_balls: ink.balls,
        ink_caps: std::array::from_fn(|r| std::array::from_fn(|i| ink.caps[r / 2][(r % 2 * 32 + i) / 2][i % 2])),
        clouds: Vec4::ZERO,
        clear: Vec4::new(0.0, 0.0, 0.0, if keep_sky { 1.0 } else { 0.0 }),
        ..default()
    };
    if !vision {
        let (danger, ab) = &mut *danger;
        *danger = hand::follow_danger(*danger, hand::danger_of(&tel, mission.alarm_raised), time.delta_secs());
        let lit = hand::beam_uniform(&beams, &solids, eye, of(true).next().map(|a| a.0 + Vec3::Y), s.night);
        hand::fill(&mut gs, level.mission_id, eye, *danger, &enc, &dry, lit);
        ab.step(time.elapsed_secs(), time.delta_secs(), &mut gs);
        tel.set("paint8_danger", *danger as f64);
        tel.set("paint8_inside", gs.room.x as f64);
        tel.set("paint8_beams", gs.script.z as f64);
    }
    gs.clouds = if vision || w6_off("I1") { Vec4::ZERO } else { cloud_decks(&env) };
    tel.set("ink_shadows", ink.n as f64);
    tel.set("render.muzzle_spill", n_mz as f64);
    tel.set("render.halo_lamps", if s.night { pick.len() as f64 } else { 0.0 });
    tel.set("render2_grade_us", t0.elapsed().as_secs_f64() * 1e6);
}

fn lin3(c: Color) -> Vec3 {
    let l = c.to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// F1 closure probe: the player's screen box (normalised 0..1, y down) in telemetry, so
/// `artifacts/render2/probe.py` can measure silhouette contrast vs the local background.
fn player_screen_box(cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>, player: Query<&GlobalTransform, With<Player>>, mut tel: ResMut<Telemetry>) {
    let (Ok((camera, ctf)), Ok(ptf)) = (cam.single(), player.single()) else { return };
    let Some(vp) = camera.logical_viewport_size() else { return };
    let p = ptf.translation();
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    let mut n = 0;
    for &(dx, dy, dz) in &[(-0.3, 0.0, -0.3), (0.3, 0.0, 0.3), (-0.3, 1.8, 0.3), (0.3, 1.8, -0.3), (-0.3, 0.9, 0.3), (0.3, 0.9, -0.3), (0.3, 0.0, -0.3), (-0.3, 1.8, -0.3)] {
        if let Ok(s) = camera.world_to_viewport(ctf, p + Vec3::new(dx, dy, dz)) {
            lo = lo.min(s / vp);
            hi = hi.max(s / vp);
            n += 1;
        }
    }
    if n < 4 {
        return;
    }
    tel.set("render.player_bx0", lo.x as f64);
    tel.set("render.player_by0", lo.y as f64);
    tel.set("render.player_bx1", hi.x as f64);
    tel.set("render.player_by1", hi.y as f64);
}

/// H6: night lamp gain (`NightScript.lamp_gain`, M5 x5) on the level's lamps (`Lamp*`) when they spawn, so a yard lamp's
/// pool reaches the flat hot rings of the cel ladder. DESTRUCTION's power toggle stores its base after this (first
/// toggle), so switching a lamp off/on keeps the gain.
fn boost_lamps(
    look: Res<RenderLook>,
    script: Res<NightScript>,
    mut points: Query<(&Name, &mut PointLight), Added<PointLight>>,
    mut spots: Query<(&Name, &mut SpotLight), Added<SpotLight>>,
    mut tel: ResMut<Telemetry>,
    mut n: Local<u32>,
) {
    if !look.night || (script.lamp_gain - 1.0).abs() < 1e-3 {
        return;
    }
    for (name, mut pl) in &mut points {
        if name.as_str().starts_with("Lamp") {
            pl.intensity *= script.lamp_gain;
            *n += 1;
        }
    }
    for (name, mut sl) in &mut spots {
        // flood masts are already 1.2M lm: only the small spots get the gain
        if name.as_str().starts_with("Lamp") && sl.intensity < 200_000.0 {
            sl.intensity *= script.lamp_gain;
            *n += 1;
        }
    }
    tel.set("render.lamps_boosted", *n as f64);
}

/// H6 (M5): a pool light under every drawn `sodium lamp` glow prop >= 4 m up without a level light within 2.5 m
/// (`NightScript.lamp_props` lumens). Named `LampFx#` so the light budget (`cap_lamps`, nearest 12) and the halos treat
/// them like level lamps; in `WorldLights` for the guards but without `eye` (exposure is tuned without them), and not on
/// a power circuit (decorative lamps). Once.
fn lamp_prop_lights(
    mut commands: Commands,
    look: Res<RenderLook>,
    script: Res<NightScript>,
    props: Query<(&Name, &Transform), Without<PointLight>>,
    lights: Query<&Transform, Or<(With<PointLight>, With<SpotLight>)>>,
    mut wl: ResMut<WorldLights>,
    mut tel: ResMut<Telemetry>,
    mut done: Local<bool>,
) {
    if *done || props.is_empty() {
        return;
    }
    *done = true;
    if !look.night || script.lamp_props <= 0.0 {
        return;
    }
    let cone = co_ai::Cone { dir: Vec3::NEG_Y, inner: 23f32.to_radians(), outer: 38f32.to_radians() };
    let existing: Vec<Vec3> = lights.iter().map(|t| t.translation).collect();
    let mut n = 0;
    for (name, tf) in &props {
        let p = tf.translation;
        if !name.as_str().ends_with("sodium lamp") || p.y < 4.0 || existing.iter().any(|l| l.distance(p) < 2.5) {
            continue;
        }
        commands.spawn((
            SpotLight { intensity: script.lamp_props, range: 15.0, color: Color::srgb(1.0, 0.62, 0.22), shadows_enabled: false, inner_angle: cone.inner, outer_angle: cone.outer, ..default() },
            Transform::from_translation(p - Vec3::Y * 0.3).looking_to(Vec3::NEG_Y, Vec3::Z),
            Name::new(format!("LampFx#{n}")),
        ));
        // What the page shows as lit, a guard sees as lit.
        wl.lights.push(WorldLight { eye: false, cone: Some(cone), ..WorldLight::new(p - Vec3::Y * 0.3, (script.lamp_props / 150_000.0).min(1.0), 15.0, None) });
        n += 1;
    }
    tel.set("render.lamp_prop_lights", n as f64);
}

/// H8 closure probe (with TACTICS3): screen box of the NEAREST living bot inside the view (normalised 0..1, y down) +
/// its distance, so a probe can measure enemy-vs-background contrast per frame (`artifacts/render4/enemyprobe.py`).
fn enemy_screen_box(
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    bots: Query<(&GlobalTransform, Option<&Health>), With<Bot>>,
    solids: Res<WorldSolids>,
    mut tel: ResMut<Telemetry>,
) {
    let Ok((camera, ctf)) = cam.single() else { return };
    let Some(vp) = camera.logical_viewport_size() else { return };
    let eye = ctf.translation();
    let fwd = ctf.forward().as_vec3();
    let mut best: Option<(f32, Vec2, Vec2)> = None;
    for (tf, hp) in &bots {
        if hp.is_some_and(|h| h.hp <= 0.0) {
            continue;
        }
        let p = tf.translation();
        let d = p.distance(eye);
        if (p - eye).dot(fwd) <= 0.5 || best.as_ref().is_some_and(|b| b.0 <= d) {
            continue;
        }
        // visible only: the chest must not be hidden behind a world solid (a box over a wall measures the wall)
        let chest = p + Vec3::Y * 1.3;
        let to = chest - eye;
        if solids.raycast(&co_core::Ray::new(eye, to), (to.length() - 0.4).max(0.0)).is_some() {
            continue;
        }
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        let mut k = 0;
        for &(dx, dy, dz) in &[(-0.3, 0.0, -0.3), (0.3, 0.0, 0.3), (-0.3, 1.8, 0.3), (0.3, 1.8, -0.3), (0.3, 0.0, -0.3), (-0.3, 1.8, -0.3)] {
            if let Ok(s) = camera.world_to_viewport(ctf, p + Vec3::new(dx, dy, dz)) {
                lo = lo.min(s / vp);
                hi = hi.max(s / vp);
                k += 1;
            }
        }
        // fully inside the frame only (a half-clipped box would mix in the frame edge)
        if k == 6 && lo.x >= 0.0 && lo.y >= 0.0 && hi.x <= 1.0 && hi.y <= 1.0 {
            best = Some((d, lo, hi));
        }
    }
    match best {
        Some((d, lo, hi)) => {
            tel.set("render.enemy_dist", d as f64);
            tel.set("render.enemy_bx0", lo.x as f64);
            tel.set("render.enemy_by0", lo.y as f64);
            tel.set("render.enemy_bx1", hi.x as f64);
            tel.set("render.enemy_by1", hi.y as f64);
        }
        None => tel.set("render.enemy_dist", -1.0),
    }
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct GradeLabel;

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct FlashLabel;

#[derive(Default)]
struct GradeNode;

#[derive(Default)]
struct FlashNode;

type GradeQuery = (&'static ViewTarget, &'static ViewPrepassTextures, &'static GradeSettings, &'static DynamicUniformIndex<GradeSettings>, &'static ViewUniformOffset);

fn run_grade_pass(
    flash: bool,
    render_context: &mut RenderContext,
    (view_target, prepass, settings, index, view_offset): QueryItem<GradeQuery>,
    world: &World,
) -> Result<(), NodeRunError> {
    // post-ink overlay: only when a flash, falling snow or lamp halos have something to draw
    if flash && settings.flash.x <= 0.001 && settings.snow.x <= 0.0 && settings.stars.w <= 0.0 && settings.misc.y < 0.5 && settings.script.z < 0.5 {
        return Ok(());
    }
    let pipe = world.resource::<GradePipeline>();
    let cache = world.resource::<PipelineCache>();
    let id = match (flash, view_target.is_hdr()) {
        (false, true) => pipe.grade_hdr,
        (false, false) => pipe.grade_sdr,
        (true, true) => pipe.flash_hdr,
        (true, false) => pipe.flash_sdr,
    };
    let Some(pipeline) = cache.get_render_pipeline(id) else { return Ok(()) };
    let Some(depth) = prepass.depth_view() else { return Ok(()) };
    let uniforms = world.resource::<ComponentUniforms<GradeSettings>>();
    let Some(binding) = uniforms.uniforms().binding() else { return Ok(()) };
    let Some(view_binding) = world.resource::<ViewUniforms>().uniforms.binding() else { return Ok(()) };
    let diagnostics = render_context.diagnostic_recorder();
    let post = view_target.post_process_write();
    let bind_group = render_context.render_device().create_bind_group(
        "render2_grade_bind_group",
        &pipe.layout,
        &BindGroupEntries::sequential((post.source, &pipe.sampler, depth, binding, view_binding)),
    );
    let mut pass = render_context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some(if flash { "render2_flash_pass" } else { "render2_grade_pass" }),
        color_attachments: &[Some(RenderPassColorAttachment { view: post.destination, resolve_target: None, ops: Operations::default() })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
    });
    let span = diagnostics.pass_span(&mut pass, if flash { "render2_flash" } else { "render2_grade" });
    pass.set_render_pipeline(pipeline);
    pass.set_bind_group(0, &bind_group, &[index.index(), view_offset.offset]);
    pass.draw(0..3, 0..1);
    span.end(&mut pass);
    Ok(())
}

impl ViewNode for GradeNode {
    type ViewQuery = GradeQuery;
    fn run(&self, _graph: &mut RenderGraphContext, render_context: &mut RenderContext, item: QueryItem<Self::ViewQuery>, world: &World) -> Result<(), NodeRunError> {
        run_grade_pass(false, render_context, item, world)
    }
}

impl ViewNode for FlashNode {
    type ViewQuery = GradeQuery;
    fn run(&self, _graph: &mut RenderGraphContext, render_context: &mut RenderContext, item: QueryItem<Self::ViewQuery>, world: &World) -> Result<(), NodeRunError> {
        run_grade_pass(true, render_context, item, world)
    }
}

#[derive(Resource)]
struct GradePipeline {
    layout: BindGroupLayout,
    sampler: Sampler,
    grade_hdr: CachedRenderPipelineId,
    grade_sdr: CachedRenderPipelineId,
    flash_hdr: CachedRenderPipelineId,
    flash_sdr: CachedRenderPipelineId,
}

impl FromWorld for GradePipeline {
    fn from_world(world: &mut World) -> Self {
        let device = world.resource::<RenderDevice>();
        let layout = device.create_bind_group_layout(
            "render2_grade_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    texture_depth_2d(),
                    uniform_buffer::<GradeSettings>(true),
                    uniform_buffer::<ViewUniform>(true),
                ),
            ),
        );
        let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
        let grade = world.load_asset(GRADE_SHADER);
        let flash = world.load_asset(FLASH_SHADER);
        let mut make = |shader: &Handle<Shader>, format: TextureFormat, label: &'static str| {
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
        let grade_hdr = make(&grade, ViewTarget::TEXTURE_FORMAT_HDR, "render2_grade_hdr");
        let grade_sdr = make(&grade, TextureFormat::bevy_default(), "render2_grade_sdr");
        let flash_hdr = make(&flash, ViewTarget::TEXTURE_FORMAT_HDR, "render2_flash_hdr");
        let flash_sdr = make(&flash, TextureFormat::bevy_default(), "render2_flash_sdr");
        Self { layout, sampler, grade_hdr, grade_sdr, flash_hdr, flash_sdr }
    }
}

// ============================================================================
// Render world: the ink post node
// ============================================================================

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
struct InkPostLabel;

/// Quarter-resolution target of the ink pre-pass ("can a line be here", ink_pre.wgsl), one per view.
#[derive(Component)]
struct InkPreTexture(CachedTexture);

fn prepare_ink_pre(mut commands: Commands, mut cache: ResMut<TextureCache>, device: Res<RenderDevice>, views: Query<(Entity, &ViewTarget), With<InkPostSettings>>) {
    for (e, target) in &views {
        let size = target.main_texture().size();
        let tex = cache.get(
            &device,
            TextureDescriptor {
                label: Some("ink_pre_texture"),
                size: Extent3d { width: size.width.div_ceil(4), height: size.height.div_ceil(4), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: INK_PRE_FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        );
        commands.entity(e).insert(InkPreTexture(tex));
    }
}

const INK_PRE_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Shader variant of the ink pass: code that never runs still costs GPU time, so the special views (thermal, night vision,
/// debug modes) and the night / day pages are separate pipelines. Bit 0 `VISION`, bit 1 `NIGHT`, bit 2 SDR target.
fn ink_variant(s: &InkPostSettings, hdr: bool) -> usize {
    let vision = s.a.z > 0.5 || s.c.x > 0.5 || s.c.y > 0.5;
    vision as usize | (s.b.w > 0.5) as usize * 2 | !hdr as usize * 4
}

#[derive(Default)]
struct InkPostNode;

impl ViewNode for InkPostNode {
    type ViewQuery = (&'static ViewTarget, &'static ViewPrepassTextures, &'static InkPostSettings, &'static DynamicUniformIndex<InkPostSettings>, &'static ViewUniformOffset, &'static InkPreTexture);

    fn run(
        &self,
        _graph: &mut RenderGraphContext,
        render_context: &mut RenderContext,
        (view_target, prepass, settings, index, view_offset, pre): QueryItem<Self::ViewQuery>,
        world: &World,
    ) -> Result<(), NodeRunError> {
        let pipe = world.resource::<InkPostPipeline>();
        let cache = world.resource::<PipelineCache>();
        let Some(pipeline) = cache.get_render_pipeline(pipe.variants[ink_variant(settings, view_target.is_hdr())]) else { return Ok(()) };
        let Some(pre_pipeline) = cache.get_render_pipeline(pipe.pre) else { return Ok(()) };
        let (Some(depth), Some(normal)) = (prepass.depth_view(), prepass.normal_view()) else { return Ok(()) };
        let uniforms = world.resource::<ComponentUniforms<InkPostSettings>>();
        let Some(binding) = uniforms.uniforms().binding() else { return Ok(()) };
        let Some(view_binding) = world.resource::<ViewUniforms>().uniforms.binding() else { return Ok(()) };
        let diagnostics = render_context.diagnostic_recorder();
        let offsets = [index.index(), view_offset.offset];
        // `repeat` > 1 only for GPU cost measurement (CO_RENDER_POST_REPEAT=N):
        // both passes then run N times per frame, so frame-time delta / (N-1) = cost of the ink pass.
        for _ in 0..pipe.repeat {
            let post = view_target.post_process_write();
            let device = render_context.render_device();
            let pre_group = device.create_bind_group(
                "ink_pre_bind_group",
                &pipe.pre_layout,
                &BindGroupEntries::sequential((post.source, &pipe.sampler, depth, normal, binding.clone(), view_binding.clone())),
            );
            let bind_group = device.create_bind_group(
                "ink_post_bind_group",
                &pipe.layout,
                &BindGroupEntries::sequential((post.source, &pipe.sampler, depth, normal, binding.clone(), view_binding.clone(), &pre.0.default_view)),
            );
            for (label, target, pl, group) in [("ink_pre", &pre.0.default_view, pre_pipeline, &pre_group), ("ink_post", post.destination, pipeline, &bind_group)] {
                let mut pass = render_context.begin_tracked_render_pass(RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[Some(RenderPassColorAttachment { view: target, resolve_target: None, ops: Operations::default() })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                let span = diagnostics.pass_span(&mut pass, label);
                pass.set_render_pipeline(pl);
                pass.set_bind_group(0, group, &offsets);
                pass.draw(0..3, 0..1);
                span.end(&mut pass);
            }
        }
        Ok(())
    }
}

#[derive(Resource)]
struct InkPostPipeline {
    layout: BindGroupLayout,
    pre_layout: BindGroupLayout,
    sampler: Sampler,
    pre: CachedRenderPipelineId,
    /// Indexed by `ink_variant`.
    variants: [CachedRenderPipelineId; 8],
    repeat: u32,
}

impl FromWorld for InkPostPipeline {
    fn from_world(world: &mut World) -> Self {
        let device = world.resource::<RenderDevice>();
        // The pre-pass sees the first six bindings, the ink pass the same six + the pre-pass texture.
        let common = (
            texture_2d(TextureSampleType::Float { filterable: true }),
            sampler(SamplerBindingType::Filtering),
            texture_depth_2d(),
            texture_2d(TextureSampleType::Float { filterable: false }),
            uniform_buffer::<InkPostSettings>(true),
            uniform_buffer::<ViewUniform>(true),
        );
        let pre_layout = device.create_bind_group_layout("ink_pre_layout", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, common));
        let (a, b, c, d, e, f) = common;
        let layout = device.create_bind_group_layout(
            "ink_post_layout",
            &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (a, b, c, d, e, f, texture_2d(TextureSampleType::Float { filterable: true }))),
        );
        let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
        let (pre_shader, shader): (Handle<Shader>, Handle<Shader>) = (world.load_asset(PRE_SHADER), world.load_asset(POST_SHADER));
        let make = |label: &'static str, shader: &Handle<Shader>, layout: &BindGroupLayout, format: TextureFormat, shader_defs: Vec<ShaderDefVal>| {
            world.resource::<PipelineCache>().queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(label.into()),
                layout: vec![layout.clone()],
                vertex: fullscreen_shader_vertex_state(),
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    shader_defs,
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
        let pre = make("ink_pre", &pre_shader, &pre_layout, INK_PRE_FORMAT, vec![]);
        let variants = std::array::from_fn(|i| {
            let defs = [(1, "VISION"), (2, "NIGHT")].into_iter().filter(|(bit, _)| i & bit != 0).map(|(_, d)| d.into()).collect();
            make("ink_post", &shader, &layout, if i & 4 == 0 { ViewTarget::TEXTURE_FORMAT_HDR } else { TextureFormat::bevy_default() }, defs)
        });
        let repeat = std::env::var("CO_RENDER_POST_REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(1u32).clamp(1, 64);
        Self { layout, pre_layout, sampler, pre, variants, repeat }
    }
}

// ============================================================================
// Tests (pure rules)
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn night_bands_rise_with_light() {
        for a in [0.96, 0.984, 0.99, 1.0] {
            let b: Vec<f32> = [0.0, 0.5 * (1.0 - a), 1.0 - a, 0.2, 0.35, 0.6, 1.0].iter().map(|d| night_band(*d, a)).collect();
            assert!(b.windows(2).all(|w| w[0] <= w[1]), "{a}: {b:?}");
            // moon shadow < moonlight < lamp pool, in three different printed tones
            let t = [night_band(0.0, a), night_band((1.0 - a).max(0.005), a), night_band(0.4, a)].map(|b| cel_tone(b, 4));
            assert!(t[0] < t[1] && t[1] < t[2], "{a}: {t:?}");
        }
    }

    #[test]
    fn ink_variant_picks_the_page() {
        let s = |mode: f32, night: f32, thermal: f32, nv: f32| InkPostSettings { a: Vec4::new(0.0, 0.05, mode, 2.0), b: Vec4::new(0.0, 0.0, 0.0, night), c: Vec4::new(thermal, nv, 9.0, 0.1), ..default() };
        assert_eq!([ink_variant(&s(0., 0., 0., 0.), true), ink_variant(&s(0., 1., 0., 0.), true), ink_variant(&s(0., 1., 0., 0.), false)], [0, 2, 6]);
        // thermal, night vision and every debug mode need the full shader
        assert_eq!([ink_variant(&s(0., 0., 1., 0.), true), ink_variant(&s(0., 1., 0., 1.), true), ink_variant(&s(4., 0., 0., 0.), true)], [1, 3, 1]);
    }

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
        assert!(cel_tone(3.0, 4) > 2.4);
        assert_eq!(cel_tone(3.0, 3), 1.0);
    }

    #[test]
    fn cast_shadows_leave_the_lit_band() {
        // day, strong sky: ambient share 0.65 -> cast shadow (t = 0.65) is MID (halftone), full sun LIT
        assert_eq!(cel_tone(band_input(0.65, 0.65), 3), cel_tone(0.45, 3));
        assert_eq!(cel_tone(band_input(1.0, 0.65), 3), 1.0);
        // night, ambient share 0.45 -> ambient-only surface is in the SHADOW band (hatching / spotted blacks)
        assert_eq!(cel_tone(band_input(0.45, 0.45), 3), cel_tone(0.2, 3));
        // H6: a night with the moon at 1.6 % of the key (M1): moonlit = lit band, moon-shadowed (ambient only) = mid band
        assert_eq!(cel_tone(band_input(1.0, 0.984), 3), 1.0);
        assert_eq!(cel_tone(band_input(0.984, 0.984), 3), cel_tone(0.45, 3));
        // ambient-only level (no moon light): everything stays lit
        assert_eq!(cel_tone(band_input(1.0, 1.0), 3), 1.0);
        // lamp pool punch kept: t = 30 on top of a night key lands in the (capped) hot core
        assert!(cel_tone(band_input(30.0, 0.45), 4) >= POOL_LEVELS[2]);
    }

    #[test]
    fn lamp_pools_are_flat_concentric_rings() {
        // a lamp pool sweep (t from 0 to 60) gives exactly 3 extra FLAT levels above "lit" (G4: capped core)
        let mut tones: Vec<u32> = (0..6000).map(|i| (cel_tone(i as f32 * 0.01, 4) * 1000.0) as u32).collect();
        tones.dedup();
        assert_eq!(tones.len(), 4 + POOL_RINGS as usize, "{tones:?}");
        assert!(tones.windows(2).all(|w| w[1] > w[0]));
        assert_eq!(cel_tone(1.5, 4), cel_tone(2.4, 4));
        assert_eq!(cel_tone(2.5, 4), cel_tone(4.3, 4));
        // the core is capped: a 50x muzzle/lamp hot spot is the same flat core as a 5x one
        assert_eq!(cel_tone(50.0, 4), cel_tone(5.0, 4));
        assert_eq!(cel_tone(50.0, 4), POOL_LEVELS[2]);
        // H6: each ring prints at least 2x the lit band, one value step above the previous (pools read on a dark night)
        assert!(cel_tone(1.4, 4) >= 2.0 && cel_tone(2.5, 4) >= 1.8 * cel_tone(1.4, 4) && cel_tone(5.0, 4) >= 1.8 * cel_tone(2.5, 4));
    }

    #[test]
    fn pool_edge_is_a_halftone_ramp() {
        assert_eq!(pool_dot_coverage(1.0), 0.0);
        assert_eq!(pool_dot_coverage(2.43), 1.0);
        let mut prev = 0.0;
        for i in 0..=100 {
            let c = pool_dot_coverage(1.12 + i as f32 * 0.0131);
            assert!(c >= prev && (0.0..=1.0).contains(&c));
            prev = c;
        }
        // half the dots at the geometric middle of the edge band
        assert!((pool_dot_coverage((1.35f32 * 2.43).sqrt()) - 0.5).abs() < 0.01);
        assert_eq!(pool_dot_coverage(1.3), 0.0);
    }

    #[test]
    fn soft_cap_never_reaches_paper_white() {
        let cap = 0.578; // sRGB 200 in linear light
        for i in 0..200 {
            let l = i as f32 * 0.05;
            let c = soft_cap(l, cap);
            assert!(c <= cap + 1e-6, "{l} -> {c}");
            if l <= 0.75 * cap {
                assert_eq!(c, l);
            }
        }
        assert!(soft_cap(1.0, cap) > soft_cap(0.6, cap));
        assert_eq!(soft_cap(3.0, 0.0), 3.0);
    }

    #[test]
    fn muzzle_light_lights_at_least_two_frames() {
        // at 5 fps (0.2 s frames) a 70 ms pulse would be over before the 2nd frame: the floor keeps it lit
        assert_eq!(muzzle_pulse_frames(0.0, MUZZLE_PULSE_S, 0), 1.0);
        assert_eq!(muzzle_pulse_frames(0.2, MUZZLE_PULSE_S, 1), 0.6);
        assert_eq!(muzzle_pulse_frames(0.4, MUZZLE_PULSE_S, 2), 0.0);
        // at 60 fps the normal decay rules after the floor
        assert!(muzzle_pulse_frames(0.033, MUZZLE_PULSE_S, 2) > 0.0);
    }

    #[test]
    fn g4_scripts_enemy_rim_exposure_and_signatures() {
        for m in [1u32, 4, 5, 8] {
            let s = script_for(m, true);
            // enemy rim hue differs from the player's rim (hue distance in normalised rgb)
            let n = |v: Vec3| v / v.max_element().max(1e-4);
            assert!((n(s.enemy_rim) - n(s.rim_col)).length() > 0.5, "{}: enemy rim too close to the player's", s.name);
            let dh = (hue_deg(s.enemy_rim) - hue_deg(s.rim_col)).abs();
            assert!(dh.min(360.0 - dh) >= 60.0, "{}: rim hues {} vs {}", s.name, hue_deg(s.enemy_rim), hue_deg(s.rim_col));
            assert!(s.pool_cap > 0.0 && s.pool_cap <= 210.0 && s.pool_dots > 0.0, "{}", s.name);
        }
        // M8 indigo, not violet: blue dominates red in the sky and the shadow tint; warm light tint
        let m8 = script_for(8, true);
        assert!(m8.sky_top.z > m8.sky_top.x * 2.0 && m8.shadow_tint.z > m8.shadow_tint.x * 2.0);
        assert!(m8.sky_hor.x <= m8.sky_hor.z * 0.5, "{:?}", m8.sky_hor);
        assert!(m8.light_tint.x > m8.light_tint.z * 1.5);
        // M7/M9 (rain dawn/dusk) brighter; M3/M6 get a day colour script + explicit sky
        for m in [7u32, 9] {
            let s = script_for(m, false);
            assert!(s.ev_bias >= 0.9 && s.day_grade && s.floor > 0.0, "{}", s.name);
        }
        for m in [3u32, 6] {
            let s = script_for(m, false);
            assert!(s.day_grade && s.sky_override && s.shadow_band > 0.0, "{}", s.name);
        }
        // M6 signature: warm (ochre) highlights over cool (teal) shadows
        let m6 = script_for(6, false);
        assert!(m6.light_tint.x > m6.light_tint.z * 2.0 && m6.shadow_tint.z > m6.shadow_tint.x);
        // the other day levels keep the neutral wave-2 look
        assert!(!script_for(0, false).day_grade && !script_for(10, false).day_grade);
    }

    #[test]
    fn each_night_level_has_its_own_colour_script() {
        let ids = [1u32, 4, 5, 8];
        let s: Vec<NightScript> = ids.iter().map(|&m| script_for(m, true)).collect();
        for (i, a) in s.iter().enumerate() {
            assert!(a.night && a.rim_strength > 0.0 && a.actor_floor > 0.0, "{}", a.name);
            for b in &s[i + 1..] {
                let d = (a.sky_hor - b.sky_hor).length() + (a.fog - b.fog).length() + (a.shadow_tint - b.shadow_tint).length();
                assert!(d > 0.1, "{} vs {} too similar ({d})", a.name, b.name);
            }
        }
        // signatures: only M1 snows, M5 is the foggiest and the most orange, M8 the most violet sky
        assert!(s[0].snow > 0.0 && s[1].snow == 0.0 && s[2].snow == 0.0 && s[3].snow == 0.0);
        assert!(s[2].fog_density > s[0].fog_density && s[2].fog_density > s[1].fog_density && s[2].fog_density > s[3].fog_density);
        assert!(s[2].sky_hor.x > s[2].sky_hor.z * 2.0);
        assert!(s[3].sky_top.z > s[3].sky_top.y * 2.0);
        // day: no night script, but dithered sky + haze
        let d = script_for(2, false);
        assert!(!d.night && d.dither > 0.0 && d.snow == 0.0 && d.rim_strength == 0.0);
    }

    #[test]
    fn test_flash_holds_its_peak_then_recovers() {
        assert_eq!(test_flash_value(-0.1), 0.0);
        assert_eq!(test_flash_value(0.0), 1.0);
        assert_eq!(test_flash_value(TEST_FLASH_HOLD - 0.01), 1.0);
        assert!(test_flash_value(TEST_FLASH_HOLD + 0.5) < 1.0);
        assert_eq!(test_flash_value(TEST_FLASH_HOLD + TEST_FLASH_DECAY + 0.1), 0.0);
        // a shot 0.05-0.25 s after the trigger lands on the full peak
        assert!((0..=4).all(|k| test_flash_value(0.05 + k as f32 * 0.05) == 1.0));
    }

    #[test]
    fn h6_drawn_flash_recovers_within_half_a_second() {
        // full white-out right after the peak (the jury frame 0.2 s after the trigger lands on it)
        assert_eq!(flash_visual(0.0), 1.0);
        assert_eq!(flash_visual(0.2), 1.0);
        // monotone recovery, gone by 0.5 s (V3: 68.9 % of the frame still > 240 luma 0.9 s after the burst)
        let mut prev = 1.0;
        for i in 0..=60 {
            let v = flash_visual(i as f32 * 0.01);
            assert!(v <= prev + 1e-6 && (0.0..=1.0).contains(&v));
            prev = v;
        }
        assert!(flash_visual(0.4) < 0.25, "{}", flash_visual(0.4));
        assert_eq!(flash_visual(FLASH_VIS_END), 0.0);
        assert!(FLASH_VIS_END <= 0.5);
        assert_eq!(flash_visual(-0.1), 0.0);
    }

    #[test]
    fn h6_night_shadow_masses_m5_pools_and_m9_gold() {
        for m in [0u32, 1, 4, 5, 8] {
            let s = script_for(m, true);
            // gate 6.0 (LIGHT-18): was >= 0.5, set while moonlight and shadow were swapped. From 0.5 on the grade cuts dark
            // shadow to solid ink, and M8's plaza lies wholly in moon shadow: it must be hatched, not blacked out
            assert!(s.shadow_mass >= 0.45 && s.shadow_mass <= 1.0, "{}", s.name);
            assert!(s.halo_radius <= 1.6, "{}: halo {}", s.name, s.halo_radius);
        }
        // day levels: no shadow-mass crush, era ink as is; nights print a denser black (1954 sepia ink luma 26 -> < 18)
        assert_eq!(script_for(3, false).shadow_mass, 0.0);
        assert_eq!(script_for(3, false).ink_value, 1.0);
        for m in [1u32, 4, 5, 8] {
            let ink54 = srgb3(0.13, 0.10, 0.08) * script_for(m, true).ink_value;
            let l = 0.2126 * ink54.x + 0.7152 * ink54.y + 0.0722 * ink54.z;
            // the ink line itself prints <= luma 18 (spotted blacks x0.6 in the grade go lower)
            assert!(l.powf(1.0 / 2.2) * 255.0 < 18.0, "{}", l);
        }
        // M5: lamps strong enough for 2 flat rings, a COOL slate base under the sodium light, fog thin enough for
        // pools 20-40 m away (fog amount at 30 m on the ground < 0.55)
        let m5 = script_for(5, true);
        assert!(m5.lamp_gain >= 3.0 && m5.lamp_props > 0.0);
        assert!([1u32, 4, 8].iter().all(|&m| script_for(m, true).lamp_props == 0.0));
        assert!(m5.shadow_tint.z > m5.shadow_tint.x && m5.light_tint.x > m5.light_tint.z * 3.0);
        assert!(1.0 - (-(m5.fog_density * (30.0 - m5.fog_start))).exp() < 0.55);
        assert!(m5.floor <= 0.05);
        // M9 "Golden": a gold horizon band + gold highlight tint
        let m9 = script_for(9, false);
        assert!(m9.sky_override && m9.sky_hor.x > m9.sky_hor.z * 2.5, "{:?}", m9.sky_hor);
        let h = hue_deg(m9.light_tint);
        assert!((30.0..=55.0).contains(&h) && m9.light_tint_a >= 0.4 && m9.key_tint >= 0.4, "gold hue {h}");
        assert!([3u32, 6, 7].iter().all(|&m| script_for(m, false).key_tint == 0.0));
        // H8: enemies get the distance contrast on every level
        for (m, n) in [(0u32, false), (3, false), (6, false), (5, true), (8, true)] {
            assert!(script_for(m, n).enemy_far > 0.0);
        }
    }

    #[test]
    fn muzzle_pulse_is_short_and_decays() {
        assert_eq!(muzzle_pulse(0.0), 1.0);
        assert!(muzzle_pulse(0.03) < 1.0 && muzzle_pulse(0.03) > 0.0);
        assert_eq!(muzzle_pulse(MUZZLE_PULSE_S), 0.0);
        assert_eq!(muzzle_pulse(-0.01), 0.0);
    }

    #[test]
    fn lamp_cap_keeps_the_nearest() {
        let lamps: Vec<Vec3> = (0..30).map(|i| Vec3::new(i as f32 * 3.0, 4.0, 0.0)).collect();
        let k = nearest_lamps(Vec3::new(40.0, 1.7, 0.0), &lamps, 12);
        assert_eq!(k.len(), 12);
        assert!(k.iter().all(|&i| (lamps[i].x - 40.0).abs() <= 19.0), "{k:?}");
        assert_eq!(nearest_lamps(Vec3::ZERO, &lamps[..3], 12).len(), 3);
    }

    /// Page and guards count the same lamps on every level, the grade's own pool lamps of M5 included.
    #[test]
    fn the_page_shows_every_lamp_the_guards_count() {
        for id in 0..=12 {
            let Some(d) = co_world::maps::level(id) else { continue };
            let props = d.props.iter().filter(|p| p.tag.ends_with("sodium lamp") && p.center.y >= 4.0).count();
            assert!(d.lights.len() + props <= MAX_ACTIVE_LAMPS, "M{id}: {} + {props}", d.lights.len());
        }
    }

    #[test]
    fn clouds_follow_the_wind_and_the_weather() {
        use co_world::Weather as W;
        let at = |w: W, cover: f32, now: f32| cloud_decks(&Environment { weather: w, cloud_cover: cover, now, wind: co_core::WindParams { dir: Vec3::X, mean: 4.0, peak: 6.0, ..default() }, ..default() });
        assert_eq!(at(W::Fog, 0.7, 5.0), Vec4::ZERO);
        let (a, b) = (at(W::Overcast, 0.9, 0.0), at(W::Overcast, 0.9, 10.0));
        assert!(b.z < a.z && b.w == a.w, "the pattern is read upwind");
        assert!((at(W::Storm, 1.0, 10.0).z / b.z - 4.0).abs() < 0.01);
        assert!(at(W::Clear, 0.1, 0.0).x < 0.4 && a.x > 0.8);
    }

    #[test]
    fn only_wet_stone_metal_and_ice_break_the_highlight() {
        assert_eq!(["Prop Box wet asphalt", "Ground", "Concrete#4", "Ice#1", "Prop Box price list", "Cloth#2"].map(skin_of), [Skin::Stone, Skin::Stone, Skin::Stone, Skin::Ice, Skin::Other, Skin::Other]);
        assert_eq!(stamp_breakup(0.9, 0.0, false, 0.0, true), Vec2::ZERO, "dry stone");
        assert_eq!(stamp_breakup(0.9, 0.0, false, 1.0, false), Vec2::ZERO, "cloth in the rain");
        assert!(stamp_breakup(0.9, 0.0, false, 1.0, true).y == 1.0 && stamp_breakup(0.35, 0.6, false, 0.0, false).x > 0.0 && stamp_breakup(0.9, 0.0, true, 0.0, false).x > 0.0);
    }

    #[test]
    fn the_eye_adapts_only_inside_a_cone() {
        let mut w = WorldLight::new(Vec3::new(0.0, 5.0, 0.0), 1.0, 18.0, None);
        let (under, beside) = (Vec3::new(0.5, 1.7, 0.0), Vec3::new(5.0, 1.7, 0.0));
        assert!(lamp_at_eye(&w, beside) > 0.3, "an omni lamp shines everywhere");
        w.cone = Some(co_ai::Cone { dir: Vec3::NEG_Y, inner: 0.42, outer: 0.7 });
        assert!(lamp_at_eye(&w, under) > 0.6 && lamp_at_eye(&w, beside) == 0.0);
        w.broken = true;
        assert_eq!(lamp_at_eye(&w, under), 0.0);
    }

    #[test]
    fn moon_sits_in_a_third_person_frame() {
        for d in [Vec3::new(0.2, 0.95, 0.1), Vec3::new(0.7, 0.05, 0.7), Vec3::Y] {
            let m = moon_dir(d.normalize());
            let el = m.y.asin().to_degrees();
            assert!((15.9..=34.1).contains(&el), "{el}");
            assert!((m.length() - 1.0).abs() < 1e-4);
        }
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
