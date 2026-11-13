//! MOTION5 (wave 4, H1): what the over-the-shoulder camera actually SEES of the hands and the weapon.
//!
//! Jury V3 read "one-handed SMG" / "hands empty while sprinting" on frames where MOTION4's numbers said
//! two hands on the gun (`hg_gap_cm` 0): from behind-right the torso hides the support hand and short
//! guns. These are the closure numbers for that: a ray test from a camera point (character-local) to
//! the support palm / the weapon's sample points against BODY's hit capsules (the body volume
//! contract), with a margin for clothing.
use co_body::gear::GunSpec;
use co_body::{Joint, Pose, Proportions};
use co_core::{BodyPart, Capsule};
use glam::Vec3;

/// Nominal shoulder cameras, character-local (root between the feet, facing -Z, +X right):
/// the V3 build's shoulder rig (2.4 m, 0.67 m right, 1.3 m up) and a pulled-back framing (CAMERA4 H4:
/// player 45-55 % of the frame height -> ~3.6 m back). Crouched: 0.3 m lower.
pub const CAM_NEAR: Vec3 = Vec3::new(0.67, 1.30, 2.35);
pub const CAM_FAR: Vec3 = Vec3::new(0.70, 1.45, 3.60);
pub const CROUCH_DROP: f32 = 0.30;

/// Clothing / ink-outline margin around the hit capsules (the drawn body is a little fatter).
pub const CLOTH: f32 = 0.02;
/// Radius of a hand (fist around a grip) as drawn.
pub const HAND_R: f32 = 0.035;

/// Parts that can hide the support hand (everything but the left arm itself).
fn occludes_support(p: BodyPart) -> bool {
    use BodyPart::*;
    !matches!(p, UpperArmL | ElbowL | LowerArmL | HandL | FingersL)
}

/// Parts that can hide the weapon (the hands are ON it: they don't count as hiding it).
fn occludes_gun(p: BodyPart) -> bool {
    use BodyPart::*;
    !matches!(p, HandL | HandR | FingersL | FingersR)
}

fn caps(pose: &Pose, props: &Proportions) -> Vec<(BodyPart, Capsule)> {
    let mut all = Vec::with_capacity(BodyPart::COUNT);
    co_body::hitbox::hitboxes_into(pose, props, &mut all);
    all
}

/// Clearance (m) of the sight line `cam -> p` against the capsules accepted by `keep`, minus `r`
/// (> 0: the sphere of radius `r` at `p` is fully visible from `cam`; < 0: hidden by that much).
fn sight_clear(cam: Vec3, p: Vec3, r: f32, caps: &[(BodyPart, Capsule)], keep: impl Fn(BodyPart) -> bool) -> f32 {
    // Stop the sight line just short of the point (a capsule the point sits ON doesn't hide it).
    let to = p + (cam - p).normalize_or(Vec3::Y) * (r + 0.01);
    let mut best = f32::MAX;
    for (bp, c) in caps {
        if !keep(*bp) {
            continue;
        }
        let (a, b) = crate::fit::seg_seg(cam, to, c.a, c.b);
        best = best.min((a - b).length() - c.radius - CLOTH - r);
    }
    best
}

/// Sight-line clearance (m) from `cam` to the world point `p` (hands excluded: they hold the gun).
pub fn point_clear(pose: &Pose, props: &Proportions, cam: Vec3, p: Vec3) -> f32 {
    let c = caps(pose, props);
    sight_clear(cam, p, 0.0, &c, occludes_gun)
}

/// Left (support) palm point of the pose (GEAR's palm rule).
pub fn palm_l(pose: &Pose) -> Vec3 {
    let w = pose.get(Joint::WristL);
    w + (pose.get(Joint::FingerTipL) - w) * crate::locomotion::PALM_AT
}

/// Support-hand visibility from `cam` (m, > 0 = visible).
pub fn support_hand_clear(pose: &Pose, props: &Proportions, cam: Vec3) -> f32 {
    let c = caps(pose, props);
    sight_clear(cam, palm_l(pose), HAND_R, &c, occludes_support)
}

