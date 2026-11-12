//! BODY lane (client side). Builds a stylised comic mannequin for every
//! `NeedsRig` actor (archetype + era outfit), poses its pieces every frame from
//! `PoseC` (MOTION) or the co_body rest pose, writes the 39 world-space
//! `HitboxSet` capsules, and simulates cloth/hair chains (coat tails, tie,
//! scarf, ponytail, strands). Debug overlay: F3 or env `CO_DEBUG_HITBOXES=1`.
//!
//! Perf rules: every mesh is built once at Startup (`RigAssets`), materials are
//! cached by colour, per-frame work is O(actors x pieces) with no allocation.
use crate::state::*;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use co_body::{
    hitboxes_into, pose_is_valid, rest_pose, to_world, Archetype, BodyDims, BodyFrame, Chain, ChainParams, Girth,
    HairStyle, Headgear, Jacket, Joint, OutfitHint, Pose, Proportions, Sex,
};
use co_core::{BodyPart, BodyRegion, Capsule};
use std::collections::HashMap;

pub struct RigPlugin;

impl Plugin for RigPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RigDebug>()
            .init_gizmo_group::<HitboxGizmos>()
            .add_systems(Startup, init_rig_assets)
            .add_systems(Update, (build_rigs, update_rigs, toggle_debug, draw_hitboxes).chain().in_set(CoSet::Rig));
    }
}

/// Hit box overlay state. F3 toggles; `CO_DEBUG_HITBOXES=1` starts it on.
#[derive(Resource)]
pub struct RigDebug {
    pub hitboxes: bool,
}

impl Default for RigDebug {
    fn default() -> Self {
        Self { hitboxes: std::env::var("CO_DEBUG_HITBOXES").map(|v| v == "1" || v == "true").unwrap_or(false) }
    }
}

/// Own gizmo group so the overlay draws on top of the bodies without touching
/// other lanes' gizmo settings.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct HitboxGizmos;

/// Per-actor rig state (BODY-owned).
#[derive(Component)]
pub struct RigState {
    pub props: Proportions,
    pub rest: Pose,
    pub archetype: Archetype,
    pub sex: Sex,
    pub outfit: OutfitHint,
    /// Pose actually used last frame (character-local).
    pub local: Pose,
    /// True when last frame's pose came from MOTION's `PoseC`.
    pub from_motion: bool,
}

/// Cloth/hair chains of one actor (world-space simulation).
#[derive(Component, Default)]
pub struct RigCloth {
    pub chains: Vec<ClothChain>,
    pub initialized: bool,
}

pub struct ClothChain {
    pub chain: Chain,
    pub frame: Frame,
    /// Anchor in frame-local coordinates.
    pub anchor: Vec3,
    /// Rest hanging direction in frame-local coordinates.
    pub rest_dir: Vec3,
}

/// Body frames that rigid pieces attach to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Pelvis,
    Chest,
    Head,
    HandL,
    HandR,
    FootL,
    FootR,
}

const FRAMES: usize = 7;

/// How a visible piece follows the skeleton.
#[derive(Clone, Copy, Debug)]
pub enum Attach {
    /// Unit frustum along +Y stretched from joint `a` to `b` (radius `r` at `a`), ends extended by `ext`.
    Seg { a: Joint, b: Joint, r: f32, ext: f32 },
    /// Sphere of radius `r` on a joint.
    Ball { j: Joint, r: f32 },
    /// Rigid piece in a body frame.
    Framed { f: Frame, t: Transform },
    /// Segment `node`..`node+1` of cloth chain `chain`.
    Cloth { chain: u8, node: u8, r: f32 },
}

#[derive(Component)]
pub struct RigPiece(pub Attach);

/// Mesh library (built once) + colour-keyed material cache.
#[derive(Resource)]
pub struct RigAssets {
    pub sphere: Handle<Mesh>,
    /// Unit frustums (height 1, bottom radius 1) indexed by `taper_index`.
    pub frustum: [Handle<Mesh>; 4],
    pub cube: Handle<Mesh>,
    pub head: Handle<Mesh>,
    pub face: Handle<Mesh>,
    pub hand_l: Handle<Mesh>,
    pub hand_r: Handle<Mesh>,
    pub boot: Handle<Mesh>,
    pub hair: HashMap<HairStyle, Handle<Mesh>>,
    pub headgear: HashMap<Headgear, Handle<Mesh>>,
    pub mats: HashMap<u32, Handle<StandardMaterial>>,
}

