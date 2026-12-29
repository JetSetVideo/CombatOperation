//! MOTION7 (wave 6, row E7, ANIM-9): what a dog does to the people round it. The handler holds the line at his left hip, leans
//! back when the dog strains, opens the clip and points; the bitten agent puts his left forearm between the dog and his throat
//! and whips it off. Laid over the finished pose: legs and gun hand stay what they were.
use crate::ik::two_bone;
use crate::skeleton::Skeleton;
use co_body::{Joint, Pose};
use glam::{Quat, Vec3};

/// Seconds of the release: hand on the collar at 0.5, clip open at 0.7, arm points at 0.8, down again at the end.
pub const RELEASE_S: f32 = 1.5;
/// Seconds of the shake-off; the dog leaves the arm at 0.42.
pub const SHAKE_S: f32 = 0.60;
/// Top speed of a man with a dog on his arm, m/s.
pub const BITTEN_MS: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// Dog on the line; `strain` 0..1.
    Line { strain: f32 },
    /// `t` s since he reached for the clip.
    Release { t: f32 },
    /// `t` s since the bite, `shake` s since the press.
    Bitten { t: f32, shake: Option<f32> },
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

const UPPER: [Joint; 16] = {
    use Joint::*;
    [SpineLower, SpineMid, Chest, Neck, Head, HeadTop, ClavicleL, ClavicleR, ShoulderL, ShoulderR, ElbowL, ElbowR, WristL, WristR, FingerTipL, FingerTipR]
};

/// Turn everything over the hips about the pelvis.
fn turn(p: &mut Pose, q: Quat) {
    let c = p.get(Joint::Pelvis);
    UPPER.into_iter().for_each(|j| p.set(j, c + q * (p.get(j) - c)));
}

/// Bend the knees: hips and all above them `d` m lower, feet where they are.
fn dip(sk: &Skeleton, p: &mut Pose, d: f32) {
    use Joint::*;
    for j in UPPER.into_iter().chain([Pelvis, HipL, HipR]) {
        p.set(j, p.get(j) + Vec3::new(0.0, -d, 0.9 * d)); // the seat goes back, or the ankles pay
    }
    for (h, k, a) in [(HipL, KneeL, AnkleL), (HipR, KneeR, AnkleR)] {
        let front = (p.get(k) - (p.get(h) + p.get(a)) * 0.5).normalize_or_zero() * 0.3 + Vec3::NEG_Z;
        let (knee, _) = two_bone(p.get(h), p.get(a), sk.thigh, sk.shin, front);
        p.set(k, knee);
    }
}

/// Put the left palm at `palm` (as far as the arm goes), fingers along `dir`, by the share `w` from where it is.
fn left_hand(sk: &Skeleton, p: &mut Pose, palm: Vec3, dir: Vec3, pole: Vec3, w: f32) {
    use Joint::*;
    let (sh, el, wr, ft) = (p.get(ShoulderL), p.get(ElbowL), p.get(WristL), p.get(FingerTipL));
    let was = (ft - wr).normalize_or(Vec3::NEG_Y);
    let d = Quat::IDENTITY.slerp(Quat::from_rotation_arc(was, dir.normalize_or(was)), w) * was;
    let goal = wr.lerp(palm - dir.normalize_or(was) * (0.42 * sk.hand), w);
    let bend = (el - (sh + wr) * 0.5).normalize_or(pole).lerp(pole.normalize_or(Vec3::NEG_Y), w);
    // Never folded past 142 deg.
    let v = goal - sh;
    let (a, b) = (sk.upper_arm, sk.forearm);
    let dmin = (a * a + b * b + 2.0 * a * b * 142f32.to_radians().cos()).sqrt();
    let goal = sh + v.normalize_or(Vec3::NEG_Z) * v.length().clamp(dmin, (a + b) * 0.995);
    let (e, w2) = two_bone(sh, goal, a, b, bend);
    p.set(ElbowL, e);
    p.set(WristL, w2);
    p.set(FingerTipL, w2 + d * sk.hand);
}

