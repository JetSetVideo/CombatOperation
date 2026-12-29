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
use co_body::wardrobe::{Camo, Feet, Lower, Sleeves};
use co_body::{
    hitboxes_into, pose_is_valid, rest_pose, to_world, Archetype, BodyDims, BodyFrame, Chain, ChainParams, Girth,
    HairStyle, Headgear, Jacket, Joint, OutfitHint, Pose, Proportions, Sex,
};
use co_core::{BodyPart, BodyRegion, Capsule};
use std::collections::HashMap;

mod hands;
mod heads;
pub(super) mod soldier;
use soldier::Cut;

pub struct RigPlugin;

impl Plugin for RigPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RigDebug>()
            .init_gizmo_group::<HitboxGizmos>()
            .add_systems(Startup, init_rig_assets)
            .add_systems(PostStartup, (wardrobe_lineup, soldier::lineup))
            .add_systems(Update, soldier::lineup_acts.in_set(CoSet::Animation))
            // Bodies are cast before anybody reads them; squads that arrive later pass here one frame after they spawn.
            .init_resource::<heads::Heads>()
            .add_systems(Update, heads::act.after(update_rigs).in_set(CoSet::Rig))
            .add_systems(Update, soldier::cast_soldiers.after(CoSet::Script).before(CoSet::Movement))
            .add_systems(Update, soldier::cast_agent.after(CoSet::Movement).before(CoSet::Animation))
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
    /// Rigid piece on a bone of a drawn soldier (LEAN, STOCKY, BIG), scaled by `k`.
    Bone { b: co_body::bodies::Bone, k: f32 },
    /// Rigid piece in a body frame.
    Framed { f: Frame, t: Transform },
    /// Segment `node`..`node+1` of cloth chain `chain`. `w > 0` = flat ribbon strip
    /// (cube, width `w`, thickness `r`, width along the chain's `side`); `w == 0` = round.
    Cloth { chain: u8, node: u8, r: f32, w: f32 },
    /// Slice `t0..t1` (fractions of `a`->`b`) of a bone, radius `r` at `t0` (sleeve cuffs, flares, camo bands).
    Band { a: Joint, b: Joint, t0: f32, t1: f32, r: f32 },
    /// Box riding a bone at fraction `t`: `off`/`size` in the bone frame (+Y along the bone,
    /// +X = actor right made perpendicular, +Z = X x Y) — pockets, camo blotches.
    SegBox { a: Joint, b: Joint, t: f32, off: Vec3, size: Vec3 },
}

#[derive(Component)]
pub struct RigPiece(pub Attach);

/// Hand piece whose mesh follows the grip state (0 = closed grip, 1 = cup, 2 = relaxed).
#[derive(Component)]
pub struct RigHand {
    pub left: bool,
    pub shape: u8,
    /// Row A1: pose and the way to it.
    turning: hands::Turning,
}

pub const HAND_GRIP: u8 = 0;
pub const HAND_CUP: u8 = 1;
pub const HAND_RELAXED: u8 = 2;
/// CHAR4 (H7): hands drawn 1.15x life size (comic convention) so three fingers + thumb read at play scale.
pub const HAND_K: f32 = 1.15;

/// Mesh library (built once) + colour-keyed material cache.
#[derive(Resource)]
pub struct RigAssets {
    pub sphere: Handle<Mesh>,
    /// Unit frustums (height 1, bottom radius 1) indexed by `taper_index`.
    pub frustum: [Handle<Mesh>; 5],
    pub cube: Handle<Mesh>,
    pub head: Handle<Mesh>,
    pub face: Handle<Mesh>,
    /// [left, right] x [grip, cup, relaxed].
    pub hands: [[Handle<Mesh>; 3]; 2],
    /// [left, right] finger-gap ink lines on the back of the hand (CHAR4).
    pub hand_ink: [Handle<Mesh>; 2],
    pub boot: Handle<Mesh>,
    pub shoe: Handle<Mesh>,
    pub heel: Handle<Mesh>,
    pub bare_foot: Handle<Mesh>,
    /// Eye whites (white material), lips, sunglasses, moustache.
    pub eyes_white: Handle<Mesh>,
    pub face_f: Handle<Mesh>,
    pub lips: Handle<Mesh>,
    pub shades: Handle<Mesh>,
    pub moustache: Handle<Mesh>,
    pub hair: HashMap<HairStyle, Handle<Mesh>>,
    pub headgear: HashMap<Headgear, Handle<Mesh>>,
    /// Cloth band of the peaked cap (accent colour), head-local.
    pub cap_band: Handle<Mesh>,
    pub mats: HashMap<u32, Handle<StandardMaterial>>,
    /// By `co_body::bodies::index_of`.
    soldiers: Vec<soldier::SoldierMeshes>,
    /// Row A1; `None` = the wave 5 hands.
    hands6: Option<hands::Hands>,
}

pub const TAPERS: [f32; 5] = [1.0, 0.86, 0.74, 0.62, 0.5];

/// Hem radius / hip radius of the rigid cocktail skirt and robe (kept small: hands hang beside them).
/// Cocktail skirt: hem radius / hip radius of the full bell (CHAR3) and its top / hem radius ratio
/// (`TAPERS` entry), i.e. waist radius = SKIRT_TOP x SKIRT_FLARE x hip.
const SKIRT_FLARE: f32 = 1.95;
const SKIRT_TOP: f32 = 0.5;
const ROBE_FLARE: f32 = 1.04;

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

fn ell_rot(c: Vec3, r: Vec3, rot: Quat) -> Mesh {
    Sphere::new(1.0).mesh().uv(12, 8).transformed_by(Transform { translation: c, rotation: rot, scale: r })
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
    merged(co_body::face::SKULL.iter().map(|(c, r)| ellipsoid(Vec3::from(*c), Vec3::from(*r))).collect())
}

/// Front surface depth (head-local z, -Z = forward) of skull + jaw at (x, y).
fn face_z(x: f32, y: f32) -> f32 {
    let sk = 1.0 - (x / 0.08).powi(2) - ((y - 0.125) / 0.1).powi(2);
    let jw = 1.0 - (x / 0.062).powi(2) - ((y - 0.055) / 0.05).powi(2);
    let zs = if sk > 0.0 { 0.005 - 0.095 * sk.sqrt() } else { 0.0 };
    let zj = if jw > 0.0 { -0.03 - 0.062 * jw.sqrt() } else { 0.0 };
    zs.min(zj)
}

/// Ink feature lying on the face surface at (x, y), `out` metres proud of it.
fn on_face(x: f32, y: f32, out: f32, size: Vec3, roll: f32) -> Mesh {
    boxm(Vec3::new(x, y, face_z(x, y) - out), size, Quat::from_rotation_z(roll))
}

/// Comic ink face that reads at inset-panel scale (CHAR2, wave 2): bold pupils,
/// heavy brows, upper lid lines, nose shadow + nostril, mouth with corner ticks,
/// cheek creases. `female`: thinner arched brows, thick lash lines with flicks.
fn face_mesh(female: bool) -> Mesh {
    let mut v = Vec::new();
    for sx in [-1.0f32, 1.0] {
        let ex = sx * 0.03;
        // Pupil (ink oval), lid line above it. CHAR3 (G3, J14 #5): ~30 % bigger so the eyes read in the XIII
        // panel close-up (and as two dots at play scale), lid line heavier, a socket shadow under the brow.
        v.push(ellipsoid(Vec3::new(ex - sx * 0.002, 0.1235, face_z(ex, 0.1235) - 0.005), Vec3::new(0.011, 0.0145, 0.007)));
        let lid_t = if female { 0.0085 } else { 0.0065 };
        v.push(on_face(ex, 0.1375, 0.002, Vec3::new(0.042, lid_t, 0.009), sx * 0.08));
        // Lower lid tick under the outer half of the eye.
        v.push(on_face(sx * 0.036, 0.1095, 0.0015, Vec3::new(0.018, 0.003, 0.007), -sx * 0.12));
        if female {
            // Lash flick at the outer corner + a thin arched brow (two strokes, peak toward the outside).
            v.push(on_face(sx * 0.051, 0.139, 0.002, Vec3::new(0.013, 0.005, 0.007), sx * 0.6));
            v.push(on_face(sx * 0.024, 0.155, 0.003, Vec3::new(0.022, 0.006, 0.01), sx * 0.18));
            v.push(on_face(sx * 0.043, 0.156, 0.003, Vec3::new(0.02, 0.006, 0.01), -sx * 0.25));
        } else {
            // Heavy scowling brow (enemies read hostile in the panel), thicker toward the nose.
            v.push(on_face(sx * 0.031, 0.1535, 0.003, Vec3::new(0.05, 0.016, 0.013), -sx * 0.2));
            // Cheek crease under the outer eye corner (men only: on women it read as stubble).
            v.push(on_face(sx * 0.05, 0.095, 0.0015, Vec3::new(0.0045, 0.022, 0.006), sx * 0.35));
            // Mouth corner tick.
            v.push(on_face(sx * 0.022, 0.062, 0.002, Vec3::new(0.004, 0.011, 0.007), sx * 0.5));
        }
    }
    // Nose: shadow line down the right side + nostril line (heavier, CHAR3).
    v.push(boxm(Vec3::new(0.0135, 0.1, -0.103), Vec3::new(0.0065, 0.032, 0.009), Quat::from_rotation_z(0.12)));
    v.push(boxm(Vec3::new(0.0, 0.076, -0.108), Vec3::new(0.026, 0.006, 0.009), Quat::IDENTITY));
    // Mouth line (a thin closed line between the lips for women).
    let mt = if female { 0.0035 } else { 0.0085 };
    v.push(on_face(0.0, 0.061, 0.002, Vec3::new(if female { 0.034 } else { 0.048 }, mt, 0.009), 0.0));
    if !female {
        // Chin cleft/shadow tick: the jaw reads as a jaw, not a blank oval, in the close-up.
        v.push(on_face(0.0, 0.032, 0.0015, Vec3::new(0.016, 0.004, 0.007), 0.0));
    }
    merged(v)
}

