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

/// Per-actor rig state (BODY-owned). `archetype`/`sex`/`outfit` are public
/// read-only info for other lanes (AI barks, HUD dossiers, MISSIONS).
#[derive(Component)]
#[allow(dead_code)]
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
    /// Ribbon width axis in frame-local coordinates (flat strips only).
    pub side: Vec3,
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
    /// Segment `node`..`node+1` of cloth chain `chain`. `w > 0` = flat ribbon strip
    /// (cube, width `w`, thickness `r`, width along the chain's `side`); `w == 0` = round.
    Cloth { chain: u8, node: u8, r: f32, w: f32 },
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
    // Gripping fingers: proximal segment bent 1.0 rad toward the palm, distal
    // segment a further 1.1 rad, so the hand reads as closed around a handle.
    for (z, len) in [(-0.03f32, 0.05f32), (-0.01, 0.06), (0.01, 0.064), (0.03, 0.058)] {
        let (l1, l2) = (len * 0.55, len * 0.5);
        let r1 = Quat::from_rotation_z(-pn * 1.0);
        let base = Vec3::new(0.0, 0.092, z);
        let mut cap = Mesh::from(Capsule3d::new(0.0105, l1));
        cap.transform_by(Transform { translation: base + r1 * Vec3::new(0.0, l1 * 0.5, 0.0), rotation: r1, ..default() });
        v.push(cap);
        let r2 = Quat::from_rotation_z(-pn * 2.1);
        let knuckle = base + r1 * Vec3::new(0.0, l1, 0.0);
        let mut cap2 = Mesh::from(Capsule3d::new(0.0098, l2));
        cap2.transform_by(Transform { translation: knuckle + r2 * Vec3::new(0.0, l2 * 0.5, 0.0), rotation: r2, ..default() });
        v.push(cap2);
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

// --- frames ------------------------------------------------------------------

/// (origin, rotation) of every `Frame` for a character-local pose.
/// Rotation columns: +X right, +Y up-the-bone, +Z back (Bevy -Z forward).
pub fn compute_frames(pose: &Pose) -> [(Vec3, Quat); FRAMES] {
    let rot = |f: &BodyFrame| Quat::from_mat3(&Mat3::from_cols(f.right, f.up, -f.fwd)).normalize();
    let pf = BodyFrame::pelvis(pose);
    let cf = BodyFrame::chest(pose);
    let hf = BodyFrame::from_axes(cf.right, pose.get(Joint::HeadTop) - pose.get(Joint::Head));
    let hand = |w: Joint, t: Joint| BodyFrame::from_axes(cf.right, pose.get(t) - pose.get(w));
    let foot = |heel: Joint, ball: Joint| {
        let fwd = (pose.get(ball) - pose.get(heel)).normalize_or(pf.fwd);
        let mut right = fwd.cross(pf.up);
        if right.length_squared() < 1e-8 {
            right = pf.right;
        }
        let right = right.normalize();
        BodyFrame { right, up: right.cross(fwd), fwd }
    };
    [
        (pose.get(Joint::Pelvis), rot(&pf)),
        (pose.get(Joint::Chest), rot(&cf)),
        (pose.get(Joint::Head), rot(&hf)),
        (pose.get(Joint::WristL), rot(&hand(Joint::WristL, Joint::FingerTipL))),
        (pose.get(Joint::WristR), rot(&hand(Joint::WristR, Joint::FingerTipR))),
        (pose.get(Joint::AnkleL), rot(&foot(Joint::HeelL, Joint::BallL))),
        (pose.get(Joint::AnkleR), rot(&foot(Joint::HeelR, Joint::BallR))),
    ]
}

/// Yaw of a direction (0 = -Z, + = toward -X, matching `Quat::from_rotation_y`).
fn yaw_of(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}

/// Turn a head frame (columns right/up/back) toward `look` (actor-local unit
/// vector): yaw about actor +Y clamped to +-1.1 rad, then pitch about the new
/// head right clamped to +-0.52 rad.
pub fn head_look(head: Quat, look: Vec3) -> Quat {
    let fwd = head * Vec3::NEG_Z;
    if look.length_squared() < 1e-6 || !look.is_finite() {
        return head;
    }
    let mut dy = yaw_of(look) - yaw_of(fwd);
    dy = (dy + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let q1 = Quat::from_rotation_y(dy.clamp(-1.1, 1.1));
    let h1 = q1 * head;
    let f1 = h1 * Vec3::NEG_Z;
    let dp = (look.y.clamp(-1.0, 1.0).asin() - f1.y.clamp(-1.0, 1.0).asin()).clamp(-0.52, 0.52);
    let right = h1 * Vec3::X;
    (Quat::from_axis_angle(right, dp) * h1).normalize()
}

fn frame_idx(f: Frame) -> usize {
    f as usize
}

fn seg_tf(a: Vec3, b: Vec3, r: f32, ext: f32) -> Transform {
    let d = b - a;
    let len = d.length();
    let dir = if len > 1e-6 { d / len } else { Vec3::Y };
    let (a, b) = (a - dir * ext, b + dir * ext);
    Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, dir), scale: Vec3::new(r, (len + 2.0 * ext).max(1e-3), r) }
}