/// Lay `hold` over the pose. `dog` = collar ring (line, release) or the dog's chest (bitten), local to the man. `w` fades it in and out.
pub fn apply(sk: &Skeleton, p: &mut Pose, hold: Hold, dog: Vec3, w: f32) {
    let w = smooth(w);
    if w <= 0.0 {
        return;
    }
    let s = sk.s;
    let away = -dog.with_y(0.0).normalize_or(Vec3::NEG_X);
    // Leaning toward `d` = turning about the axis across it.
    let lean = |d: Vec3, deg: f32| Quat::from_axis_angle(Vec3::Y.cross(d).normalize_or(Vec3::X), deg.to_radians());
    let pel = p.get(Joint::Pelvis);
    let hip = pel + Vec3::new(-(sk.hip_half + 0.09 * s), 0.02 * s, -0.10 * s);
    match hold {
        Hold::Line { strain } => {
            let k = smooth(strain);
            turn(p, lean(away, 8.0 * k * w));
            let sh = p.get(Joint::ShoulderL);
            // 160 deg at the elbow.
            let (a, b) = (sk.upper_arm, sk.forearm);
            let reach = (a * a + b * b + 2.0 * a * b * 20f32.to_radians().cos()).sqrt();
            let to = (dog - sh).normalize_or(Vec3::NEG_Y);
            let taut = sh + to * (reach + 0.42 * sk.hand);
            left_hand(sk, p, hip.lerp(taut, k), (dog - hip).normalize_or(Vec3::NEG_Y).lerp(to, k), Vec3::new(-0.8, -0.2, 0.6), w);
        }
        Hold::Release { t } => {
            // Down to the collar, clip, up and out.
            let down = smooth(t / 0.45) * (1.0 - smooth((t - 0.62) / 0.18));
            let point = smooth((t - 0.62) / 0.18) * (1.0 - smooth((t - (RELEASE_S - 0.35)) / 0.35));
            let rest = 1.0 - smooth((t - (RELEASE_S - 0.35)) / 0.35);
            // More forward than sideways: he bows over the dog.
            dip(sk, p, 0.13 * s * down * w);
            turn(p, lean((dog.with_y(0.0).normalize_or(Vec3::NEG_X) + Vec3::NEG_Z * 1.2).normalize_or(Vec3::NEG_Z), 42.0 * down * w));
            let sh = p.get(Joint::ShoulderL);
            let far = sh + Vec3::new(-0.10, 0.02, -1.0).normalize() * ((sk.upper_arm + sk.forearm) * 0.99 + 0.42 * sk.hand);
            let at = hip.lerp(dog, down).lerp(far, point);
            let dir = (dog - sh).normalize_or(Vec3::NEG_Y).lerp(Vec3::NEG_Z, point);
            left_hand(sk, p, at, dir, Vec3::new(-0.8, -0.3, 0.5), w * rest);
        }
        Hold::Bitten { t, shake } => {
            let up = smooth(t / 0.15);
            let side = if dog.x < 0.0 { 1.0 } else { -1.0 }; // + = the dog is on his left
            let (mut yaw, mut free) = (0.0, 0.0);
            if let Some(u) = shake {
                yaw = 40.0 * smooth(u / 0.20) - 60.0 * smooth((u - 0.20) / 0.20) + 20.0 * smooth((u - 0.42) / 0.18);
                free = smooth((u - 0.24) / 0.18) * (1.0 - smooth((u - 0.44) / 0.16));
            }
            turn(p, Quat::from_rotation_y((yaw * side * w).to_radians()) * lean(away, 12.0 * up * w));
            let (sh, chest, neck) = (p.get(Joint::ShoulderL), p.get(Joint::Chest), p.get(Joint::Neck));
            let right = (p.get(Joint::ShoulderR) - sh).normalize_or(Vec3::X);
            let up_ax = (neck - chest).normalize_or(Vec3::Y);
            let front = up_ax.cross(right).normalize_or(Vec3::NEG_Z);
            // Forearm across the chest, elbow at about 80 deg, a hand's breadth before the collar bones.
            let guard = sh + right * (0.24 * s) + front * (0.32 * s) - up_ax * (0.21 * s);
            let flung = sh + (front * 0.9 - right * 0.6 * side - up_ax * 0.1).normalize_or(front) * (sk.upper_arm + sk.forearm + 0.4 * sk.hand);
            left_hand(sk, p, guard.lerp(flung, free), right.lerp(front, free), -right * 0.6 - up_ax * 0.7, w * up);
        }
    }
}
