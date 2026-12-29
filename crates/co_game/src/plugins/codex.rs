//! FRONT lane (wave 5b). A4 Codex: one page per `crate::codex_data::entries()` row (11 agents, 11 factions, every
//! catalogue weapon, GOLIATH, the physical props) with
//! * a TURNING 3-D PREVIEW of the in-game model, built here from the pure crates (ruling R2; menu mode has no RIG /
//!   GEAR / RENDER plugin): characters = `co_body::relaxed_pose` / `rest_pose` + `co_body::hitboxes` capsules dressed
//!   in `co_body::wardrobe::outfit_for` colours (+ headgear, hair, the era's gun in hand from `gear::gun_spec`);
//!   weapons = `co_body::gear::gun_spec` parts (the same parts GEAR meshes in game); the robot = CHAR5's
//!   `co_body::robot` pieces on `robot_pose` (the mission-11 model); props = `PropKind::default_size` shapes. Every piece
//!   gets an inverted-hull ink outline. Rendered by a camera into an image (RenderLayers 1), shown in a UI panel;
//!   drag with the mouse to turn it, it spins on its own otherwise. The cover (menu.rs) reuses it for the featured agent.
//! * a concept panel: `assets/<entry.concept>` when the Nano Banana job produced it, else a drawn stand-in
//!   (halftone + hatching + lettering) generated in code;
//! * the blurb in the comic's voice, the stats table, PREV / NEXT, tabs per kind, a scrolling list.
//!
//! Mouse: click tabs / list rows / PREV / NEXT / BACK, wheel scrolls the list, drag the preview. Keys: arrows move the
//! focus (the page follows the list focus), PageUp/PageDown or Q/E = previous/next page, Esc = back. Pad: D-pad,
//! LB/RB pages, A, B. Kill switch `CO_FRONT_OFF=1`: no 3-D preview (the page shows the concept panel only).
use super::menu::{self, BaseColor, Fonts, MenuArt, MenuSet, MenuState, Nav, NavState, Screen, CREAM, INK, PAPER, RED, YELLOW};
use crate::codex_data::{entries, CodexEntry, CodexKind, CodexModel};
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::render::camera::RenderTarget;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::RenderLayers;
use bevy::window::PrimaryWindow;
use co_body::{gear, wardrobe, Archetype, Headgear, HairStyle, Joint, Sex};
use co_core::BodyPart;
use co_world::PropKind;

pub struct CodexPlugin;

impl Plugin for CodexPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CodexState>()
            .init_resource::<CodexPreview>()
            .add_systems(Startup, setup_preview)
            .add_systems(Update, codex_actions.in_set(MenuSet::Act))
            .add_systems(Update, (codex_build, preview_sync).chain().in_set(MenuSet::Build))
            .add_systems(Update, (preview_turn, list_scroll).in_set(MenuSet::Style));
    }
}

/// Preview render target size (px).
const PREVIEW_PX: u32 = 640;
const LAYER: usize = 1;

// ------------------------------------------------------------------ pure model builders

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PShape {
    /// Capsule along local Y: radius, cylinder length.
    Capsule(f32, f32),
    /// Full extents.
    Box(Vec3),
    /// Cylinder along local Y: radius, height.
    Cyl(f32, f32),
    /// Ellipsoid diameters.
    Ball(Vec3),
    /// Cone frustum along local Y: top radius, bottom radius, height (skirts, robes).
    Frustum(f32, f32, f32),
    /// Piece `i` of the knife of mission `m` (`co_body::props6::knife`), centred, with its half extents.
    Knife(u32, usize, Vec3),
    /// The drawn gun of a catalogue id (`gear::work::on_show`), centred, with its half extents.
    Gun(&'static str, Vec3),
}

/// One coloured, ink-outlined piece of a preview model (model space, +Y up, front = -Z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub shape: PShape,
    pub pos: Vec3,
    pub rot: Quat,
    pub rgb: [f32; 3],
    pub glow: bool,
    pub outline: bool,
}

impl Piece {
    fn new(shape: PShape, pos: Vec3, rot: Quat, rgb: [f32; 3]) -> Self {
        Self { shape, pos, rot, rgb, glow: false, outline: true }
    }
    /// Half extents in local space.
    pub fn half(&self) -> Vec3 {
        match self.shape {
            PShape::Capsule(r, l) => Vec3::new(r, l * 0.5 + r, r),
            PShape::Box(s) => s * 0.5,
            PShape::Cyl(r, h) => Vec3::new(r, h * 0.5, r),
            PShape::Ball(d) => d * 0.5,
            PShape::Frustum(a, b, h) => Vec3::new(a.max(b), h * 0.5, a.max(b)),
            PShape::Knife(_, _, h) | PShape::Gun(_, h) => h,
        }
    }
}

/// Segment a->b as a capsule piece.
fn seg(a: Vec3, b: Vec3, r: f32, rgb: [f32; 3]) -> Piece {
    let d = b - a;
    let len = d.length();
    let rot = if len > 1e-5 { Quat::from_rotation_arc(Vec3::Y, d / len) } else { Quat::IDENTITY };
    Piece::new(PShape::Capsule(r, len.max(1e-3)), (a + b) * 0.5, rot, rgb)
}

/// Axis-aligned bounds of a piece list (conservative: rotated half extents).
pub fn bounds(pieces: &[Piece]) -> (Vec3, Vec3) {
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for p in pieces {
        let h = p.half();
        let m = Mat3::from_quat(p.rot);
        let ext = Vec3::new(
            m.x_axis.x.abs() * h.x + m.y_axis.x.abs() * h.y + m.z_axis.x.abs() * h.z,
            m.x_axis.y.abs() * h.x + m.y_axis.y.abs() * h.y + m.z_axis.y.abs() * h.z,
            m.x_axis.z.abs() * h.x + m.y_axis.z.abs() * h.y + m.z_axis.z.abs() * h.z,
        );
        lo = lo.min(p.pos - ext);
        hi = hi.max(p.pos + ext);
    }
    (lo, hi)
}

const SKIN_TONES: [[f32; 3]; 3] = [[0.95, 0.77, 0.62], [0.82, 0.60, 0.44], [0.62, 0.42, 0.30]];

