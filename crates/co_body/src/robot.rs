//! GOLIATH, the mission-11 war robot (wave 5, CHAR5, item D7). Pure model + damage rules, no Bevy:
//! the client (`co_game/src/plugins/robot.rs`) spawns one mesh entity per (bone, part, material) group,
//! FRONT's codex (R2) can draw a turning preview from `robot_pose` + `robot_pieces` alone.
//!
//! Space: robot-local, metres, origin on the ground between the feet, facing -Z, +Y up, +X = robot's right
//! (the same convention as `co_body::Pose`; the robot pose reuses `Joint` slots).
//!
//! Silhouette (comic, ink-friendly): 3.2 m tall, broad chest housing with a glowing reactor core behind an
//! ivory chest plate with a hazard stripe, a small helmeted head with a red visor slit, big pauldrons,
//! a rotary gun on the right forearm and a launcher pod on the left, armoured thighs, piston shins, flat feet.
//! Plates (`RobotPart::is_plate`) fall off at 0 hp and expose the part beneath; arms and legs come off at the
//! shoulder / hip; with a leg gone it crawls on its arms (`robot_pose` with `legs` = false).
use crate::{Joint, Pose};
use co_core::{BodyPart, Capsule, RobotPart};
use glam::{Mat3, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Standing height to the top of the head plate, metres.
pub const ROBOT_HEIGHT: f32 = 3.2;

/// Rigid segments the pieces ride on (one frame per bone, from `bone_frame`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RobotBone {
    /// Pelvis -> Chest.
    Torso,
    /// Neck -> HeadTop.
    Head,
    UpperArmL,
    UpperArmR,
    /// Elbow -> FingerTip (weapon muzzle).
    ForearmL,
    ForearmR,
    ThighL,
    ThighR,
    ShinL,
    ShinR,
    /// Ankle -> ToeTip.
    FootL,
    FootR,
}

impl RobotBone {
    pub const ALL: [RobotBone; 12] = {
        use RobotBone::*;
        [Torso, Head, UpperArmL, UpperArmR, ForearmL, ForearmR, ThighL, ThighR, ShinL, ShinR, FootL, FootR]
    };
    /// Joint pair (from, to): the bone's +Y runs from -> to.
    pub fn joints(self) -> (Joint, Joint) {
        use RobotBone::*;
        match self {
            Torso => (Joint::Pelvis, Joint::Chest),
            Head => (Joint::Neck, Joint::HeadTop),
            UpperArmL => (Joint::ShoulderL, Joint::ElbowL),
            UpperArmR => (Joint::ShoulderR, Joint::ElbowR),
            ForearmL => (Joint::ElbowL, Joint::FingerTipL),
            ForearmR => (Joint::ElbowR, Joint::FingerTipR),
            ThighL => (Joint::HipL, Joint::KneeL),
            ThighR => (Joint::HipR, Joint::KneeR),
            ShinL => (Joint::KneeL, Joint::AnkleL),
            ShinR => (Joint::KneeR, Joint::AnkleR),
            FootL => (Joint::AnkleL, Joint::ToeTipL),
            FootR => (Joint::AnkleR, Joint::ToeTipR),
        }
    }
    /// The structural part the bone belongs to (a severed limb hides all its bones).
    pub fn limb(self) -> Option<RobotPart> {
        use RobotBone::*;
        match self {
            UpperArmL | ForearmL => Some(RobotPart::ArmL),
            UpperArmR | ForearmR => Some(RobotPart::ArmR),
            ThighL | ShinL | FootL => Some(RobotPart::LegL),
            ThighR | ShinR | FootR => Some(RobotPart::LegR),
            _ => None,
        }
    }
    pub fn index(self) -> usize {
        RobotBone::ALL.iter().position(|&b| b == self).unwrap_or(0)
    }
}

/// Flat colour groups (RENDER cel-shades lit ones; `Core`/`Visor` are drawn unlit = self-lit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RobotMat {
    /// Dark gunmetal frame, pistons, joints.
    Frame,
    /// Ivory armour plates (Terminus livery).
    Plate,
    /// Hazard orange stripes, knee caps, muzzle crowns.
    Accent,
    /// Black rubber / cables / vents (ink-like dark mass for the silhouette).
    Dark,
    /// Reactor core glow (unlit orange).
    Core,
    /// Visor slit (unlit red).
    Visor,
}

impl RobotMat {
    pub const ALL: [RobotMat; 6] = [RobotMat::Frame, RobotMat::Plate, RobotMat::Accent, RobotMat::Dark, RobotMat::Core, RobotMat::Visor];
    /// sRGB base colour.
    pub fn rgb(self) -> [f32; 3] {
        match self {
            RobotMat::Frame => [0.20, 0.22, 0.26],
            RobotMat::Plate => [0.86, 0.82, 0.70],
            RobotMat::Accent => [0.95, 0.46, 0.08],
            RobotMat::Dark => [0.06, 0.06, 0.07],
            RobotMat::Core => [1.0, 0.62, 0.18],
            RobotMat::Visor => [1.0, 0.12, 0.08],
        }
    }
    pub fn unlit(self) -> bool {
        matches!(self, RobotMat::Core | RobotMat::Visor)
    }
}

/// Shapes, same convention as `gear::Shape`: Box = unit cube scaled by `size`; Cyl along local Z with
/// diameters `size.x/size.y` and length `size.z`; Ball = ellipsoid with diameters `size`.
pub use crate::gear::Shape;

/// One piece of armour / frame in its bone's local frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RobotPiece {
    /// Owner part: hidden when that plate falls off / that limb is severed.
    pub part: RobotPart,
    pub bone: RobotBone,
    pub mat: RobotMat,
    pub shape: Shape,
    pub center: Vec3,
    pub size: Vec3,
    pub rot: Quat,
}