/// What the camera sees of the held weapon.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct View {
    /// Support palm sight-line clearance (m; > 0 visible).
    pub support: f32,
    /// Firing palm sight-line clearance (m; > 0 visible).
    pub firing: f32,
    /// Share (0..1) of the weapon model's sample points with a clear sight line.
    pub gun_vis: f32,
}

/// Visibility of both hands and of GEAR's model placed in the right palm (GEAR's rule).
pub fn view(pose: &Pose, props: &Proportions, spec: Option<&GunSpec>, cam: Vec3) -> View {
    let c = caps(pose, props);
    let wr = pose.get(Joint::WristR);
    let palm_r = wr + (pose.get(Joint::FingerTipR) - wr) * crate::locomotion::PALM_AT;
    let support = sight_clear(cam, palm_l(pose), HAND_R, &c, occludes_support);
    let firing = sight_clear(cam, palm_r, HAND_R, &c, |p| {
        use BodyPart::*;
        !matches!(p, UpperArmR | ElbowR | LowerArmR | HandR | FingersR)
    });
    let mut gun_vis = 0.0;
    if let Some(spec) = spec {
        let place = crate::fit::held_place(pose, spec);
        // Only capsules near the cone from the camera to the gun can hide it (cost: ~1/4 of the body).
        let centre = place.0 + place.1 * Vec3::new(0.0, 0.0, -spec.length * 0.5);
        let near: Vec<(BodyPart, Capsule)> = c
            .iter()
            .filter(|(bp, k)| {
                let (a, b) = crate::fit::seg_seg(cam, centre, k.a, k.b);
                occludes_gun(*bp) && (a - b).length() < k.radius + CLOTH + spec.length * 0.6 + 0.05
            })
            .copied()
            .collect();
        let (mut n, mut seen, mut k) = (0u32, 0u32, 0u32);
        crate::fit::gun_points_step(spec, place, 0.08, |q, _| {
            // every 2nd sample point (the 3 x 3 grid per station is dense for a visibility share)
            k += 1;
            if k % 2 == 1 {
                return;
            }
            n += 1;
            if sight_clear(cam, q, 0.0, &near, occludes_gun) > 0.0 {
                seen += 1;
            }
        });
        gun_vis = if n > 0 { seen as f32 / n as f32 } else { 0.0 };
    }
    View { support, firing, gun_vis }
}

/// Shoulder-pocket placement of a long gun's butt plate: (lateral offset of the plate from the
/// sternum line toward the firing shoulder, as a share of the shoulder half-width; height of the plate
/// below the shoulder joint, m). Pocket = 0.55-1.0 share and 0-10 cm below the shoulder; mid-chest
/// ~0-0.35. Measured in the CHEST frame (the bladed stance turns the chest, not the pocket).
pub fn butt_pocket(pose: &Pose, spec: &GunSpec) -> (f32, f32) {
    let place = crate::fit::held_place(pose, spec);
    let plate = place.0 + place.1 * Vec3::new(0.0, -0.03, 0.0);
    let (sl, sr) = (pose.get(Joint::ShoulderL), pose.get(Joint::ShoulderR));
    let mid = (sl + sr) * 0.5;
    let half = ((sr - sl) * 0.5).length().max(1e-3);
    let rc = (sr - sl).normalize_or(Vec3::X);
    ((plate - mid).dot(rc) / half, sr.y - plate.y)
}

/// Eye relative to the bore line through the firing palm (m): + x = eye right of the bore, + y = above.
pub fn eye_over_bore(pose: &Pose, eye: Vec3) -> (f32, f32) {
    let w = pose.get(Joint::WristR);
    let d = (pose.get(Joint::FingerTipR) - w).normalize_or(Vec3::NEG_Z);
    let palm = w + (pose.get(Joint::FingerTipR) - w) * crate::locomotion::PALM_AT;
    let v = eye - palm;
    let vp = v - d * v.dot(d);
    let gr = d.cross(Vec3::Y).normalize_or(Vec3::X);
    let gu = gr.cross(d);
    (vp.dot(gr), vp.dot(gu))
}