fn shade(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Character model: the archetype's proportions, a real pose, the hit-capsule body dressed in the wardrobe.
pub fn character_pieces(archetype: Archetype, sex: Sex, mission: u32, player: bool) -> Vec<Piece> {
    let year = co_world::CANON.iter().find(|c| c.0 == mission).map_or(1960, |c| c.1);
    let props = archetype.proportions(sex);
    let o = wardrobe::outfit_for(archetype, sex, mission, year, mission * 7 + 3, player);
    // agents carry the sidearm low (relaxed), faction soldiers the rifle at the ready
    let pose = if player { co_body::relaxed_pose(&props) } else { co_body::rest_pose(&props) };
    let caps = co_body::hitboxes(&pose, &props);
    let skin = SKIN_TONES[(mission as usize * 5 + usize::from(!player)) % 3];
    let short_sleeves = matches!(o.sleeves, wardrobe::Sleeves::Short);
    let skirt = matches!(o.lower, wardrobe::Lower::Skirt | wardrobe::Lower::Robe);
    let mut out = Vec::new();
    for (part, c) in &caps {
        use BodyPart::*;
        let rgb = match part {
            Head | Neck => skin,
            HandL | HandR | FingersL | FingersR => {
                if o.gloves {
                    [0.08, 0.08, 0.09]
                } else {
                    skin
                }
            }
            LowerArmL | LowerArmR if short_sleeves => skin,
            KneeL | KneeR | LowerLegFrontL | LowerLegFrontR | LowerLegBackL | LowerLegBackR if skirt && o.lower == wardrobe::Lower::Skirt => skin,
            Chest | Heart | Abdomen | UpperBack | MiddleBack | LowerBack | ShoulderL | ShoulderR | UpperArmL | UpperArmR | ElbowL | ElbowR | LowerArmL | LowerArmR => o.jacket_rgb,
            Hips | Groin | Buttocks | UpperLegFrontL | UpperLegFrontR | UpperLegBackL | UpperLegBackR | KneeL | KneeR | LowerLegFrontL | LowerLegFrontR | LowerLegBackL | LowerLegBackR => o.trousers_rgb,
            AnkleL | AnkleR | FootL | FootR | ToesL | ToesR => o.boots_rgb,
        };
        out.push(seg(c.a, c.b, c.radius, rgb));
    }
    // jacket block over the torso capsules: a clean comic silhouette (shoulders -> hips), collar, belt
    let (shl, shr, pel) = (pose.get(Joint::ShoulderL), pose.get(Joint::ShoulderR), pose.get(Joint::Pelvis));
    let neck0 = pose.get(Joint::Neck);
    let up = (neck0 - pel).normalize_or(Vec3::Y);
    let torso_rot = Quat::from_rotation_arc(Vec3::Y, up);
    let top_c = (shl + shr) * 0.5;
    let torso_h = (top_c - pel).length() + 0.04;
    let torso_w = (shr - shl).length() * 0.92 + 0.04;
    let depth = props.height * (0.115 + 0.03 * props.build);
    let jacket_c = pel.lerp(top_c, 0.5) + Vec3::new(0.0, 0.0, 0.005);
    out.push(Piece::new(PShape::Box(Vec3::new(torso_w, torso_h, depth)), jacket_c, torso_rot, o.jacket_rgb));
    out.push(Piece::new(PShape::Box(Vec3::new(torso_w * 0.86, 0.05, depth * 1.06)), pel + up * 0.06, torso_rot, shade(o.trousers_rgb, 0.55)));
    let mut collar = Piece::new(PShape::Box(Vec3::new(torso_w * 0.28, torso_h * 0.30, 0.02)), top_c - up * (torso_h * 0.12) + Vec3::new(0.0, 0.0, -depth * 0.51), torso_rot, o.shirt_rgb);
    collar.outline = false;
    out.push(collar);
    if skirt {
        let knee = (pose.get(Joint::KneeL) + pose.get(Joint::KneeR)) * 0.5;
        let ankle = (pose.get(Joint::AnkleL) + pose.get(Joint::AnkleR)) * 0.5;
        let hem = if o.lower == wardrobe::Lower::Robe { ankle.y + 0.08 } else { knee.y - 0.02 };
        let waist = pel.y + 0.08;
        let h = (waist - hem).max(0.1);
        let rb = (pose.get(Joint::HipR) - pose.get(Joint::HipL)).length() * 0.5 + props.height * 0.09;
        out.push(Piece::new(PShape::Frustum(torso_w * 0.42, rb, h), Vec3::new(pel.x, waist - h * 0.5, pel.z), Quat::IDENTITY, o.trousers_rgb));
    }
    if o.coat_tails {
        let knee = (pose.get(Joint::KneeL) + pose.get(Joint::KneeR)) * 0.5;
        let h = (pel.y - knee.y).max(0.1) * 0.9;
        out.push(Piece::new(PShape::Box(Vec3::new(torso_w * 1.02, h, depth * 1.05)), Vec3::new(pel.x, pel.y - h * 0.5 + 0.03, pel.z + 0.01), Quat::IDENTITY, shade(o.jacket_rgb, 0.92)));
    }
    let head = pose.get(Joint::Head);
    let top = pose.get(Joint::HeadTop);
    let hr = (top - head).length() * 0.62;
    let mid = head.lerp(top, 0.55);
    // face: eyes + shirt/tie accent
    for s in [-1.0, 1.0] {
        let mut e = Piece::new(PShape::Ball(Vec3::splat(hr * 0.22)), mid + Vec3::new(s * hr * 0.38, 0.0, -hr * 0.92), Quat::IDENTITY, [0.05, 0.05, 0.06]);
        e.outline = false;
        out.push(e);
    }
    let chest = pose.get(Joint::Chest);
    let neck = pose.get(Joint::Neck);
    if o.tie || o.scarf || o.bow_tie {
        let mut t = Piece::new(PShape::Box(Vec3::new(0.05, (neck.y - chest.y).abs().max(0.12) * 1.2, 0.03)), neck.lerp(chest, 0.55) + Vec3::new(0.0, 0.0, -depth * 0.53), Quat::IDENTITY, o.accent_rgb);
        t.outline = false;
        out.push(t);
    }
    // hair
    if o.hair != HairStyle::Bald {
        out.push(Piece::new(PShape::Ball(Vec3::new(hr * 2.08, hr * 1.4, hr * 2.0)), mid + Vec3::new(0.0, hr * 0.62, hr * 0.32), Quat::IDENTITY, o.hair_rgb));
        if matches!(o.hair, HairStyle::Long | HairStyle::Ponytail) {
            out.push(seg(mid + Vec3::new(0.0, hr * 0.3, hr * 0.85), mid + Vec3::new(0.0, -hr * 1.8, hr * 0.95), hr * 0.42, o.hair_rgb));
        }
        if o.hair == HairStyle::Bun {
            out.push(Piece::new(PShape::Ball(Vec3::splat(hr * 0.9)), mid + Vec3::new(0.0, hr * 0.2, hr * 1.05), Quat::IDENTITY, o.hair_rgb));
        }
    }
    // headgear
    let crown = top + Vec3::new(0.0, -hr * 0.15, 0.0);
    match o.headgear {
        Headgear::None => {}
        Headgear::Helmet => out.push(Piece::new(PShape::Ball(Vec3::new(hr * 2.45, hr * 1.7, hr * 2.5)), mid + Vec3::new(0.0, hr * 0.55, 0.0), Quat::IDENTITY, o.headgear_rgb)),
        Headgear::Fedora | Headgear::Boonie => {
            out.push(Piece::new(PShape::Cyl(hr * 1.75, hr * 0.12), crown, Quat::IDENTITY, o.headgear_rgb));
            out.push(Piece::new(PShape::Cyl(hr * 1.02, hr * 0.85), crown + Vec3::Y * hr * 0.4, Quat::IDENTITY, o.headgear_rgb));
        }
        Headgear::Cap | Headgear::FlatCap | Headgear::BallCap => {
            out.push(Piece::new(PShape::Cyl(hr * 1.08, hr * 0.55), crown + Vec3::Y * hr * 0.1, Quat::IDENTITY, o.headgear_rgb));
            out.push(Piece::new(PShape::Box(Vec3::new(hr * 1.6, hr * 0.1, hr * 0.9)), crown + Vec3::new(0.0, -hr * 0.1, -hr * 1.2), Quat::IDENTITY, shade(o.headgear_rgb, 0.7)));
        }
        Headgear::Beret | Headgear::Beanie => out.push(Piece::new(PShape::Ball(Vec3::new(hr * 2.2, hr * 1.0, hr * 2.2)), crown + Vec3::Y * hr * 0.05, Quat::IDENTITY, o.headgear_rgb)),
        #[allow(unreachable_patterns)]
        _ => out.push(Piece::new(PShape::Ball(Vec3::new(hr * 2.2, hr * 1.0, hr * 2.2)), crown, Quat::IDENTITY, o.headgear_rgb)),
    }
    // the era's gun in the right hand
    let lo = co_combat::weapons::era_loadout(year);
    let id = if player { lo[0] } else { lo[2] };
    if let (Some(fam), Some(w)) = (gear::GunFamily::from_id(id), co_combat::weapons::catalogue().into_iter().find(|w| w.id == id)) {
        let spec = gear::gun_spec(fam, w.length_m, w.suppressed, w.era_from);
        let wr = pose.get(Joint::WristR);
        let palm = wr + (pose.get(Joint::FingerTipR) - wr) * 0.42;
        let (dir, up) = if player { (Vec3::new(0.0, -0.94, -0.34).normalize(), Vec3::NEG_Z) } else { (Vec3::NEG_Z, Vec3::Y) };
        let (origin, rot) = gear::held_transform(&spec, palm, dir, up, 0.0);
        for p in drawn_gun(&w).map_or_else(|| gun_parts(&spec), |p| vec![p]) {
            out.push(Piece { pos: origin + rot * p.pos, rot: rot * p.rot, ..p });
        }
    }
    // Wave 6 (D3): one block = a regular, on both upper arms.
    if !player {
        let m = co_body::props6::arm_mount(&props, &o);
        let (t0, t1) = co_body::props6::RANK_BLOCKS[0];
        for (sh, el) in [(Joint::ShoulderL, Joint::ElbowL), (Joint::ShoulderR, Joint::ElbowR)] {
            let (a, b) = (pose.get(sh), pose.get(el));
            let rot = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize_or(Vec3::NEG_Y));
            let r = m.radius(t0) + co_body::props6::RANK_PROUD + 0.012;
            out.push(Piece::new(PShape::Cyl(r, (b - a).length() * (t1 - t0)), a.lerp(b, (t0 + t1) * 0.5), rot, co_body::props6::rank_rgb(mission, o.jacket_rgb)));
        }
    }
    out
}