/// Bone frame: origin at the `from` joint, +Y toward `to`, +X as close to the robot's right (`right`) as possible,
/// +Z = X x Y (backward for a vertical bone). Returns (origin, rotation, length).
pub fn bone_frame(pose: &Pose, bone: RobotBone, right: Vec3) -> (Vec3, Quat, f32) {
    let (a, b) = bone.joints();
    let (pa, pb) = (pose.get(a), pose.get(b));
    let d = pb - pa;
    let len = d.length();
    let y = if len > 1e-5 { d / len } else { Vec3::Y };
    let mut x = right - y * right.dot(y);
    if x.length_squared() < 1e-6 {
        x = Vec3::Z.cross(y);
        if x.length_squared() < 1e-6 {
            x = Vec3::X;
        }
    }
    let x = x.normalize();
    let z = x.cross(y);
    (pa, Quat::from_mat3(&Mat3::from_cols(x, y, z)).normalize(), len)
}

/// Inputs of the procedural pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RobotPoseIn {
    /// Gait phase, radians (advance by `speed * 2.2` rad/s while walking).
    pub phase: f32,
    /// 0 = standing .. 1 = full stomp.
    pub speed01: f32,
    /// Weapon-arm aim pitch, radians (+ = up).
    pub aim_pitch: f32,
    /// Attached limbs: [ArmL, ArmR] and [LegL, LegR].
    pub arms: [bool; 2],
    pub legs: [bool; 2],
    /// Core destroyed: slumped wreck.
    pub dead: bool,
    /// Seconds since death (slump blend).
    pub dead_t: f32,
}

impl Default for RobotPoseIn {
    fn default() -> Self {
        Self { phase: 0.0, speed01: 0.0, aim_pitch: 0.0, arms: [true; 2], legs: [true; 2], dead: false, dead_t: 0.0 }
    }
}

impl RobotPoseIn {
    /// From a part-attached table (`RobotState::attached` order = `RobotPart::ALL`).
    pub fn with_attached(mut self, attached: &[bool; RobotPart::COUNT]) -> Self {
        self.arms = [attached[RobotPart::ArmL.index()], attached[RobotPart::ArmR.index()]];
        self.legs = [attached[RobotPart::LegL.index()], attached[RobotPart::LegR.index()]];
        self.dead = !attached[RobotPart::Core.index()];
        self
    }
    /// Crawling = a leg is gone (and the core still works).
    pub fn crawling(&self) -> bool {
        !self.dead && !(self.legs[0] && self.legs[1])
    }
}

// Dimensions (metres).
const PELVIS_Y: f32 = 1.55;
const HIP_HALF: f32 = 0.36;
const THIGH: f32 = 0.78;
const SHIN: f32 = 0.70;
const ANKLE_Y: f32 = 0.14;
const FOOT_LEN: f32 = 0.62;
const TORSO: f32 = 0.78;
const SHOULDER_HALF: f32 = 0.80;
const SHOULDER_UP: f32 = 0.22;
const UPPER_ARM: f32 = 0.66;
const FOREARM: f32 = 1.05;
const NECK_UP: f32 = 0.42;
const HEAD_LEN: f32 = 0.48;

/// Two-segment chain: mid joint bent toward `pole`.
fn chain(root: Vec3, target: Vec3, l1: f32, l2: f32, pole: Vec3) -> (Vec3, Vec3) {
    crate::two_bone_ik(root, target, l1, l2, pole)
}

