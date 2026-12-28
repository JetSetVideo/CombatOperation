//! Lane DOG (wave 6, E7, SCULPT-7): the shepherd's skeleton, bone frames and hit capsules. The skin is in `dog/mesh.rs`.
//!
//! Space: dog-local metres, origin on the ground under the withers, facing -Z, +Y up, +X = the dog's right.
//! `co_motion::quad` writes a [`DogPose`], [`skin_matrices`] turns it into one matrix per [`DogBone`]; tests, previews and
//! the game all go through that one function. No dog dies: nothing here knows a ragdoll.
use co_core::{BodyPart, Capsule};
use glam::{Affine3A, Mat3, Quat, Vec3};

pub mod mesh;

/// Height at the withers, metres.
pub const W: f32 = 0.63;
pub const MASS_KG: f32 = 34.0;
/// Collar to hand, metres (MIL: 60 inches).
pub const LEASH_M: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DogJoint {
    Withers,
    MidBack,
    Loin,
    TailRoot,
    TailMid,
    TailTip,
    NeckBase,
    Skull,
    Nose,
    Jaw,
    EarL,
    EarR,
    ShoulderL,
    ElbowL,
    WristL,
    PawL,
    ShoulderR,
    ElbowR,
    WristR,
    PawR,
    HipL,
    StifleL,
    HockL,
    HindPawL,
    HipR,
    StifleR,
    HockR,
    HindPawR,
}
use DogJoint as J;

impl DogJoint {
    pub const COUNT: usize = 28;
}

/// Legs in the order of ANIM-8's gait table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Leg {
    LH,
    LF,
    RH,
    RF,
}

impl Leg {
    pub const ALL: [Leg; 4] = [Leg::LH, Leg::LF, Leg::RH, Leg::RF];
    pub fn fore(self) -> bool {
        matches!(self, Leg::LF | Leg::RF)
    }
    /// -1 = left, +1 = right.
    pub fn side(self) -> f32 {
        if matches!(self, Leg::LH | Leg::LF) { -1.0 } else { 1.0 }
    }
    /// Shoulder, elbow, wrist, paw / hip, stifle, hock, paw.
    pub fn joints(self) -> [DogJoint; 4] {
        match self {
            Leg::LF => [J::ShoulderL, J::ElbowL, J::WristL, J::PawL],
            Leg::RF => [J::ShoulderR, J::ElbowR, J::WristR, J::PawR],
            Leg::LH => [J::HipL, J::StifleL, J::HockL, J::HindPawL],
            Leg::RH => [J::HipR, J::StifleR, J::HockR, J::HindPawR],
        }
    }
}

/// One frame of the dog, dog-local.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DogPose {
    pub j: [Vec3; DogJoint::COUNT],
    /// Turn of the three rigid parts from rest.
    pub pelvis: Quat,
    pub chest: Quat,
    pub head: Quat,
    /// Turn of each paw from flat and straight ahead, by `Leg`.
    pub toes: [Quat; 4],
    /// Extra roll of the loose skin on loin, mid-back, chest, neck (the shake), radians.
    pub coat: [f32; 4],
}

impl DogPose {
    pub fn get(&self, j: DogJoint) -> Vec3 {
        self.j[j as usize]
    }
    pub fn set(&mut self, j: DogJoint, p: Vec3) {
        self.j[j as usize] = p;
    }
    /// Middle of the pelvis.
    pub fn hips(&self) -> Vec3 {
        (self.get(J::HipL) + self.get(J::HipR)) * 0.5
    }
    /// Where the jaws close.
    pub fn bite_point(&self) -> Vec3 {
        head_point(self, BITE)
    }
}

/// (forward of the withers, up, outward) in withers heights -> dog-local metres, `side` -1 = left.
pub fn at(x: f32, y: f32, out: f32, side: f32) -> Vec3 {
    Vec3::new(out * side, y, -x) * W
}

/// Points of the rigid parts, in withers heights, relative to the part's origin (chest: withers; head: skull base).
pub(crate) const SCAPULA_TOP: (f32, f32, f32) = (0.02, -0.03, 0.085);
pub const JAW_HINGE: (f32, f32, f32) = (0.11, -0.035, 0.0);
pub const EAR_ROOT: (f32, f32, f32) = (0.040, 0.085, 0.072);
const BITE: (f32, f32, f32) = (0.31, -0.03, 0.0);
/// Leash ring, relative to the neck bone: share of the neck's length, then metres below its axis.
const RING: (f32, f32) = (0.50, 0.133);

