//! MOTION7: whole-body poses from joint angles (roll, get-ups, sleep, collapse). Keys are blended as ANGLES, so bone lengths
//! hold and a limit kept by two keys is kept between them. Built round the pelvis, then turned and laid on the ground.
use crate::ik::two_bone;
use crate::skeleton::Skeleton;
use co_body::{Joint, Pose, Proportions};
use glam::{Quat, Vec3};

/// Degrees. Pairs are [left, right]. Flexion bends forward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fold {
    pub trunk: f32,
    /// Side bend (+ = right) and twist (+ = left) of the trunk.
    pub side: f32,
    pub twist: f32,
    pub neck: f32,
    pub neck_yaw: f32,
    /// Head toward the right shoulder = +.
    pub neck_side: f32,
    pub hip: [f32; 2],
    /// Thigh away from the midline.
    pub spread: [f32; 2],
    pub knee: [f32; 2],
    /// Toes up = +.
    pub ankle: [f32; 2],
    /// Palms.
    pub hand: [Hand; 2],
    /// Direction from the wrist to the finger tips, chest frame (right, up, forward).
    pub point: [Vec3; 2],
    /// Elbow direction, chest frame.
    pub elbow: [Vec3; 2],
}

/// Where a palm goes: metres (x body scale) from the chest joint in the chest frame (right, up, forward), or from the middle
/// of the knees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub at: Vec3,
    /// 0 = measured from the chest, 1 = from the knees.
    pub knees: f32,
}

impl Hand {
    pub const fn chest(x: f32, y: f32, z: f32) -> Self {
        Self { at: Vec3::new(x, y, z), knees: 0.0 }
    }
    pub const fn knees(x: f32, y: f32, z: f32) -> Self {
        Self { at: Vec3::new(x, y, z), knees: 1.0 }
    }
}

impl Default for Fold {
    fn default() -> Self {
        Self {
            trunk: 0.0,
            side: 0.0,
            twist: 0.0,
            neck: 0.0,
            neck_yaw: 0.0,
            neck_side: 0.0,
            hip: [0.0; 2],
            spread: [2.0; 2],
            knee: [5.0; 2],
            ankle: [0.0; 2],
            hand: [Hand::chest(-0.24, -0.45, 0.05), Hand::chest(0.24, -0.45, 0.05)],
            point: [Vec3::new(0.0, -1.0, 0.1); 2],
            elbow: [Vec3::new(-0.5, -0.2, -1.0), Vec3::new(0.5, -0.2, -1.0)],
        }
    }
}

impl Fold {
    pub fn lerp(&self, b: &Fold, u: f32) -> Fold {
        let f = |x: f32, y: f32| x + (y - x) * u;
        let p = |x: [f32; 2], y: [f32; 2]| [f(x[0], y[0]), f(x[1], y[1])];
        let v = |x: [Vec3; 2], y: [Vec3; 2]| [x[0].lerp(y[0], u), x[1].lerp(y[1], u)];
        let h = |x: Hand, y: Hand| Hand { at: x.at.lerp(y.at, u), knees: f(x.knees, y.knees) };
        Fold {
            trunk: f(self.trunk, b.trunk),
            side: f(self.side, b.side),
            twist: f(self.twist, b.twist),
            neck: f(self.neck, b.neck),
            neck_yaw: f(self.neck_yaw, b.neck_yaw),
            neck_side: f(self.neck_side, b.neck_side),
            hip: p(self.hip, b.hip),
            spread: p(self.spread, b.spread),
            knee: p(self.knee, b.knee),
            ankle: p(self.ankle, b.ankle),
            hand: [h(self.hand[0], b.hand[0]), h(self.hand[1], b.hand[1])],
            point: v(self.point, b.point),
            elbow: v(self.elbow, b.elbow),
        }
    }