/// Procedural GOLIATH pose (robot-local). Walk = heavy stomp with a hip sway; crawl (a leg gone) = chest low and
/// forward, the arms pulling hand over hand, the remaining leg pushing; dead = slumped on its knees / side.
pub fn robot_pose(inp: &RobotPoseIn) -> Pose {
    let mut p = Pose::default();
    let ph = inp.phase;
    let sp = inp.speed01.clamp(0.0, 1.0);
    // Posture follows the legs even once dead (a legless wreck slumps where it crawled).
    let crawl = !(inp.legs[0] && inp.legs[1]);
    let dead_k = if inp.dead { (inp.dead_t / 0.9).clamp(0.0, 1.0) } else { 0.0 };

    // --- torso placement
    let (pelvis, chest, lean_fwd) = if crawl {
        // Belly low, chest ahead and down; a slow surge with the arm pull.
        let surge = (ph).sin() * 0.08;
        let pelvis = Vec3::new(0.0, 0.62 + 0.04 * (ph * 2.0).sin().abs(), 0.55);
        let chest = pelvis + Vec3::new(0.0, 0.32, -TORSO * 0.92 + surge);
        (pelvis, chest, 1.15f32)
    } else {
        let bob = sp * 0.07 * (ph * 2.0).cos();
        let sway = sp * 0.06 * ph.sin();
        let pelvis = Vec3::new(sway, PELVIS_Y - 0.08 * sp + bob, 0.0);
        let lean = 0.06 + 0.12 * sp;
        let chest = pelvis + Vec3::new(sway * 0.4, TORSO * lean.cos(), -TORSO * lean.sin());
        (pelvis, chest, lean)
    };
    // Slump on death: pelvis to the ground on the knees, chest falls forward.
    let pelvis = pelvis.lerp(Vec3::new(0.0, if crawl { 0.42 } else { 0.78 }, pelvis.z + 0.1), dead_k);
    let chest = chest.lerp(pelvis + Vec3::new(0.25, 0.45, -0.55), dead_k);
    let up = (chest - pelvis).normalize_or(Vec3::Y);
    let fwd = Vec3::new(0.0, 0.0, -1.0);
    let right = Vec3::X;
    p.set(Joint::Pelvis, pelvis);
    p.set(Joint::SpineLower, pelvis.lerp(chest, 0.33));
    p.set(Joint::SpineMid, pelvis.lerp(chest, 0.66));
    p.set(Joint::Chest, chest);
    let neck = chest + up * NECK_UP * 0.55 + fwd * 0.06 * (1.0 - lean_fwd.min(1.0) * 0.5);
    let head_dir = if crawl { (up + fwd * 0.9 + Vec3::Y * 0.6).normalize() } else { (up + fwd * 0.08).normalize() };
    let head_dir = head_dir.lerp(Vec3::new(0.2, 0.3, -1.0).normalize(), dead_k).normalize();
    p.set(Joint::Neck, neck);
    p.set(Joint::Head, neck + head_dir * 0.12);
    p.set(Joint::HeadTop, neck + head_dir * HEAD_LEN);

    // --- shoulders
    let sh_c = chest + up * SHOULDER_UP;
    let sh_l = sh_c - right * SHOULDER_HALF;
    let sh_r = sh_c + right * SHOULDER_HALF;
    p.set(Joint::ClavicleL, sh_c - right * 0.3);
    p.set(Joint::ClavicleR, sh_c + right * 0.3);
    p.set(Joint::ShoulderL, sh_l);
    p.set(Joint::ShoulderR, sh_r);

    // --- arms
    for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let sh = if i == 0 { sh_l } else { sh_r };
        let (elbow, tip) = if !inp.arms[i] {
            // Severed: joints collapse onto the shoulder (pieces hidden; hit boxes dropped).
            (sh, sh)
        } else if crawl {
            // Hand over hand: each arm reaches ahead and pulls back, half a cycle apart; weapon = the "hand".
            let c = ph + if i == 0 { 0.0 } else { PI };
            let reach = 0.5 + 0.5 * c.sin();
            let hand = Vec3::new(side * (SHOULDER_HALF + 0.1), 0.05, sh.z - 0.55 - 0.75 * reach);
            let lift = (c.cos().max(0.0)) * 0.25;
            let hand = hand + Vec3::Y * lift;
            let (e, _) = chain(sh, hand, UPPER_ARM, FOREARM, Vec3::new(side, 0.6, 0.6));
            (e, hand)
        } else {
            // Weapons forward at chest height, elbow out and down; aim pitch tilts the forearm.
            let swing = sp * 0.06 * (ph + if i == 0 { 0.0 } else { PI }).sin();
            let elbow = sh + Vec3::new(side * 0.08, -UPPER_ARM * 0.92, 0.18 + swing);
            let ap = inp.aim_pitch.clamp(-0.6, 0.6);
            let dir = Vec3::new(-side * 0.04, ap.sin(), -ap.cos()).normalize();
            (elbow, elbow + dir * FOREARM)
        };
        // Dead: arms drop to the ground beside the body.
        let elbow = elbow.lerp(sh + Vec3::new(side * 0.35, -0.55, 0.1), dead_k);
        let tip = tip.lerp(Vec3::new(sh.x + side * 0.6, 0.15, sh.z - 0.6), dead_k);
        let (je, jw, jt) = if i == 0 { (Joint::ElbowL, Joint::WristL, Joint::FingerTipL) } else { (Joint::ElbowR, Joint::WristR, Joint::FingerTipR) };
        p.set(je, elbow);
        p.set(jw, elbow.lerp(tip, 0.35));
        p.set(jt, tip);
    }

    // --- legs
    for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let hip = pelvis + right * side * HIP_HALF - up * 0.12;
        let (knee, ankle, toe) = if !inp.legs[i] {
            (hip, hip, hip)
        } else if crawl {
            // Remaining leg kneels and pushes behind the body.
            let c = ph + PI * 0.5;
            let push = 0.5 + 0.5 * c.sin();
            let knee = Vec3::new(hip.x + side * 0.1, 0.18, hip.z + 0.15 + 0.15 * push);
            let ankle = knee + Vec3::new(0.0, 0.08, SHIN * 0.95);
            let toe = ankle + Vec3::new(0.0, -0.08, 0.25);
            (knee, ankle, toe)
        } else {
            // Stomp cycle: stance foot planted (slides back), swing foot lifts high and forward.
            let c = ph + if i == 0 { 0.0 } else { PI };
            let stride = 0.55 * sp;
            let fz = -stride * c.cos();
            let lift = if c.sin() > 0.0 { 0.32 * sp * c.sin() } else { 0.0 };
            let ankle_t = Vec3::new(hip.x * 0.95 + side * 0.04, ANKLE_Y + lift, fz);
            let (k, a) = chain(hip, ankle_t, THIGH, SHIN, Vec3::new(0.0, 0.0, -1.0));
            let toe = a + Vec3::new(0.0, -0.03 + lift * 0.3, -FOOT_LEN * 0.7);
            (k, a, toe)
        };
        let knee = knee.lerp(Vec3::new(hip.x + side * 0.1, 0.2, hip.z - 0.35), dead_k);
        let ankle = ankle.lerp(knee + Vec3::new(0.0, 0.05, SHIN * 0.95), dead_k);
        let toe = toe.lerp(ankle + Vec3::new(0.0, -0.05, 0.3), dead_k);
        let (jh, jk, ja, jheel, jb, jt) = if i == 0 {
            (Joint::HipL, Joint::KneeL, Joint::AnkleL, Joint::HeelL, Joint::BallL, Joint::ToeTipL)
        } else {
            (Joint::HipR, Joint::KneeR, Joint::AnkleR, Joint::HeelR, Joint::BallR, Joint::ToeTipR)
        };
        p.set(jh, hip);
        p.set(jk, knee);
        p.set(ja, ankle);
        p.set(jheel, ankle + Vec3::new(0.0, -0.08, 0.12));
        p.set(jb, ankle.lerp(toe, 0.7));
        p.set(jt, toe);
    }
    p
}

struct PB {
    v: Vec<RobotPiece>,
}