/// Gate 8.2: the gun as it is drawn in the game, one piece.
fn drawn_gun(w: &co_combat::WeaponDef) -> Option<Piece> {
    let (c, h) = knife_box(&super::gear::work::on_show(w)?);
    Some(Piece::new(PShape::Gun(w.id, h), c, Quat::IDENTITY, gear::METAL_RGB))
}

fn gun_parts(spec: &gear::GunSpec) -> Vec<Piece> {
    let furn = spec.furniture.rgb();
    spec.parts
        .iter()
        .map(|p| {
            let rgb = match p.mat {
                gear::PartMat::Metal => gear::METAL_RGB,
                gear::PartMat::Furniture => furn,
                gear::PartMat::Accent => gear::ACCENT_RGB,
            };
            match p.shape {
                gear::Shape::Box => Piece::new(PShape::Box(p.size), p.center, p.rot, rgb),
                // gear cylinders run along local Z with x/y diameters
                gear::Shape::Cyl => Piece::new(PShape::Cyl(0.25 * (p.size.x + p.size.y), p.size.z), p.center, p.rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), rgb),
                gear::Shape::Ball => Piece::new(PShape::Ball(p.size), p.center, p.rot, rgb),
            }
        })
        .collect()
}

/// Box of one knife mesh: (middle, half extents).
fn knife_box(m: &co_body::co_mesh::PMesh) -> (Vec3, Vec3) {
    let (lo, hi) = m.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(l, h), v| (l.min(*v), h.max(*v)));
    ((lo + hi) * 0.5, (hi - lo) * 0.5)
}

/// The agent's knives (wave 6): the mission whose knife shows the model, by codex id.
fn knife_of(id: &str) -> Option<u32> {
    crate::codex_data::KNIVES.iter().find(|k| k.0 == id).map(|k| k.1)
}

/// Weapon model: GEAR's real part list for the catalogue id.
pub fn weapon_pieces(id: &str) -> Vec<Piece> {
    if let Some(m) = knife_of(id) {
        let k = co_body::props6::knife::knife(m);
        return k.knife.iter().enumerate().map(|(i, p)| { let (c, h) = knife_box(&p.mesh); Piece::new(PShape::Knife(m, i, h), c, Quat::IDENTITY, p.rgb) }).collect();
    }
    let Some(w) = co_combat::weapons::by_id(id) else { return Vec::new() };
    if let Some(p) = drawn_gun(&w) {
        return vec![p];
    }
    let fam = gear::GunFamily::from_id(id).unwrap_or(gear::GunFamily::Pistol);
    gun_parts(&gear::gun_spec(fam, w.length_m, w.suppressed, w.era_from))
}

/// GOLIATH: CHAR5's real model (`co_body::robot::{robot_pose, robot_pieces, bone_frame, piece_transform}`), the same
/// pieces robot.rs meshes in mission 11, standing pose, every plate attached. Falls back to the stand-in if empty.
pub fn robot_pieces() -> Vec<Piece> {
    use co_body::robot as rb;
    let pose = rb::robot_pose(&rb::RobotPoseIn::default());
    let mut v = Vec::new();
    for rp in rb::robot_pieces() {
        let (o, r, _) = rb::bone_frame(&pose, rp.bone, Vec3::X);
        let (pos, rot) = rb::piece_transform(&rp, (o, r));
        let rgb = rp.mat.rgb();
        let mut piece = match rp.shape {
            gear::Shape::Box => Piece::new(PShape::Box(rp.size), pos, rot, rgb),
            gear::Shape::Cyl => Piece::new(PShape::Cyl(0.25 * (rp.size.x + rp.size.y), rp.size.z), pos, rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), rgb),
            gear::Shape::Ball => Piece::new(PShape::Ball(rp.size), pos, rot, rgb),
        };
        piece.glow = rp.mat.unlit();
        piece.outline = !rp.mat.unlit();
        v.push(piece);
    }
    if v.is_empty() {
        return robot_standin_pieces();
    }
    v
}