pub const TAPERS: [f32; 4] = [1.0, 0.86, 0.74, 0.62];

fn taper_index(t: f32) -> usize {
    TAPERS.iter().enumerate().min_by(|a, b| (a.1 - t).abs().total_cmp(&(b.1 - t).abs())).map(|x| x.0).unwrap_or(0)
}

impl RigAssets {
    /// Cached flat material (RENDER cel-shades every StandardMaterial).
    pub fn mat(&mut self, mats: &mut Assets<StandardMaterial>, rgb: [f32; 3], double_sided: bool) -> Handle<StandardMaterial> {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
        let key = (q(rgb[0]) << 16 | q(rgb[1]) << 8 | q(rgb[2])) | ((double_sided as u32) << 24);
        self.mats
            .entry(key)
            .or_insert_with(|| {
                mats.add(StandardMaterial {
                    base_color: Color::srgb(rgb[0], rgb[1], rgb[2]),
                    perceptual_roughness: 0.92,
                    reflectance: 0.2,
                    cull_mode: if double_sided { None } else { Some(bevy::render::render_resource::Face::Back) },
                    double_sided,
                    ..default()
                })
            })
            .clone()
    }
}

// --- mesh construction (Startup only) --------------------------------------

fn tf(c: Vec3, r: Vec3) -> Transform {
    Transform { translation: c, scale: r, ..default() }
}

fn ellipsoid(c: Vec3, r: Vec3) -> Mesh {
    Sphere::new(1.0).mesh().uv(18, 12).transformed_by(tf(c, r))
}

