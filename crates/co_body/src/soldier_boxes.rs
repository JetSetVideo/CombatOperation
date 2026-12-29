//! Hit boxes of the three soldiers, laid into the ring table of `bodies.rs`. Every capsule is fixed to the same bone as the
//! drawn piece around it, so boxes and drawing cannot drift apart in any pose.
use crate::bodies::{arm_at, bind_pose, bones, row_at, shapes, props_of, Bone, BODIES, HERO_MAN};
use crate::{BodyDims, Joint, Pose, Proportions};
use co_core::{BodyPart, Capsule};
use co_mesh::body::{BodyShape, Row};
use glam::Vec3;
use std::sync::OnceLock;

/// One capsule in the frame of a bone, metres at the height of the table.
#[derive(Clone, Copy, Debug)]
struct Fixed {
    part: BodyPart,
    bone: Bone,
    a: Vec3,
    b: Vec3,
    r: f32,
}

/// Shares that place the capsules in the table. The same for all six bodies; found by `tests/drawn_boxes.rs::tune`.
/// Torso rows: height (0 = pelvis, 1 = neck), radius / half depth, half width kept. Limbs: radius / table radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit(pub [f32; 60]);

impl Fit {
    /// LEAN, STOCKY, BIG; a woman takes the shares of her build; then the agent, man and woman. Tuned on the one-piece skin, 34 poses each (`tests/motion_poses.txt`).
    pub const BEST: [Fit; 5] = [
        Fit([
        0.799, 1.074, 0.997, // chest
        0.455, 0.99, 1.015, // abdomen
        0.82, 1.031, 0.975, // upper back
        0.564, 1.094, 0.991, // middle back
        0.258, 0.989, 1.014, // lower back
        0.089, 0.918, 1.044, // hips
        -0.068, 0.999, 0.994, // buttocks
        0.855, 1.021, 0.953, 0.94, // shoulder, upper arm, elbow, forearm
        1.008, 0.974, 0.919, // thigh front, thigh back, knee
        0.921, 0.98, 0.95, // shin front, shin back, ankle
        1.057, 0.664, // foot, toes
        0.5, // shoulder drop / radius
        -0.002, 0.92, // forearm from, to (share of the bone)
        0.074, 0.589, 0.197, 0.854, // thigh front from, to, thigh back from, to
        0.11, 0.807, -0.026, 0.517, // shin front from, to, shin back from, to
        0.022, // ankle ball above the joint
        0.649, 0.625, // ball of the foot, start of the toe cap (share of the toe length)
        0.089, 0.01, 0.14, -0.006, 0.084, // head: low end up, forward, high end up, forward, radius (head frame, 1.8 m man)
        0.196, 0.234, 0.039, 0.132, 0.088, 0.178, 0.302, // the seven trunk rows: pushed out of the cloth by this share of the depth
            0.75, // boot and toes: height of the axis over the sole, in radii
        ]),
        Fit([
        0.81, 1.082, 0.995, // chest
        0.384, 0.945, 1.047, // abdomen
        0.82, 0.994, 0.99, // upper back
        0.607, 1.032, 1.006, // middle back
        0.315, 0.928, 1.034, // lower back
        0.069, 0.977, 0.999, // hips
        -0.016, 0.942, 1.002, // buttocks
        0.645, 1.007, 0.981, 0.941, // shoulder, upper arm, elbow, forearm
        1.04, 1.0, 0.925, // thigh front, thigh back, knee
        0.913, 0.996, 1.021, // shin front, shin back, ankle
        0.95, 0.38, // foot, toes
        0.544, // shoulder drop / radius
        0.033, 0.861, // forearm from, to (share of the bone)
        0.206, 0.481, 0.298, 0.92, // thigh front from, to, thigh back from, to
        0.082, 0.738, 0.025, 0.445, // shin front from, to, shin back from, to
        0.024, // ankle ball above the joint
        0.764, 0.65, // ball of the foot, start of the toe cap (share of the toe length)
        0.104, 0.008, 0.139, -0.009, 0.084, // head: low end up, forward, high end up, forward, radius (head frame, 1.8 m man)
        0.161, 0.047, 0.024, 0.082, 0.027, -0.01, 0.186, // the seven trunk rows: pushed out of the cloth by this share of the depth
            0.73, // boot and toes: height of the axis over the sole, in radii
        ]),
        Fit([
        0.713, 0.996, 0.979, // chest
        0.429, 0.873, 1.013, // abdomen
        0.9, 0.849, 0.825, // upper back
        0.66, 1.066, 1.009, // middle back
        0.311, 0.942, 1.0, // lower back
        0.058, 0.957, 1.003, // hips
        -0.069, 1.034, 0.97, // buttocks
        0.649, 1.0, 0.868, 0.979, // shoulder, upper arm, elbow, forearm
        1.001, 0.95, 0.983, // thigh front, thigh back, knee
        0.926, 1.0, 0.978, // shin front, shin back, ankle
        0.929, 0.215, // foot, toes
        0.474, // shoulder drop / radius
        0.031, 0.82, // forearm from, to (share of the bone)
        0.264, 0.577, 0.3, 0.811, // thigh front from, to, thigh back from, to
        0.096, 0.734, 0.047, 0.48, // shin front from, to, shin back from, to
        0.045, // ankle ball above the joint
        0.804, 0.7, // ball of the foot, start of the toe cap (share of the toe length)
        0.062, -0.001, 0.139, -0.008, 0.084, // head: low end up, forward, high end up, forward, radius (head frame, 1.8 m man)
        0.095, 0.055, 0.023, 0.202, 0.055, 0.226, 0.205, // the seven trunk rows: pushed out of the cloth by this share of the depth
            0.8, // boot and toes: height of the axis over the sole, in radii
        ]),
        // The agent as a man. Order of the shares as in LEAN.
        Fit([
            0.733, 1.035, 1.006, 0.422, 0.896, 1.024, 0.89, 0.849, 0.815, 0.66, 1.086, 0.986, 0.304, 0.948, 1.031,
            0.059, 0.965, 1.006, -0.089, 1.011, 0.983, 0.612, 0.983, 0.868, 0.979, 1.001, 0.963, 0.966, 0.926, 1.003,
            1.007, 0.972, 0.195, 0.427, 0.008, 0.859, 0.224, 0.607, 0.244, 0.821, 0.132, 0.734, 0.074, 0.47, 0.044,
            0.784, 0.7, 0.071, 0.01, 0.14, -0.007, 0.084, 0.116, 0.018, 0.003, 0.192, 0.052, 0.179, 0.254, 0.804,
        ]),
        // The agent as a woman.
        Fit([
            0.733, 1.059, 0.999, 0.416, 0.913, 1.013, 0.91, 0.849, 0.792, 0.69, 1.069, 0.989, 0.318, 0.968, 1.01,
            0.048, 1.0, 0.986, -0.086, 0.932, 0.987, 0.652, 0.983, 0.868, 1.019, 1.004, 0.956, 0.993, 0.916, 1.02,
            0.991, 1.012, 0.195, 0.486, 0.017, 0.873, 0.234, 0.58, 0.207, 0.827, 0.115, 0.774, 0.134, 0.49, 0.04,
            0.78, 0.7, 0.078, 0.004, 0.14, -0.008, 0.084, 0.125, 0.032, 0.014, 0.212, 0.052, 0.186, 0.16, 0.784,
        ]),
    ];