/// Eye whites (behind the pupils).
fn eyes_white_mesh() -> Mesh {
    merged(
        [-1.0f32, 1.0]
            .iter()
            .map(|&sx| ellipsoid(Vec3::new(sx * 0.03, 0.124, face_z(sx * 0.03, 0.124) + 0.0005), Vec3::new(0.021, 0.0145, 0.007)))
            .collect(),
    )
}

fn lips_mesh() -> Mesh {
    merged(vec![
        on_face(0.0, 0.0645, 0.001, Vec3::new(0.034, 0.0065, 0.007), 0.0),
        on_face(0.0, 0.0575, 0.001, Vec3::new(0.026, 0.0075, 0.007), 0.0),
    ])
}

fn shades_mesh() -> Mesh {
    let mut v = Vec::new();
    for sx in [-1.0f32, 1.0] {
        v.push(on_face(sx * 0.031, 0.124, 0.008, Vec3::new(0.04, 0.026, 0.008), 0.0));
        v.push(boxm(Vec3::new(sx * 0.079, 0.13, -0.04), Vec3::new(0.006, 0.006, 0.09), Quat::IDENTITY));
    }
    v.push(on_face(0.0, 0.13, 0.01, Vec3::new(0.026, 0.006, 0.008), 0.0));
    merged(v)
}

fn moustache_mesh() -> Mesh {
    merged(vec![
        on_face(-0.016, 0.074, 0.004, Vec3::new(0.03, 0.011, 0.012), 0.22),
        on_face(0.016, 0.074, 0.004, Vec3::new(0.03, 0.011, 0.012), -0.22),
    ])
}

/// Hand-local (origin = wrist, +Y toward the fingertips, +Z thumb side,
/// palm facing -X for the right hand, +X for the left): palm block, four
/// two-segment finger blocks and a two-segment thumb block.
/// `shape`: `HAND_GRIP` (closed on a handle), `HAND_CUP` (support hand under a
/// pistol: fingers half-curled, thumb straight forward), `HAND_RELAXED`.
fn hand_mesh(right: bool, shape: u8) -> Mesh {
    let pn = if right { -1.0 } else { 1.0 };
    let (c1, c2) = match shape {
        HAND_GRIP => (1.25, 1.35),
        HAND_CUP => (0.75, 1.0),
        _ => (0.3, 0.4),
    };
    // CHAR4: rounded palm (a flat box face cel-shades as one flat "mitten" quadrilateral) + a row of knuckle
    // bumps on the back so the outline scallops where the fingers start.
    let mut v = vec![ellipsoid(Vec3::new(0.0, 0.047, 0.0), Vec3::new(0.018, 0.05, 0.043))];
    for z in [-0.031f32, 0.0, 0.031] {
        v.push(ellipsoid(Vec3::new(-pn * 0.009, 0.086, z), Vec3::new(0.013, 0.013, 0.0095)));
    }
    // CHAR4 (H7, J24 #4 "every hand is a mitten" at play scale): at the jury framing (~500-615 px/m on a
    // 3200 px frame) the near silhouette ink is 7-9 px wide and swallowed CHAR3's 11 mm (~6 px) finger gaps.
    // Comic convention instead (J24: "3-finger + thumb grip"): THREE chunky fingers 16 mm wide on a 31 mm
    // pitch (15 mm gaps) in a hand drawn 1.15x life size (`HAND_K`): ~17 mm = 9-11 px gaps at play scale,
    // wider than the ink line, so each finger keeps its own outline. Curl staggered (index straighter).
    for (k, (z, len)) in [(-0.032f32, 0.072f32), (0.0, 0.082), (0.032, 0.075)].iter().enumerate() {
        let (z, len) = (*z, *len);
        let (l1, l2) = (len * 0.55, len * 0.48);
        let stag = 0.1 * (k as f32 - 1.0);
        let fan = Quat::from_rotation_x(-0.09 * (k as f32 - 1.0) * if shape == HAND_RELAXED { 1.6 } else { 1.0 });
        let r1 = fan * Quat::from_rotation_z(-pn * (c1 + stag));
        let base = Vec3::new(0.0, 0.088, z);
        // Rounded "sausage" segments: the outline pinches at every knuckle and tip (boxes read as fused blocks).
        v.push(ell_rot(base + r1 * Vec3::new(0.0, l1 * 0.5, 0.0), Vec3::new(0.0115, l1 * 0.5 + 0.006, 0.0085), r1));
        let r2 = fan * Quat::from_rotation_z(-pn * (c1 + stag + c2));
        let knuckle = base + r1 * Vec3::new(0.0, l1, 0.0);
        v.push(ell_rot(knuckle + r2 * Vec3::new(0.0, l2 * 0.5, 0.0), Vec3::new(0.0105, l2 * 0.5 + 0.005, 0.008), r2));
    }
    // Thumb: rooted at the heel of the palm on the +Z side.
    let (ta, tb) = match shape {
        HAND_GRIP => (Quat::from_rotation_z(-pn * 0.75) * Quat::from_rotation_x(-0.55), -pn * 0.6),
        HAND_CUP => (Quat::from_rotation_x(-0.25), 0.0),
        _ => (Quat::from_rotation_x(-0.75), -pn * 0.2),
    };
    let t0 = Vec3::new(pn * 0.006, 0.022, 0.04);
    v.push(ell_rot(t0 + ta * Vec3::new(0.0, 0.02, 0.0), Vec3::new(0.011, 0.024, 0.0105), ta));
    let tb = ta * Quat::from_rotation_z(tb);
    let t1 = t0 + ta * Vec3::new(0.0, 0.04, 0.0);
    v.push(ell_rot(t1 + tb * Vec3::new(0.0, 0.015, 0.0), Vec3::new(0.0095, 0.019, 0.009), tb));
    merged(v)
}