/// Standing alert (SCULPT-7's table; widths and tail are ours).
pub fn rest_pose() -> DogPose {
    let mut j = [Vec3::ZERO; DogJoint::COUNT];
    let mut set = |k: DogJoint, x, y, out, side| j[k as usize] = at(x, y, out, side);
    set(J::Withers, 0.0, 1.0, 0.0, 1.0);
    set(J::MidBack, -0.30, 0.965, 0.0, 1.0);
    set(J::Loin, -0.54, 0.93, 0.0, 1.0);
    set(J::TailRoot, -0.84, 0.86, 0.0, 1.0);
    set(J::TailMid, -0.98, 0.59, 0.0, 1.0);
    set(J::TailTip, -1.07, 0.29, 0.0, 1.0);
    set(J::NeckBase, 0.14, 0.93, 0.0, 1.0);
    set(J::Skull, 0.38, 1.22, 0.0, 1.0);
    set(J::Nose, 0.78, 1.20, 0.0, 1.0);
    set(J::Jaw, 0.70, 1.145, 0.0, 1.0);
    for (side, ear, f, h) in [(-1.0, J::EarL, Leg::LF, Leg::LH), (1.0, J::EarR, Leg::RF, Leg::RH)] {
        set(ear, 0.415, 1.485, 0.100, side);
        for (k, p) in f.joints().into_iter().zip([(0.22, 0.72, 0.135), (0.0, 0.53, 0.14), (0.02, 0.20, 0.125), (0.06, 0.0, 0.125)]) {
            set(k, p.0, p.1, p.2, side);
        }
        for (k, p) in h.joints().into_iter().zip([(-0.72, 0.80, 0.105), (-0.60, 0.49, 0.145), (-0.94, 0.26, 0.12), (-0.90, 0.0, 0.12)]) {
            set(k, p.0, p.1, p.2, side);
        }
    }
    DogPose { j, pelvis: Quat::IDENTITY, chest: Quat::IDENTITY, head: Quat::IDENTITY, toes: [Quat::IDENTITY; 4], coat: [0.0; 4] }
}

/// Bone lengths, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DogDims {
    /// Scapula, humerus, forearm, pastern.
    pub fore: [f32; 4],
    /// Thigh, shin, rear pastern.
    pub hind: [f32; 3],
    pub neck: f32,
}

pub fn dims() -> DogDims {
    let r = rest_pose();
    let d = |a: DogJoint, b: DogJoint| r.get(a).distance(r.get(b));
    DogDims {
        fore: [scapula_top(&r, 1.0).distance(r.get(J::ShoulderR)), d(J::ShoulderR, J::ElbowR), d(J::ElbowR, J::WristR), d(J::WristR, J::PawR)],
        hind: [d(J::HipR, J::StifleR), d(J::StifleR, J::HockR), d(J::HockR, J::HindPawR)],
        neck: d(J::NeckBase, J::Skull),
    }
}

/// Top of the shoulder blade: it hangs in muscle beside the withers.
pub fn scapula_top(p: &DogPose, side: f32) -> Vec3 {
    p.get(J::Withers) + p.chest * at(SCAPULA_TOP.0, SCAPULA_TOP.1, SCAPULA_TOP.2, side)
}

fn head_point(p: &DogPose, k: (f32, f32, f32)) -> Vec3 {
    p.get(J::Skull) + p.head * at(k.0, k.1, k.2, 1.0)
}

/// Offset of the biting point from the skull base, head unturned.
pub fn bite_offset() -> Vec3 {
    at(BITE.0, BITE.1, BITE.2, 1.0)
}

/// Leash ring on the collar, under the throat.
pub fn collar_ring(p: &DogPose) -> Vec3 {
    let (o, q) = frame(p, DogBone::Neck);
    o + q * Vec3::new(0.0, RING.0 * p.get(J::NeckBase).distance(p.get(J::Skull)), -RING.1)
}

/// Every bone the skin hangs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum DogBone {
    Pelvis,
    Loin,
    Mid,
    Chest,
    Neck,
    Head,
    Jaw,
    EarL,
    EarR,
    Tail1,
    Tail2,
    ScapulaL,
    HumerusL,
    ForearmL,
    PasternL,
    ToesL,
    ScapulaR,
    HumerusR,
    ForearmR,
    PasternR,
    ToesR,
    ThighL,
    ShinL,
    RearPasternL,
    HindToesL,
    ThighR,
    ShinR,
    RearPasternR,
    HindToesR,
}
use DogBone as B;