/// Flat strip (unit cube) from `a` to `b`, `w` wide along `side` (made
/// perpendicular to the strip), `t` thick. Ends overlap by 30 % of the width so
/// consecutive segments read as one ribbon.
pub fn ribbon_tf(a: Vec3, b: Vec3, side: Vec3, w: f32, t: f32) -> Transform {
    let d = b - a;
    let len = d.length();
    let dir = if len > 1e-6 { d / len } else { Vec3::NEG_Y };
    let mut x = side - dir * side.dot(dir);
    if x.length_squared() < 1e-8 {
        x = dir.any_orthonormal_vector();
    }
    let x = x.normalize();
    let z = x.cross(dir);
    Transform { translation: (a + b) * 0.5, rotation: Quat::from_mat3(&Mat3::from_cols(x, dir, z)).normalize(), scale: Vec3::new(w, len + 0.3 * t.max(w * 0.15), t) }
}

fn shade(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn rgb(c: Color) -> [f32; 3] {
    let s = c.to_srgba();
    [s.red, s.green, s.blue]
}

// --- building ------------------------------------------------------------------

fn build_rigs(
    mut commands: Commands,
    q: Query<(Entity, &NeedsRig, Option<&ProportionsC>, Option<&Player>, Option<&Actor>), Added<NeedsRig>>,
    assets: Option<ResMut<RigAssets>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    level: Option<Res<LevelInfo>>,
    mut seq: Local<u32>,
) {
    let Some(mut assets) = assets else { return };
    let year = level.map(|l| l.era_year).unwrap_or(1965);
    for (e, spec, pc, player, actor) in &q {
        let seed = actor.map(|a| a.id.0).unwrap_or(*seq);
        *seq += 1;
        // Casting preset (`NeedsRig.archetype`) wins; else the shared derive rule.
        let (arch, sex, derived) = Archetype::derive_cast(spec.height, spec.build, spec.archetype, seed, player.is_some());
        let props = pc.map(|p| p.0).unwrap_or(derived);
        let mut outfit = arch.outfit(sex, year, seed);
        outfit.jacket_rgb = rgb(spec.outfit);
        let rest = rest_pose(&props);
        let d = BodyDims::from(&props);
        let g = Girth::from(&props);
        let s = g.s;
        let hs = props.head_scale;
        let fr = compute_frames(&rest);
        let local_in = |f: Frame, p: Vec3| {
            let (o, r) = fr[frame_idx(f)];
            r.inverse() * (p - o)
        };

        let m_jacket = assets.mat(&mut mats, outfit.jacket_rgb, false);
        let m_jacket_dk = assets.mat(&mut mats, shade(outfit.jacket_rgb, 0.72), false);
        let m_trousers = assets.mat(&mut mats, outfit.trousers_rgb, false);
        let m_boots = assets.mat(&mut mats, outfit.boots_rgb, false);
        let m_skin = assets.mat(&mut mats, rgb(spec.skin), false);
        let m_hair = assets.mat(&mut mats, outfit.hair_rgb, true);
        let m_hat = assets.mat(&mut mats, outfit.headgear_rgb, true);
        let m_accent = assets.mat(&mut mats, outfit.accent_rgb, false);
        let m_ink = assets.mat(&mut mats, [0.05, 0.045, 0.06], false);
        let m_shirt = assets.mat(&mut mats, [0.92, 0.90, 0.84], false);
        let m_vest = assets.mat(&mut mats, shade(outfit.trousers_rgb, 0.8), false);
        let m_hand = if outfit.gloves { assets.mat(&mut mats, [0.11, 0.10, 0.09], false) } else { m_skin.clone() };

        let fr_t = |t: f32| assets.frustum[taper_index(t)].clone();
        let flip = Quat::from_rotation_z(std::f32::consts::PI);
        let mut pieces: Vec<(Attach, Handle<Mesh>, Handle<StandardMaterial>)> = Vec::with_capacity(48);
        let framed = |f: Frame, c: Vec3, rot: Quat, sc: Vec3| Attach::Framed { f, t: Transform { translation: c, rotation: rot, scale: sc } };

        // Torso: chest (wide at the shoulders), abdomen, trousers seat, belt.
        let chest_w = d.shoulder_half * 0.9;
        let depth = 0.122 * s * g.torso;
        let c_bot = local_in(Frame::Chest, rest.get(Joint::SpineMid)).y;
        let c_top = local_in(Frame::Chest, rest.get(Joint::Neck)).y - 0.012 * s;
        pieces.push((framed(Frame::Chest, Vec3::new(0.0, (c_bot + c_top) * 0.5, 0.008 * s), flip, Vec3::new(chest_w, c_top - c_bot, depth)), fr_t(0.74), m_jacket.clone()));
        let a_top = local_in(Frame::Pelvis, rest.get(Joint::SpineMid)).y + 0.02 * s;
        let a_bot = -0.03 * s;
        let waist_r = chest_w * 0.86;
        pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, (a_top + a_bot) * 0.5, 0.008 * s), Quat::IDENTITY, Vec3::new(waist_r, a_top - a_bot, depth * 0.95)), fr_t(0.86), m_jacket.clone()));
        let hip_rx = d.hip_half + 0.072 * s * g.torso;
        pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.05 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx, 0.1 * s, 0.112 * s * g.torso)), assets.sphere.clone(), m_trousers.clone()));
        pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.005 * s, 0.008 * s), Quat::IDENTITY, Vec3::new(waist_r * 1.0, 0.032 * s, depth * 0.97)), fr_t(1.0), m_boots.clone()));

        // Jacket variations.
        match outfit.jacket {
            Jacket::Trenchcoat => {
                // Flared skirt (wide at the bottom) down to mid-thigh; tails continue below.
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.16 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx * 1.22, 0.32 * s, 0.15 * s * g.torso)), fr_t(0.86), m_jacket.clone()));
            }
            Jacket::Suit | Jacket::Leather | Jacket::FieldJacket => {
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.07 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx * 1.12, 0.13 * s, 0.125 * s * g.torso)), fr_t(0.86), m_jacket.clone()));
            }
            _ => {}
        }
        if matches!(outfit.jacket, Jacket::Suit) || outfit.tie {
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, c_top - 0.065 * s, -depth * 0.93), Quat::from_rotation_x(0.25), Vec3::new(0.075 * s, 0.11 * s, 0.03 * s)), assets.cube.clone(), m_shirt.clone()));
        }
        if matches!(outfit.jacket, Jacket::FieldJacket) {
            for sx in [-1.0, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * chest_w * 0.42, c_top - 0.11 * s, -depth * 0.96), Quat::IDENTITY, Vec3::new(0.07 * s, 0.075 * s, 0.025 * s)), assets.cube.clone(), m_jacket_dk.clone()));
            }
        }
        if outfit.vest || matches!(outfit.jacket, Jacket::TacticalVest) {
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, (c_bot + c_top) * 0.5 - 0.02 * s, 0.008 * s), Quat::IDENTITY, Vec3::new(chest_w * 1.75, (c_top - c_bot) * 0.78, depth * 2.25)), assets.cube.clone(), m_vest.clone()));
            for sx in [-1.0, 0.0, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * chest_w * 0.5, c_bot + 0.03 * s, -depth * 1.2), Quat::IDENTITY, Vec3::new(0.065 * s, 0.085 * s, 0.04 * s)), assets.cube.clone(), m_vest.clone()));
            }
        }
        let collar_m = if outfit.scarf { m_accent.clone() } else { m_jacket.clone() };
        if outfit.scarf || matches!(outfit.jacket, Jacket::Trenchcoat | Jacket::Sweater | Jacket::Leather | Jacket::Suit) {
            let ny = local_in(Frame::Chest, rest.get(Joint::Neck)).y;
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, ny + 0.01 * s, 0.006 * s), Quat::IDENTITY, Vec3::new(0.075 * s * g.torso, 0.055 * s, 0.075 * s * g.torso)), fr_t(0.86), collar_m));
        }

        // Neck + head + face + hair + headgear.
        pieces.push((Attach::Seg { a: Joint::Neck, b: Joint::Head, r: 0.05 * s * g.torso, ext: 0.025 * s }, fr_t(0.86), m_skin.clone()));
        let head_sc = Vec3::splat(s * hs);
        pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), assets.head.clone(), m_skin.clone()));
        pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), assets.face.clone(), m_ink.clone()));
        if let Some(h) = assets.hair.get(&outfit.hair).cloned() {
            pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), h, m_hair.clone()));
        }
        if let Some(h) = assets.headgear.get(&outfit.headgear).cloned() {
            let m = if outfit.headgear == Headgear::Beret { m_accent.clone() } else { m_hat.clone() };
            pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), h, m));
        }

        // Arms: deltoid, sleeve upper/lower (tapered), elbow, wrist, hands.
        for (sh, el, wr) in [(Joint::ShoulderL, Joint::ElbowL, Joint::WristL), (Joint::ShoulderR, Joint::ElbowR, Joint::WristR)] {
            pieces.push((Attach::Ball { j: sh, r: 0.07 * s * g.limb }, assets.sphere.clone(), m_jacket.clone()));
            pieces.push((Attach::Seg { a: sh, b: el, r: 0.06 * s * g.limb, ext: 0.0 }, fr_t(0.86), m_jacket.clone()));
            pieces.push((Attach::Ball { j: el, r: 0.051 * s * g.limb }, assets.sphere.clone(), m_jacket.clone()));
            pieces.push((Attach::Seg { a: el, b: wr, r: 0.052 * s * g.limb, ext: 0.0 }, fr_t(0.74), m_jacket.clone()));
            pieces.push((Attach::Ball { j: wr, r: 0.03 * s }, assets.sphere.clone(), m_hand.clone()));
        }
        pieces.push((framed(Frame::HandL, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), assets.hand_l.clone(), m_hand.clone()));
        pieces.push((framed(Frame::HandR, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), assets.hand_r.clone(), m_hand.clone()));

        // Legs: tapered thigh/shin, knee, boots with toe caps.
        for (hp, kn, an) in [(Joint::HipL, Joint::KneeL, Joint::AnkleL), (Joint::HipR, Joint::KneeR, Joint::AnkleR)] {
            pieces.push((Attach::Seg { a: hp, b: kn, r: 0.088 * s * g.limb, ext: 0.03 * s }, fr_t(0.74), m_trousers.clone()));
            pieces.push((Attach::Ball { j: kn, r: 0.062 * s * g.limb }, assets.sphere.clone(), m_trousers.clone()));
            pieces.push((Attach::Seg { a: kn, b: an, r: 0.064 * s * g.limb, ext: 0.0 }, fr_t(0.74), m_trousers.clone()));
        }
        pieces.push((framed(Frame::FootL, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), assets.boot.clone(), m_boots.clone()));
        pieces.push((framed(Frame::FootR, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), assets.boot.clone(), m_boots.clone()));

        // Cloth + hair chains (anchors in frame-local space).
        // (chain, thickness-or-radius, ribbon width (0 = round), material)
        let mut chains: Vec<(ClothChain, f32, f32, Handle<StandardMaterial>)> = Vec::new();
        let mk = |frame: Frame, anchor: Vec3, rest_dir: Vec3, nodes: usize, seg: f32, p: ChainParams| ClothChain {
            chain: Chain::new(Vec3::ZERO, Vec3::NEG_Y, nodes, seg, p),
            frame,
            anchor,
            rest_dir: rest_dir.normalize(),
            side: Vec3::X,
        };
        // Ribbon: same chain with a width axis (tangent of the hem / around the skull).
        let flat_side = |mut c: ClothChain, side: Vec3| {
            c.side = side.normalize_or(Vec3::X);
            c
        };
        if outfit.tie {
            chains.push((mk(Frame::Chest, Vec3::new(0.0, c_top - 0.03 * s, -depth - 0.012 * s), Vec3::new(0.0, -1.0, -0.12), 5, 0.06 * s, ChainParams::TIE), 0.009 * s, 0.05 * s, m_accent.clone()));
        }
        if outfit.scarf {
            chains.push((mk(Frame::Chest, Vec3::new(0.05 * s, c_top - 0.005 * s, depth * 0.75), Vec3::new(0.15, -1.0, 0.45), 6, 0.055 * s, ChainParams::SCARF), 0.012 * s, 0.075 * s, m_accent.clone()));
        }
        if outfit.coat_tails {
            // Panels hang from just inside the skirt hem ring (radius at the hem = scale x).
            let (rx, rz) = (hip_rx * 1.22 * 0.85, 0.15 * s * g.torso * 0.85);
            for (x, z) in [(-0.38, 0.92), (0.38, 0.92), (-0.93, 0.35), (0.93, 0.35)] {
                // Flat panel, width along the hem tangent (-z, 0, x).
                let c = flat_side(mk(Frame::Pelvis, Vec3::new(x * rx, -0.30 * s, z * rz), Vec3::new(x * 0.08, -1.0, z * 0.12), 4, 0.085 * s, ChainParams::COAT), Vec3::new(-z, 0.0, x));
                chains.push((c, 0.016 * s, 0.17 * s, m_jacket.clone()));
            }
        }
        let hk = s * hs;
        match outfit.hair {
            HairStyle::Ponytail => chains.push((mk(Frame::Head, Vec3::new(0.0, 0.15, 0.1) * hk, Vec3::new(0.0, -0.7, 1.0), 6, 0.042 * s, ChainParams::PONYTAIL), 0.026 * s, 0.0, m_hair.clone())),
            HairStyle::Long => {
                for (x, y, z) in [(-0.07, 0.112, 0.055), (0.0, 0.12, 0.09), (0.07, 0.112, 0.055)] {
                    // Flat lock, width around the skull.
                    let c = flat_side(mk(Frame::Head, Vec3::new(x, y, z) * hk, Vec3::new(x * 3.0, -1.0, 0.35), 5, 0.045 * s, ChainParams::HAIR), Vec3::new(-z, 0.0, x + 0.0001));
                    chains.push((c, 0.014 * s, 0.07 * s, m_hair.clone()));
                }
            }
            _ => {}
        }
        for (ci, (c, r, w, m)) in chains.iter().enumerate() {
            let n = c.chain.len();
            for node in 0..n - 1 {
                let k = 1.0 - 0.3 * node as f32 / n as f32;
                if *w > 0.0 {
                    // Ribbons keep their thickness; the width narrows a little toward the tip.
                    pieces.push((Attach::Cloth { chain: ci as u8, node: node as u8, r: *r, w: w * (0.55 + 0.45 * k) }, assets.cube.clone(), m.clone()));
                } else {
                    pieces.push((Attach::Cloth { chain: ci as u8, node: node as u8, r: r * k, w: 0.0 }, fr_t(0.86), m.clone()));
                }
            }
        }
        let cloth = RigCloth { chains: chains.into_iter().map(|c| c.0).collect(), initialized: false };
        if pc.is_none() {
            // Same value MOTION derives (Archetype::derive with Actor.id): one shared silhouette.
            commands.entity(e).insert(ProportionsC(props));
        }

        commands
            .entity(e)
            .insert((
                RigState { props, rest: rest.clone(), archetype: arch, sex, outfit, local: rest, from_motion: false },
                cloth,
                HitboxSet { parts: Vec::with_capacity(BodyPart::COUNT) },
            ))
            .with_children(|p| {
                for (att, mesh, mat) in pieces {
                    p.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), RigPiece(att)));
                }
            });
    }
}