/// CHAR4 (H7): ink lines on the back of the hand continuing the two finger gaps toward the wrist (what a comic
/// artist draws on a fist), so a hand wrapped around a fore-end still reads as fingers at play scale.
fn hand_ink_mesh(right: bool) -> Mesh {
    let pn = if right { -1.0 } else { 1.0 };
    merged(
        [-0.0155f32, 0.0155]
            .iter()
            .map(|&z| ellipsoid(Vec3::new(-pn * 0.0155, 0.07, z), Vec3::new(0.0035, 0.024, 0.0032)))
            .collect(),
    )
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

/// Low shoe (no shaft); `heel` adds an evening-pump heel post and a pointed toe.
fn shoe_mesh(heel: bool) -> Mesh {
    let mut v = vec![
        ellipsoid(Vec3::new(0.0, -0.045, 0.025), Vec3::new(0.046, 0.035, 0.05)),
        ellipsoid(Vec3::new(0.0, -0.05, -0.065), Vec3::new(0.047, 0.035, 0.11)),
        boxm(Vec3::new(0.0, -0.075, -0.06), Vec3::new(0.094, 0.016, 0.26), Quat::IDENTITY),
    ];
    if heel {
        // 1959 court shoe (J19): slim stiletto post, low-cut vamp, pointed toe (was a chunky block heel).
        v[0] = ellipsoid(Vec3::new(0.0, -0.04, 0.022), Vec3::new(0.036, 0.03, 0.042));
        v[1] = ellipsoid(Vec3::new(0.0, -0.058, -0.08), Vec3::new(0.038, 0.024, 0.1));
        v[2] = boxm(Vec3::new(0.0, -0.072, -0.12), Vec3::new(0.062, 0.01, 0.15), Quat::from_rotation_x(-0.18));
        v.push(boxm(Vec3::new(0.0, -0.075, 0.045), Vec3::new(0.016, 0.065, 0.016), Quat::from_rotation_x(0.12)));
        v.push(ellipsoid(Vec3::new(0.0, -0.064, -0.19), Vec3::new(0.026, 0.018, 0.065)));
    }
    merged(v)
}

/// Bare foot: sole, instep, heel and five toe blocks.
fn bare_foot_mesh() -> Mesh {
    let mut v = vec![
        ellipsoid(Vec3::new(0.0, -0.045, 0.02), Vec3::new(0.04, 0.035, 0.045)),
        ellipsoid(Vec3::new(0.0, -0.055, -0.06), Vec3::new(0.045, 0.03, 0.1)),
    ];
    for (i, x) in [-0.03f32, -0.012, 0.004, 0.018, 0.031].iter().enumerate() {
        let r = if i == 0 { 0.014 } else { 0.01 };
        v.push(ellipsoid(Vec3::new(*x, -0.068, -0.16 + (i as f32) * 0.008), Vec3::new(r, 0.012, 0.016)));
    }
    merged(v)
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
        HairStyle::Bun => merged(vec![
            // Bouffant crown + full sides over the ears + swept fringe + chignon (reads female from the front).
            dome(Vec3::new(0.0, 0.135, 0.012), Vec3::new(0.095, 0.115, 0.106), 0.3),
            ellipsoid(Vec3::new(-0.074, 0.11, 0.015), Vec3::new(0.032, 0.06, 0.07)),
            ellipsoid(Vec3::new(0.074, 0.11, 0.015), Vec3::new(0.032, 0.06, 0.07)),
            ellipsoid(Vec3::new(0.02, 0.2, -0.07), Vec3::new(0.065, 0.026, 0.038)),
            ellipsoid(Vec3::new(0.0, 0.14, 0.11), Vec3::new(0.05, 0.046, 0.04)),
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
        // CHAR3 (G3): the rim rides at the brow line, tipped up at the front so the eyes stay visible in the
        // XIII panel close-up (V2: "faceless grey helmet"); the dome still covers the skull.
        Headgear::Helmet => merged(vec![
            dome(Vec3::new(0.0, 0.142, 0.012), Vec3::new(0.104, 0.11, 0.117), 0.22),
            disc(Vec3::new(0.0, 0.144, 0.012), Vec3::new(0.114, 0.011, 0.126), Quat::from_rotation_x(0.22)),
        ]),
        Headgear::Cap => merged(vec![
            dome(Vec3::new(0.0, 0.18, 0.01), Vec3::new(0.095, 0.06, 0.104), 0.0),
            disc(Vec3::new(0.0, 0.165, 0.01), Vec3::new(0.092, 0.035, 0.1), Quat::IDENTITY),
            boxm(Vec3::new(0.0, 0.166, -0.115), Vec3::new(0.13, 0.008, 0.06), Quat::from_rotation_x(-0.18)),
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
        Headgear::FlatCap => merged(vec![
            ellipsoid(Vec3::new(0.0, 0.2, -0.005), Vec3::new(0.098, 0.04, 0.112)),
            boxm(Vec3::new(0.0, 0.19, -0.1), Vec3::new(0.12, 0.01, 0.05), Quat::from_rotation_x(-0.2)),
        ]),
        Headgear::BallCap => merged(vec![
            dome(Vec3::new(0.0, 0.16, 0.01), Vec3::new(0.094, 0.08, 0.102), 0.05),
            boxm(Vec3::new(0.0, 0.172, -0.125), Vec3::new(0.13, 0.009, 0.085), Quat::from_rotation_x(-0.08)),
        ]),
        Headgear::HardHat => merged(vec![
            dome(Vec3::new(0.0, 0.16, 0.008), Vec3::new(0.1, 0.1, 0.11), 0.0),
            disc(Vec3::new(0.0, 0.162, 0.008), Vec3::new(0.135, 0.009, 0.145), Quat::IDENTITY),
            boxm(Vec3::new(0.0, 0.215, 0.008), Vec3::new(0.025, 0.04, 0.2), Quat::IDENTITY),
        ]),
        Headgear::Hood => merged(vec![
            dome(Vec3::new(0.0, 0.11, 0.025), Vec3::new(0.108, 0.13, 0.118), 0.55),
            ellipsoid(Vec3::new(0.0, 0.06, 0.07), Vec3::new(0.1, 0.07, 0.07)),
        ]),
        Headgear::PeakedCap => merged(vec![
            // Flat crown wider than the band, raised at the front; visor sloping down, clear of the brows.
            Sphere::new(1.0).mesh().uv(18, 12).transformed_by(Transform { translation: Vec3::new(0.0, 0.228, -0.004), rotation: Quat::from_rotation_x(0.12), scale: Vec3::new(0.108, 0.03, 0.12) }),
            disc(Vec3::new(0.0, 0.2, 0.006), Vec3::new(0.088, 0.05, 0.1), Quat::IDENTITY),
            boxm(Vec3::new(0.0, 0.18, -0.118), Vec3::new(0.13, 0.008, 0.065), Quat::from_rotation_x(-0.3)),
        ]),
        Headgear::Bandana => merged(vec![
            disc(Vec3::new(0.0, 0.17, 0.006), Vec3::new(0.092, 0.03, 0.103), Quat::from_rotation_x(0.15)),
            boxm(Vec3::new(0.0, 0.16, 0.115), Vec3::new(0.03, 0.06, 0.012), Quat::from_rotation_x(0.4)),
        ]),
    })
}

fn init_rig_assets(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut tele: ResMut<Telemetry>) {
    let t0 = std::time::Instant::now();
    let soldiers = soldier::build(&mut meshes);
    let hands6 = (!w6_off("A1")).then(|| hands::build(&mut meshes));
    tele.set("body6_mesh_build_ms", t0.elapsed().as_secs_f64() * 1e3);
    let mut hair = HashMap::new();
    for s in [HairStyle::Crew, HairStyle::Slick, HairStyle::Short, HairStyle::Ponytail, HairStyle::Long, HairStyle::Bun] {
        if let Some(m) = hair_mesh(s) {
            hair.insert(s, meshes.add(m));
        }
    }
    let mut headgear = HashMap::new();
    for h in [
        Headgear::Helmet,
        Headgear::Cap,
        Headgear::Beret,
        Headgear::Fedora,
        Headgear::Beanie,
        Headgear::Boonie,
        Headgear::FlatCap,
        Headgear::BallCap,
        Headgear::HardHat,
        Headgear::Hood,
        Headgear::Bandana,
        Headgear::PeakedCap,
    ] {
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
        face: meshes.add(face_mesh(false)),
        hands: [false, true].map(|right| [HAND_GRIP, HAND_CUP, HAND_RELAXED].map(|k| meshes.add(hand_mesh(right, k)))),
        hand_ink: [false, true].map(|right| meshes.add(hand_ink_mesh(right))),
        boot: meshes.add(boot_mesh()),
        shoe: meshes.add(shoe_mesh(false)),
        heel: meshes.add(shoe_mesh(true)),
        bare_foot: meshes.add(bare_foot_mesh()),
        eyes_white: meshes.add(eyes_white_mesh()),
        face_f: meshes.add(face_mesh(true)),
        lips: meshes.add(lips_mesh()),
        shades: meshes.add(shades_mesh()),
        moustache: meshes.add(moustache_mesh()),
        hair,
        headgear,
        cap_band: meshes.add(disc(Vec3::new(0.0, 0.192, 0.006), Vec3::new(0.091, 0.026, 0.103), Quat::IDENTITY)),
        mats: HashMap::new(),
        soldiers,
        hands6,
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

/// Turn a head frame toward `look` (actor-local unit vector). CHAR4: the one definition lives in
/// `co_body::face` so the XIII panel-1 lens (hud.rs) aims at the face this rig draws.
pub fn head_look(head: Quat, look: Vec3) -> Quat {
    co_body::face::head_look(head, look)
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
    (mut meshes, mut heads): (ResMut<Assets<Mesh>>, ResMut<heads::Heads>),
    level: Option<Res<LevelInfo>>,
    mut seq: Local<u32>,
    mut tele: ResMut<Telemetry>,
    mut looks: Local<std::collections::HashSet<u16>>,
) {
    let Some(mut assets) = assets else { return };
    let (mission, year) = level.map(|l| (l.mission_id, l.era_year)).unwrap_or((0, 1965));
    for (e, spec, pc, player, actor) in &q {
        let seed = actor.map(|a| a.id.0).unwrap_or(*seq);
        *seq += 1;
        // Casting preset (`NeedsRig.archetype`) wins; else the shared derive rule.
        let (arch, sex, derived) = Archetype::derive_cast(spec.height, spec.build, spec.archetype, seed, player.is_some());
        let props = pc.map(|p| p.0).unwrap_or(derived);
        // A net player who joins between MOVEMENT and here has not met `cast_agent` yet.
        let props = co_body::bodies::hero(&props).filter(|_| actor.is_some() && !w6_off("A2")).unwrap_or(props);
        // Wave 2 wardrobe (F11): mission agent costume / faction uniform per role; the
        // spawner's single `NeedsRig.outfit` colour no longer paints every jacket.
        let outfit = co_body::wardrobe::outfit_for(arch, sex, mission, year, seed, player.is_some());
        // F11 closure telemetry: the player's look code (mission * 10) and the distinct looks on stage.
        if player.is_some() {
            tele.set("rig_player_look", outfit.look as f64);
            tele.set("rig_player_female", (sex == Sex::Female) as u8 as f64);
        }
        looks.insert(outfit.look);
        tele.set("rig_looks", looks.len() as f64);
        let rest = rest_pose(&props);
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
        let skin = rgb(spec.skin);
        let m_skin = assets.mat(&mut mats, skin, false);
        let m_hair = assets.mat(&mut mats, outfit.hair_rgb, true);
        let m_hat = assets.mat(&mut mats, outfit.headgear_rgb, true);
        let m_accent = assets.mat(&mut mats, outfit.accent_rgb, false);
        let m_ink = assets.mat(&mut mats, [0.05, 0.045, 0.06], false);
        let m_white = assets.mat(&mut mats, [0.95, 0.94, 0.9], false);
        let m_shirt = assets.mat(&mut mats, outfit.shirt_rgb, false);
        let m_vest = assets.mat(&mut mats, shade(outfit.trousers_rgb, 0.8), false);
        // Gloves: black field/leather gloves, or short white evening gloves with a cocktail dress (1959).
        let m_hand = match (outfit.gloves, outfit.jacket) {
            (true, Jacket::Dress) => assets.mat(&mut mats, [0.93, 0.91, 0.86], false),
            // CHAR4 (H7, J21 #5 "black glove + black gun merge into one blob"): brown leather, not black.
            (true, _) => assets.mat(&mut mats, [0.30, 0.19, 0.11], false),
            _ => m_skin.clone(),
        };
        let m_camo = outfit.camo_rgb.map(|c| assets.mat(&mut mats, c, false));
        let m_lips = assets.mat(&mut mats, [0.60, 0.13, 0.15], false);
        // Stockings under a skirt; the robe hides the legs in its own colour.
        let m_legs = match outfit.lower {
            Lower::Skirt => assets.mat(&mut mats, shade(skin, 0.86), false),
            _ => m_trousers.clone(),
        };
        // Two-sided cloth for the one-piece skin: a limb folded hard turns a few faces of the armpit or the groin over.
        let legs_rgb = if outfit.lower == Lower::Skirt { shade(skin, 0.86) } else { outfit.trousers_rgb };
        let [cloth, legs, boot, bare_] = [outfit.jacket_rgb, legs_rgb, outfit.boots_rgb, skin].map(|c| assets.mat(&mut mats, c, true));
        let female = sex == Sex::Female;

        let fr_t = |t: f32| assets.frustum[taper_index(t)].clone();
        let flip = Quat::from_rotation_z(std::f32::consts::PI);
        let mut pieces: Vec<(Attach, Handle<Mesh>, Handle<StandardMaterial>)> = Vec::with_capacity(96);
        let framed = |f: Frame, c: Vec3, rot: Quat, sc: Vec3| Attach::Framed { f, t: Transform { translation: c, rotation: rot, scale: sc } };

        // A soldier's girth comes from the ring table his pieces and his hit boxes are made of.
        let sol = co_body::bodies::index_of(&props);
        let ms = co_body::bodies::measures(&props);
        let rest_y = |j: Joint| rest.get(j).y;
        // Front of the trunk at a height over the chest joint: where pockets, ties and buttons lie.
        let front = |y: f32| match co_body::bodies::shape_of(&props) {
            Some((sh, k)) => co_body::bodies::trunk_at(sh, k, rest_y(Joint::Chest) + y).1,
            None => 0.122 * s * g.torso,
        };
        let cut = |pieces: &mut Vec<(Attach, Handle<Mesh>, Handle<StandardMaterial>)>, c: Cut, m: &Handle<StandardMaterial>| {
            if let Some((b, mesh)) = sol.and_then(|(i, _)| assets.soldiers[i].cuts.get(&c)) {
                pieces.push((Attach::Bone { b: *b, k: sol.map_or(1.0, |x| x.1) }, mesh.clone(), m.clone()));
            }
        };

        // Torso: chest (wide at the shoulders), abdomen, trousers seat, belt.
        let chest_w = ms.chest_half;
        let depth = ms.chest_front;
        let c_bot = local_in(Frame::Chest, rest.get(Joint::SpineMid)).y;
        let c_top = local_in(Frame::Chest, rest.get(Joint::Neck)).y - 0.012 * s;
        let ny = local_in(Frame::Chest, rest.get(Joint::Neck)).y;
        let a_top = local_in(Frame::Pelvis, rest.get(Joint::SpineMid)).y + 0.02 * s;
        let a_bot = -0.03 * s;
        let waist_r = ms.belly_half;
        let hip_rx = ms.hip_half;
        let skinned = sol.filter(|_| super::skin::skin_on());
        if let Some((shape, k)) = skinned {
            use co_body::co_mesh::figure::{BELT, BOOTS, JACKET, NECK, TROUSERS};
            use co_body::skin::{FOREARM, SHOE, UPPER_ARM};
            let boots = outfit.feet == Feet::Boots;
            let sleeve = |bare: bool| if bare { bare_.clone() } else { cloth.clone() };
            let mut mats = vec![
                (JACKET, cloth.clone()),
                (TROUSERS, legs.clone()),
                (BELT, boot.clone()),
                (BOOTS, if boots { boot.clone() } else { legs.clone() }),
                (NECK, sleeve(outfit.jacket != Jacket::Turtleneck)),
                (UPPER_ARM, sleeve(matches!(outfit.sleeves, Sleeves::Short | Sleeves::Bare))),
                (FOREARM, sleeve(outfit.sleeves != Sleeves::Long)),
            ];
            if boots {
                mats.push((SHOE, boot));
            }
            commands.entity(e).insert(super::skin::SkinOf { shape, k, mats });
        } else if let Some((i, k)) = sol {
            for (b, piece, tag, mesh) in &assets.soldiers[i].pieces {
                use co_body::co_mesh::figure::{Piece as P, BELT, BOOTS, NECK, TROUSERS};
                let bare = |under: bool| if under { m_skin.clone() } else { m_jacket.clone() };
                let mat = match (piece, *tag) {
                    // Low shoes keep their own mesh; the trousers go on to the ankle.
                    (P::Boot, _) if outfit.feet != Feet::Boots => continue,
                    (P::Shin, BOOTS) if outfit.feet != Feet::Boots => m_legs.clone(),
                    (P::UpperArm, _) => bare(matches!(outfit.sleeves, Sleeves::Short | Sleeves::Bare)),
                    (P::Forearm, _) => bare(outfit.sleeves != Sleeves::Long),
                    (P::Neck, _) if matches!(outfit.jacket, Jacket::Turtleneck) => m_jacket.clone(),
                    (_, TROUSERS) => m_legs.clone(),
                    (_, BELT | BOOTS) => m_boots.clone(),
                    (_, NECK) => m_skin.clone(),
                    _ => m_jacket.clone(),
                };
                pieces.push((Attach::Bone { b: *b, k }, mesh.clone(), mat));
            }
        } else {
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, (c_bot + c_top) * 0.5, 0.008 * s), flip, Vec3::new(chest_w, c_top - c_bot, depth)), fr_t(0.74), m_jacket.clone()));
            pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, (a_top + a_bot) * 0.5, 0.008 * s), Quat::IDENTITY, Vec3::new(waist_r, a_top - a_bot, depth * 0.95)), fr_t(0.86), m_jacket.clone()));
            pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.05 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx, 0.1 * s, 0.112 * s * g.torso)), assets.sphere.clone(), m_trousers.clone()));
            if !matches!(outfit.jacket, Jacket::Dress | Jacket::Robe) {
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.005 * s, 0.008 * s), Quat::IDENTITY, Vec3::new(waist_r * 1.0, 0.032 * s, depth * 0.97)), fr_t(1.0), m_boots.clone()));
            }
        }

        // Skirts, coat skirts and jacket hems.
        match (outfit.lower, outfit.jacket) {
            (Lower::Skirt, _) => {
                // CHAR3 (J19, G-dress): 1959 cocktail dress = fitted bodice + FULL bell skirt from the
                // waist to just below the knee (New Look line, petticoat volume), one rigid bell with an
                // even hem instead of the ragged cloth panels that read as a "tunic". Pleat lines give the
                // ink pass the folds; a black sash with a back bow marks the waist.
                let knee_y = local_in(Frame::Pelvis, rest.get(Joint::KneeL)).y;
                let (top_y, hem_y) = (0.0, knee_y - 0.05 * s);
                let (hem_rx, hem_rz) = (hip_rx * SKIRT_FLARE, 0.15 * s * g.torso * SKIRT_FLARE);
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, (top_y + hem_y) * 0.5, 0.01 * s), Quat::IDENTITY, Vec3::new(hem_rx, top_y - hem_y, hem_rz)), fr_t(SKIRT_TOP), m_jacket.clone()));
                // Hem band (slightly darker, a little proud) so the hem line is one clean ink edge.
                let band_h = 0.035 * s;
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, hem_y + band_h * 0.5, 0.01 * s), Quat::IDENTITY, Vec3::new(hem_rx * 1.02, band_h, hem_rz * 1.02)), fr_t(0.97), m_jacket_dk.clone()));
                // Pleats: thin dark strips down the bell surface (8 around).
                for k in 0..8 {
                    let th = (k as f32 + 0.5) / 8.0 * std::f32::consts::TAU;
                    let (sx, cz) = (th.sin(), th.cos());
                    let (r0x, r0z) = (hem_rx * SKIRT_TOP * sx, hem_rz * SKIRT_TOP * cz);
                    let (r1x, r1z) = (hem_rx * sx, hem_rz * cz);
                    let a = Vec3::new(r0x * 1.03, top_y - 0.06 * s, r0z * 1.03 + 0.01 * s);
                    let b = Vec3::new(r1x * 1.01, hem_y + band_h, r1z * 1.01 + 0.01 * s);
                    let d = b - a;
                    let rot = Quat::from_rotation_arc(Vec3::Y, d.normalize());
                    pieces.push((framed(Frame::Pelvis, (a + b) * 0.5, rot, Vec3::new(0.007 * s, d.length(), 0.007 * s)), assets.cube.clone(), m_jacket_dk.clone()));
                }
                // Waist sash + back bow.
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, 0.01 * s, 0.008 * s), Quat::IDENTITY, Vec3::new(waist_r * 1.03, 0.045 * s, depth * 1.0)), fr_t(1.0), m_ink.clone()));
                for sx in [-1.0f32, 1.0] {
                    pieces.push((framed(Frame::Pelvis, Vec3::new(sx * 0.035 * s, 0.015 * s, depth + 0.02 * s), Quat::from_rotation_z(sx * 0.5), Vec3::new(0.045 * s, 0.028 * s, 0.03 * s)), assets.sphere.clone(), m_ink.clone()));
                }
            }
            (Lower::Robe, _) if sol.is_some() => cut(&mut pieces, Cut::Robe, &m_jacket),
            (Lower::Robe, _) => {
                // Djellaba: straight robe body, narrow enough for hands hanging at the sides.
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.16 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx * ROBE_FLARE, 0.32 * s, 0.15 * s * g.torso)), fr_t(0.86), m_jacket.clone()));
            }
            (_, Jacket::Trenchcoat) => {
                // Flared skirt (wide at the bottom) down to mid-thigh; tails continue below.
                cut(&mut pieces, Cut::Coat, &m_jacket);
                if sol.is_none() {
                    pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.16 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx * 1.22, 0.32 * s, 0.15 * s * g.torso)), fr_t(0.86), m_jacket.clone()));
                }
                // Greatcoat front (CHAR3, M5 VoPo): double-breasted, two rows of 3 bright buttons.
                for sx in [-1.0f32, 1.0] {
                    for k in 0..3 {
                        let y = c_top - (0.07 + 0.075 * k as f32) * s;
                        pieces.push((framed(Frame::Chest, Vec3::new(sx * 0.055 * s, y, -front(y) * 0.98 - 0.006 * s), Quat::IDENTITY, Vec3::splat(0.012 * s)), assets.sphere.clone(), m_white.clone()));
                    }
                }
            }
            (_, Jacket::Parka) if sol.is_some() => cut(&mut pieces, Cut::Parka, &m_jacket),
            (_, Jacket::Parka) => {
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.1 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx * 1.16, 0.2 * s, 0.13 * s * g.torso)), fr_t(0.86), m_jacket.clone()));
            }
            (_, Jacket::Suit | Jacket::Leather | Jacket::FieldJacket) if sol.is_some() => cut(&mut pieces, Cut::Hem, &m_jacket),
            (_, Jacket::Suit | Jacket::Leather | Jacket::FieldJacket) => {
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.07 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx * 1.12, 0.13 * s, 0.125 * s * g.torso)), fr_t(0.86), m_jacket.clone()));
            }
            (_, Jacket::Hoodie | Jacket::Sweater) if sol.is_some() => cut(&mut pieces, Cut::Rib, &m_jacket_dk),
            (_, Jacket::Hoodie | Jacket::Sweater) => {
                // Ribbed waistband.
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.03 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx * 1.06, 0.05 * s, 0.12 * s * g.torso)), fr_t(1.0), m_jacket_dk.clone()));
            }
            _ => {}
        }
        // Shirt front (suits, open leather jackets) + lapels, tie knot, bow tie.
        let open_front = matches!(outfit.jacket, Jacket::Suit | Jacket::Leather);
        if open_front || outfit.tie {
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, c_top - 0.065 * s, -front(c_top - 0.065 * s) * 0.93), Quat::from_rotation_x(0.25), Vec3::new(0.075 * s, 0.11 * s, 0.03 * s)), assets.cube.clone(), m_shirt.clone()));
        }
        if open_front {
            for sx in [-1.0f32, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * 0.05 * s, c_top - 0.085 * s, -front(c_top - 0.085 * s) * 0.97), Quat::from_rotation_z(sx * 0.32), Vec3::new(0.028 * s, 0.15 * s, 0.022 * s)), assets.cube.clone(), m_jacket_dk.clone()));
            }
        }
        if outfit.bow_tie {
            for sx in [-1.0f32, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * 0.017 * s, c_top - 0.02 * s, -front(c_top - 0.02 * s) - 0.006 * s), Quat::from_rotation_z(sx * 0.45), Vec3::new(0.032 * s, 0.022 * s, 0.014 * s)), assets.cube.clone(), m_accent.clone()));
            }
        }
        if outfit.pockets && matches!(outfit.jacket, Jacket::FieldJacket | Jacket::Shirt | Jacket::Parka | Jacket::Sweater) || matches!(outfit.jacket, Jacket::FieldJacket) {
            for sx in [-1.0, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * chest_w * 0.42, c_top - 0.11 * s, -front(c_top - 0.11 * s) * 0.96), Quat::IDENTITY, Vec3::new(0.07 * s, 0.075 * s, 0.025 * s)), assets.cube.clone(), m_jacket_dk.clone()));
            }
        }
        if matches!(outfit.jacket, Jacket::Overalls | Jacket::Parka) {
            // Front zip line.
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, (c_bot + c_top) * 0.5, -depth * 0.97), Quat::IDENTITY, Vec3::new(0.008 * s, c_top - c_bot, 0.02 * s)), assets.cube.clone(), m_ink.clone()));
        }
        if matches!(outfit.jacket, Jacket::Hoodie) {
            // Kangaroo pocket + drawstrings.
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, c_bot + 0.02 * s, -front(c_bot + 0.02 * s) * 0.97), Quat::IDENTITY, Vec3::new(0.17 * s, 0.075 * s, 0.024 * s)), assets.cube.clone(), m_jacket_dk.clone()));
            for sx in [-1.0f32, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * 0.025 * s, c_top - 0.07 * s, -front(c_top - 0.07 * s) - 0.004 * s), Quat::IDENTITY, Vec3::new(0.007 * s, 0.085 * s, 0.007 * s)), assets.cube.clone(), m_white.clone()));
            }
        }
        if outfit.hood && outfit.headgear != Headgear::Hood {
            // Hood hanging down the back of the neck.
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, ny - 0.02 * s, if sol.is_some() { ms.chest_back * 0.8 } else { depth * 0.9 }), Quat::from_rotation_x(0.35), Vec3::new(0.105 * s, 0.075 * s, 0.065 * s)), assets.sphere.clone(), m_jacket_dk.clone()));
        }
        if outfit.vest || matches!(outfit.jacket, Jacket::TacticalVest) {
            cut(&mut pieces, Cut::Vest, &m_vest);
            if sol.is_none() {
                pieces.push((framed(Frame::Chest, Vec3::new(0.0, (c_bot + c_top) * 0.5 - 0.02 * s, 0.008 * s), Quat::IDENTITY, Vec3::new(chest_w * 1.75, (c_top - c_bot) * 0.78, depth * 2.25)), assets.cube.clone(), m_vest.clone()));
            }
            let pouch_z = if sol.is_some() { front(c_bot + 0.03 * s) + 0.03 * s } else { depth * 1.2 };
            for sx in [-1.0, 0.0, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * chest_w * 0.5, c_bot + 0.03 * s, -pouch_z), Quat::IDENTITY, Vec3::new(0.065 * s, 0.085 * s, 0.04 * s)), assets.cube.clone(), m_vest.clone()));
            }
        }
        // Torso camouflage: tilted stripes (tiger) or blotches (ERDL / print shirt).
        match outfit.camo {
            Camo::TigerStripe if sol.is_some() => {
                for n in 0..4 {
                    cut(&mut pieces, Cut::Stripe(n), &m_camo[n as usize % 2]);
                }
            }
            Camo::TigerStripe => {
                for (k, u) in [0.22f32, 0.5, 0.8].iter().enumerate() {
                    let f = 0.74 + 0.26 * u;
                    let y = c_bot + (c_top - c_bot) * u;
                    let roll = if k % 2 == 0 { 0.22 } else { -0.18 };
                    pieces.push((framed(Frame::Chest, Vec3::new(0.0, y, 0.008 * s), Quat::from_rotation_z(roll), Vec3::new(chest_w * f * 1.04, 0.026 * s, depth * 1.05)), fr_t(1.0), m_camo[k % 2].clone()));
                }
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, a_top * 0.5, 0.008 * s), Quat::from_rotation_z(0.2), Vec3::new(waist_r * 1.04, 0.026 * s, depth * 1.0)), fr_t(1.0), m_camo[0].clone()));
            }
            Camo::Erdl => {
                for (k, (x, u, z)) in [(-0.45f32, 0.7f32, -1.0f32), (0.4, 0.35, -1.0), (0.1, 0.85, -1.0), (-0.3, 0.3, 1.0), (0.45, 0.75, 1.0), (0.0, 0.5, 1.0)].iter().enumerate() {
                    let y = c_bot + (c_top - c_bot) * u;
                    let f = 0.74 + 0.26 * u;
                    pieces.push((framed(Frame::Chest, Vec3::new(x * chest_w * f, y, if sol.is_some() { z * front(y) * 0.86 } else { z * depth * 0.93 }), Quat::from_rotation_z(0.5 * k as f32), Vec3::new(0.07 * s, 0.045 * s, 0.03 * s)), assets.sphere.clone(), m_camo[k % 2].clone()));
                }
            }
            Camo::None => {}
        }
        // Inner radius of a collar, around the neck.
        let neck_r = co_body::bodies::shape_of(&props).map(|(sh, k)| sh.torso[14].1 * 0.011 * k);
        let collar_m = if outfit.scarf { m_accent.clone() } else { m_jacket.clone() };
        if matches!(outfit.jacket, Jacket::Turtleneck) && !outfit.scarf {
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, ny + 0.025 * s, 0.006 * s), Quat::IDENTITY, { let r = neck_r.unwrap_or(0.068 * s * g.torso); Vec3::new(r, 0.085 * s, r) }), fr_t(0.86), m_jacket.clone()));
        } else if outfit.scarf || matches!(outfit.jacket, Jacket::Trenchcoat | Jacket::Sweater | Jacket::Leather | Jacket::Suit | Jacket::Polo | Jacket::Shirt | Jacket::Parka | Jacket::Hoodie | Jacket::Overalls) {
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, ny + 0.01 * s, 0.006 * s), Quat::IDENTITY, { let r = neck_r.map_or(0.075 * s * g.torso, |r| r * 1.12); Vec3::new(r, 0.055 * s, r) }), fr_t(0.86), collar_m));
        }
        if outfit.necklace {
            for i in 0..9 {
                let th = -1.1 + 2.2 * i as f32 / 8.0;
                let c = Vec3::new(th.sin() * 0.062 * s * g.torso, ny - 0.035 * s - 0.03 * s * th.cos(), -th.cos() * 0.07 * s * g.torso - 0.004 * s);
                pieces.push((framed(Frame::Chest, c, Quat::IDENTITY, Vec3::splat(0.0085 * s)), assets.sphere.clone(), m_white.clone()));
            }
        }

        // Neck + head + face + hair + headgear.
        if sol.is_none() {
            pieces.push((Attach::Seg { a: Joint::Neck, b: Joint::Head, r: 0.05 * s * g.torso, ext: 0.025 * s }, fr_t(0.86), m_skin.clone()));
        }
        let head_sc = Vec3::splat(s * hs);
        let head_at = |m: Handle<Mesh>| (Attach::Framed { f: Frame::Head, t: Transform { scale: head_sc, ..default() } }, m);
        // A soldier's own head (row A1); women, civilians and the agent keep the wave 5 face.
        let man = sol.filter(|(i, _)| *i < 3 && !w6_off("A1")).map(|(i, _)| co_body::heads::HeadLook::new(i, seed));
        let mut face_idx = None;
        if let Some(l) = man {
            let [ink, white] = heads.face(l, default(), &mut meshes);
            let skull = heads.skull(l, &mut meshes);
            face_idx = Some((pieces.len() + 1, l));
            for (m, mat) in [(skull, &m_skin), (ink, &m_ink), (white, &m_white)] {
                let (pa, pm) = head_at(m);
                pieces.push((pa, pm, mat.clone()));
            }
        } else {
            let (pa, pm) = head_at(assets.head.clone());
            pieces.push((pa, pm, m_skin.clone()));
            let (pa, pm) = head_at(assets.eyes_white.clone());
            pieces.push((pa, pm, m_white.clone()));
            let (pa, pm) = head_at(if female { assets.face_f.clone() } else { assets.face.clone() });
            pieces.push((pa, pm, m_ink.clone()));
        }
        if female {
            let (pa, pm) = head_at(assets.lips.clone());
            pieces.push((pa, pm, m_lips.clone()));
        }
        if outfit.moustache && !female {
            let (pa, pm) = head_at(assets.moustache.clone());
            pieces.push((pa, pm, m_hair.clone()));
        }
        if outfit.sunglasses {
            let (pa, pm) = head_at(assets.shades.clone());
            pieces.push((pa, pm, m_ink.clone()));
        }
        let hooded = outfit.headgear == Headgear::Hood;
        if !hooded {
            if let Some(h) = assets.hair.get(&outfit.hair).cloned() {
                pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), h, m_hair.clone()));
            }
        }
        if let Some(h) = assets.headgear.get(&outfit.headgear).cloned() {
            let m = if matches!(outfit.headgear, Headgear::Beret | Headgear::Bandana) { m_accent.clone() } else { m_hat.clone() };
            pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), h, m));
        }
        if outfit.headgear == Headgear::PeakedCap {
            pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), assets.cap_band.clone(), m_accent.clone()));
        }

        // Limb camouflage on one bone (radius at the bone start `r`, taper `tp`).
        let camo_on = |pieces: &mut Vec<(Attach, Handle<Mesh>, Handle<StandardMaterial>)>, a: Joint, b: Joint, r: f32, tp: f32, k0: usize| match outfit.camo {
            Camo::TigerStripe => {
                for (k, t) in [0.2f32, 0.52, 0.82].iter().enumerate() {
                    let rt = r * (1.0 - (1.0 - tp) * t) * 1.07;
                    pieces.push((Attach::Band { a, b, t0: t - 0.05, t1: t + 0.05, r: rt }, assets.frustum[0].clone(), m_camo[(k + k0) % 2].clone()));
                }
            }
            Camo::Erdl => {
                for (k, (t, th)) in [(0.3f32, 0.7f32), (0.62, 2.6), (0.45, 4.4), (0.8, 5.6)].iter().enumerate() {
                    let rt = r * (1.0 - (1.0 - tp) * t) * 0.9;
                    pieces.push((Attach::SegBox { a, b, t: *t, off: Vec3::new(th.cos() * rt, 0.0, th.sin() * rt), size: Vec3::new(0.045, 0.075, 0.045) * s }, assets.sphere.clone(), m_camo[(k + k0) % 2].clone()));
                }
            }
            Camo::None => {}
        };

        // Arms: deltoid, sleeve upper/lower (tapered), elbow, wrist, hands; sleeves by wardrobe.
        let (m_delt, m_upper, m_fore) = match outfit.sleeves {
            Sleeves::Long => (m_jacket.clone(), m_jacket.clone(), m_jacket.clone()),
            Sleeves::Rolled => (m_jacket.clone(), m_jacket.clone(), m_skin.clone()),
            Sleeves::Short => (m_jacket.clone(), m_skin.clone(), m_skin.clone()),
            Sleeves::Bare => (m_skin.clone(), m_skin.clone(), m_skin.clone()),
        };
        let delt_k = if outfit.shoulder_pads { 1.3 } else { 1.0 };
        for (sh, el, wr) in [(Joint::ShoulderL, Joint::ElbowL, Joint::WristL), (Joint::ShoulderR, Joint::ElbowR, Joint::WristR)] {
            let (ru, rf, tu, tf) = match co_body::bodies::shape_of(&props) {
                Some((sh, k)) => (sh.arm[1] * 0.0101 * k, sh.arm[5] * 0.0101 * k, sh.arm[5] / sh.arm[1], sh.arm[9] / sh.arm[5]),
                None => (0.06 * s * g.limb, 0.052 * s * g.limb, 0.86, 0.74),
            };
            if sol.is_none() {
                pieces.push((Attach::Ball { j: sh, r: 0.07 * s * g.limb * delt_k }, assets.sphere.clone(), m_delt.clone()));
                pieces.push((Attach::Seg { a: sh, b: el, r: ru, ext: 0.0 }, fr_t(0.86), m_upper.clone()));
                pieces.push((Attach::Ball { j: el, r: 0.051 * s * g.limb }, assets.sphere.clone(), if outfit.sleeves == Sleeves::Long || outfit.sleeves == Sleeves::Rolled { m_jacket.clone() } else { m_skin.clone() }));
                pieces.push((Attach::Seg { a: el, b: wr, r: rf, ext: 0.0 }, fr_t(0.74), m_fore.clone()));
            }
            pieces.push((Attach::Ball { j: wr, r: 0.03 * s }, assets.sphere.clone(), m_hand.clone()));
            if outfit.gloves && outfit.jacket == Jacket::Dress {
                // Evening glove cuff over the lower forearm: the glove edge reads against the bare arm.
                pieces.push((Attach::Band { a: el, b: wr, t0: 0.62, t1: 1.02, r: rf * 1.04 }, fr_t(0.74), m_hand.clone()));
            }
            match outfit.sleeves {
                // Rolled cuff above the elbow; short sleeve over the upper arm.
                Sleeves::Rolled => pieces.push((Attach::Band { a: el, b: wr, t0: -0.04, t1: 0.16, r: rf * 1.18 }, assets.frustum[0].clone(), m_jacket_dk.clone())),
                Sleeves::Short => pieces.push((Attach::Band { a: sh, b: el, t0: -0.05, t1: 0.5, r: ru * 1.1 }, fr_t(0.86), m_jacket.clone())),
                _ => {}
            }
            if outfit.sleeves != Sleeves::Bare {
                camo_on(&mut pieces, sh, el, ru, tu, 0);
            }
            if outfit.sleeves == Sleeves::Long {
                camo_on(&mut pieces, el, wr, rf, tf, 1);
            }
        }
        let hand_idx = [pieces.len(), pieces.len() + 1];
        // The eight hands (A1) are modelled at their final size and carry their own finger lines.
        let new_hands = assets.hands6.is_some();
        let hand_k = Vec3::splat(if new_hands { s } else { s * HAND_K });
        for (side, f) in [Frame::HandL, Frame::HandR].into_iter().enumerate() {
            let mesh = assets.hands6.as_ref().map_or(&assets.hands[side][HAND_RELAXED as usize], |h| h.mesh(side == 1, default()));
            pieces.push((framed(f, Vec3::ZERO, Quat::IDENTITY, hand_k), mesh.clone(), m_hand.clone()));
        }
        if !new_hands {
            // Ink lines: black on skin / brown gloves; a light line on black gloves would be wrong, so dark always.
            pieces.push((framed(Frame::HandL, Vec3::ZERO, Quat::IDENTITY, hand_k), assets.hand_ink[0].clone(), m_ink.clone()));
            pieces.push((framed(Frame::HandR, Vec3::ZERO, Quat::IDENTITY, hand_k), assets.hand_ink[1].clone(), m_ink.clone()));
        }

        // Legs: tapered thigh/shin, knee, footwear by wardrobe; flares, cargo pockets, camo.
        for (side, (hp, kn, an)) in [(-1.0f32, (Joint::HipL, Joint::KneeL, Joint::AnkleL)), (1.0, (Joint::HipR, Joint::KneeR, Joint::AnkleR))] {
            let (rt, rs, tt, ts) = match co_body::bodies::shape_of(&props) {
                Some((sh, k)) => (sh.leg[0].1 * 0.0105 * k, sh.leg[3].1 * 0.0108 * k, sh.leg[3].1 / sh.leg[0].1, sh.leg[6].1 / sh.leg[3].1),
                None => (0.088 * s * g.limb, 0.064 * s * g.limb, 0.74, 0.74),
            };
            if sol.is_none() {
                pieces.push((Attach::Seg { a: hp, b: kn, r: rt, ext: 0.03 * s }, fr_t(0.74), m_legs.clone()));
                pieces.push((Attach::Ball { j: kn, r: 0.062 * s * g.limb }, assets.sphere.clone(), m_legs.clone()));
                pieces.push((Attach::Seg { a: kn, b: an, r: rs, ext: 0.0 }, fr_t(0.74), m_legs.clone()));
            }
            if outfit.lower == Lower::Flares {
                // Bell-bottom: a cone opening toward the ankle.
                pieces.push((Attach::Band { a: an, b: kn, t0: -0.06, t1: 0.5, r: rs * 1.45 }, fr_t(0.62), m_trousers.clone()));
            }
            if outfit.lower == Lower::Cargo {
                pieces.push((Attach::SegBox { a: hp, b: kn, t: 0.55, off: Vec3::new(side * rt * 0.82, 0.0, 0.0), size: Vec3::new(0.035, 0.12, 0.1) * s }, assets.cube.clone(), m_jacket_dk.clone()));
            }
            if !matches!(outfit.lower, Lower::Skirt | Lower::Robe) {
                camo_on(&mut pieces, hp, kn, rt, tt, 1);
                camo_on(&mut pieces, kn, an, rs, ts, 0);
            }
        }
        let (foot_mesh, m_foot) = match outfit.feet {
            Feet::Boots => (assets.boot.clone(), m_boots.clone()),
            Feet::Shoes | Feet::Sneakers => (assets.shoe.clone(), m_boots.clone()),
            Feet::Heels => (assets.heel.clone(), m_boots.clone()),
            Feet::Bare => (assets.bare_foot.clone(), m_skin.clone()),
        };
        if sol.is_none() || outfit.feet != Feet::Boots {
            pieces.push((framed(Frame::FootL, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), foot_mesh.clone(), m_foot.clone()));
            pieces.push((framed(Frame::FootR, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), foot_mesh, m_foot));
        }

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
            chains.push((mk(Frame::Chest, Vec3::new(0.0, c_top - 0.03 * s, -front(c_top - 0.03 * s) - 0.012 * s), Vec3::new(0.0, -1.0, -0.12), 5, 0.06 * s, ChainParams::TIE), 0.009 * s, 0.05 * s, m_accent.clone()));
        }
        if outfit.scarf {
            chains.push((mk(Frame::Chest, Vec3::new(0.05 * s, c_top - 0.005 * s, depth * 0.75), Vec3::new(0.15, -1.0, 0.45), 6, 0.055 * s, ChainParams::SCARF), 0.012 * s, 0.075 * s, m_accent.clone()));
        }
        // The full cocktail skirt is one rigid bell (no panels: they read as a ragged tunic hem).
        if outfit.coat_tails && outfit.lower != Lower::Skirt {
            // Panels hang from just inside the skirt hem ring (radius at the hem = scale x).
            // Coat: 4 nodes to the knee; cocktail skirt: 3 short nodes; robe: 7 nodes to the ankle.
            let (hem_y, nodes, seg, kx) = match outfit.lower {
                Lower::Skirt => (-0.31 * s, 3, 0.08 * s, SKIRT_FLARE),
                Lower::Robe => (-0.30 * s, 7, 0.088 * s, ROBE_FLARE),
                _ => (-0.30 * s, 4, 0.085 * s, 1.22),
            };
            let (rx, rz) = if sol.is_some() { (hip_rx + 0.035 * s, ms.hip_back + 0.03 * s) } else { (hip_rx * kx * 0.85, 0.15 * s * g.torso * 0.85) };
            for (x, z) in [(-0.38, 0.92), (0.38, 0.92), (-0.93, 0.35), (0.93, 0.35), (-0.38, -0.92), (0.38, -0.92)] {
                // Long garments close at the front too (skirt, robe); coats stay open at the front.
                if z < 0.0 && !matches!(outfit.lower, Lower::Skirt | Lower::Robe) {
                    continue;
                }
                // Flat panel, width along the hem tangent (-z, 0, x).
                let c = flat_side(mk(Frame::Pelvis, Vec3::new(x * rx, hem_y, z * rz), Vec3::new(x * 0.08, -1.0, z * 0.12), nodes, seg, ChainParams::COAT), Vec3::new(-z, 0.0, x));
                chains.push((c, 0.016 * s, 0.17 * s, m_jacket.clone()));
            }
        }
        let hk = s * hs;
        match (outfit.hair, hooded) {
            (HairStyle::Ponytail, false) => chains.push((mk(Frame::Head, Vec3::new(0.0, 0.15, 0.1) * hk, Vec3::new(0.0, -0.7, 1.0), 6, 0.042 * s, ChainParams::PONYTAIL), 0.026 * s, 0.0, m_hair.clone())),
            (HairStyle::Long, false) => {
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
                for (i, (att, mesh, mat)) in pieces.into_iter().enumerate() {
                    let mut ec = p.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), RigPiece(att)));
                    if let Some(k) = hand_idx.iter().position(|&h| h == i) {
                        ec.insert(RigHand { left: k == 0, shape: HAND_RELAXED, turning: default() });
                    }
                    if let Some((at, look)) = face_idx.filter(|(at, _)| i == *at || i == at + 1) {
                        ec.insert(heads::FacePart { look, mood: default(), white: i > at });
                    }
                }
            });
    }
}