impl PB {
    fn add(&mut self, part: RobotPart, bone: RobotBone, mat: RobotMat, shape: Shape, center: Vec3, size: Vec3, rot: Quat) {
        self.v.push(RobotPiece { part, bone, mat, shape, center, size, rot });
    }
    fn bx(&mut self, part: RobotPart, bone: RobotBone, mat: RobotMat, c: [f32; 3], s: [f32; 3]) {
        self.add(part, bone, mat, Shape::Box, Vec3::from(c), Vec3::from(s), Quat::IDENTITY);
    }
    /// Cylinder along the bone (+Y).
    fn cyl_y(&mut self, part: RobotPart, bone: RobotBone, mat: RobotMat, c: [f32; 3], d: f32, len: f32) {
        self.add(part, bone, mat, Shape::Cyl, Vec3::from(c), Vec3::new(d, d, len), Quat::from_rotation_x(FRAC_PI_2));
    }
    fn ball(&mut self, part: RobotPart, bone: RobotBone, mat: RobotMat, c: [f32; 3], d: [f32; 3]) {
        self.add(part, bone, mat, Shape::Ball, Vec3::from(c), Vec3::from(d), Quat::IDENTITY);
    }
}

/// Every piece of GOLIATH in bone-local space (static: build once, place per frame with `bone_frame`).
/// Bone-local axes: +Y along the bone, +X robot-right, +Z = back for vertical bones / up for the foot.
pub fn robot_pieces() -> Vec<RobotPiece> {
    use RobotBone as B;
    use RobotMat as M;
    use RobotPart as P;
    let mut b = PB { v: Vec::with_capacity(96) };
    // ---------------- pelvis + torso (bone Torso: y 0 = pelvis, y TORSO = chest joint)
    b.bx(P::Pelvis, B::Torso, M::Frame, [0.0, 0.0, 0.02], [0.86, 0.34, 0.58]);
    b.bx(P::Pelvis, B::Torso, M::Dark, [0.0, -0.2, 0.0], [0.5, 0.12, 0.42]); // crotch block
    b.bx(P::Pelvis, B::Torso, M::Accent, [0.0, 0.05, -0.3], [0.5, 0.1, 0.04]); // belt stripe
    b.bx(P::Torso, B::Torso, M::Dark, [0.0, 0.38, 0.05], [0.56, 0.5, 0.44]); // waist (dark: separates hips / chest)
    b.bx(P::Torso, B::Torso, M::Frame, [0.0, 0.95, 0.04], [1.22, 0.74, 0.78]); // chest housing
    b.bx(P::Torso, B::Torso, M::Frame, [0.0, 1.36, 0.06], [0.9, 0.12, 0.62]); // shoulder yoke
    for x in [-0.32f32, 0.32] {
        b.cyl_y(P::Torso, B::Torso, M::Dark, [x, 1.32, 0.5], 0.14, 0.5); // exhaust stacks
        b.cyl_y(P::Torso, B::Torso, M::Accent, [x, 1.58, 0.5], 0.16, 0.04);
    }
    b.ball(P::Core, B::Torso, M::Core, [0.0, 0.92, -0.38], [0.32, 0.32, 0.14]);
    b.bx(P::Core, B::Torso, M::Dark, [0.0, 0.92, -0.37], [0.44, 0.44, 0.06]); // core socket ring
    // Chest plate: two halves either side of the core slit + hazard stripe + rivets.
    for x in [-0.33f32, 0.33] {
        b.bx(P::PlateChest, B::Torso, M::Plate, [x, 0.98, -0.45], [0.5, 0.66, 0.1]);
    }
    b.bx(P::PlateChest, B::Torso, M::Plate, [0.0, 1.24, -0.45], [0.26, 0.14, 0.1]); // bridge over the core
    b.bx(P::PlateChest, B::Torso, M::Accent, [0.0, 0.7, -0.5], [1.06, 0.08, 0.03]); // hazard stripe
    b.bx(P::PlateBack, B::Torso, M::Plate, [0.0, 0.92, 0.47], [1.08, 0.74, 0.11]);
    b.bx(P::PlateBack, B::Torso, M::Accent, [0.0, 0.62, 0.53], [0.9, 0.07, 0.03]);
    // ---------------- head (bone Head: y 0 = neck, y HEAD_LEN = crown)
    b.cyl_y(P::Head, B::Head, M::Dark, [0.0, 0.06, 0.0], 0.22, 0.16); // neck
    b.bx(P::Head, B::Head, M::Frame, [0.0, 0.24, 0.0], [0.46, 0.32, 0.5]);
    b.bx(P::Head, B::Head, M::Visor, [0.0, 0.25, -0.26], [0.36, 0.06, 0.03]); // visor slit
    b.bx(P::Head, B::Head, M::Dark, [0.0, 0.14, -0.24], [0.3, 0.08, 0.06]); // jaw grille
    b.cyl_y(P::Head, B::Head, M::Dark, [0.17, 0.52, 0.12], 0.025, 0.3); // antenna
    b.bx(P::PlateHead, B::Head, M::Plate, [0.0, 0.43, 0.0], [0.54, 0.12, 0.58]); // helmet crown
    b.bx(P::PlateHead, B::Head, M::Plate, [0.0, 0.33, -0.27], [0.52, 0.08, 0.06]); // brow
    for x in [-0.26f32, 0.26] {
        b.bx(P::PlateHead, B::Head, M::Plate, [x, 0.27, 0.0], [0.06, 0.26, 0.5]); // cheek guards
    }
    b.bx(P::PlateHead, B::Head, M::Accent, [0.0, 0.5, 0.0], [0.08, 0.04, 0.5]); // crest
    // ---------------- arms
    for (s, ua, fa, arm, plate) in [(-1.0f32, B::UpperArmL, B::ForearmL, P::ArmL, P::PlateShoulderL), (1.0, B::UpperArmR, B::ForearmR, P::ArmR, P::PlateShoulderR)] {
        b.ball(arm, ua, M::Frame, [0.0, 0.0, 0.0], [0.36, 0.36, 0.36]); // shoulder joint
        b.cyl_y(arm, ua, M::Frame, [0.0, UPPER_ARM * 0.5, 0.0], 0.22, UPPER_ARM * 0.9);
        b.cyl_y(arm, ua, M::Dark, [s * 0.02, UPPER_ARM * 0.5, 0.13], 0.07, UPPER_ARM * 0.7); // cable
        b.ball(arm, ua, M::Dark, [0.0, UPPER_ARM, 0.0], [0.26, 0.26, 0.26]); // elbow
        // Pauldron: big ivory shell over the shoulder, hazard edge.
        b.bx(plate, ua, M::Plate, [s * 0.1, 0.02, 0.0], [0.46, 0.3, 0.56]);
        b.bx(plate, ua, M::Plate, [s * 0.24, -0.12, 0.0], [0.1, 0.3, 0.52]);
        b.bx(plate, ua, M::Accent, [s * 0.1, 0.18, 0.0], [0.42, 0.04, 0.5]);
        // Forearm armour (bone Forearm: y 0 = elbow, y FOREARM = muzzle).
        b.bx(arm, fa, M::Frame, [0.0, 0.26, 0.0], [0.32, 0.48, 0.32]);
        b.bx(arm, fa, M::Accent, [0.0, 0.08, 0.0], [0.34, 0.05, 0.34]);
        if s > 0.0 {
            // Right: rotary gun — housing + 3 barrels + crown.
            b.cyl_y(arm, fa, M::Frame, [0.0, 0.58, 0.0], 0.24, 0.22);
            for k in 0..3 {
                let a = k as f32 * TAU / 3.0;
                b.cyl_y(arm, fa, M::Dark, [0.06 * a.cos(), 0.84, 0.06 * a.sin()], 0.055, 0.44);
            }
            b.cyl_y(arm, fa, M::Accent, [0.0, FOREARM - 0.03, 0.0], 0.2, 0.05);
            b.bx(arm, fa, M::Dark, [0.0, 0.5, 0.2], [0.14, 0.3, 0.12]); // ammo feed
        } else {
            // Left: 4-tube launcher pod.
            b.bx(arm, fa, M::Frame, [0.0, 0.72, 0.0], [0.38, 0.6, 0.36]);
            for (x, z) in [(-0.09f32, -0.09f32), (0.09, -0.09), (-0.09, 0.09), (0.09, 0.09)] {
                b.cyl_y(arm, fa, M::Dark, [x, FOREARM - 0.02, z], 0.12, 0.06);
            }
            b.bx(arm, fa, M::Accent, [0.0, 0.5, -0.19], [0.36, 0.06, 0.02]);
        }
    }
    // ---------------- legs
    for (s, th, sh, ft, leg, plate) in [(-1.0f32, B::ThighL, B::ShinL, B::FootL, P::LegL, P::PlateThighL), (1.0, B::ThighR, B::ShinR, B::FootR, P::LegR, P::PlateThighR)] {
        b.ball(leg, th, M::Dark, [0.0, 0.0, 0.0], [0.3, 0.3, 0.3]); // hip joint
        b.cyl_y(leg, th, M::Frame, [0.0, THIGH * 0.5, 0.0], 0.26, THIGH * 0.9);
        b.bx(plate, th, M::Plate, [s * 0.03, THIGH * 0.42, -0.04], [0.38, THIGH * 0.66, 0.4]);
        b.bx(plate, th, M::Accent, [s * 0.03, THIGH * 0.12, -0.04], [0.4, 0.05, 0.42]);
        b.ball(leg, th, M::Accent, [0.0, THIGH, -0.06], [0.3, 0.3, 0.3]); // knee cap
        b.bx(leg, sh, M::Frame, [0.0, SHIN * 0.45, -0.02], [0.3, SHIN * 0.8, 0.34]);
        b.cyl_y(leg, sh, M::Dark, [0.0, SHIN * 0.5, 0.2], 0.08, SHIN * 0.7); // calf piston
        b.cyl_y(leg, sh, M::Accent, [0.0, SHIN * 0.82, 0.2], 0.1, 0.06);
        b.ball(leg, sh, M::Dark, [0.0, SHIN, 0.0], [0.22, 0.22, 0.22]); // ankle
        // Foot (bone Foot: y along the foot, +Z up).
        b.bx(leg, ft, M::Frame, [0.0, FOOT_LEN * 0.42, 0.0], [0.42, FOOT_LEN, 0.15]);
        b.bx(leg, ft, M::Dark, [0.0, FOOT_LEN * 0.42, -0.08], [0.44, FOOT_LEN + 0.04, 0.045]); // sole
        b.bx(leg, ft, M::Accent, [0.0, FOOT_LEN * 0.88, 0.0], [0.42, 0.06, 0.12]); // toe cap
    }
    b.v
}