    /// Which of [`Fit::BEST`] belongs to `shapes()[i]`.
    pub fn slot(i: usize) -> usize {
        if i < HERO_MAN { i % 3 } else { 3 + i - HERO_MAN }
    }
}

fn mean(r: &Row) -> f32 {
    (2.0 * r.1 + r.2 + r.3) / 4.0
}

/// The skull and the jaw it was drawn with (`face::SKULL`), in the frame of the head.
fn head(pose: &Pose, p: &Proportions, f: &[f32; 60]) -> Capsule {
    let (o, q, k) = (pose.get(Joint::Head), crate::face::head_rot(pose), p.height / 1.8 * p.head_scale);
    let at = |up: f32, fwd: f32| o + q * (Vec3::new(0.0, up, -fwd) * k);
    Capsule::new(at(f[47], f[48]), at(f[49], f[50]), f[51] * k)
}

/// Everything but head, neck and hands, which follow their own joints.
fn lay(i: usize, fit: &Fit) -> Vec<Fixed> {
    use BodyPart as B;
    let (s, p, f): (&BodyShape, _, _) = (&shapes()[i], props_of(i), &fit.0);
    let (bind, d) = (bind_pose(&p), BodyDims::from(&p));
    let frames = bones(&bind);
    let mut out: Vec<Fixed> = Vec::with_capacity(BodyPart::COUNT);
    let mut put = |part: B, bone: Bone, a: Vec3, b: Vec3, r: f32| {
        let (o, q) = frames[bone as usize];
        out.push(Fixed { part, bone, a: q.inverse() * (a - o), b: q.inverse() * (b - o), r });
    };
    let y_of = |t: f32| d.pelvis_y + (d.neck_y - d.pelvis_y) * t;
    let bone_of = |t: f32| if t < 0.22 { Bone::Pelvis } else if t < 0.48 { Bone::Belly } else if t < 0.74 { Bone::Ribs } else { Bone::Chest };
    // Across the trunk, touching its front or its back.
    let mut torso = |part: B, k: usize, front: bool| {
        let (t, kr, kw) = (f[k], f[k + 1], f[k + 2]);
        let c = row_at(&s.torso, y_of(t));
        let r = (c.2 + c.3) * 0.5 * kr;
        let proud = (c.2 + c.3) * 0.5 * f[52 + k / 3];
        let z = if front { -(c.2 - r + proud) } else { c.3 - r + proud };
        let x = (c.1 * kw - r).max(0.01);
        put(part, bone_of(t), Vec3::new(-x, c.0, z), Vec3::new(x, c.0, z), r);
    };
    torso(B::Chest, 0, true);
    torso(B::Abdomen, 3, true);
    torso(B::UpperBack, 6, false);
    torso(B::MiddleBack, 9, false);
    torso(B::LowerBack, 12, false);
    torso(B::Hips, 15, true);
    torso(B::Buttocks, 18, false);
    // Heart: inside the chest capsule, on his left (-X), a little forward.
    let c = row_at(&s.torso, y_of(0.74));
    let h = Vec3::new(-0.035 * p.height / 1.8, c.0, -(c.2 * 0.35));
    put(B::Heart, Bone::Chest, h, h, 0.042 * p.height / 1.8);
    let g = row_at(&s.torso, y_of(-0.17));
    let r = 0.05 * p.height / 1.8;
    put(B::Groin, Bone::Pelvis, Vec3::new(0.0, g.0 + 0.02, -(g.2 - r)), Vec3::new(0.0, g.0 - 0.02, -(g.2 - r)), r);
    for right in [false, true] {
        use Joint as J;
        let side = if right { 1.0 } else { -1.0 };
        let pick = |l: J, r: J| bind.get(if right { r } else { l });
        let part = |l: B, r: B| if right { r } else { l };
        let bone = |l: Bone, r: Bone| if right { r } else { l };
        let (sh, el, wr) = (pick(J::ShoulderL, J::ShoulderR), pick(J::ElbowL, J::ElbowR), pick(J::WristL, J::WristR));
        let (ua, fa) = (bone(Bone::UpperArmL, Bone::UpperArmR), bone(Bone::ForearmL, Bone::ForearmR));
        let r = arm_at(s, 0.1) * f[21];
        let drop = Vec3::NEG_Y * (r * f[33]);
        put(part(B::ShoulderL, B::ShoulderR), Bone::Chest, sh - Vec3::X * side * 0.06 + drop, sh + drop, r);
        put(part(B::UpperArmL, B::UpperArmR), ua, sh.lerp(el, 0.2), sh.lerp(el, 0.85), arm_at(s, 0.5) * f[22]);
        put(part(B::ElbowL, B::ElbowR), fa, el, el, arm_at(s, 1.0) * f[23]);
        put(part(B::LowerArmL, B::LowerArmR), fa, el.lerp(wr, f[34]), el.lerp(wr, f[35]), arm_at(s, 1.45) * f[24]);

        let (hp, kn, an) = (pick(J::HipL, J::HipR), pick(J::KneeL, J::KneeR), pick(J::AnkleL, J::AnkleR));
        let (th, sn, ft) = (bone(Bone::ThighL, Bone::ThighR), bone(Bone::ShinL, Bone::ShinR), bone(Bone::FootL, Bone::FootR));
        // A leg capsule touches the front or the back of the table at both ends.
        let along = |a: Vec3, b: Vec3, t: f32| {
            let c = a.lerp(b, t);
            let out = s.leg_out * 0.01 * (1.0 - ((hp.y - c.y) / (hp.y - an.y)).clamp(0.0, 1.0) / 0.52).max(0.0);
            c + Vec3::X * side * out
        };
        let mut limb = |part: B, bone: Bone, a: Vec3, b: Vec3, t0: f32, t1: f32, kr: f32, front: bool| {
            let (p0, p1) = (along(a, b, t0), along(a, b, t1));
            let (c0, c1) = (row_at(&s.leg, p0.y), row_at(&s.leg, p1.y));
            let r = (c0.1 + c1.1) * 0.5 * kr;
            let z = |c: Row| if front { -(c.2 - r) } else { c.3 - r };
            put(part, bone, p0 + Vec3::Z * z(c0), p1 + Vec3::Z * z(c1), r);
        };
        limb(part(B::UpperLegFrontL, B::UpperLegFrontR), th, hp, kn, f[36], f[37], f[25], true);
        limb(part(B::UpperLegBackL, B::UpperLegBackR), th, hp, kn, f[38], f[39], f[26], false);
        limb(part(B::LowerLegFrontL, B::LowerLegFrontR), sn, kn, an, f[40], f[41], f[28], true);
        limb(part(B::LowerLegBackL, B::LowerLegBackR), sn, kn, an, f[42], f[43], f[29], false);
        put(part(B::KneeL, B::KneeR), sn, kn, kn, mean(&row_at(&s.leg, kn.y)) * f[27]);
        put(part(B::AnkleL, B::AnkleR), sn, an + Vec3::Y * f[44], an + Vec3::Y * f[44], mean(&s.leg[9]) * 0.01 * f[30]);
        // The boot: from the heel to the ball, then the toe cap, both resting on the sole.
        let (sole, toe) = (s.leg[12], s.leg[12].2 * 0.01);
        let (rf, rt) = (sole.1 * 0.01 * f[31], sole.1 * 0.01 * f[32]);
        // A capsule is round, a sole is not: it sinks a little into the floor to reach the corners.
        let at = |z: f32, r: f32| Vec3::new(an.x, r * f[59], z);
        put(part(B::FootL, B::FootR), ft, at(sole.3 * 0.01 - rf, rf), at(-toe * f[45], rf), rf);
        put(part(B::ToesL, B::ToesR), ft, at(-toe * f[46], rt), at(-(toe - rt), rt), rt);
    }
    out
}