impl DogBone {
    pub const COUNT: usize = 29;
    pub const ALL: [DogBone; Self::COUNT] = [
        B::Pelvis, B::Loin, B::Mid, B::Chest, B::Neck, B::Head, B::Jaw, B::EarL, B::EarR, B::Tail1, B::Tail2, B::ScapulaL, B::HumerusL, B::ForearmL,
        B::PasternL, B::ToesL, B::ScapulaR, B::HumerusR, B::ForearmR, B::PasternR, B::ToesR, B::ThighL, B::ShinL, B::RearPasternL, B::HindToesL,
        B::ThighR, B::ShinR, B::RearPasternR, B::HindToesR,
    ];
    /// Bones of a leg, top to toes (fore: scapula first, hind: thigh first).
    pub fn of_leg(l: Leg) -> &'static [DogBone] {
        match l {
            Leg::LF => &[B::ScapulaL, B::HumerusL, B::ForearmL, B::PasternL, B::ToesL],
            Leg::RF => &[B::ScapulaR, B::HumerusR, B::ForearmR, B::PasternR, B::ToesR],
            Leg::LH => &[B::ThighL, B::ShinL, B::RearPasternL, B::HindToesL],
            Leg::RH => &[B::ThighR, B::ShinR, B::RearPasternR, B::HindToesR],
        }
    }
}