/// Is a piece drawn on the robot, given the attached table? (plates: their own flag; limb pieces: the limb's flag;
/// everything goes when its owner is gone).
pub fn piece_attached(piece: &RobotPiece, attached: &[bool; RobotPart::COUNT]) -> bool {
    let own = attached[piece.part.index()];
    let limb = piece.bone.limb().map_or(true, |l| attached[l.index()]);
    let head = piece.bone != RobotBone::Head || attached[RobotPart::Head.index()];
    own && limb && head
}

/// World-ish transform of a piece given its bone frame.
pub fn piece_transform(piece: &RobotPiece, frame: (Vec3, Quat)) -> (Vec3, Quat) {
    (frame.0 + frame.1 * piece.center, (frame.1 * piece.rot).normalize())
}

/// Hit capsules (robot-local; transform by the actor's matrix) mapped to ordinary `BodyPart`s so ballistics needs no
/// change; `RobotPart::from_body_part` resolves them. Severed limbs / a lost head carry no capsule.
pub fn robot_hitboxes(pose: &Pose, attached: &[bool; RobotPart::COUNT], out: &mut Vec<(BodyPart, Capsule)>) {
    out.clear();
    let g = |j: Joint| pose.get(j);
    let pelvis = g(Joint::Pelvis);
    let chest = g(Joint::Chest);
    let up = (chest - pelvis).normalize_or(Vec3::Y);
    // Chest: front half -> Chest (Core behind the chest plate); back half -> UpperBack (Torso, back plate).
    let c = chest + up * 0.2;
    let fwd = Vec3::NEG_Z;
    out.push((BodyPart::Chest, Capsule::new(c - Vec3::X * 0.42 + fwd * 0.14, c + Vec3::X * 0.42 + fwd * 0.14, 0.3)));
    out.push((BodyPart::UpperBack, Capsule::new(c - Vec3::X * 0.42 - fwd * 0.18, c + Vec3::X * 0.42 - fwd * 0.18, 0.3)));
    out.push((BodyPart::Abdomen, Capsule::new(pelvis + up * 0.3, chest - up * 0.1, 0.3)));
    out.push((BodyPart::Hips, Capsule::new(pelvis - Vec3::X * 0.3, pelvis + Vec3::X * 0.3, 0.26)));
    if attached[RobotPart::Head.index()] {
        out.push((BodyPart::Head, Capsule::new(g(Joint::Neck) + (g(Joint::HeadTop) - g(Joint::Neck)) * 0.35, g(Joint::HeadTop), 0.26)));
    }
    for (arm, sh, el, tip, pu, pl) in [
        (RobotPart::ArmL, Joint::ShoulderL, Joint::ElbowL, Joint::FingerTipL, BodyPart::UpperArmL, BodyPart::LowerArmL),
        (RobotPart::ArmR, Joint::ShoulderR, Joint::ElbowR, Joint::FingerTipR, BodyPart::UpperArmR, BodyPart::LowerArmR),
    ] {
        if attached[arm.index()] {
            out.push((pu, Capsule::new(g(sh), g(el), 0.22)));
            out.push((pl, Capsule::new(g(el), g(tip), 0.2)));
        }
    }
    for (leg, hip, knee, ankle, toe, pu, pl, pf) in [
        (RobotPart::LegL, Joint::HipL, Joint::KneeL, Joint::AnkleL, Joint::ToeTipL, BodyPart::UpperLegFrontL, BodyPart::LowerLegFrontL, BodyPart::FootL),
        (RobotPart::LegR, Joint::HipR, Joint::KneeR, Joint::AnkleR, Joint::ToeTipR, BodyPart::UpperLegFrontR, BodyPart::LowerLegFrontR, BodyPart::FootR),
    ] {
        if attached[leg.index()] {
            out.push((pu, Capsule::new(g(hip), g(knee), 0.24)));
            out.push((pl, Capsule::new(g(knee), g(ankle), 0.19)));
            out.push((pf, Capsule::new(g(ankle), g(toe), 0.13)));
        }
    }
}