    /// Joints round the pelvis at the origin, upright pelvis, facing -Z.
    pub fn build(&self, sk: &Skeleton) -> [Vec3; Joint::COUNT] {
        use Joint::*;
        let s = sk.s;
        let mut j = [Vec3::ZERO; Joint::COUNT];
        let rx = |d: f32| Quat::from_rotation_x(-d.to_radians());
        let trunk = |k: f32, ky: f32| Quat::from_rotation_y((self.twist * ky).to_radians()) * Quat::from_rotation_z((-self.side * k).to_radians()) * rx(self.trunk * k);
        let mut cur = Vec3::ZERO;
        for (l, (jt, k)) in [(SpineLower, 0.15), (SpineMid, 0.5), (Chest, 0.9), (Neck, 1.1)].into_iter().enumerate() {
            cur += trunk(k, crate::turn::TWIST_SHARE[l]) * Vec3::Y * sk.spine[l];
            j[jt.index()] = cur;
        }
        let qc = trunk(1.0, 1.0);
        let (r, u, f) = (qc * Vec3::X, qc * Vec3::Y, qc * Vec3::NEG_Z);
        let neck = cur;
        let tilt = |k: f32| Quat::from_rotation_z((-self.neck_side * k).to_radians());
        let qh = qc * tilt(1.0) * Quat::from_rotation_y(self.neck_yaw.to_radians()) * rx(self.neck);
        let qn = qc * tilt(0.6) * rx(self.neck * 0.5);
        let head = neck + qn * Vec3::Y * sk.spine[4];
        j[Head.index()] = head;
        j[HeadTop.index()] = head + qh * Vec3::Y * sk.spine[5];
        let ankle_mid = |a: Vec3, b: Vec3| (a + b) * 0.5;
        for (i, side, h, k, a, he, b, t) in [(0usize, -1.0f32, HipL, KneeL, AnkleL, HeelL, BallL, ToeTipL), (1, 1.0, HipR, KneeR, AnkleR, HeelR, BallR, ToeTipR)] {
            let hip = Vec3::new(side * sk.hip_half, -sk.hip_drop, 0.0);
            // Spread after the flexion: the thigh turns outward about the body's up for a flexed hip, about its forward for a straight one.
            let (sf, cf) = self.hip[i].to_radians().sin_cos();
            let out = side * self.spread[i].to_radians();
            let q = Quat::from_axis_angle((Vec3::Y * sf + Vec3::NEG_Z * -cf).normalize_or(Vec3::Y), -out) * Quat::from_rotation_x(self.hip[i].to_radians());
            let knee = hip + q * Vec3::NEG_Y * sk.thigh;
            let qs = q * Quat::from_rotation_x(-self.knee[i].to_radians());
            let ankle = knee + qs * Vec3::NEG_Y * sk.shin;
            let qf = qs * Quat::from_rotation_x(self.ankle[i].to_radians());
            let heel_d = Vec3::new(0.0, -sk.ankle_h, sk.heel_back);
            let ball_d = Vec3::new(0.0, -sk.ankle_h, -sk.ball_fwd);
            j[h.index()] = hip;
            j[k.index()] = knee;
            j[a.index()] = ankle;
            j[he.index()] = ankle + qf * heel_d;
            j[b.index()] = ankle + qf * ball_d;
            j[t.index()] = ankle + qf * (ball_d + Vec3::NEG_Z * sk.toe_len);
        }
        let knees = ankle_mid(j[KneeL.index()], j[KneeR.index()]);
        let chest = j[Chest.index()];
        for (i, side, c, sh, e, w, t) in [(0usize, -1.0f32, ClavicleL, ShoulderL, ElbowL, WristL, FingerTipL), (1, 1.0, ClavicleR, ShoulderR, ElbowR, WristR, FingerTipR)] {
            j[c.index()] = neck - u * sk.clav_drop + r * (side * sk.clav_half);
            let shoulder = neck - u * sk.shoulder_drop + r * (side * sk.shoulder_half);
            j[sh.index()] = shoulder;
            let hd = self.hand[i];
            let local = (r * hd.at.x + u * hd.at.y + f * hd.at.z) * s;
            // From the knees the offset is in the pelvis frame: they move with it, not with the chest.
            let local_k = Vec3::new(hd.at.x, hd.at.y, -hd.at.z) * s;
            let palm = (chest + local).lerp(knees + local_k, hd.knees);
            let d = (r * self.point[i].x + u * self.point[i].y + f * self.point[i].z).normalize_or(-u);
            let pole = r * self.elbow[i].x + u * self.elbow[i].y + f * self.elbow[i].z;
            // No elbow past 142 deg: a palm that is too near moves out along its own direction from the shoulder.
            let (la, lb) = (sk.upper_arm, sk.forearm);
            let dmin = (la * la + lb * lb - 2.0 * la * lb * 38f32.to_radians().cos()).sqrt();
            let mut wrist = palm - d * crate::locomotion::PALM_AT * sk.hand;
            let v = wrist - shoulder;
            if v.length() < dmin {
                wrist = shoulder + v.normalize_or(f) * dmin;
            }
            let (el, wr) = two_bone(shoulder, wrist, la, lb, pole);
            j[e.index()] = el;
            j[w.index()] = wr;
            j[t.index()] = wr + d * sk.hand;
        }
        j
    }
}

/// Keys (time, value) with a smooth step between neighbours.
pub fn key_at<T: Copy>(keys: &[(f32, T)], t: f32, mix: impl Fn(&T, &T, f32) -> T) -> T {
    if t <= keys[0].0 {
        return keys[0].1;
    }
    for w in keys.windows(2) {
        if t <= w[1].0 {
            let u = ((t - w[0].0) / (w[1].0 - w[0].0).max(1e-4)).clamp(0.0, 1.0);
            return mix(&w[0].1, &w[1].1, u * u * (3.0 - 2.0 * u));
        }
    }
    keys[keys.len() - 1].1
}

/// Lowest and highest point of the hit capsules of a pose.
pub fn extent(pose: &Pose, props: &Proportions) -> (f32, f32) {
    let mut v = Vec::with_capacity(39);
    co_body::hitboxes_into(pose, props, &mut v);
    v.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (_, c)| (lo.min(c.a.y.min(c.b.y) - c.radius), hi.max(c.a.y.max(c.b.y) + c.radius)))
}

/// Turn the joints by `q` about the pelvis and lay them on the ground plane (character-local y = 0): the lowest capsule
/// touches it. `at` = horizontal place of the pelvis.
pub fn lay(j: [Vec3; Joint::COUNT], q: Quat, at: Vec3, props: &Proportions) -> Pose {
    let mut p = Pose { joints: j.map(|v| q * v), root_offset: Vec3::ZERO };
    let (lo, _) = extent(&p, props);
    let up = Vec3::new(at.x, -lo + 0.004, at.z);
    for v in p.joints.iter_mut() {
        *v += up;
    }
    p
}