/// +Y along `dir`, +X as near to `right` as it gets. -Z is then the belly side of the spine and the rear of a leg.
fn along(dir: Vec3, right: Vec3) -> Quat {
    let y = dir.normalize_or(Vec3::Y);
    let x = (right - y * right.dot(y)).try_normalize().unwrap_or_else(|| y.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// Origin and turn of a bone.
pub fn frame(p: &DogPose, b: DogBone) -> (Vec3, Quat) {
    let g = |j: DogJoint| p.get(j);
    let (pr, cr, hr) = (p.pelvis * Vec3::X, p.chest * Vec3::X, p.head * Vec3::X);
    let seg = |a: Vec3, b: Vec3, right: Vec3| (a, along(b - a, right));
    let roll = |f: (Vec3, Quat), a: f32| (f.0, f.1 * Quat::from_rotation_y(a));
    let leg = |l: Leg, i: usize, right: Vec3| {
        let k = l.joints();
        seg(g(k[i]), g(k[i + 1]), right)
    };
    let toes = |l: Leg| (g(l.joints()[3]), p.toes[l as usize]);
    match b {
        B::Pelvis => (p.hips(), p.pelvis),
        B::Loin => roll(seg(g(J::Loin), g(J::MidBack), pr.lerp(cr, 0.35)), p.coat[0]),
        B::Mid => roll(seg(g(J::MidBack), g(J::Withers), pr.lerp(cr, 0.7)), p.coat[1]),
        B::Chest => (g(J::Withers), p.chest * Quat::from_rotation_z(-p.coat[2])),
        B::Neck => roll(seg(g(J::NeckBase), g(J::Skull), cr.lerp(hr, 0.5)), p.coat[3]),
        B::Head => (g(J::Skull), p.head),
        B::Jaw => seg(head_point(p, JAW_HINGE), g(J::Jaw), hr),
        B::EarL | B::EarR => {
            let (s, tip) = if b == B::EarL { (-1.0, J::EarL) } else { (1.0, J::EarR) };
            seg(g(J::Skull) + p.head * at(EAR_ROOT.0, EAR_ROOT.1, EAR_ROOT.2, s), g(tip), hr)
        }
        B::Tail1 => seg(g(J::TailRoot), g(J::TailMid), pr),
        B::Tail2 => seg(g(J::TailMid), g(J::TailTip), pr),
        B::ScapulaL => seg(scapula_top(p, -1.0), g(J::ShoulderL), cr),
        B::ScapulaR => seg(scapula_top(p, 1.0), g(J::ShoulderR), cr),
        B::HumerusL => leg(Leg::LF, 0, cr),
        B::ForearmL => leg(Leg::LF, 1, cr),
        B::PasternL => leg(Leg::LF, 2, cr),
        B::HumerusR => leg(Leg::RF, 0, cr),
        B::ForearmR => leg(Leg::RF, 1, cr),
        B::PasternR => leg(Leg::RF, 2, cr),
        B::ThighL => leg(Leg::LH, 0, pr),
        B::ShinL => leg(Leg::LH, 1, pr),
        B::RearPasternL => leg(Leg::LH, 2, pr),
        B::ThighR => leg(Leg::RH, 0, pr),
        B::ShinR => leg(Leg::RH, 1, pr),
        B::RearPasternR => leg(Leg::RH, 2, pr),
        B::ToesL => toes(Leg::LF),
        B::ToesR => toes(Leg::RF),
        B::HindToesL => toes(Leg::LH),
        B::HindToesR => toes(Leg::RH),
    }
}

/// Inverse bind matrices.
pub fn bind() -> [Affine3A; DogBone::COUNT] {
    bone_matrices(&rest_pose()).map(|m| m.inverse())
}

/// Bone frames as matrices, dog-local; with [`bind`] this is what the renderer needs.
pub fn bone_matrices(p: &DogPose) -> [Affine3A; DogBone::COUNT] {
    DogBone::ALL.map(|b| {
        let (t, q) = frame(p, b);
        Affine3A::from_rotation_translation(q, t)
    })
}

/// Rest position -> posed position, per bone.
pub fn skin_matrices(p: &DogPose) -> [Affine3A; DogBone::COUNT] {
    let (b, m) = (bind(), bone_matrices(p));
    std::array::from_fn(|i| m[i] * b[i])
}

/// 16 hit capsules, dog-local (the council's 14 left the hind feet open). They reuse human part names so that no exhaustive match breaks: fore legs are arms.
pub fn hitboxes(p: &DogPose) -> [(BodyPart, Capsule); 16] {
    use BodyPart as P;
    let g = |j: DogJoint| p.get(j);
    let c = |part, a: Vec3, b: Vec3, r: f32| (part, Capsule::new(a, b, r * W));
    let chest = |x, y| g(J::Withers) + p.chest * at(x, y, 0.0, 1.0);
    let pelvis = |x, y| p.hips() + p.pelvis * at(x, y, 0.0, 1.0);
    let down = (p.chest * Vec3::Y).lerp(p.pelvis * Vec3::Y, 0.5) * W;
    let belly = |a: Vec3, d: f32| a - down * d;
    let toe = |l: Leg| g(l.joints()[3]) + p.toes[l as usize] * at(0.05, 0.02, 0.0, 1.0);
    [
        c(P::Head, head_point(p, (0.06, 0.0, 0.0)), head_point(p, (0.34, -0.015, 0.0)), 0.085),
        c(P::Neck, g(J::NeckBase) + p.chest * at(0.03, -0.05, 0.0, 1.0), g(J::Skull), 0.125),
        c(P::Chest, chest(0.08, -0.24), chest(-0.14, -0.23), 0.22),
        c(P::MiddleBack, belly(g(J::MidBack), 0.17), belly(g(J::Withers).lerp(g(J::MidBack), 0.5), 0.20), 0.18),
        c(P::Abdomen, belly(g(J::Loin), 0.12), belly(g(J::MidBack), 0.15), 0.155),
        c(P::Hips, pelvis(-0.05, 0.0), pelvis(0.12, 0.02), 0.145),
        c(P::UpperArmL, g(J::ShoulderL), g(J::ElbowL), 0.075),
        c(P::UpperArmR, g(J::ShoulderR), g(J::ElbowR), 0.075),
        c(P::LowerArmL, g(J::ElbowL), toe(Leg::LF), 0.05),
        c(P::LowerArmR, g(J::ElbowR), toe(Leg::RF), 0.05),
        c(P::UpperLegFrontL, g(J::HipL), g(J::StifleL), 0.115),
        c(P::UpperLegFrontR, g(J::HipR), g(J::StifleR), 0.115),
        c(P::LowerLegFrontL, g(J::StifleL), g(J::HockL), 0.05),
        c(P::LowerLegFrontR, g(J::StifleR), g(J::HockR), 0.05),
        c(P::LowerLegBackL, g(J::HockL), toe(Leg::LH), 0.045),
        c(P::LowerLegBackR, g(J::HockR), toe(Leg::RH), 0.045),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rest_is_the_council_table_and_binds_to_itself() {
        let r = rest_pose();
        assert!((r.get(J::Withers).y - 0.63).abs() < 1e-6);
        assert!(r.get(J::PawL).y.abs() < 1e-6 && r.get(J::HindPawR).y.abs() < 1e-6);
        for m in skin_matrices(&r) {
            for p in [Vec3::ZERO, Vec3::new(0.3, 0.5, -0.4)] {
                assert!(m.transform_point3(p).distance(p) < 1e-5);
            }
        }
        for (l, x) in [(J::EarL, J::EarR), (J::ElbowL, J::ElbowR), (J::HockL, J::HockR)] {
            assert_eq!(r.get(l) * Vec3::new(-1.0, 1.0, 1.0), r.get(x));
        }
    }

    #[test]
    fn collar_ring_sits_under_the_throat() {
        let r = collar_ring(&rest_pose());
        assert!(r.x.abs() < 1e-4 && r.z < -0.12 && (0.45..0.75).contains(&r.y), "{r}");
    }
}