/// GOLIATH stand-in from `co_core::RobotPart` (used only if CHAR5's builder returns nothing).
pub fn robot_standin_pieces() -> Vec<Piece> {
    use co_core::RobotPart as R;
    let steel = [0.30, 0.33, 0.38];
    let dark = [0.14, 0.15, 0.18];
    let plate = [0.93, 0.70, 0.12];
    let mut v = Vec::new();
    for part in R::ALL {
        match part {
            R::Pelvis => v.push(Piece::new(PShape::Box(Vec3::new(0.70, 0.30, 0.45)), Vec3::new(0.0, 1.30, 0.0), Quat::IDENTITY, dark)),
            R::Torso => v.push(Piece::new(PShape::Box(Vec3::new(1.05, 0.85, 0.65)), Vec3::new(0.0, 1.95, 0.0), Quat::IDENTITY, steel)),
            R::Core => {
                let mut c = Piece::new(PShape::Ball(Vec3::splat(0.30)), Vec3::new(0.0, 1.98, -0.30), Quat::IDENTITY, [1.0, 0.35, 0.10]);
                c.glow = true;
                v.push(c);
            }
            R::Head => {
                v.push(Piece::new(PShape::Box(Vec3::new(0.40, 0.30, 0.42)), Vec3::new(0.0, 2.58, -0.05), Quat::IDENTITY, steel));
                let mut eye = Piece::new(PShape::Box(Vec3::new(0.30, 0.06, 0.04)), Vec3::new(0.0, 2.60, -0.27), Quat::IDENTITY, [0.2, 0.9, 1.0]);
                eye.glow = true;
                eye.outline = false;
                v.push(eye);
            }
            R::ArmL | R::ArmR => {
                let s = if part == R::ArmL { -1.0 } else { 1.0 };
                let sh = Vec3::new(s * 0.68, 2.20, 0.0);
                let el = Vec3::new(s * 0.80, 1.65, -0.10);
                let hand = Vec3::new(s * 0.78, 1.45, -0.65);
                v.push(seg(sh, el, 0.14, steel));
                v.push(seg(el, hand, 0.13, dark));
                // gun pod + twin barrels
                v.push(Piece::new(PShape::Box(Vec3::new(0.26, 0.26, 0.50)), hand, Quat::IDENTITY, steel));
                for dx in [-0.06, 0.06] {
                    v.push(Piece::new(PShape::Cyl(0.035, 0.55), hand + Vec3::new(dx, 0.0, -0.45), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), dark));
                }
            }
            R::LegL | R::LegR => {
                let s = if part == R::LegL { -1.0 } else { 1.0 };
                let hip = Vec3::new(s * 0.30, 1.25, 0.0);
                let knee = Vec3::new(s * 0.36, 0.70, -0.18);
                let ankle = Vec3::new(s * 0.36, 0.14, 0.05);
                v.push(seg(hip, knee, 0.16, steel));
                v.push(seg(knee, ankle, 0.14, dark));
                v.push(Piece::new(PShape::Box(Vec3::new(0.34, 0.14, 0.62)), Vec3::new(s * 0.36, 0.07, -0.10), Quat::IDENTITY, steel));
            }
            R::PlateHead => v.push(Piece::new(PShape::Box(Vec3::new(0.46, 0.10, 0.48)), Vec3::new(0.0, 2.77, -0.05), Quat::IDENTITY, plate)),
            R::PlateChest => v.push(Piece::new(PShape::Box(Vec3::new(0.95, 0.38, 0.08)), Vec3::new(0.0, 2.22, -0.36), Quat::from_rotation_x(-0.12), plate)),
            R::PlateBack => v.push(Piece::new(PShape::Box(Vec3::new(0.95, 0.70, 0.08)), Vec3::new(0.0, 1.98, 0.36), Quat::IDENTITY, plate)),
            R::PlateShoulderL | R::PlateShoulderR => {
                let s = if part == R::PlateShoulderL { -1.0 } else { 1.0 };
                v.push(Piece::new(PShape::Box(Vec3::new(0.42, 0.14, 0.48)), Vec3::new(s * 0.70, 2.42, 0.0), Quat::from_rotation_z(-s * 0.35), plate));
            }
            R::PlateThighL | R::PlateThighR => {
                let s = if part == R::PlateThighL { -1.0 } else { 1.0 };
                v.push(Piece::new(PShape::Box(Vec3::new(0.30, 0.42, 0.08)), Vec3::new(s * 0.33, 0.98, -0.22), Quat::from_rotation_x(0.3), plate));
            }
        }
    }
    v
}

/// Physical prop model at `PropKind::default_size`.
pub fn prop_pieces(k: PropKind) -> Vec<Piece> {
    let s = k.default_size();
    let mut v = Vec::new();
    match k {
        PropKind::ExplosiveBarrel => {
            let r = s.x * 0.5;
            v.push(Piece::new(PShape::Cyl(r, s.y), Vec3::Y * s.y * 0.5, Quat::IDENTITY, [0.80, 0.12, 0.08]));
            for y in [0.3, 0.7] {
                let mut b = Piece::new(PShape::Cyl(r * 1.04, 0.04), Vec3::Y * s.y * y, Quat::IDENTITY, [0.12, 0.10, 0.10]);
                b.outline = false;
                v.push(b);
            }
            v.push(Piece::new(PShape::Box(Vec3::new(r * 1.1, 0.02, 0.22)), Vec3::new(0.0, s.y * 0.5, -r * 0.98), Quat::IDENTITY, [0.98, 0.85, 0.15]));
            v.push(Piece::new(PShape::Cyl(0.05, 0.04), Vec3::new(r * 0.5, s.y + 0.02, 0.0), Quat::IDENTITY, [0.2, 0.2, 0.2]));
        }
        PropKind::AmmoCrate => {
            v.push(Piece::new(PShape::Box(s), Vec3::Y * s.y * 0.5, Quat::IDENTITY, [0.58, 0.42, 0.20]));
            for x in [-0.36, 0.0, 0.36] {
                let mut sl = Piece::new(PShape::Box(Vec3::new(0.06, s.y * 1.01, s.z * 1.02)), Vec3::new(x * s.x, s.y * 0.5, 0.0), Quat::IDENTITY, [0.40, 0.28, 0.12]);
                sl.outline = false;
                v.push(sl);
            }
            v.push(Piece::new(PShape::Box(Vec3::new(s.x * 0.5, s.y * 0.35, 0.01)), Vec3::new(0.0, s.y * 0.55, -s.z * 0.51), Quat::IDENTITY, [0.95, 0.88, 0.55]));
        }
        PropKind::FuelTank => {
            let r = s.x * 0.45;
            v.push(Piece::new(PShape::Capsule(r, s.z - 2.0 * r), Vec3::Y * (r + 0.35), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), [0.92, 0.92, 0.88]));
            let mut band = Piece::new(PShape::Cyl(r * 1.02, 0.35), Vec3::Y * (r + 0.35), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), [0.80, 0.12, 0.10]);
            band.outline = false;
            v.push(band);
            for z in [-0.8, 0.8] {
                v.push(Piece::new(PShape::Box(Vec3::new(s.x * 0.8, 0.40, 0.14)), Vec3::new(0.0, 0.20, z), Quat::IDENTITY, [0.25, 0.25, 0.27]));
            }
            v.push(Piece::new(PShape::Cyl(0.08, 0.2), Vec3::new(0.0, 2.0 * r + 0.45, 0.4), Quat::IDENTITY, [0.3, 0.3, 0.32]));
        }
        PropKind::WindowGlass => {
            let f = 0.06;
            let frame = [0.30, 0.22, 0.16];
            for (pos, size) in [
                (Vec3::new(0.0, s.y, 0.0), Vec3::new(s.x + f, f, f)),
                (Vec3::new(0.0, 0.0, 0.0), Vec3::new(s.x + f, f, f)),
                (Vec3::new(-s.x * 0.5, s.y * 0.5, 0.0), Vec3::new(f, s.y, f)),
                (Vec3::new(s.x * 0.5, s.y * 0.5, 0.0), Vec3::new(f, s.y, f)),
                (Vec3::new(0.0, s.y * 0.5, 0.0), Vec3::new(f * 0.6, s.y, f * 0.6)),
            ] {
                v.push(Piece::new(PShape::Box(size), pos, Quat::IDENTITY, frame));
            }
            let mut pane = Piece::new(PShape::Box(Vec3::new(s.x, s.y, 0.02)), Vec3::Y * s.y * 0.5, Quat::IDENTITY, [0.62, 0.85, 0.92]);
            pane.outline = false;
            v.push(pane);
            // crack lines
            for (a, b) in [(Vec2::new(0.1, 0.9), Vec2::new(0.35, 0.6)), (Vec2::new(0.35, 0.6), Vec2::new(0.25, 0.3)), (Vec2::new(0.35, 0.6), Vec2::new(0.48, 0.42))] {
                let pa = Vec3::new((a.x - 0.5) * s.x, a.y * s.y, -0.02);
                let pb = Vec3::new((b.x - 0.5) * s.x, b.y * s.y, -0.02);
                let mut c = seg(pa, pb, 0.008, [1.0, 1.0, 1.0]);
                c.outline = false;
                v.push(c);
            }
        }
    }
    v
}