// --- per-frame -------------------------------------------------------------------

/// Parts the cloth collides with (shrunk a little so cloth sits on the mesh).
const CLOTH_COLLIDERS: [BodyPart; 15] = [
    BodyPart::Head,
    BodyPart::Neck,
    BodyPart::Chest,
    BodyPart::Abdomen,
    BodyPart::UpperBack,
    BodyPart::MiddleBack,
    BodyPart::LowerBack,
    BodyPart::Hips,
    BodyPart::Buttocks,
    BodyPart::ShoulderL,
    BodyPart::ShoulderR,
    BodyPart::UpperLegFrontL,
    BodyPart::UpperLegFrontR,
    BodyPart::UpperLegBackL,
    BodyPart::UpperLegBackR,
];

#[allow(clippy::type_complexity)]
fn update_rigs(
    time: Res<Time>,
    mut actors: Query<(&Transform, &mut RigState, &mut HitboxSet, Option<&PoseC>, &mut RigCloth, &Children, Option<&AimState>)>,
    mut pieces: Query<(&RigPiece, &mut Transform), Without<RigState>>,
    mut tele: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs();
    let (mut n_actors, mut n_motion, mut n_nodes, mut n_parts, mut n_look) = (0u32, 0u32, 0u32, 0u32, 0u32);
    for (tf, mut rs, mut hb, pose_c, mut cloth, children, aim) in &mut actors {
        n_actors += 1;
        let m = tf.compute_matrix();
        let inv = m.inverse();
        let props = rs.props;
        // 1. Pose: MOTION's PoseC when valid, else the rest pose.
        let mut ragdoll = false;
        let local = match pose_c {
            Some(pc) if pose_is_valid(&pc.pose) => {
                n_motion += 1;
                if pc.ragdoll {
                    ragdoll = true;
                    let mut l = pc.pose.clone();
                    for j in l.joints.iter_mut() {
                        *j = inv.transform_point3(*j);
                    }
                    l
                } else {
                    pc.pose.clone()
                }
            }
            _ => rs.rest.clone(),
        };
        rs.from_motion = pose_c.is_some_and(|pc| pose_is_valid(&pc.pose));
        // 2. Hit boxes (world).
        match pose_c {
            Some(pc) if ragdoll => hitboxes_into(&pc.pose, &props, &mut hb.parts),
            _ => {
                hitboxes_into(&local, &props, &mut hb.parts);
                to_world(&mut hb.parts, m);
            }
        }
        n_parts += hb.parts.len() as u32;
        let mut frames = compute_frames(&local);
        // Head look: the skull turns toward the aim on its own (yaw +-63 deg, pitch
        // +-30 deg relative to where the neck points), the chest keeps MOTION's pose.
        if let (false, Some(aim)) = (ragdoll, aim) {
            let look = tf.rotation.inverse() * (Quat::from_euler(EulerRot::YXZ, aim.yaw, aim.pitch, 0.0) * Vec3::NEG_Z);
            let hq = &mut frames[frame_idx(Frame::Head)].1;
            *hq = head_look(*hq, look);
            n_look += 1;
        }
        // 3. Cloth (world space), colliding with the world hit boxes.
        let mut cols = [Capsule::new(Vec3::ZERO, Vec3::ZERO, 0.0); CLOTH_COLLIDERS.len()];
        let shrink = 0.022 * props.height / 1.8;
        for (i, bp) in CLOTH_COLLIDERS.iter().enumerate() {
            if let Some((_, c)) = hb.parts.get(bp.index()) {
                cols[i] = Capsule::new(c.a, c.b, (c.radius - shrink).max(0.01));
            }
        }
        let init = !cloth.initialized;
        for cc in cloth.chains.iter_mut() {
            let (o, r) = frames[frame_idx(cc.frame)];
            let anchor = m.transform_point3(o + r * cc.anchor);
            let rest_dir = m.transform_vector3(r * cc.rest_dir).normalize_or(Vec3::NEG_Y);
            if init {
                cc.chain.reset(anchor, rest_dir);
            }
            cc.chain.step(dt, anchor, rest_dir, &cols);
            n_nodes += cc.chain.len() as u32;
        }
        cloth.initialized = true;
        // 4. Visible pieces (actor-local transforms).
        for child in children.iter() {
            let Ok((piece, mut t)) = pieces.get_mut(child) else { continue };
            *t = match piece.0 {
                Attach::Seg { a, b, r, ext } => seg_tf(local.get(a), local.get(b), r, ext),
                Attach::Ball { j, r } => Transform { translation: local.get(j), scale: Vec3::splat(r), ..default() },
                Attach::Framed { f, t: lt } => {
                    let (o, r) = frames[frame_idx(f)];
                    Transform { translation: o + r * lt.translation, rotation: r * lt.rotation, scale: lt.scale }
                }
                Attach::Cloth { chain, node, r, w } => {
                    let Some(cc) = cloth.chains.get(chain as usize) else { continue };
                    let (i, j) = (node as usize, node as usize + 1);
                    if j >= cc.chain.len() {
                        continue;
                    }
                    let (a, b) = (inv.transform_point3(cc.chain.pos[i]), inv.transform_point3(cc.chain.pos[j]));
                    if w > 0.0 {
                        ribbon_tf(a, b, frames[frame_idx(cc.frame)].1 * cc.side, w, r)
                    } else {
                        seg_tf(a, b, r, r * 0.4)
                    }
                }
            };
        }
        rs.local = local;
    }
    tele.set("rig_actors", n_actors as f64);
    tele.set("rig_head_look", n_look as f64);
    tele.set("rig_pose_from_motion", n_motion as f64);
    tele.set("rig_cloth_nodes", n_nodes as f64);
    tele.set("rig_hitbox_parts", n_parts as f64);
    tele.set("rig_update_us", t0.elapsed().as_secs_f64() * 1e6);
}