/// What a hit took off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RobotLoss {
    /// An armour plate fell off (the part beneath is exposed).
    PlateOff(RobotPart),
    /// An arm / leg was severed at the shoulder / hip (its plate goes with it).
    LimbOff(RobotPart),
    /// The sensor head was blown off.
    HeadOff,
    /// Reactor core (or the torso frame) destroyed: the robot is dead.
    CoreDestroyed,
}

/// Share of a plate hit that leaks through to the part beneath.
pub const PLATE_LEAK: f32 = 0.15;

/// Apply one ballistic hit (`part` = the `BodyPart` of the capsule that was struck, `damage` = COMBAT/BALLISTICS'
/// damage number). A plate that still covers the struck part absorbs it (PLATE_LEAK passes through); parts at
/// 0 hp come off. Torso frame at 0 = core destroyed; pelvis at 0 = both legs off. Returns what came off, in order.
pub fn apply_hit(hp: &mut [f32; RobotPart::COUNT], attached: &mut [bool; RobotPart::COUNT], part: BodyPart, damage: f32) -> Vec<RobotLoss> {
    let mut out = Vec::new();
    if damage <= 0.0 || !attached[RobotPart::Core.index()] {
        return out;
    }
    let s = RobotPart::from_body_part(part);
    if !attached[s.index()] {
        return out;
    }
    let mut direct = damage;
    if let Some(pl) = s.plate().filter(|pl| attached[pl.index()]) {
        hp[pl.index()] -= damage;
        direct = damage * PLATE_LEAK;
        if hp[pl.index()] <= 0.0 {
            hp[pl.index()] = 0.0;
            attached[pl.index()] = false;
            out.push(RobotLoss::PlateOff(pl));
        }
    }
    hp[s.index()] -= direct;
    if hp[s.index()] <= 0.0 {
        hp[s.index()] = 0.0;
        let mut sever = |limb: RobotPart, out: &mut Vec<RobotLoss>| {
            if attached[limb.index()] {
                attached[limb.index()] = false;
                hp[limb.index()] = 0.0;
                if let Some(pl) = limb.plate() {
                    attached[pl.index()] = false;
                }
                out.push(RobotLoss::LimbOff(limb));
            }
        };
        match s {
            RobotPart::ArmL | RobotPart::ArmR | RobotPart::LegL | RobotPart::LegR => sever(s, &mut out),
            RobotPart::Pelvis => {
                sever(RobotPart::LegL, &mut out);
                sever(RobotPart::LegR, &mut out);
            }
            RobotPart::Head => {
                attached[s.index()] = false;
                attached[RobotPart::PlateHead.index()] = false;
                out.push(RobotLoss::HeadOff);
            }
            RobotPart::Core | RobotPart::Torso => {
                attached[RobotPart::Core.index()] = false;
                hp[RobotPart::Core.index()] = 0.0;
                out.push(RobotLoss::CoreDestroyed);
            }
            _ => {}
        }
    }
    out
}

