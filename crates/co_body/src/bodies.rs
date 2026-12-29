//! The three soldiers (wave 6, row A2): LEAN, STOCKY and BIG. One ring table (`co_mesh::body`) feeds the drawn pieces, the
//! hit boxes (`hitbox.rs`), the girth of a fallen body (`settle.rs`) and the carry points of gear.
//!
//! A soldier is recognised by his `Proportions`, so every lane that already passes `Proportions` around gets the right
//! body without a new argument. Body type changes shape and mass, never health, and the AI eye stays at 1.62 m.
use crate::{Archetype, BodyDims, BodyFrame, Joint, Pose, PoseTwist, Proportions, Sex};
use co_mesh::body::{BodyShape, Row, ALL, HERO};
pub use co_mesh::body::Morph;
use glam::{Mat3, Quat, Vec3};
use std::sync::OnceLock;

/// How many bodies there are: six soldiers, then the player's agent as a man ([`HERO_MAN`]) and as a woman.
pub const BODIES: usize = 8;
pub const HERO_MAN: usize = 6;

/// The shapes: LEAN, STOCKY, BIG, then the same as women (height x 0.93, shoulders x 0.85, hips x 1.06), then the two agents.
pub fn shapes() -> &'static [BodyShape; BODIES] {
    static S: OnceLock<[BodyShape; BODIES]> = OnceLock::new();
    S.get_or_init(|| {
        let [a, b, c] = ALL;
        let w = |s: BodyShape| s.resized(0.93, 0.85, 1.06);
        let [man, woman] = HERO;
        [a, b, c, w(a), w(b), w(c), man, woman]
    })
}

fn all() -> &'static [Proportions; BODIES] {
    static P: OnceLock<[Proportions; BODIES]> = OnceLock::new();
    P.get_or_init(|| {
        shapes().map(|s| {
            let [height, build, wide, leg_ratio, arm_ratio, head_scale, muscle] = s.props;
            // `BodyDims` knows no shoulder factor, so narrow shoulders become a smaller (even negative) shoulder width.
            let shoulder_width = ((0.098 + 0.03 * wide + 0.01 * build) * s.shoulder_k - 0.098 - 0.01 * build) / 0.03;
            Proportions { height, build, shoulder_width, leg_ratio, arm_ratio, head_scale, muscle }
        })
    })
}

/// Proportions of a soldier. `period` scales the height only, see [`period_height`].
pub fn soldier(m: Morph, sex: Sex, period: f32) -> Proportions {
    let i = match (m, sex) {
        (Morph::Hero, Sex::Male) => HERO_MAN,
        (Morph::Hero, Sex::Female) => HERO_MAN + 1,
        (m, Sex::Male) => m as usize,
        (m, Sex::Female) => m as usize + 3,
    };
    let p = all()[i];
    Proportions { height: p.height * period, ..p }
}

/// Men were shorter: conscripts of 1950 against those of 1990 (SCULPT-5).
pub fn period_height(year: u32) -> f32 {
    match year {
        0..=1964 => 0.970,
        1965..=1984 => 0.985,
        _ => 1.0,
    }
}

/// Proportions of `shapes()[i]`.
pub fn props_of(i: usize) -> Proportions {
    all()[i]
}

/// The agent's proportions as the drawn body of wave 6: the same height, build and bones. (MOTION knows him by [`index_of`]
/// from then on: the arms hold the gun round the new flesh and the head comes 2.5 cm lower at the sights.) Only `muscle`, which no bone length reads, tells the two bodies apart. `None` = not an agent as he is cast, or done already.
pub fn hero(p: &Proportions) -> Option<Proportions> {
    [Sex::Male, Sex::Female].into_iter().enumerate().find_map(|(n, sex)| {
        let cast = Proportions { height: p.height, build: p.build, ..Archetype::Agent.proportions(sex) };
        let new = Proportions { muscle: all()[HERO_MAN + n].muscle, ..*p };
        (cast == *p && index_of(&new).is_some()).then_some(new)
    })
}

/// Has this man a ring table? Index into [`shapes`] and the scale of its table (period height). `None` = civilians, and an agent
/// who did not go through [`hero`]: they keep the wave 5 body.
pub fn index_of(p: &Proportions) -> Option<(usize, f32)> {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    let i = all().iter().position(|q| near(q.build, p.build) && near(q.leg_ratio, p.leg_ratio) && near(q.head_scale, p.head_scale) && near(q.shoulder_width, p.shoulder_width) && near(q.muscle, p.muscle))?;
    Some((i, p.height / all()[i].height))
}

/// Shape and scale of a soldier.
pub fn shape_of(p: &Proportions) -> Option<(&'static BodyShape, f32)> {
    index_of(p).map(|(i, k)| (&shapes()[i], k))
}