/// QA hook (CHAR2, F11 evidence): `CO_CHAR2_LINEUP=1` spawns static, unarmed mannequins of every
/// role in the mission's faction wardrobe, in a row 4 m on +X of the player spawn (z -3..+3), facing
/// -X (toward the spawn). No `Actor`: AI, gear and combat ignore them; the rig dresses them like bots.
fn wardrobe_lineup(mut commands: Commands, spawns: Option<Res<SpawnPoints>>) {
    if !std::env::var("CO_CHAR2_LINEUP").is_ok_and(|v| v == "1") {
        return;
    }
    let Some(sp) = spawns else { return };
    let cast = [
        (Archetype::Guard, Sex::Male, 1.80),
        (Archetype::Heavy, Sex::Male, 1.88),
        (Archetype::Officer, Sex::Male, 1.78),
        (Archetype::Sniper, Sex::Male, 1.76),
        (Archetype::Guard, Sex::Female, 1.70),
        (Archetype::Civilian, Sex::Female, 1.66),
        (Archetype::Civilian, Sex::Male, 1.75),
    ];
    for (i, (a, sex, h)) in cast.iter().enumerate() {
        let pos = sp.player + Vec3::new(4.0, 0.0, -3.0 + i as f32);
        commands.spawn((
            Name::new("Char2Mannequin"),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
            Visibility::default(),
            NeedsRig { height: *h, build: if *a == Archetype::Heavy { 0.85 } else { 0.45 }, archetype: Some((*a, *sex)), ..default() },
        ));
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
pub(super) fn update_rigs(
    time: Res<Time>,
    mut actors: Query<(Entity, &Transform, &mut RigState, &mut HitboxSet, Option<&PoseC>, &mut RigCloth, &Children, Option<&AimState>, Option<&WeaponGrip>, Has<Player>, Option<&PoseTwistC>)>,
    mut pieces: Query<(&RigPiece, &mut Transform, Option<&mut RigHand>, &mut Mesh3d), Without<RigState>>,
    assets: Option<Res<RigAssets>>,
    solids: Option<Res<WorldSolids>>,
    mut tele: ResMut<Telemetry>,
    mut no_settle: Local<Option<bool>>,
    mut near: Local<Vec<co_core::Aabb>>,
    in_hand: Option<Res<super::gear::hold::InHand>>,
) {
    let Some(assets) = assets else { return };
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs();
    let (mut n_actors, mut n_motion, mut n_nodes, mut n_parts, mut n_look) = (0u32, 0u32, 0u32, 0u32, 0u32);
    let mut n_cup = 0u32;
    // CHAR4 (H7): drawn-body settle for ragdolls; `CO_CHAR4_NO_SETTLE=1` = A/B off switch.
    let settle_on = !*no_settle.get_or_insert_with(|| std::env::var("CO_CHAR4_NO_SETTLE").is_ok_and(|v| v == "1"));
    let (mut rag_sink, mut rag_after, mut n_settled) = (0.0f32, 0.0f32, 0u32);
    for (me, tf, mut rs, mut hb, pose_c, mut cloth, children, aim, grip, is_player, twist) in &mut actors {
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
                    // CHAR4 (H7, J24 #7): the ragdoll rests its thin JOINT spheres on the floor / crate tops;
                    // lift each drawn joint out of the support by the rig's girth (max 8 cm) so thighs, skull,
                    // helmet and boots stop sinking into the ground or the crate (hit boxes keep the physics pose).
                    if let Some(sol) = solids.as_deref() {
                        // Supports near this body only (the body spans < 2.2 m): same rule as
                        // `WorldSolids::ground_height`, limited to tops at most 12 cm above the joint (a body
                        // under a desk is not lifted onto it).
                        let pel = l.get(Joint::Pelvis);
                        near.clear();
                        near.extend(sol.solids.iter().filter(|s| s.alive && s.aabb.min.x < pel.x + 2.2 && s.aabb.max.x > pel.x - 2.2 && s.aabb.min.z < pel.z + 2.2 && s.aabb.max.z > pel.z - 2.2).map(|s| s.aabb));
                        let ground = |p: Vec3| {
                            near.iter().filter(|b| p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z && b.max.y <= p.y + 0.12).fold(0.0f32, |g, b| g.max(b.max.y))
                        };
                        let mut tmp = l.clone();
                        let sink = co_body::settle::settle(&mut tmp, &props, 0.08, ground);
                        rag_after = rag_after.max(co_body::settle::settle(&mut tmp.clone(), &props, 0.08, ground));
                        rag_sink = rag_sink.max(sink);
                        if settle_on {
                            l = tmp;
                            n_settled += 1;
                        } else {
                            rag_after = rag_after.max(sink);
                        }
                    }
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
        let bones = co_body::bodies::index_of(&props).map(|_| co_body::bodies::bones_turned(&local, &twist.map(|t| t.0).unwrap_or_default(), 0.5));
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
        // Hand shapes (F8): closed on the gun while held; the support hand cups a two-handed
        // pistol (gun < 0.4 m); relaxed when empty-handed, holstered or ragdolled.
        // Cup only when the left palm really is at the firing hand (MOTION3's one-handed pistol low ready leaves it
        // hanging ~50 cm away).
        let palm = |w: Joint, t: Joint| local.get(w) + (local.get(t) - local.get(w)) * 0.42;
        let together = (palm(Joint::WristL, Joint::FingerTipL) - palm(Joint::WristR, Joint::FingerTipR)).length() < 0.15 * props.height / 1.8;
        let knife = is_player && tele.counters.get("arms6_knife01").is_some_and(|v| *v > 0.5);
        // Rope, bomb, throat: GEAR has taken the gun out of the hands, so they do not hold one either.
        let busy = is_player && super::gear::knife::hands_busy(&tele);
        let mut want6 = hands::wanted(grip, ragdoll, knife, busy, together);
        // Hands on a long gun roll with the gun (row A1); a left hand that has left it (drags, gestures, a shove) is free.
        if assets.hands6.is_some() && !ragdoll && !busy && grip.is_some_and(|g| g.held && g.two_handed && g.length_m >= 0.4) {
            let axis = |w: Joint, t: Joint| local.get(t) - local.get(w);
            let bore = axis(Joint::WristR, Joint::FingerTipR);
            frames[frame_idx(Frame::HandR)].1 = co_body::hands::on_gun(false, bore, bore);
            if hands::on_fore(palm(Joint::WristL, Joint::FingerTipL) - palm(Joint::WristR, Joint::FingerTipR), bore, props.height / 1.8) {
                frames[frame_idx(Frame::HandL)].1 = co_body::hands::on_gun(true, axis(Joint::WristL, Joint::FingerTipL), bore);
            } else {
                want6.0 = co_body::hands::HandPose::Open;
            }
        }
        if let Some(p) = in_hand.as_ref().and_then(|h| h.0.get(&me)).filter(|_| !ragdoll) {
            want6.0 = *p;
        }
        let (shape_l, shape_r) = match grip {
            Some(g) if g.held && !ragdoll && !busy => {
                if g.two_handed && g.length_m < 0.4 && !together {
                    (HAND_RELAXED, HAND_GRIP)
                } else if g.two_handed && g.length_m < 0.4 {
                    (HAND_CUP, HAND_GRIP)
                } else if g.two_handed {
                    (HAND_GRIP, HAND_GRIP)
                } else {
                    (HAND_RELAXED, HAND_GRIP)
                }
            }
            _ => (HAND_RELAXED, HAND_RELAXED),
        };
        if shape_l == HAND_CUP {
            n_cup += 1;
        }
        // 4. Visible pieces (actor-local transforms).
        for child in children.iter() {
            let Ok((piece, mut t, hand, mut mesh)) = pieces.get_mut(child) else { continue };
            if let Some(mut h) = hand {
                if let Some(set) = assets.hands6.as_ref() {
                    let before = h.turning;
                    let want = if h.left { want6.0 } else { want6.1 };
                    h.turning.follow(want, dt);
                    if h.turning != before {
                        mesh.0 = set.mesh(!h.left, h.turning).clone();
                    }
                } else {
                    let want = if h.left { shape_l } else { shape_r };
                    if h.shape != want {
                        h.shape = want;
                        mesh.0 = assets.hands[usize::from(!h.left)][want as usize].clone();
                    }
                }
            }
            *t = match piece.0 {
                Attach::Seg { a, b, r, ext } => seg_tf(local.get(a), local.get(b), r, ext),
                Attach::Ball { j, r } => Transform { translation: local.get(j), scale: Vec3::splat(r), ..default() },
                Attach::Bone { b, k } => {
                    let Some((o, r)) = bones.as_ref().map(|x| x[b as usize]) else { continue };
                    Transform { translation: o, rotation: r, scale: Vec3::splat(k) }
                }
                Attach::Framed { f, t: lt } => {
                    let (o, r) = frames[frame_idx(f)];
                    Transform { translation: o + r * lt.translation, rotation: r * lt.rotation, scale: lt.scale }
                }
                Attach::Band { a, b, t0, t1, r } => {
                    let (pa, pb) = (local.get(a), local.get(b));
                    seg_tf(pa.lerp(pb, t0), pa.lerp(pb, t1), r, 0.0)
                }
                Attach::SegBox { a, b, t, off, size } => {
                    let (pa, pb) = (local.get(a), local.get(b));
                    let y = (pb - pa).normalize_or(Vec3::NEG_Y);
                    let mut x = Vec3::X - y * y.x;
                    if x.length_squared() < 1e-6 {
                        x = y.any_orthonormal_vector();
                    }
                    let x = x.normalize();
                    let rot = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))).normalize();
                    Transform { translation: pa.lerp(pb, t) + rot * off, rotation: rot, scale: size }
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
    tele.set("rig_rag_sink_cm", (rag_sink * 100.0) as f64);
    tele.set("rig_rag_settled", n_settled as f64);
    tele.set("rig_rag_sink_after_cm", (rag_after * 100.0) as f64);
    tele.set("rig_actors", n_actors as f64);
    tele.set("rig_head_look", n_look as f64);
    tele.set("rig_hand_cup", n_cup as f64);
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