/// The model for a Codex entry.
pub fn model_pieces(e: &CodexEntry) -> Vec<Piece> {
    match &e.model {
        CodexModel::Character { archetype, sex, mission } => character_pieces(*archetype, *sex, *mission, e.kind == CodexKind::Agent),
        CodexModel::Weapon { id } => weapon_pieces(id),
        CodexModel::Robot => robot_pieces(),
        CodexModel::Prop(k) => prop_pieces(*k),
    }
}

// ------------------------------------------------------------------ preview runtime

/// Turning 3-D preview: request + render target. Writers: menu.rs / codex.rs (`want`), codex.rs (the rest).
#[derive(Resource, Default)]
pub struct CodexPreview {
    pub want: Option<String>,
    pub image: Handle<Image>,
    shown: Option<String>,
    pub yaw: f32,
    drag_last: Option<Vec2>,
    /// Seconds since the last drag (auto-spin resumes after 1.5 s).
    idle: f32,
    pub pieces: usize,
}

#[derive(Component)]
struct PreviewCam;
#[derive(Component)]
struct PreviewModel;
/// UI panel showing the preview (drag target).
#[derive(Component)]
pub struct PreviewPanel;

fn setup_preview(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut pv: ResMut<CodexPreview>) {
    if menu::front_off() {
        return;
    }
    let mut image = Image::new_fill(Extent3d { width: PREVIEW_PX, height: PREVIEW_PX, depth_or_array_layers: 1 }, TextureDimension::D2, &[0, 0, 0, 0], TextureFormat::Bgra8UnormSrgb, RenderAssetUsages::default());
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    pv.image = images.add(image);
    commands.spawn((
        PreviewCam,
        Camera3d::default(),
        Camera { target: RenderTarget::Image(pv.image.clone().into()), order: -1, clear_color: ClearColorConfig::Custom(Color::NONE), is_active: false, ..default() },
        Msaa::Sample4,
        Transform::from_xyz(0.0, 0.3, -4.0).looking_at(Vec3::ZERO, Vec3::Y),
        RenderLayers::layer(LAYER),
        Name::new("codex preview camera"),
    ));
    commands.spawn((DirectionalLight { illuminance: 9000.0, shadows_enabled: false, ..default() }, Transform::from_xyz(-3.0, 5.0, -4.0).looking_at(Vec3::ZERO, Vec3::Y), RenderLayers::layer(LAYER)));
    commands.spawn((DirectionalLight { illuminance: 2500.0, shadows_enabled: false, color: Color::srgb(0.75, 0.85, 1.0), ..default() }, Transform::from_xyz(4.0, 2.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y), RenderLayers::layer(LAYER)));
    commands.insert_resource(AmbientLight { color: Color::WHITE, brightness: 900.0, ..default() });
}

/// A drawn gun round its own middle; with `ink`, the hull of its outline.
fn gun_mesh(id: &str, ink: Option<f32>) -> Mesh {
    use super::gear::work as gw;
    let Some(m) = co_combat::weapons::by_id(id).and_then(|w| gw::on_show(&w)) else { return Cuboid::from_length(1e-3).into() };
    let m = m.clone().moved(-knife_box(&m).0);
    ink.map_or_else(|| gw::to_mesh(&m), |w| gw::hull(&m, w))
}

fn piece_mesh(s: PShape) -> Mesh {
    match s {
        PShape::Capsule(r, l) => Capsule3d::new(r, l).mesh().rings(4).latitudes(10).longitudes(14).build(),
        PShape::Box(e) => Cuboid::new(e.x.max(1e-3), e.y.max(1e-3), e.z.max(1e-3)).into(),
        PShape::Cyl(r, h) => Cylinder::new(r, h).mesh().resolution(20).build(),
        PShape::Ball(_) => Sphere::new(0.5).mesh().uv(16, 10),
        PShape::Frustum(a, b, h) => ConicalFrustum { radius_top: a, radius_bottom: b, height: h }.mesh().resolution(24).build(),        PShape::Knife(m, i, _) => {
            let mut k = co_body::props6::knife::knife(m);
            let p = k.knife.swap_remove(i);
            super::gear::knife::to_mesh(&p).translated_by(-knife_box(&p.mesh).0)
        }
        PShape::Gun(id, _) => gun_mesh(id, None),
    }
}

#[allow(clippy::too_many_arguments)]
fn preview_sync(
    mut commands: Commands,
    mut pv: ResMut<CodexPreview>,
    st: Res<MenuState>,
    cx: Res<CodexState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    models: Query<Entity, With<PreviewModel>>,
    mut cams: Query<(&mut Camera, &mut Transform), With<PreviewCam>>,
) {
    let Ok((mut cam, mut cam_tf)) = cams.single_mut() else { return };
    let want = match st.screen {
        Screen::Codex => cx.entries.get(cx.page).map(|e| e.id.clone()),
        Screen::Title => pv.want.clone(),
        Screen::Campaign => None,
    };
    let active = want.is_some();
    if cam.is_active != active {
        cam.is_active = active;
    }
    if pv.shown == want {
        return;
    }
    for e in &models {
        commands.entity(e).despawn();
    }
    pv.shown = want.clone();
    let Some(id) = want else { return };
    let Some(entry) = cx.entries.iter().find(|e| e.id == id) else { return };
    let pieces = model_pieces(entry);
    pv.pieces = pieces.len();
    if pieces.is_empty() {
        return;
    }
    let (lo, hi) = bounds(&pieces);
    let c = (lo + hi) * 0.5;
    let size = hi - lo;
    let weapon = matches!(entry.model, CodexModel::Weapon { .. });
    pv.yaw = if weapon { std::f32::consts::FRAC_PI_2 } else { 0.45 };
    let ink = mats.add(StandardMaterial { base_color: INK, unlit: true, cull_mode: Some(Face::Front), ..default() });
    let outline_w = (size.max_element() * 0.012).max(0.002);
    commands
        .spawn((PreviewModel, Transform::from_rotation(Quat::from_rotation_y(pv.yaw)), Visibility::default(), RenderLayers::layer(LAYER)))
        .with_children(|m| {
            for p in &pieces {
                if let PShape::Gun(id, h) = p.shape {
                    let tf = Transform { translation: p.pos - c, rotation: p.rot, ..default() };
                    m.spawn((Mesh3d(meshes.add(gun_mesh(id, None))), MeshMaterial3d(super::gear::work::paint(&mut mats)), tf, RenderLayers::layer(LAYER)));
                    let line = (h.max_element() * 0.012).clamp(0.0012, 0.006);
                    m.spawn((Mesh3d(meshes.add(gun_mesh(id, Some(line)))), MeshMaterial3d(ink.clone()), tf, RenderLayers::layer(LAYER)));
                    continue;
                }
                let mesh = meshes.add(piece_mesh(p.shape));
                let col = Color::srgb(p.rgb[0], p.rgb[1], p.rgb[2]);
                let mat = mats.add(StandardMaterial {
                    base_color: col,
                    perceptual_roughness: 0.85,
                    reflectance: 0.2,
                    emissive: if p.glow { LinearRgba::from(col) * 4.0 } else { LinearRgba::BLACK },
                    alpha_mode: if p.rgb == [0.62, 0.85, 0.92] { AlphaMode::Blend } else { AlphaMode::Opaque },
                    ..default()
                });
                let scale = match p.shape {
                    PShape::Ball(d) => d,
                    _ => Vec3::ONE,
                };
                let tf = Transform { translation: p.pos - c, rotation: p.rot, scale };
                m.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat), tf, RenderLayers::layer(LAYER)));
                if p.outline {
                    let h = p.half() * if matches!(p.shape, PShape::Ball(_)) { Vec3::ONE } else { Vec3::ONE };
                    let base = match p.shape {
                        PShape::Ball(d) => d * 0.5,
                        _ => h,
                    };
                    let k = (base + Vec3::splat(outline_w)) / base.max(Vec3::splat(1e-4));
                    m.spawn((Mesh3d(mesh), MeshMaterial3d(ink.clone()), Transform { scale: scale * k, ..tf }, RenderLayers::layer(LAYER)));
                }
            }
        });
    // frame: vertical fov 45 deg, fit the larger of height / width with margin
    let fov = std::f32::consts::FRAC_PI_4;
    let hr = size.x.max(size.z) * 0.5;
    let dist = (size.y * 0.5).max(hr * 0.95) / (fov * 0.5).tan() * 1.04 + hr * 0.6;
    let eye = Vec3::new(0.0, size.y * 0.08, -dist);
    *cam_tf = Transform::from_translation(eye).looking_at(Vec3::ZERO, Vec3::Y);
}