/// World anchor where a lost part leaves the body (robot-local, from the pose): shoulder / hip / neck / plate centre.
/// FX6 sparks + oil hooks use the same point (published by the client as telemetry).
pub fn loss_anchor(pose: &Pose, part: RobotPart) -> Vec3 {
    let g = |j: Joint| pose.get(j);
    match part {
        RobotPart::ArmL | RobotPart::PlateShoulderL => g(Joint::ShoulderL),
        RobotPart::ArmR | RobotPart::PlateShoulderR => g(Joint::ShoulderR),
        RobotPart::LegL => g(Joint::HipL),
        RobotPart::LegR => g(Joint::HipR),
        RobotPart::PlateThighL => g(Joint::HipL).lerp(g(Joint::KneeL), 0.45),
        RobotPart::PlateThighR => g(Joint::HipR).lerp(g(Joint::KneeR), 0.45),
        RobotPart::Head | RobotPart::PlateHead => g(Joint::HeadTop).lerp(g(Joint::Neck), 0.4),
        RobotPart::PlateChest | RobotPart::Core => g(Joint::Chest) + Vec3::new(0.0, 0.15, -0.45),
        RobotPart::PlateBack | RobotPart::Torso => g(Joint::Chest) + Vec3::new(0.0, 0.15, 0.45),
        RobotPart::Pelvis => g(Joint::Pelvis),
    }
}

/// Muzzle points of the weapon arms (robot-local): [left launcher, right rotary gun]; None when that arm is gone.
pub fn muzzles(pose: &Pose, attached: &[bool; RobotPart::COUNT]) -> [Option<Vec3>; 2] {
    [
        attached[RobotPart::ArmL.index()].then(|| pose.get(Joint::FingerTipL)),
        attached[RobotPart::ArmR.index()].then(|| pose.get(Joint::FingerTipR)),
    ]
}

/// Falling debris (a plate or a severed limb): rigid body with gravity, ground bounce, friction and spin damping;
/// it stays where it lands (no rest-orientation snap, so a limb lies the way it fell).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Debris {
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub spin: Vec3,
    /// Half height used for the ground contact (metres).
    pub half: f32,
    pub resting: bool,
    pub age: f32,
}