// --- debug overlay -----------------------------------------------------------------

fn toggle_debug(keys: Option<Res<ButtonInput<KeyCode>>>, mut dbg: ResMut<RigDebug>, mut tele: ResMut<Telemetry>, mut store: ResMut<GizmoConfigStore>, mut configured: Local<bool>) {
    if !*configured {
        let (cfg, _) = store.config_mut::<HitboxGizmos>();
        cfg.depth_bias = -1.0;
        cfg.line.width = 2.0;
        *configured = true;
    }
    if keys.is_some_and(|k| k.just_pressed(KeyCode::F3)) {
        dbg.hitboxes = !dbg.hitboxes;
    }
    tele.set("rig_debug_hitboxes", dbg.hitboxes as u8 as f64);
}

/// Overlay colour per region; back/rear halves darker so the front/back split reads.
pub fn part_color(bp: BodyPart) -> Color {
    use BodyPart::*;
    match bp {
        Heart => Color::srgb(1.0, 0.0, 0.55),
        Head | Neck => Color::srgb(1.0, 0.15, 0.12),
        Chest | Abdomen => Color::srgb(1.0, 0.6, 0.1),
        UpperBack | MiddleBack | LowerBack => Color::srgb(0.95, 0.95, 0.2),
        Groin => Color::srgb(0.9, 0.2, 0.9),
        Hips | Buttocks => Color::srgb(0.6, 0.35, 1.0),
        UpperLegBackL | UpperLegBackR | LowerLegBackL | LowerLegBackR => Color::srgb(0.1, 0.55, 0.45),
        _ => match bp.region() {
            BodyRegion::Arm => Color::srgb(0.2, 0.85, 1.0),
            _ => Color::srgb(0.25, 1.0, 0.3),
        },
    }
}

fn draw_hitboxes(dbg: Res<RigDebug>, q: Query<&HitboxSet>, mut gizmos: Gizmos<HitboxGizmos>) {
    if !dbg.hitboxes {
        return;
    }
    for hb in &q {
        for (bp, c) in &hb.parts {
            let col = part_color(*bp);
            let ax = c.b - c.a;
            let len = ax.length();
            gizmos.sphere(Isometry3d::from_translation(c.a), c.radius, col).resolution(10);
            if len > 1e-4 {
                gizmos.sphere(Isometry3d::from_translation(c.b), c.radius, col).resolution(10);
                let (u, v) = (ax / len).any_orthonormal_pair();
                for o in [u, -u, v, -v] {
                    gizmos.line(c.a + o * c.radius, c.b + o * c.radius, col);
                }
            }
        }
    }
}