/// Capsules of soldier `i` (see `bodies::index_of`) in the space of the pose. Fills the slots of `out` by part.
fn place(list: &[Fixed], pose: &Pose, k: f32, out: &mut [(BodyPart, Capsule)]) {
    let frames = bones(pose);
    for c in list {
        let (o, q) = frames[c.bone as usize];
        out[c.part.index()].1 = Capsule::new(o + q * (c.a * k), o + q * (c.b * k), c.r * k);
    }
}

/// The boxes of soldier `i` at scale `k` over the general ones in `out`.
pub(crate) fn fill(i: usize, k: f32, pose: &Pose, p: &Proportions, out: &mut [(BodyPart, Capsule)]) {
    let c = &shapes()[i].torso[15];
    out[BodyPart::Neck.index()].1.radius = (c.1 + c.2) * 0.005 * k;
    out[BodyPart::Head.index()].1 = head(pose, p, &Fit::BEST[Fit::slot(i)].0);
    place(best(i), pose, k, out);
}

fn best(i: usize) -> &'static [Fixed] {
    static L: OnceLock<Vec<Vec<Fixed>>> = OnceLock::new();
    &L.get_or_init(|| (0..BODIES).map(|i| lay(i, &Fit::BEST[Fit::slot(i)])).collect())[i]
}

/// Hit boxes with other shares than [`Fit::BEST`]: for tuning and for proving that the comparison can fail.
pub fn hitboxes_with(pose: &Pose, p: &Proportions, fit: &Fit) -> Vec<(BodyPart, Capsule)> {
    let mut v = crate::hitboxes(pose, p);
    if let Some((i, k)) = crate::bodies::index_of(p) {
        v[BodyPart::Head.index()].1 = head(pose, p, &fit.0);
        place(&lay(i, fit), pose, k, &mut v);
    }
    v
}