fn preview_turn(
    mut pv: ResMut<CodexPreview>,
    mut models: Query<&mut Transform, With<PreviewModel>>,
    panels: Query<&Interaction, With<PreviewPanel>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    real: Res<Time<Real>>,
) {
    let dt = real.delta_secs().min(0.1);
    let cursor = windows.single().ok().and_then(|w| w.cursor_position());
    let over = panels.iter().any(|i| *i != Interaction::None);
    if mouse.pressed(MouseButton::Left) && (over || pv.drag_last.is_some()) {
        if let (Some(c), Some(last)) = (cursor, pv.drag_last) {
            pv.yaw += (c.x - last.x) * 0.012;
        }
        pv.drag_last = cursor;
        pv.idle = 0.0;
    } else {
        pv.drag_last = None;
        pv.idle += dt;
        if pv.idle > 1.5 {
            pv.yaw += dt * 0.7;
        }
    }
    for mut t in &mut models {
        t.rotation = Quat::from_rotation_y(pv.yaw);
    }
}

// ------------------------------------------------------------------ pages

/// Codex page state. Writer: codex.rs. Readers: menu.rs (script trace), VERIFY3.
#[derive(Resource)]
pub struct CodexState {
    pub entries: Vec<CodexEntry>,
    /// Index into `entries`.
    pub page: usize,
    shown: Option<usize>,
    pub list_scroll: f32,
    standins: std::collections::HashMap<String, Handle<Image>>,
}

impl Default for CodexState {
    fn default() -> Self {
        let entries = entries();
        let page = std::env::var("CO_MENU_PAGE").ok().and_then(|p| p.strip_prefix("codex:").map(str::to_string)).and_then(|id| entries.iter().position(|e| e.id == id)).unwrap_or(0);
        Self { entries, page, shown: None, list_scroll: 0.0, standins: Default::default() }
    }
}

impl CodexState {
    pub fn page_id(&self) -> String {
        self.entries.get(self.page).map(|e| e.id.clone()).unwrap_or_default()
    }
    fn kind(&self) -> CodexKind {
        self.entries.get(self.page).map_or(CodexKind::Agent, |e| e.kind)
    }
}

pub const KINDS: [(CodexKind, &str); 5] = [(CodexKind::Agent, "AGENTS"), (CodexKind::Faction, "FACTIONS"), (CodexKind::Weapon, "WEAPONS"), (CodexKind::Robot, "GOLIATH"), (CodexKind::Prop, "PROPS")];