/// Guards of each level, one letter per guard in spawn order, then again from the start. Neighbours differ.
const GUARDS: [&str; 13] = ["LSLS", "SLLSLS", "LSSLSL", "SLSLLS", "LSLSSL", "SSLSLL", "LSLLSS", "LLSLSL", "SLSSLL", "LSSLLS", "LLSSLS", "SLSLSL", "LS"];
/// Officers may have any of the three bodies.
const OFFICERS: [Morph; 13] = {
    use Morph::*;
    [Big, Lean, Stocky, Big, Stocky, Big, Lean, Stocky, Big, Lean, Stocky, Big, Stocky]
};

/// Who gets which body: heavy = BIG, sniper = LEAN, guards by the level list, officers any. Agents (see [`hero`]) and civilians: `None`.
pub fn cast(mission: u32, a: Archetype, actor: u32) -> Option<Morph> {
    let m = (mission as usize).min(GUARDS.len() - 1);
    Some(match a {
        Archetype::Heavy => Morph::Big,
        Archetype::Sniper => Morph::Lean,
        Archetype::Officer => OFFICERS[m],
        Archetype::Guard => {
            let list = GUARDS[m].as_bytes();
            if list[actor as usize % list.len()] == b'L' { Morph::Lean } else { Morph::Stocky }
        }
        Archetype::Agent | Archetype::Civilian => return None,
    })
}

/// Straight between the table rows (torso or leg), centimetres in the table, metres out.
pub(crate) fn row_at(rows: &[Row], y: f32) -> Row {
    let up = rows[0].0 < rows[rows.len() - 1].0;
    let y = y * 100.0;
    let i = rows.partition_point(|r| if up { r.0 <= y } else { r.0 >= y }).clamp(1, rows.len() - 1);
    let (a, b) = (rows[i - 1], rows[i]);
    let t = ((y - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let f = |a: f32, b: f32| (a + (b - a) * t) * 0.01;
    Row(f(a.0, b.0), f(a.1, b.1), f(a.2, b.2), f(a.3, b.3))
}

/// Arm radius at `t` (0 shoulder, 1 elbow, 2 wrist), metres.
pub(crate) fn arm_at(s: &BodyShape, t: f32) -> f32 {
    let i = co_mesh::body::ARM_T.partition_point(|x| *x <= t).clamp(1, 10);
    let (a, b) = (co_mesh::body::ARM_T[i - 1], co_mesh::body::ARM_T[i]);
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    (s.arm[i - 1] + (s.arm[i] - s.arm[i - 1]) * k) * 0.01
}

/// Trunk of a soldier at `y` metres above his feet in the bind pose: (half width, depth to the front, depth to the back).
pub fn trunk_at(s: &BodyShape, k: f32, y: f32) -> (f32, f32, f32) {
    let r = row_at(&s.torso, y / k);
    (r.1 * k, r.2 * k, r.3 * k)
}

/// Drawn sleeve radius at `t` of the upper arm (0 shoulder, 1 elbow), metres, for bands and blocks. Any body.
pub fn sleeve_radius(p: &Proportions, t: f32) -> f32 {
    match shape_of(p) {
        Some((s, k)) => arm_at(s, t.clamp(0.0, 1.0)) * k,
        None => {
            let g = crate::Girth::from(p);
            0.06 * g.s * g.limb * (1.0 - 0.14 * t)
        }
    }
}

/// Where things hang on a body, metres from the middle line of the trunk. For gear, pouches, blocks and coats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measures {
    pub chest_half: f32,
    pub chest_front: f32,
    pub chest_back: f32,
    pub belly_half: f32,
    pub belly_front: f32,
    pub belly_back: f32,
    pub hip_half: f32,
    pub hip_front: f32,
    pub hip_back: f32,
    /// Sleeve radius a third of the way from the shoulder to the elbow: the seat of the rank blocks.
    pub upper_arm: f32,
    pub thigh: f32,
}

pub fn measures(p: &Proportions) -> Measures {
    if let Some((s, k)) = shape_of(p) {
        let (c, b, h, t) = (s.torso[7], s.torso[4], s.torso[1], s.leg[0]);
        let k = k * 0.01;
        return Measures {
            chest_half: c.1 * k, chest_front: c.2 * k, chest_back: c.3 * k,
            belly_half: b.1 * k, belly_front: b.2 * k, belly_back: b.3 * k,
            hip_half: h.1 * k, hip_front: h.2 * k, hip_back: h.3 * k,
            upper_arm: s.arm[2] * k, thigh: t.1 * k,
        };
    }
    // The wave 5 body, as rig.rs draws it.
    let (g, d) = (crate::Girth::from(p), BodyDims::from(p));
    let (half, depth) = (d.shoulder_half * 0.9, 0.122 * g.s * g.torso);
    let hip = 0.112 * g.s * g.torso;
    Measures {
        chest_half: half, chest_front: depth, chest_back: depth,
        belly_half: half * 0.86, belly_front: depth * 0.95, belly_back: depth * 0.95,
        hip_half: d.hip_half + 0.072 * g.s * g.torso, hip_front: hip, hip_back: hip,
        upper_arm: 0.057 * g.s * g.limb, thigh: 0.088 * g.s * g.limb,
    }
}

/// The rigid bones of a drawn body. Every piece is bound to one of them in [`bind_pose`] and follows it after that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Bone {
    Pelvis,
    Belly,
    Ribs,
    Chest,
    Neck,
    UpperArmL,
    UpperArmR,
    ForearmL,
    ForearmR,
    ThighL,
    ThighR,
    ShinL,
    ShinR,
    FootL,
    FootR,
}