/// Open unit hemisphere (y >= 0), outward normals.
fn dome_mesh(segs: u32, rings: u32) -> Mesh {
    let mut pos = Vec::new();
    let mut nrm = Vec::new();
    let mut uv = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for r in 0..=rings {
        let phi = r as f32 / rings as f32 * std::f32::consts::FRAC_PI_2;
        let (sp, cp) = phi.sin_cos();
        for s in 0..=segs {
            let th = s as f32 / segs as f32 * std::f32::consts::TAU;
            let p = [sp * th.cos(), cp, sp * th.sin()];
            pos.push(p);
            nrm.push(p);
            uv.push([s as f32 / segs as f32, r as f32 / rings as f32]);
        }
    }
    for r in 0..rings {
        for s in 0..segs {
            let a = r * (segs + 1) + s;
            let b = a + segs + 1;
            idx.extend([a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

fn dome(c: Vec3, r: Vec3, tilt_back: f32) -> Mesh {
    dome_mesh(20, 8).transformed_by(Transform { translation: c, rotation: Quat::from_rotation_x(tilt_back), scale: r })
}

fn disc(c: Vec3, r: Vec3, rot: Quat) -> Mesh {
    Mesh::from(Cylinder::new(1.0, 1.0)).transformed_by(Transform { translation: c, rotation: rot, scale: r })
}

fn boxm(c: Vec3, size: Vec3, rot: Quat) -> Mesh {
    Mesh::from(Cuboid::new(1.0, 1.0, 1.0)).transformed_by(Transform { translation: c, rotation: rot, scale: size })
}

fn merged(parts: Vec<Mesh>) -> Mesh {
    let mut it = parts.into_iter();
    let mut m = it.next().expect("at least one mesh");
    for p in it {
        let _ = m.merge(&p);
    }
    m
}

/// Head-local (origin = `Joint::Head`, +Y up the skull, -Z face): skull, jaw,
/// nose and ear hints, sized for a 1.8 m reference body.
fn head_mesh() -> Mesh {
    merged(vec![
        ellipsoid(Vec3::new(0.0, 0.125, 0.005), Vec3::new(0.08, 0.1, 0.095)),
        ellipsoid(Vec3::new(0.0, 0.055, -0.03), Vec3::new(0.062, 0.05, 0.062)),
        ellipsoid(Vec3::new(0.0, 0.098, -0.094), Vec3::new(0.014, 0.028, 0.022)),
        ellipsoid(Vec3::new(-0.08, 0.112, 0.005), Vec3::new(0.014, 0.028, 0.02)),
        ellipsoid(Vec3::new(0.08, 0.112, 0.005), Vec3::new(0.014, 0.028, 0.02)),
    ])
}

/// Comic ink face: eyes, brows, mouth line.
fn face_mesh() -> Mesh {
    merged(vec![
        ellipsoid(Vec3::new(-0.03, 0.122, -0.085), Vec3::new(0.011, 0.014, 0.008)),
        ellipsoid(Vec3::new(0.03, 0.122, -0.085), Vec3::new(0.011, 0.014, 0.008)),
        boxm(Vec3::new(-0.031, 0.146, -0.088), Vec3::new(0.036, 0.008, 0.01), Quat::from_rotation_z(-0.12)),
        boxm(Vec3::new(0.031, 0.146, -0.088), Vec3::new(0.036, 0.008, 0.01), Quat::from_rotation_z(0.12)),
        boxm(Vec3::new(0.0, 0.058, -0.091), Vec3::new(0.032, 0.005, 0.006), Quat::IDENTITY),
    ])
}

/// Hand-local (origin = wrist, +Y toward the fingertips, +Z thumb side,
/// palm facing -X for the right hand, +X for the left): palm block, four
/// curled fingers, thumb.
fn hand_mesh(right: bool) -> Mesh {
    let pn = if right { -1.0 } else { 1.0 };
    let mut v = vec![boxm(Vec3::new(0.0, 0.048, 0.0), Vec3::new(0.032, 0.095, 0.082), Quat::IDENTITY)];
    for (z, len) in [(-0.03f32, 0.05f32), (-0.01, 0.06), (0.01, 0.064), (0.03, 0.058)] {
        let rot = Quat::from_rotation_z(-pn * 0.55);
        let base = Vec3::new(0.0, 0.092, z);
        let mut cap = Mesh::from(Capsule3d::new(0.0105, len));
        cap.transform_by(Transform { translation: base + rot * Vec3::new(0.0, len * 0.5, 0.0), rotation: rot, ..default() });
        v.push(cap);
    }
    let trot = Quat::from_rotation_z(-pn * 0.6) * Quat::from_rotation_x(-0.5);
    let mut thumb = Mesh::from(Capsule3d::new(0.012, 0.045));
    thumb.transform_by(Transform { translation: Vec3::new(pn * 0.012, 0.035, 0.042) + trot * Vec3::new(0.0, 0.022, 0.0), rotation: trot, ..default() });
    v.push(thumb);
    merged(v)
}

/// Foot-local (origin = ankle, -Z toward the toes, sole on the ground for the
/// reference body): shaft, heel, upper, rounded toe cap, sole.
fn boot_mesh() -> Mesh {
    merged(vec![
        disc(Vec3::new(0.0, 0.02, 0.005), Vec3::new(0.058, 0.13, 0.06), Quat::IDENTITY),
        ellipsoid(Vec3::new(0.0, -0.045, 0.03), Vec3::new(0.05, 0.04, 0.055)),
        ellipsoid(Vec3::new(0.0, -0.04, -0.06), Vec3::new(0.052, 0.045, 0.11)),
        ellipsoid(Vec3::new(0.0, -0.052, -0.16), Vec3::new(0.052, 0.034, 0.062)),
        boxm(Vec3::new(0.0, -0.07, -0.068), Vec3::new(0.104, 0.022, 0.29), Quat::IDENTITY),
    ])
}

fn hair_mesh(style: HairStyle) -> Option<Mesh> {
    Some(match style {
        HairStyle::Bald => return None,
        HairStyle::Crew => dome(Vec3::new(0.0, 0.128, 0.012), Vec3::new(0.085, 0.1, 0.098), 0.38),
        HairStyle::Slick => merged(vec![
            dome(Vec3::new(0.0, 0.13, 0.012), Vec3::new(0.087, 0.098, 0.101), 0.3),
            ellipsoid(Vec3::new(0.0, 0.205, -0.06), Vec3::new(0.06, 0.025, 0.04)),
        ]),
        HairStyle::Short => merged(vec![
            dome(Vec3::new(0.0, 0.128, 0.012), Vec3::new(0.089, 0.108, 0.101), 0.34),
            ellipsoid(Vec3::new(0.025, 0.2, -0.065), Vec3::new(0.05, 0.022, 0.035)),
        ]),
        HairStyle::Ponytail | HairStyle::Long => merged(vec![
            dome(Vec3::new(0.0, 0.125, 0.012), Vec3::new(0.09, 0.11, 0.103), 0.5),
            ellipsoid(Vec3::new(0.0, 0.095, 0.055), Vec3::new(0.083, 0.085, 0.06)),
        ]),
    })
}

fn headgear_mesh(h: Headgear) -> Option<Mesh> {
    Some(match h {
        Headgear::None => return None,
        Headgear::Helmet => merged(vec![
            dome(Vec3::new(0.0, 0.13, 0.008), Vec3::new(0.104, 0.112, 0.117), 0.12),
            disc(Vec3::new(0.0, 0.132, 0.008), Vec3::new(0.115, 0.012, 0.128), Quat::from_rotation_x(0.12)),
        ]),
        Headgear::Cap => merged(vec![
            dome(Vec3::new(0.0, 0.18, 0.01), Vec3::new(0.095, 0.06, 0.104), 0.0),
            disc(Vec3::new(0.0, 0.165, 0.01), Vec3::new(0.092, 0.035, 0.1), Quat::IDENTITY),
            boxm(Vec3::new(0.0, 0.152, -0.115), Vec3::new(0.13, 0.008, 0.06), Quat::from_rotation_x(-0.25)),
        ]),
        Headgear::Beret => ellipsoid(Vec3::new(-0.018, 0.205, 0.008), Vec3::new(0.1, 0.032, 0.105)),
        Headgear::Fedora => merged(vec![
            Mesh::from(ConicalFrustum { radius_top: 0.075, radius_bottom: 0.088, height: 0.085 })
                .transformed_by(Transform::from_xyz(0.0, 0.215, 0.005)),
            disc(Vec3::new(0.0, 0.175, 0.005), Vec3::new(0.155, 0.01, 0.165), Quat::IDENTITY),
        ]),
        Headgear::Beanie => merged(vec![
            dome(Vec3::new(0.0, 0.13, 0.01), Vec3::new(0.091, 0.118, 0.101), 0.22),
            disc(Vec3::new(0.0, 0.14, 0.012), Vec3::new(0.093, 0.03, 0.103), Quat::from_rotation_x(0.22)),
        ]),
        Headgear::Boonie => merged(vec![
            dome(Vec3::new(0.0, 0.165, 0.01), Vec3::new(0.093, 0.075, 0.1), 0.0),
            disc(Vec3::new(0.0, 0.165, 0.01), Vec3::new(0.15, 0.008, 0.16), Quat::from_rotation_x(0.06)),
        ]),
    })
}

fn init_rig_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut hair = HashMap::new();
    for s in [HairStyle::Crew, HairStyle::Slick, HairStyle::Short, HairStyle::Ponytail, HairStyle::Long] {
        if let Some(m) = hair_mesh(s) {
            hair.insert(s, meshes.add(m));
        }
    }
    let mut headgear = HashMap::new();
    for h in [Headgear::Helmet, Headgear::Cap, Headgear::Beret, Headgear::Fedora, Headgear::Beanie, Headgear::Boonie] {
        if let Some(m) = headgear_mesh(h) {
            headgear.insert(h, meshes.add(m));
        }
    }
    let frustum = TAPERS.map(|t| meshes.add(Mesh::from(ConicalFrustum { radius_top: t, radius_bottom: 1.0, height: 1.0 })));
    commands.insert_resource(RigAssets {
        sphere: meshes.add(Sphere::new(1.0).mesh().uv(16, 10)),
        frustum,
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        head: meshes.add(head_mesh()),
        face: meshes.add(face_mesh()),
        hand_l: meshes.add(hand_mesh(false)),
        hand_r: meshes.add(hand_mesh(true)),
        boot: meshes.add(boot_mesh()),
        hair,
        headgear,
        mats: HashMap::new(),
    });
}