pub fn kind_color(k: CodexKind) -> Color {
    match k {
        CodexKind::Agent => Color::srgb(0.13, 0.33, 0.62),
        CodexKind::Faction => Color::srgb(0.62, 0.12, 0.12),
        CodexKind::Weapon => Color::srgb(0.22, 0.24, 0.27),
        CodexKind::Robot => Color::srgb(0.85, 0.55, 0.05),
        CodexKind::Prop => Color::srgb(0.20, 0.50, 0.30),
    }
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodexAction {
    Tab(CodexKind),
    Page(usize),
    Prev,
    Next,
    Back,
}

#[derive(Component)]
struct CodexRoot;
#[derive(Component)]
struct ListBox;
#[derive(Component)]
struct ListRow(usize);

const ROW_H: f32 = 40.0;

/// Drawn concept stand-in: kind-coloured halftone ramp, hatching and an ink frame (lettering goes on top in UI).
pub fn standin_image(kind: CodexKind, seed: u32) -> Image {
    let base = kind_color(kind).to_srgba();
    let (w, h) = (480u32, 300u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            let border = x < 6 || y < 6 || x >= w - 6 || y >= h - 6;
            let hatch = ((fx + fy * 0.6 + seed as f32 * 13.0) as u32 % 11) == 0 && fy > h as f32 * 0.55;
            let tone = 0.15 + 0.6 * ((fx / w as f32) * 0.6 + (fy / h as f32) * 0.4);
            let dot = menu::halftone(fx, fy, 10.0, tone);
            let c = if border || hatch {
                [0.08, 0.07, 0.10]
            } else if dot {
                [base.red, base.green, base.blue]
            } else {
                [0.97, 0.93, 0.83]
            };
            data.extend_from_slice(&[(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]);
        }
    }
    Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// `assets/<concept>` exists on disk (Nano Banana output landed).
pub fn concept_on_disk(concept: &str) -> bool {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(concept).is_file()
}

#[allow(clippy::too_many_arguments)]
fn codex_build(
    mut commands: Commands,
    st: Res<MenuState>,
    mut cx: ResMut<CodexState>,
    assets: Res<AssetServer>,
    art: Option<Res<MenuArt>>,
    pv: Res<CodexPreview>,
    roots: Query<Entity, With<CodexRoot>>,
    mut nav: ResMut<NavState>,
    mut images: ResMut<Assets<Image>>,
) {
    if st.screen != Screen::Codex {
        if cx.shown.is_some() {
            for e in &roots {
                commands.entity(e).despawn();
            }
            cx.shown = None;
        }
        return;
    }
    let Some(art) = art else { return };
    if cx.shown == Some(cx.page) && !roots.is_empty() {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    let Some(entry) = cx.entries.get(cx.page).cloned() else { return };
    let f = Fonts::load(&assets);
    let kind = entry.kind;
    let concept = if concept_on_disk(&entry.concept) {
        assets.load(entry.concept.clone())
    } else {
        let seed = cx.page as u32;
        let key = format!("{kind:?}");
        cx.standins.entry(key).or_insert_with(|| images.add(standin_image(kind, seed))).clone()
    };
    let real_concept = concept_on_disk(&entry.concept);
    let in_tab: Vec<(usize, CodexEntry)> = cx.entries.iter().cloned().enumerate().filter(|(_, e)| e.kind == kind).collect();
    let total = cx.entries.len();
    let page = cx.page;
    let mut focus_row: Option<Entity> = None;
    let preview = if menu::front_off() { None } else { Some(pv.image.clone()) };
    commands
        .spawn((CodexRoot, Node { width: Val::Percent(100.0), height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }, BackgroundColor(PAPER)))
        .with_children(|full| {
            full.spawn((ImageNode::new(art.paper.clone()).with_mode(NodeImageMode::Stretch), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
            full.spawn(Node { width: Val::Px(menu::DESIGN_W), height: Val::Px(menu::DESIGN_H), flex_direction: FlexDirection::Column, ..default() }).with_children(|root| {
                // top bar: back, title, tabs
                root.spawn(Node { height: Val::Px(70.0), margin: UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::Px(12.0), Val::Px(6.0)), align_items: AlignItems::Center, ..default() }).with_children(|bar| {
                    menu::button(bar, "< BACK", &f.title, 28.0, CREAM, Node { width: Val::Px(120.0), height: Val::Px(52.0), margin: UiRect::right(Val::Px(18.0)), ..default() }, CodexAction::Back);
                    bar.spawn(menu::inked(&f.title, "THE CODEX", 58.0, RED, 4.0));
                    bar.spawn(Node { flex_grow: 1.0, ..default() });
                    for (k, label) in KINDS {
                        let n = cx.entries.iter().filter(|e| e.kind == k).count();
                        let sel = k == kind;
                        let bg = if sel { YELLOW } else { CREAM };
                        let lbl = if n > 1 { format!("{label} {n}") } else { label.to_string() };
                        menu::button(bar, &lbl, &f.title, 22.0, bg, Node { height: Val::Px(44.0), padding: UiRect::horizontal(Val::Px(10.0)), margin: UiRect::left(Val::Px(6.0)), border: UiRect::all(Val::Px(if sel { 4.0 } else { 3.0 })), ..default() }, CodexAction::Tab(k));
                    }
                });
                root.spawn(Node { flex_grow: 1.0, margin: UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::Px(0.0), Val::Px(16.0)), ..default() }).with_children(|row| {
                    // list
                    row.spawn((ListBox, Node { width: Val::Px(290.0), flex_shrink: 0.0, flex_direction: FlexDirection::Column, border: UiRect::all(Val::Px(4.0)), padding: UiRect::all(Val::Px(6.0)), overflow: Overflow::scroll_y(), ..default() }, BorderColor(INK), BackgroundColor(CREAM), ScrollPosition { offset_x: 0.0, offset_y: cx.list_scroll }))
                        .with_children(|list| {
                            for (i, (gi, e)) in in_tab.iter().enumerate() {
                                let sel = *gi == page;
                                let bg = if sel { YELLOW } else { CREAM };
                                let id = list
                                    .spawn((
                                        Button,
                                        Nav,
                                        CodexAction::Page(*gi),
                                        ListRow(i),
                                        BaseColor(bg),
                                        Node { height: Val::Px(ROW_H - 4.0), min_height: Val::Px(ROW_H - 4.0), margin: UiRect::bottom(Val::Px(4.0)), padding: UiRect::horizontal(Val::Px(8.0)), border: UiRect::all(Val::Px(2.0)), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() },
                                        BorderColor(if sel { RED } else { INK }),
                                        BackgroundColor(bg),
                                    ))
                                    .with_children(|b| {
                                        let name: String = if e.name.chars().count() > 22 { format!("{}…", e.name.chars().take(21).collect::<String>()) } else { e.name.clone() };
                                        b.spawn(menu::txt(&f.title, name, 19.0, INK));
                                        b.spawn(menu::txt(&f.bold, e.era.to_string(), 13.0, INK));
                                    })
                                    .id();
                                if sel {
                                    focus_row = Some(id);
                                }
                            }
                        });
                    // preview column
                    row.spawn(Node { width: Val::Px(440.0), flex_shrink: 0.0, flex_direction: FlexDirection::Column, margin: UiRect::horizontal(Val::Px(14.0)), ..default() }).with_children(|col| {
                        col.spawn((Button, PreviewPanel, Node { width: Val::Px(440.0), height: Val::Px(440.0), border: UiRect::all(Val::Px(5.0)), overflow: Overflow::clip(), ..default() }, BorderColor(INK), BackgroundColor(YELLOW), BoxShadow::new(INK, Val::Px(6.0), Val::Px(6.0), Val::Px(0.0), Val::Px(0.0))))
                            .with_children(|p| {
                                p.spawn((ImageNode::new(art.sunburst.clone()).with_mode(NodeImageMode::Stretch), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
                                if let Some(h) = preview.clone() {
                                    p.spawn((ImageNode::new(h).with_mode(NodeImageMode::Stretch), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
                                }
                                p.spawn((Node { position_type: PositionType::Absolute, left: Val::Px(8.0), bottom: Val::Px(8.0), padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor(INK), BackgroundColor(CREAM)))
                                    .with_children(|c| {
                                        c.spawn(menu::txt(&f.title, if preview.is_some() { "DRAG TO TURN" } else { "PREVIEW OFF" }, 16.0, INK));
                                    });
                                p.spawn((Node { position_type: PositionType::Absolute, right: Val::Px(8.0), top: Val::Px(8.0), padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), ..default() }, BackgroundColor(kind_color(kind))))
                                    .with_children(|c| {
                                        c.spawn(menu::txt(&f.title, format!("{kind:?}").to_uppercase(), 18.0, CREAM));
                                    });
                            });
                        col.spawn(Node { margin: UiRect::top(Val::Px(12.0)), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                            menu::button(r, "< PREV", &f.title, 26.0, CREAM, Node { width: Val::Px(130.0), height: Val::Px(48.0), ..default() }, CodexAction::Prev);
                            r.spawn(menu::txt(&f.title, format!("PAGE {} / {}", page + 1, total), 24.0, INK));
                            menu::button(r, "NEXT >", &f.title, 26.0, CREAM, Node { width: Val::Px(130.0), height: Val::Px(48.0), ..default() }, CodexAction::Next);
                        });
                    });
                    // info column
                    row.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, min_width: Val::Px(0.0), flex_direction: FlexDirection::Column, ..default() }).with_children(|col| {
                        col.spawn(menu::inked(&f.title, entry.name.to_uppercase(), if entry.name.len() > 18 { 36.0 } else { 46.0 }, YELLOW, 3.0));
                        col.spawn(menu::txt(&f.type_, format!("{} · {}", entry.faction, entry.era), 15.0, INK));
                        // concept panel
                        col.spawn((Node { width: Val::Px(440.0), height: Val::Px(200.0), margin: UiRect::vertical(Val::Px(8.0)), border: UiRect::all(Val::Px(4.0)), overflow: Overflow::clip(), ..default() }, BorderColor(INK), BackgroundColor(CREAM)))
                            .with_children(|cp| {
                                cp.spawn((ImageNode::new(concept.clone()).with_mode(NodeImageMode::Stretch), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
                                if !real_concept {
                                    cp.spawn(Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }).with_children(|t| {
                                        t.spawn(menu::inked(&f.title, initials(&entry.name), 84.0, CREAM, 5.0));
                                        t.spawn((Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor(RED), BackgroundColor(CREAM))).with_children(|s| {
                                            s.spawn(menu::txt(&f.marker, "CONCEPT ART PENDING - ART DEPT.", 14.0, RED));
                                        });
                                    });
                                }
                            });
                        // blurb caption
                        col.spawn((Node { padding: UiRect::all(Val::Px(8.0)), border: UiRect::all(Val::Px(3.0)), margin: UiRect::bottom(Val::Px(8.0)), ..default() }, BorderColor(INK), BackgroundColor(YELLOW))).with_children(|b| {
                            b.spawn(menu::txt(&f.bold, entry.blurb.clone(), 16.0, INK));
                        });
                        // stats
                        col.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|t| {
                            for (k, v) in &entry.stats {
                                t.spawn(Node { justify_content: JustifyContent::SpaceBetween, border: UiRect::bottom(Val::Px(1.0)), padding: UiRect::vertical(Val::Px(1.0)), ..default() }).insert(BorderColor(Color::srgba(0.08, 0.07, 0.10, 0.35))).with_children(|r| {
                                    r.spawn(menu::txt(&f.title, k.to_uppercase(), 17.0, menu::GREY));
                                    r.spawn((menu::txt(&f.bold, v.clone(), 15.0, INK), Node { max_width: Val::Px(300.0), ..default() }));
                                });
                            }
                        });
                    });
                });
            });
        });
    cx.shown = Some(page);
    if let Some(r) = focus_row {
        nav.want_focus = Some(r);
    }
}

/// "Hugo Valcourt" -> "HV", "GOLIATH" -> "GO".
pub fn initials(name: &str) -> String {
    let w: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect();
    match w.as_slice() {
        [] => "?".into(),
        [one] => one.chars().take(2).collect::<String>().to_uppercase(),
        many => many.iter().take(2).filter_map(|s| s.chars().next()).collect::<String>().to_uppercase(),
    }
}

#[allow(clippy::too_many_arguments)]
fn codex_actions(
    mut nav: ResMut<NavState>,
    mut st: ResMut<MenuState>,
    mut cx: ResMut<CodexState>,
    actions: Query<&CodexAction>,
    rows: Query<&ListRow>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
) {
    if st.screen != Screen::Codex || nav.blocked {
        return;
    }
    let n = cx.entries.len();
    let mut page = cx.page;
    if let Some(a) = nav.pressed.and_then(|e| actions.get(e).ok()) {
        match *a {
            CodexAction::Back => {
                st.screen = Screen::Title;
                return;
            }
            CodexAction::Tab(k) => {
                if let Some(i) = cx.entries.iter().position(|e| e.kind == k) {
                    if cx.kind() != k {
                        cx.list_scroll = 0.0;
                    }
                    page = i;
                }
            }
            CodexAction::Page(i) => page = i,
            CodexAction::Prev => page = (page + n - 1) % n,
            CodexAction::Next => page = (page + 1) % n,
        }
    } else if nav.back {
        st.screen = Screen::Title;
        return;
    }
    let pad = |b: GamepadButton| pads.iter().any(|p| p.just_pressed(b));
    if keys.just_pressed(KeyCode::PageDown) || keys.just_pressed(KeyCode::KeyE) || pad(GamepadButton::RightTrigger) {
        page = (page + 1) % n;
    }
    if keys.just_pressed(KeyCode::PageUp) || keys.just_pressed(KeyCode::KeyQ) || pad(GamepadButton::LeftTrigger) {
        page = (page + n - 1) % n;
    }
    // keyboard focus on a list row opens that page (the mouse opens by clicking)
    if nav.by_keys {
        if let Some(CodexAction::Page(i)) = nav.focus.and_then(|e| actions.get(e).ok()).copied() {
            if rows.get(nav.focus.unwrap_or(Entity::PLACEHOLDER)).is_ok() {
                page = i;
            }
        }
    }
    if page != cx.page {
        let old_kind = cx.kind();
        cx.page = page;
        if cx.kind() != old_kind {
            cx.list_scroll = 0.0;
        }
    }
}

/// Wheel scrolls the list; keyboard focus keeps its row in view.
fn list_scroll(
    mut cx: ResMut<CodexState>,
    st: Res<MenuState>,
    nav: Res<NavState>,
    mut wheel: EventReader<MouseWheel>,
    mut boxes: Query<(&mut ScrollPosition, &ComputedNode, Option<&Children>), With<ListBox>>,
    rows: Query<&ListRow>,
) {
    let dy: f32 = wheel
        .read()
        .map(|w| match w.unit {
            MouseScrollUnit::Line => w.y * ROW_H,
            MouseScrollUnit::Pixel => w.y,
        })
        .sum();
    if st.screen != Screen::Codex {
        return;
    }
    let Ok((mut sp, cn, children)) = boxes.single_mut() else { return };
    let n = children.map_or(0, |c| c.len()) as f32;
    let visible = cn.size().y * cn.inverse_scale_factor() - 20.0;
    let max = (n * ROW_H - visible).max(0.0);
    let mut off = cx.list_scroll;
    if dy != 0.0 && !nav.blocked {
        off -= dy;
    }
    if nav.by_keys {
        if let Some(r) = nav.focus.and_then(|e| rows.get(e).ok()) {
            let top = r.0 as f32 * ROW_H;
            if top < off {
                off = top;
            } else if top + ROW_H > off + visible {
                off = top + ROW_H - visible;
            }
        }
    }
    off = off.clamp(0.0, max);
    if (off - cx.list_scroll).abs() > 0.01 || (sp.offset_y - off).abs() > 0.01 {
        cx.list_scroll = off;
        sp.offset_y = off;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_a_bounded_model() {
        for e in entries() {
            let p = model_pieces(&e);
            assert!(p.len() >= 3 || matches!(p[..], [Piece { shape: PShape::Gun(..), .. }]), "{} has {} pieces", e.id, p.len());
            let (lo, hi) = bounds(&p);
            let size = hi - lo;
            assert!(size.is_finite() && size.max_element() > 0.05 && size.max_element() < 4.0, "{} size {size:?}", e.id);
            for x in &p {
                assert!(x.pos.is_finite() && x.rot.is_finite() && x.rgb.iter().all(|c| (0.0..=1.0).contains(c)), "{}", e.id);
            }
        }
    }

    #[test]
    fn characters_are_dressed_and_armed() {
        // agent of mission 1: a person-sized model with the wardrobe's jacket colour and a gun
        let o = wardrobe::outfit_for(Archetype::Agent, Sex::Male, 1, 1954, 10, true);
        let p = character_pieces(Archetype::Agent, Sex::Male, 1, true);
        let (lo, hi) = bounds(&p);
        assert!((1.6..2.3).contains(&(hi.y - lo.y)), "height {}", hi.y - lo.y);
        assert!(p.iter().any(|x| x.rgb == o.jacket_rgb), "jacket colour used");
        assert!(p.iter().any(|x| x.rgb == gear::METAL_RGB), "gun in hand");
        // agents and faction soldiers of the same mission look different
        let f = character_pieces(Archetype::Guard, Sex::Male, 1, false);
        assert_ne!(p, f);
    }

    #[test]
    fn weapons_differ_and_initials_read() {
        let a = weapon_pieces("p9");
        let b = weapon_pieces("am50");
        let la = bounds(&a).1 - bounds(&a).0;
        let lb = bounds(&b).1 - bounds(&b).0;
        assert!(lb.max_element() > la.max_element() * 3.0, "rifle longer than pistol");
        assert_eq!(initials("Hugo Valcourt"), "HV");
        assert_eq!(initials("GOLIATH"), "GO");
        assert_eq!(initials("9mm service pistol"), "9S");
        assert_eq!(initials("Silenced .22 spy pistol"), "S2");
        assert!(standin_image(CodexKind::Weapon, 3).data.as_ref().is_some_and(|d| d.len() == 480 * 300 * 4));
    }
}