impl Debris {
    pub fn new(pos: Vec3, rot: Quat, vel: Vec3, spin: Vec3, half: f32) -> Self {
        Self { pos, vel, rot, spin, half, resting: false, age: 0.0 }
    }
    pub fn step(&mut self, dt: f32, ground: f32) {
        if self.resting {
            return;
        }
        let mut left = dt.clamp(0.0, 0.25);
        while left > 1e-6 {
            let h = left.min(1.0 / 120.0);
            left -= h;
            self.age += h;
            self.vel.y -= 9.81 * h;
            self.pos += self.vel * h;
            let w = self.spin.length();
            if w > 1e-5 {
                self.rot = (Quat::from_axis_angle(self.spin / w, w * h) * self.rot).normalize();
            }
            if self.pos.y <= ground + self.half {
                self.pos.y = ground + self.half;
                if self.vel.y < 0.0 {
                    self.vel.y = -self.vel.y * 0.2;
                }
                self.vel.x *= 0.6;
                self.vel.z *= 0.6;
                self.spin *= 0.4;
                if self.vel.length() < 0.3 && self.spin.length() < 0.5 {
                    self.vel = Vec3::ZERO;
                    self.spin = Vec3::ZERO;
                    self.resting = true;
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_attached() -> [bool; RobotPart::COUNT] {
        [true; RobotPart::COUNT]
    }

    #[test]
    fn standing_pose_is_3_2m_tall_and_feet_on_the_ground() {
        let p = robot_pose(&RobotPoseIn::default());
        let top = p.get(Joint::HeadTop).y;
        assert!((2.9..3.4).contains(&top), "head top {top}");
        for a in [Joint::AnkleL, Joint::AnkleR] {
            assert!((p.get(a).y - ANKLE_Y).abs() < 0.03, "ankle {:?}", p.get(a));
        }
        // Bone lengths hold through the walk cycle.
        for k in 0..16 {
            let p = robot_pose(&RobotPoseIn { phase: k as f32 * 0.4, speed01: 1.0, ..Default::default() });
            for (a, b, l) in [(Joint::HipL, Joint::KneeL, THIGH), (Joint::KneeR, Joint::AnkleR, SHIN), (Joint::ShoulderR, Joint::ElbowR, UPPER_ARM)] {
                let d = (p.get(a) - p.get(b)).length();
                assert!((d - l).abs() < 0.08 * l, "bone {a:?}-{b:?} {d} vs {l}");
            }
            assert!(p.get(Joint::AnkleL).y >= ANKLE_Y - 0.02 && p.get(Joint::AnkleR).y >= ANKLE_Y - 0.02);
        }
    }

    #[test]
    fn crawl_silhouette_is_low_and_long_after_a_leg_loss() {
        let stand = robot_pose(&RobotPoseIn::default());
        let mut at = all_attached();
        at[RobotPart::LegL.index()] = false;
        let inp = RobotPoseIn::default().with_attached(&at);
        assert!(inp.crawling());
        let mut max_h = 0.0f32;
        let mut min_z = f32::MAX;
        let mut max_z = f32::MIN;
        for k in 0..12 {
            let p = robot_pose(&RobotPoseIn { phase: k as f32 * 0.5, ..inp });
            for j in Joint::ALL {
                if matches!(j, Joint::HipL | Joint::KneeL | Joint::AnkleL | Joint::HeelL | Joint::BallL | Joint::ToeTipL) {
                    continue;
                }
                max_h = max_h.max(p.get(j).y);
                min_z = min_z.min(p.get(j).z);
                max_z = max_z.max(p.get(j).z);
            }
            // Arms reach the ground (hands within 0.35 m of it at some point of the pull).
            assert!(p.get(Joint::FingerTipL).y < 0.4 || p.get(Joint::FingerTipR).y < 0.4);
        }
        let stand_h = stand.get(Joint::HeadTop).y;
        assert!(max_h < 0.55 * stand_h, "crawl height {max_h} vs standing {stand_h}");
        assert!(max_z - min_z > 2.0, "crawl length {}", max_z - min_z);
    }

    #[test]
    fn plates_absorb_then_fall_and_limbs_sever() {
        let mut hp = RobotPart::ALL.map(|p| p.base_hp());
        let mut at = all_attached();
        // Shoot the right upper arm: the shoulder plate takes it first.
        let mut losses = Vec::new();
        let mut shots = 0;
        while at[RobotPart::ArmR.index()] {
            losses.extend(apply_hit(&mut hp, &mut at, BodyPart::UpperArmR, 40.0));
            shots += 1;
            assert!(shots < 100);
        }
        assert_eq!(losses.first(), Some(&RobotLoss::PlateOff(RobotPart::PlateShoulderR)));
        assert_eq!(losses.last(), Some(&RobotLoss::LimbOff(RobotPart::ArmR)));
        // Plate 120 hp / 40 = 3 shots (+ leak 18 hp), then 202 / 40 -> 6 more.
        assert_eq!(shots, 9);
        // Severed arm: further hits do nothing; hitboxes drop the arm.
        assert!(apply_hit(&mut hp, &mut at, BodyPart::LowerArmR, 500.0).is_empty());
        let p = robot_pose(&RobotPoseIn::default().with_attached(&at));
        let mut hb = Vec::new();
        robot_hitboxes(&p, &at, &mut hb);
        assert!(!hb.iter().any(|(bp, _)| matches!(bp, BodyPart::UpperArmR | BodyPart::LowerArmR)));
        assert!(hb.iter().any(|(bp, _)| *bp == BodyPart::UpperArmL));
        // Core: chest plate (200) first, then the core (300).
        let mut n = 0;
        let mut dead = false;
        while !dead {
            dead = apply_hit(&mut hp, &mut at, BodyPart::Chest, 50.0).contains(&RobotLoss::CoreDestroyed);
            n += 1;
            assert!(n < 100);
        }
        assert!(!at[RobotPart::PlateChest.index()] && !at[RobotPart::Core.index()]);
        assert!(apply_hit(&mut hp, &mut at, BodyPart::Head, 999.0).is_empty(), "dead robots take no more losses");
        // Pelvis destroyed = both legs off.
        let mut hp2 = RobotPart::ALL.map(|p| p.base_hp());
        let mut at2 = all_attached();
        let l = apply_hit(&mut hp2, &mut at2, BodyPart::Hips, 1000.0);
        assert!(l.contains(&RobotLoss::LimbOff(RobotPart::LegL)) && l.contains(&RobotLoss::LimbOff(RobotPart::LegR)));
    }

    #[test]
    fn pieces_cover_every_part_and_hide_with_their_owner() {
        let ps = robot_pieces();
        for part in RobotPart::ALL {
            assert!(ps.iter().any(|p| p.part == part), "no piece for {part:?}");
        }
        for m in RobotMat::ALL {
            assert!(ps.iter().any(|p| p.mat == m), "no piece in {m:?}");
        }
        let mut at = all_attached();
        let shown = |at: &[bool; RobotPart::COUNT]| ps.iter().filter(|p| piece_attached(p, at)).count();
        let n0 = shown(&at);
        assert_eq!(n0, ps.len());
        at[RobotPart::PlateChest.index()] = false;
        let n1 = shown(&at);
        assert!(n1 < n0);
        at[RobotPart::LegR.index()] = false;
        assert!(shown(&at) < n1);
        assert!(ps.iter().filter(|p| p.bone.limb() == Some(RobotPart::LegR)).all(|p| !piece_attached(p, &at)));
    }

    #[test]
    fn standing_silhouette_reads_at_play_scale() {
        // Jury frame ~467 px/m: chest housing >= 1.1 m wide (~515 px), pauldrons stick out past the chest, the
        // forearm weapons are >= 0.3 m thick (>= 140 px) and the visor >= 0.05 m tall (>= 23 px, above the 9 px ink).
        let p = robot_pose(&RobotPoseIn::default());
        let ps = robot_pieces();
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for pc in &ps {
            let f = bone_frame(&p, pc.bone, Vec3::X);
            let (c, r) = piece_transform(pc, (f.0, f.1));
            let m = Mat3::from_quat(r);
            let h = pc.size * 0.5;
            let e = m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z;
            lo = lo.min(c - e);
            hi = hi.max(c + e);
        }
        let w = hi.x - lo.x;
        assert!(w > 2.0, "shoulder span {w}");
        assert!(hi.y > 3.0 && hi.y < 3.5, "top {}", hi.y);
        assert!(lo.y > -0.1, "below ground {}", lo.y);
        let visor = ps.iter().find(|p| p.mat == RobotMat::Visor).unwrap();
        assert!(visor.size.y * 467.0 >= 23.0);
    }

    #[test]
    fn debris_falls_and_stays() {
        let mut d = Debris::new(Vec3::new(0.0, 2.5, 0.0), Quat::IDENTITY, Vec3::new(1.0, 2.0, 0.0), Vec3::new(3.0, 0.0, 1.0), 0.15);
        for _ in 0..600 {
            d.step(1.0 / 60.0, 0.0);
        }
        assert!(d.resting, "debris rests");
        assert!((d.pos.y - 0.15).abs() < 1e-3);
        let p = d.pos;
        d.step(1.0, 0.0);
        assert_eq!(d.pos, p);
    }
}