impl Bone {
    pub const COUNT: usize = 15;
    pub const ALL: [Bone; Self::COUNT] = {
        use Bone::*;
        [Pelvis, Belly, Ribs, Chest, Neck, UpperArmL, UpperArmR, ForearmL, ForearmR, ThighL, ThighR, ShinL, ShinR, FootL, FootR]
    };
}

fn turn(f: &BodyFrame) -> Quat {
    Quat::from_mat3(&Mat3::from_cols(f.right, f.up, -f.fwd)).normalize()
}

/// How far the foot is turned about the shin, radians: the shortest turn of thigh and shin knows nothing of the toes. The calf
/// takes this up. Fades out when the toes point along the shin, where the angle means nothing.
pub(crate) fn toe_yaw(shin: Quat, toes: Vec3) -> f32 {
    let d = shin.inverse() * toes;
    let flat = d.x.hypot(d.z);
    (-d.x).atan2(-d.z).clamp(-1.2, 1.2) * ((flat - 0.2) / 0.3).clamp(0.0, 1.0)
}

/// Place and turn of every bone, in the space of the pose. The spine turn is shared equally by the three cuts. A limb takes
/// the shortest turn from hanging straight down under its parent, so it never flips; its own roll comes with `PoseTwist`.
pub fn bones(p: &Pose) -> [(Vec3, Quat); Bone::COUNT] {
    bones_turned(p, &PoseTwist::default(), 0.5)
}

/// [`bones`] with the rolls of `PoseTwist`. A roll grows along its limb, so a rigid piece takes the `middle` share of its own
/// roll (0.5) and all of the roll of the limb above it. The skin asks for 0 and spreads the rest over its rings.
pub fn bones_turned(p: &Pose, tw: &PoseTwist, middle: f32) -> [(Vec3, Quat); Bone::COUNT] {
    use Joint as J;
    let g = |j: J| p.get(j);
    let axis = |a: J, b: J| g(b) - g(a);
    let (hips, girdle) = (axis(J::HipL, J::HipR).normalize_or(Vec3::X), axis(J::ShoulderL, J::ShoulderR).normalize_or(Vec3::X));
    let spine = |a: J, b: J, t: f32| turn(&BodyFrame::from_axes(hips.lerp(girdle, t).normalize_or(hips), axis(a, b)));
    let pelvis = spine(J::Pelvis, J::SpineLower, 0.0);
    let chest = spine(J::Chest, J::Neck, 1.0);
    let hang = |parent: Quat, a: J, b: J| {
        let d = parent.inverse() * axis(a, b).normalize_or(parent * Vec3::NEG_Y);
        (parent * Quat::from_rotation_arc(Vec3::NEG_Y, d)).normalize()
    };
    let neck = (Quat::from_rotation_arc(chest * Vec3::Y, axis(J::Neck, J::Head).normalize_or(chest * Vec3::Y)) * chest).normalize();
    // Limbs hang from the whole-body frames of hit boxes and gear, not from the tilted end pieces of the spine.
    let (cf, pf) = (turn(&BodyFrame::chest(p)), turn(&BodyFrame::pelvis(p)));
    let (ul, ur) = (hang(cf, J::ShoulderL, J::ElbowL), hang(cf, J::ShoulderR, J::ElbowR));
    let roll = |q: Quat, by: f32| q * Quat::from_rotation_y(by);
    let (tl, tr) = (hang(pf, J::HipL, J::KneeL), hang(pf, J::HipR, J::KneeR));
    let (sl, sr) = (hang(roll(tl, tw.thigh[0]), J::KneeL, J::AnkleL), hang(roll(tr, tw.thigh[1]), J::KneeR, J::AnkleR));
    let foot = |shin: Quat, tilt: f32, heel: J, ball: J| {
        // Toes give the direction, the shin gives the side.
        let fwd = axis(heel, ball).normalize_or(shin * Vec3::NEG_Z);
        let right = shin * Quat::from_rotation_y(toe_yaw(shin, fwd)) * Vec3::X;
        let right = (right - fwd * right.dot(fwd)).normalize_or(fwd.any_orthonormal_vector());
        turn(&BodyFrame { right, up: right.cross(fwd), fwd }) * Quat::from_rotation_z(tilt)
    };
    [
        (g(J::Pelvis), pelvis),
        (g(J::SpineLower), spine(J::SpineLower, J::SpineMid, 1.0 / 3.0)),
        (g(J::SpineMid), spine(J::SpineMid, J::Chest, 2.0 / 3.0)),
        (g(J::Chest), chest),
        (g(J::Neck), roll(neck, tw.neck * middle)),
        (g(J::ShoulderL), ul),
        (g(J::ShoulderR), ur),
        (g(J::ElbowL), roll(hang(ul, J::ElbowL, J::WristL), tw.forearm[0] * middle)),
        (g(J::ElbowR), roll(hang(ur, J::ElbowR, J::WristR), tw.forearm[1] * middle)),
        (g(J::HipL), roll(tl, tw.thigh[0] * middle)),
        (g(J::HipR), roll(tr, tw.thigh[1] * middle)),
        (g(J::KneeL), roll(sl, tw.shin[0] * middle)),
        (g(J::KneeR), roll(sr, tw.shin[1] * middle)),
        (g(J::AnkleL), foot(roll(sl, tw.shin[0]), tw.foot_roll[0], J::HeelL, J::BallL)),
        (g(J::AnkleR), foot(roll(sr, tw.shin[1]), tw.foot_roll[1], J::HeelR, J::BallR)),
    ]
}

/// The pose the pieces are modelled in: standing, arms and legs straight down, spine curve of the rest pose.
pub fn bind_pose(p: &Proportions) -> Pose {
    use Joint as J;
    let mut pose = crate::relaxed_pose(p);
    let d = BodyDims::from(p);
    for (sh, el, wr, ft, hip, kn, an) in [
        (J::ShoulderL, J::ElbowL, J::WristL, J::FingerTipL, J::HipL, J::KneeL, J::AnkleL),
        (J::ShoulderR, J::ElbowR, J::WristR, J::FingerTipR, J::HipR, J::KneeR, J::AnkleR),
    ] {
        let mut at = pose.get(sh);
        for (j, l) in [(el, d.upper_arm), (wr, d.forearm), (ft, d.hand)] {
            at.y -= l;
            pose.set(j, at);
        }
        let (h, a) = (pose.get(hip), Vec3::new(pose.get(hip).x * 1.05, d.ankle_y, 0.0));
        pose.set(an, a);
        pose.set(kn, h.lerp(a, 0.52));
    }
    pose
}

/// Which pieces a drawn body is made of, in the frame of their bones and at the height of `shapes()[i]`: the right side comes
/// from the table, the left side is its mirror image. Scale by `index_of(..).1` and place with [`bones`].
pub fn drawn_pieces(i: usize) -> Vec<(Bone, co_mesh::figure::Piece, co_mesh::PMesh)> {
    use co_mesh::figure::Piece as P;
    let frames = bones(&bind_pose(&all()[i]));
    let mut out = vec![];
    for (piece, m) in co_mesh::figure::pieces(&shapes()[i], 0.0) {
        let (l, r) = match piece {
            P::Pelvis => (None, Bone::Pelvis),
            P::Belly => (None, Bone::Belly),
            P::Ribs => (None, Bone::Ribs),
            P::Chest => (None, Bone::Chest),
            P::Neck => (None, Bone::Neck),
            P::UpperArm => (Some(Bone::UpperArmL), Bone::UpperArmR),
            P::Forearm => (Some(Bone::ForearmL), Bone::ForearmR),
            P::Thigh => (Some(Bone::ThighL), Bone::ThighR),
            P::Shin => (Some(Bone::ShinL), Bone::ShinR),
            P::Boot => (Some(Bone::FootL), Bone::FootR),
        };
        let mut fix = |b: Bone, mut m: co_mesh::PMesh| {
            let (o, q) = frames[b as usize];
            m.transform(glam::Affine3A::from_quat(q.inverse()) * glam::Affine3A::from_translation(-o));
            out.push((b, piece, m));
        };
        if let Some(l) = l {
            fix(l, m.mirror_x());
        }
        fix(r, m);
    }
    out
}
