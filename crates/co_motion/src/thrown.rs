//! MOTION7 (wave 6, B3 + E6, ANIM-5 and -6): a living man who loses his feet. Thrown by a blast or a drum he is a loose body
//! that pulls itself into a ball, lands, lies, turns the way he lies (on his back or his face) and gets up. Darted he sinks to
//! his knees, sits back, tips over and sleeps on his side. [`Fall`] is the whole clock; the client gives it walls and ground
//! and draws [`Fall::joints`] (world) while [`Fall::loose`], else the local [`Fall::pose`].
use crate::fold::{extent, key_at, lay, Fold, Hand};
use crate::locomotion::{basis, to_world};
use crate::ragdoll::Ragdoll;
use crate::skeleton::Skeleton;
use co_body::{Joint, Pose, Proportions};
use co_core::{Aabb, Rank};
use glam::{Quat, Vec3};
use std::f32::consts::PI;

/// Longest time from the first contact of the trunk until he counts as landed.
pub const SETTLE_S: f32 = 1.2;
/// Slower than this (centre of mass) with the trunk down = landed.
const STILL_MS: f32 = 0.35;
/// He lies this long before he starts to get up.
pub const LIE_S: f32 = 0.35;
/// The council's 1.70 and 1.25 s would need a chest at more than 3 m/s.
pub const SUPINE_S: f32 = 1.85;
pub const PRONE_S: f32 = 1.45;
/// Blend from the way he really lies into the first key.
const TAKE_S: f32 = 0.55;
/// Blend out into the live pose, at the end of the get-up.
const GIVE_S: f32 = 0.30;
pub const COLLAPSE_S: f32 = 1.4;
/// Woken men are slower.
pub const WOKEN: f32 = 1.4;
const BREATH_HZ: f32 = 0.22;
const BREATH_M: f32 = 0.012;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// In the air or still sliding (world joints).
    Fly,
    /// On the floor. A thrown man for a moment (world joints), a sleeper from the first dip of his knees (local).
    Lie,
    /// Getting up (local joints).
    Rise,
}

/// Factor on the get-up time.
pub fn rank_factor(rank: Rank) -> f32 {
    match rank {
        Rank::Recruit => 1.2,
        Rank::Regular => 1.0,
        Rank::Elite => 0.8,
    }
}

#[derive(Clone, Debug)]
pub struct Fall {
    pub phase: Phase,
    /// Seconds since it began, and since the phase began.
    pub t: f32,
    pub phase_t: f32,
    pub asleep: bool,
    pub rag: Ragdoll,
    pub touched: Option<f32>,
    /// Root and yaw the local poses are drawn from (feet level, under the pelvis).
    pub root: Vec3,
    pub yaw: f32,
    pub supine: bool,
    /// Launch point, for the distance.
    pub from: Vec3,
    /// Time factor of the get-up.
    pub slow: f32,
    /// How he lay when he began to rise (or stood when he began to sink), against the first pose of what follows.
    ease: Option<Ease>,
    /// Sleeper: which way he tips (+1 = right) and how far he turns while he sinks, rad.
    tip: (f32, f32),
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Curled for the flight: chin on the chest, forearms up to the head, knees drawn in.
fn curl() -> Fold {
    Fold {
        trunk: 26.0,
        neck: 30.0,
        hip: [68.0, 54.0],
        spread: [8.0, 8.0],
        knee: [78.0, 62.0],
        ankle: [-12.0, -12.0],
        hand: [Hand::chest(-0.13, 0.22, 0.27), Hand::chest(0.13, 0.20, 0.30)],
        point: [Vec3::new(0.2, 0.9, 0.2), Vec3::new(-0.2, 0.9, 0.2)],
        elbow: [Vec3::new(-0.9, -0.7, 0.3), Vec3::new(0.9, -0.7, 0.3)],
        ..Default::default()
    }
}

/// The first tenth of a second: blown open, back arched, arms trailing.
fn arch() -> Fold {
    Fold {
        trunk: -16.0,
        neck: -10.0,
        hip: [12.0, 28.0],
        spread: [10.0, 10.0],
        knee: [35.0, 25.0],
        ankle: [-25.0, -25.0],
        hand: [Hand::chest(-0.50, 0.05, 0.28), Hand::chest(0.52, 0.12, 0.24)],
        point: [Vec3::new(-0.6, 0.3, 0.6), Vec3::new(0.6, 0.3, 0.6)],
        ..Default::default()
    }
}

/// A key on the floor. Pelvis pitch: +90 = on his back (head behind him), -90 = on his face; roll about his long axis:
/// + = onto his right side.
#[derive(Clone, Copy)]
struct Key {
    fold: Fold,
    pitch: f32,
    roll: f32,
}

fn mix(a: &Key, b: &Key, u: f32) -> Key {
    let f = |x: f32, y: f32| x + (y - x) * u;
    Key { fold: a.fold.lerp(&b.fold, u), pitch: f(a.pitch, b.pitch), roll: f(a.roll, b.roll) }
}

impl Key {
    fn pose(&self, sk: &Skeleton) -> Pose {
        let q = Quat::from_rotation_x(self.pitch.to_radians()) * Quat::from_rotation_y(-self.roll.to_radians());
        lay(self.fold.build(sk), q, Vec3::ZERO, &sk.props)
    }
}

/// Right knee down, the left foot flat, a hand on the raised knee.
fn half_kneel() -> Fold {
    Fold {
        trunk: 18.0,
        neck: -8.0,
        hip: [92.0, 8.0],
        spread: [6.0, 4.0],
        knee: [96.0, 100.0],
        ankle: [4.0, 10.0],
        hand: [Hand::chest(-0.16, -0.30, 0.40), Hand::chest(0.26, -0.34, 0.20)],
        point: [Vec3::new(0.0, -0.4, 0.9), Vec3::new(0.0, -0.7, 0.7)],
        elbow: [Vec3::new(-0.8, -0.3, -0.6), Vec3::new(0.8, -0.2, -0.8)],
        ..Default::default()
    }
}

/// Knees still a little bent; the live pose takes over from here.
fn stand() -> Fold {
    Fold {
        trunk: 12.0,
        neck: -4.0,
        hip: [22.0, 14.0],
        spread: [3.0, 3.0],
        knee: [24.0, 22.0],
        ankle: [10.0, 8.0],
        hand: [Hand::chest(-0.02, -0.18, 0.40), Hand::chest(0.18, -0.24, 0.24)],
        point: [Vec3::new(0.4, -0.3, 0.8), Vec3::new(0.0, -0.4, 0.9)],
        ..Default::default()
    }
}

fn supine_keys() -> [(f32, Key); 5] {
    let flat = Fold {
        trunk: 6.0,
        neck: 14.0,
        hip: [22.0, 12.0],
        spread: [6.0, 8.0],
        knee: [34.0, 18.0],
        ankle: [-22.0, -22.0],
        hand: [Hand::chest(-0.36, -0.32, 0.02), Hand::chest(0.38, -0.30, 0.02)],
        ..Default::default()
    };
    let side = Fold {
        trunk: 24.0,
        twist: 14.0,
        neck: 16.0,
        hip: [84.0, 30.0],
        knee: [92.0, 46.0],
        hand: [Hand::chest(0.05, -0.12, 0.42), Hand::chest(0.30, -0.16, 0.26)],
        point: [Vec3::new(0.4, -0.4, 0.8), Vec3::new(0.4, 0.0, 0.9)],
        elbow: [Vec3::new(-0.8, -0.5, 0.0), Vec3::new(0.7, -0.7, -0.2)],
        ..flat
    };
    let prop = Fold {
        trunk: 34.0,
        side: 6.0,
        twist: 10.0,
        neck: 2.0,
        hip: [88.0, 60.0],
        spread: [4.0, 4.0],
        knee: [104.0, 98.0],
        ankle: [2.0, -20.0],
        hand: [Hand::chest(-0.10, -0.22, 0.42), Hand::chest(0.42, -0.40, 0.05)],
        point: [Vec3::new(0.0, -0.3, 0.9), Vec3::new(0.3, -0.7, 0.5)],
        elbow: [Vec3::new(-0.8, -0.4, -0.2), Vec3::new(0.7, 0.1, -0.7)],
        ..flat
    };
    let k = |fold, pitch, roll| Key { fold, pitch, roll };
    [(0.0, k(flat, 88.0, 0.0)), (0.38, k(side, 86.0, 52.0)), (1.05, k(prop, 26.0, 26.0)), (1.45, k(half_kneel(), -4.0, 0.0)), (SUPINE_S, k(stand(), 0.0, 0.0))]
}

fn prone_keys() -> [(f32, Key); 5] {
    let palms = Fold {
        trunk: -4.0,
        neck: -14.0,
        hip: [6.0, 10.0],
        spread: [6.0, 8.0],
        knee: [8.0, 14.0],
        ankle: [-45.0, -45.0],
        hand: [Hand::chest(-0.27, 0.0, 0.10), Hand::chest(0.27, 0.0, 0.10)],
        point: [Vec3::new(0.1, 0.95, 0.2), Vec3::new(-0.1, 0.95, 0.2)],
        elbow: [Vec3::new(-0.7, -0.7, -0.6), Vec3::new(0.7, -0.7, -0.6)],
        ..Default::default()
    };
    let push = Fold {
        trunk: 8.0,
        neck: -18.0,
        hip: [62.0, 84.0],
        knee: [84.0, 108.0],
        ankle: [-20.0, -25.0],
        hand: [Hand::chest(-0.22, 0.02, 0.46), Hand::chest(0.22, 0.02, 0.46)],
        ..palms
    };
    let k = |fold, pitch| Key { fold, pitch, roll: 0.0 };
    [(0.0, k(palms, -88.0)), (0.22, k(palms, -84.0)), (0.74, k(push, -48.0)), (1.10, k(half_kneel(), -8.0)), (PRONE_S, k(stand(), 0.0))]
}

fn kneeling() -> Fold {
    Fold {
        trunk: 20.0,
        neck: 26.0,
        hip: [6.0, 4.0],
        spread: [8.0, 8.0],
        knee: [92.0, 90.0],
        ankle: [-40.0, -40.0],
        hand: [Hand::chest(-0.27, -0.42, 0.16), Hand::chest(0.27, -0.42, 0.18)],
        point: [Vec3::new(0.0, -0.95, 0.3); 2],
        ..Default::default()
    }
}

fn on_heels() -> Fold {
    Fold { trunk: 34.0, neck: 34.0, hip: [58.0, 54.0], knee: [132.0, 130.0], ankle: [-44.0, -44.0], ..kneeling() }
}

/// Side-lying: hips 45, knees 70, one arm under the head. Written for the right side; `mirror` makes the other.
fn sleeper() -> Fold {
    Fold {
        trunk: 18.0,
        side: 4.0,
        neck: 14.0,
        neck_side: 30.0,
        hip: [56.0, 42.0],
        spread: [0.0, 0.0],
        knee: [80.0, 66.0],
        ankle: [-18.0, -22.0],
        hand: [Hand::chest(0.10, 0.02, 0.34), Hand::chest(0.21, 0.36, 0.08)],
        point: [Vec3::new(0.6, 0.0, 0.6), Vec3::new(0.0, 0.6, -0.8)],
        elbow: [Vec3::new(-0.5, -0.8, 0.1), Vec3::new(0.25, 0.3, 1.0)],
        ..Default::default()
    }
}

/// Left and right swapped.
fn mirror(f: &Fold) -> Fold {
    let x = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
    let sw = |a: [f32; 2]| [a[1], a[0]];
    let h = |h: Hand| Hand { at: x(h.at), knees: h.knees };
    Fold {
        side: -f.side,
        twist: -f.twist,
        neck_yaw: -f.neck_yaw,
        neck_side: -f.neck_side,
        hip: sw(f.hip),
        spread: sw(f.spread),
        knee: sw(f.knee),
        ankle: sw(f.ankle),
        hand: [h(f.hand[1]), h(f.hand[0])],
        point: [x(f.point[1]), x(f.point[0])],
        elbow: [x(f.elbow[1]), x(f.elbow[0])],
        ..*f
    }
}

/// Body of a man `t` s after he fell asleep on his feet: knees, heels, over to the side `tip` (+1 right), turning by `turn`.
fn collapse(sk: &Skeleton, t: f32, tip: f32, turn: f32) -> Pose {
    let side = if tip > 0.0 { sleeper() } else { mirror(&sleeper()) };
    // A man who tips lets his arms go first.
    let over = on_heels().lerp(&side, 0.6);
    let f = key_at(&[(0.0, kneeling()), (0.30, kneeling()), (0.62, on_heels()), (0.92, over), (COLLAPSE_S, side)], t, |a, b, u| a.lerp(b, u));
    let u = smooth((t - 0.55) / (1.22 - 0.55));
    let q = Quat::from_rotation_y(turn * smooth((t - 0.2) / 0.9)) * Quat::from_rotation_z(-tip * u * PI * 0.5);
    // His feet stay where they stand: the hips go forward over the knees, then back onto the heels.
    let ahead = key_at(&[(0.0, 0.0f32), (0.32, 0.36), (0.66, 0.06), (1.2, 0.0)], t, |a, b, u| a + (b - a) * u);
    lay(f.build(sk), q, Vec3::NEG_Z * (ahead * sk.s), &sk.props)
}

/// Asleep: the chest rises, once in a while something twitches.
fn breathe(p: &mut Pose, t: f32) {
    use Joint::*;
    let b = BREATH_M * (0.5 - 0.5 * (t * std::f32::consts::TAU * BREATH_HZ).cos());
    for (j, k) in [(SpineMid, 0.5), (Chest, 1.0), (ShoulderL, 0.7), (ShoulderR, 0.4), (ClavicleL, 0.7), (ClavicleR, 0.4), (ElbowL, 0.5)] {
        p.set(j, p.get(j) + Vec3::Y * (b * k));
    }
    let w = (t % 27.0) - 26.4;
    if w > 0.0 {
        let k = (w / 0.6 * PI).sin().max(0.0) * (w * 40.0).sin() * 0.018;
        for j in [WristL, FingerTipL, BallL, ToeTipL] {
            p.set(j, p.get(j) + Vec3::Y * k.abs());
        }
    }
}

type Limb = (Joint, Joint, Joint);

fn quat_of(right: Vec3, up: Vec3) -> Quat {
    let r = (right - up * right.dot(up)).normalize_or(up.any_orthonormal_vector());
    Quat::from_mat3(&glam::Mat3::from_cols(r, up, r.cross(up))).normalize()
}

/// Trunk of a pose: turn (right, up, back) and pelvis.
fn trunk(p: &Pose) -> (Quat, Vec3) {
    use Joint::*;
    let up = (p.get(Neck) - p.get(Pelvis)).normalize_or(Vec3::Y);
    (quat_of(p.get(HipR) - p.get(HipL) + p.get(ShoulderR) - p.get(ShoulderL), up), p.get(Pelvis))
}

const LIMBS: [(Limb, Vec3); 4] = [((Joint::HipL, Joint::KneeL, Joint::AnkleL), Vec3::NEG_Z), ((Joint::HipR, Joint::KneeR, Joint::AnkleR), Vec3::NEG_Z), ((Joint::ShoulderL, Joint::ElbowL, Joint::WristL), Vec3::Z), ((Joint::ShoulderR, Joint::ElbowR, Joint::WristR), Vec3::Z)];

fn foot(e: Joint) -> [Joint; 3] {
    if e == Joint::AnkleL { [Joint::HeelL, Joint::BallL, Joint::ToeTipL] } else { [Joint::HeelR, Joint::BallR, Joint::ToeTipR] }
}

fn shin(up: Vec3, side: Vec3) -> Quat {
    quat_of(side, up.normalize_or(Vec3::Y))
}

/// A limb in the trunk's frame: direction, length, side of the bend; turn of the hand or foot.
fn limb(g: &dyn Fn(Joint) -> Vec3, l: Limb, usual: Vec3) -> (Vec3, f32, Vec3, Quat) {
    let (r, m, e) = l;
    let v = g(e) - g(r);
    let ax = v.normalize_or(Vec3::NEG_Y);
    let k = g(m) - g(r);
    // A straight limb has no side: then the usual one.
    let side = (k - ax * k.dot(ax) + (usual - ax * usual.dot(ax)) * 0.02).normalize_or(ax.any_orthonormal_vector());
    let end = match e {
        Joint::WristL => Quat::from_rotation_arc(Vec3::NEG_Y, (g(Joint::FingerTipL) - g(e)).normalize_or(Vec3::NEG_Y)),
        Joint::WristR => Quat::from_rotation_arc(Vec3::NEG_Y, (g(Joint::FingerTipR) - g(e)).normalize_or(Vec3::NEG_Y)),
        _ => {
            let [h, b, _] = foot(e);
            // Against the shin: an ankle turns little, a foot in the room may turn right round.
            shin(g(m) - g(e), side).inverse() * quat_of(g(e) - (g(h) + g(b)) * 0.5, (g(b) - g(h)).normalize_or(Vec3::NEG_Z))
        }
    };
    (ax, v.length(), side, end)
}

/// How one pose differs from another, as turns: the trunk, each limb's direction, its roll, its reach, its hand or foot. Taken
/// once and then faded out over a moving pose, so no knee or elbow can snap through on the way (inertial blending).
#[derive(Clone, Debug)]
pub struct Ease {
    turn: Quat,
    at: Vec3,
    joints: [Vec3; Joint::COUNT],
    limbs: [(Quat, f32, f32, Quat); 4],
    /// What the turns do not catch (shoulders that had slid on the ribs): the first frame is exactly `from`.
    rest: [Vec3; Joint::COUNT],
}

impl Ease {
    /// `from` against `to`.
    pub fn new(sk: &Skeleton, from: &Pose, to: &Pose) -> Self {
        let ((qa, pa), (qb, pb)) = (trunk(from), trunk(to));
        let (ia, ib) = (qa.inverse(), qb.inverse());
        let la = |j: Joint| ia * (from.get(j) - pa);
        let lb = |j: Joint| ib * (to.get(j) - pb);
        let limbs = LIMBS.map(|(l, usual)| {
            let ((xa, na, da, ea), (xb, nb, db, eb)) = (limb(&la, l, usual), limb(&lb, l, usual));
            let swing = Quat::from_rotation_arc(xb, xa);
            let want = swing.inverse() * da;
            // A foot that lies the wrong way round comes back in a line (`rest`), not through its own shin.
            let end = ea * eb.inverse();
            let end = if end.w < 0.0 { -end } else { end };
            let a = 2.0 * end.w.min(1.0).acos();
            (swing, xb.dot(db.cross(want)).atan2(db.dot(want)), na - nb, if a > 1.0 { Quat::IDENTITY.slerp(end, 1.0 / a) } else { end })
        });
        let mut e = Self { turn: qa * qb.inverse(), at: pa - pb, joints: std::array::from_fn(|i| la(Joint::ALL[i]) - lb(Joint::ALL[i])), limbs, rest: [Vec3::ZERO; Joint::COUNT] };
        let near = e.on(sk, to, 1.0);
        e.rest = std::array::from_fn(|i| from.joints[i] - near.joints[i]);
        e
    }

    /// `to` with the share `w` (1 = `from`, 0 = `to`) of the difference on it.
    pub fn on(&self, sk: &Skeleton, to: &Pose, w: f32) -> Pose {
        if w <= 0.0 {
            return to.clone();
        }
        let (qb, pb) = trunk(to);
        let ib = qb.inverse();
        let lb = |j: Joint| ib * (to.get(j) - pb);
        let part = |q: Quat| Quat::IDENTITY.slerp(if q.w < 0.0 { -q } else { q }, w);
        let (q, at) = (part(self.turn) * qb, pb + self.at * w);
        let mut p = Pose { joints: std::array::from_fn(|i| lb(Joint::ALL[i]) + self.joints[i] * w), root_offset: Vec3::ZERO };
        co_body::enforce_lengths(&mut p, &sk.props);
        for (k, (l, usual)) in LIMBS.into_iter().enumerate() {
            let (r, m, e) = l;
            let leg = k < 2;
            let (l1, l2, fold) = if leg { (sk.thigh, sk.shin, 138f32) } else { (sk.upper_arm, sk.forearm, 142.0) };
            let (xb, nb, db, eb) = limb(&lb, l, usual);
            let (swing, roll, dn, end) = self.limbs[k];
            let sw = part(swing);
            let pole = sw * Quat::from_axis_angle(xb, roll * w) * db;
            let dmin = (l1 * l1 + l2 * l2 - 2.0 * l1 * l2 * (180.0 - fold).to_radians().cos()).sqrt();
            let (mid, tip) = crate::ik::two_bone(p.get(r), p.get(r) + sw * xb * (nb + dn * w).max(dmin), l1, l2, pole);
            p.set(m, mid);
            p.set(e, tip);
            if leg {
                let now = shin(mid - tip, pole) * part(end) * eb;
                let was = shin(lb(m) - lb(e), db) * eb;
                for j in foot(e) {
                    p.set(j, tip + now * was.inverse() * (lb(j) - lb(e)));
                }
            } else {
                p.set(if k == 2 { Joint::FingerTipL } else { Joint::FingerTipR }, tip + part(end) * eb * Vec3::NEG_Y * sk.hand);
            }
        }
        p.joints.iter_mut().for_each(|v| *v = at + q * *v);
        crate::locomotion::limit_ankles(&mut p);
        for (v, d) in p.joints.iter_mut().zip(self.rest) {
            *v += d * w * w;
        }
        p
    }
}

/// Mix two poses that are close to each other.
pub fn blend(sk: &Skeleton, a: &Pose, b: &Pose, u: f32) -> Pose {
    if u <= 0.0 { a.clone() } else { Ease::new(sk, a, b).on(sk, b, 1.0 - u.min(1.0)) }
}

/// Keys with straight pieces, rounded over a tenth of a second either way: he never stops at a key.
fn glide<T: Copy>(keys: &[(f32, T)], t: f32, mix: impl Fn(&T, &T, f32) -> T) -> T {
    let at = |t: f32| {
        for w in keys.windows(2) {
            if t <= w[1].0 {
                return mix(&w[0].1, &w[1].1, ((t - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0));
            }
        }
        keys[keys.len() - 1].1
    };
    let mut out = at(t - 0.10);
    for i in 1..7 {
        out = mix(&out, &at(t - 0.10 + i as f32 * 0.2 / 6.0), 1.0 / (i as f32 + 1.0));
    }
    out
}

/// Nothing of him below the floor, on any floor: joints that sank come up, then the bones hold again.
fn on_floor(p: &mut Pose, sk: &Skeleton, root: Vec3, yaw: f32, w: f32, ground: &dyn Fn(f32, f32) -> f32) {
    let q = Quat::from_rotation_y(yaw);
    let mut uneven = false;
    for v in p.joints.iter_mut() {
        let w = root + q * *v;
        let g = ground(w.x, w.z) - root.y;
        if g.abs() < 0.6 && v.y < g + 0.03 {
            v.y = g + 0.03;
        }
        uneven |= g.abs() > 0.05;
    }
    // On the flat this is a finger's breadth; on a step the bones need their length back.
    if uneven {
        co_body::enforce_lengths(p, &sk.props);
    }
    let (lo, _) = extent(p, &sk.props);
    let g = ground(root.x, root.z) - root.y;
    if g.abs() < 0.6 && lo < g {
        p.joints.iter_mut().for_each(|v| v.y += (g - lo) * w);
    }
}

fn yaw_to(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}

impl Fall {
    /// He leaves the ground. `world` = his joints now; `velocity` m/s and `spin` rad/s of the whole body.
    pub fn thrown(world: &[Vec3; Joint::COUNT], props: &Proportions, velocity: Vec3, spin: Vec3, slow: f32) -> Self {
        let mut rag = Ragdoll::from_world(world, Vec3::ZERO);
        rag.set_girth(props);
        // At most 0.8 of a turn before he touches down: comic, not a wheel.
        let air = (velocity.y + (velocity.y.powi(2) + 2.0 * 9.81 * 0.8).sqrt()) / 9.81;
        rag.launch(velocity, spin.clamp_length_max(0.75 * std::f32::consts::TAU / air.max(0.2)));
        let from = world[Joint::Pelvis.index()];
        Self { phase: Phase::Fly, t: 0.0, phase_t: 0.0, asleep: false, rag, touched: None, root: from, yaw: 0.0, supine: false, from, slow, ease: None, tip: (1.0, 0.0) }
    }

    /// He falls asleep where he stands (or kneels). `pose` = his local pose now, `tip` from [`choose_bed`].
    pub fn asleep(sk: &Skeleton, pose: &Pose, root: Vec3, yaw: f32, tip: (f32, f32)) -> Self {
        let rag = Ragdoll::from_world(&to_world(pose, root, yaw), Vec3::ZERO);
        Self { phase: Phase::Lie, t: 0.0, phase_t: 0.0, asleep: true, rag, touched: None, root, yaw, supine: false, from: root, slow: WOKEN, ease: Some(Ease::new(sk, pose, &collapse(sk, 0.0, tip.0, tip.1))), tip }
    }

    /// Joints are world-space (draw as a ragdoll), not local to `root`.
    pub fn loose(&self) -> bool {
        !self.asleep && self.phase != Phase::Rise
    }

    /// He has landed: Thrown may end.
    pub fn landed(&self) -> bool {
        self.phase != Phase::Fly
    }

    pub fn rise_s(&self) -> f32 {
        self.slow * if self.supine { SUPINE_S } else { PRONE_S }
    }

    /// He stands: the client drops the `Fall`.
    pub fn done(&self) -> bool {
        self.phase == Phase::Rise && self.phase_t >= self.rise_s()
    }

    /// One frame of any phase. The caller refreshes `rag.colliders` (10 times a second is enough).
    pub fn step(&mut self, dt: f32, sk: &Skeleton, ground: &dyn Fn(f32, f32) -> f32) {
        self.t += dt;
        self.phase_t += dt;
        if !self.loose() {
            return;
        }
        // He pulls himself together: open for a tenth of a second, then a ball, limp again as he comes to rest.
        self.rag.shape = Some(arch().lerp(&curl(), smooth((self.t - 0.06) / 0.16)).build(sk));
        self.rag.pull = match self.touched {
            None => 0.30,
            Some(t0) => 0.30 * (1.0 - smooth((self.t - t0) / 0.35)) + 0.02,
        };
        self.rag.step(dt, ground);
        if self.rag.body_down && self.touched.is_none() {
            self.touched = Some(self.t);
        }
        if let (Phase::Fly, Some(t0)) = (self.phase, self.touched) {
            let v = self.rag.centre().1.length();
            if self.rag.at_rest || (v < STILL_MS && self.t - t0 > 0.15) || self.t - t0 > SETTLE_S {
                (self.phase, self.phase_t) = (Phase::Lie, 0.0);
            }
        }
    }

    /// He lies still enough to begin to get up.
    pub fn ready(&self) -> bool {
        self.phase == Phase::Lie && !self.asleep && self.phase_t > LIE_S && (self.rag.max_speed() < 0.8 || self.phase_t > 1.2)
    }

    /// Way of the pelvis over the ground, m.
    pub fn distance(&self) -> f32 {
        let d = self.rag.pos[Joint::Pelvis.index()] - self.from;
        d.with_y(0.0).length()
    }

    /// Begin to get up from `world`. `stand` = where he will stand (free of walls), given the point of his pelvis.
    pub fn rise(&mut self, sk: &Skeleton, world: &[Vec3; Joint::COUNT], ground: &dyn Fn(f32, f32) -> f32, stand: impl FnOnce(Vec3) -> Vec3) {
        use Joint::*;
        // The rig draws a loose body lifted onto its flesh (`co_body::settle`): start from what is seen.
        let mut seen = Pose { joints: *world, root_offset: Vec3::ZERO };
        if self.loose() {
            co_body::settle::settle(&mut seen, &sk.props, 0.08, |p| ground(p.x, p.z));
        }
        let world = &seen.joints;
        let g = |j: Joint| world[j.index()];
        let up = g(Neck) - g(Pelvis);
        let front = up.cross(g(ShoulderR) - g(ShoulderL)).normalize_or(Vec3::Y);
        self.supine = front.y > 0.15;
        let flat = up.with_y(0.0).normalize_or(Vec3::NEG_Z);
        self.yaw = yaw_to(if self.supine { -flat } else { flat });
        self.root = stand(g(Pelvis));
        let inv = Quat::from_rotation_y(-self.yaw);
        let lying = Pose { joints: world.map(|p| inv * (p - self.root)), root_offset: Vec3::ZERO };
        self.ease = Some(Ease::new(sk, &lying, &self.key(0.0).pose(sk)));
        (self.phase, self.phase_t) = (Phase::Rise, 0.0);
    }

    fn key(&self, t: f32) -> Key {
        if self.supine { glide(&supine_keys(), t, mix) } else { glide(&prone_keys(), t, mix) }
    }

    /// The local pose (sleeping or getting up). `live` = the ordinary standing pose at the same root and yaw.
    pub fn pose(&self, sk: &Skeleton, live: Option<&Pose>, ground: &dyn Fn(f32, f32) -> f32) -> Pose {
        let mut p;
        if self.asleep && self.phase == Phase::Lie {
            p = collapse(sk, self.phase_t, self.tip.0, self.tip.1);
            if let Some(e) = &self.ease {
                p = e.on(sk, &p, 1.0 - smooth(self.phase_t / 0.36));
            }
            if self.phase_t > COLLAPSE_S {
                breathe(&mut p, self.phase_t - COLLAPSE_S);
            }
        } else {
            let t = self.phase_t / self.slow;
            let end = if self.supine { SUPINE_S } else { PRONE_S };
            p = self.key(t).pose(sk);
            if let Some(e) = &self.ease {
                p = e.on(sk, &p, 1.0 - smooth(t / TAKE_S));
            }
            if let Some(l) = live {
                p = blend(sk, &p, l, smooth((t - (end - GIVE_S)) / GIVE_S));
            }
        }
        on_floor(&mut p, sk, self.root, self.yaw, smooth(self.phase_t / 0.55), ground);
        p
    }
}

/// Where a man can lie down: which side he tips to and how far he turns first. The bed is the box his side-lying body takes,
/// 0.3 m clear of every wall; the least turn wins, and with no free bed the one that is least in a wall.
pub fn choose_bed(root: Vec3, yaw: f32, walls: &[Aabb], ground: &dyn Fn(f32, f32) -> f32) -> (f32, f32) {
    const BODY: [(f32, f32); 7] = [(-0.68, 0.22), (-0.45, 0.35), (-0.15, 0.40), (0.0, 0.0), (0.45, 0.0), (0.45, 0.35), (0.80, 0.0)];
    let mut best = (f32::MAX, (1.0, 0.0));
    for turn in [0.0f32, 0.6, -0.6, 1.2, -1.2, 1.9, -1.9, 2.6, -2.6] {
        for tip in [1.0f32, -1.0] {
            let (fwd, right) = basis(yaw + turn);
            let mut cost = turn.abs() * 0.05;
            for (a, f) in BODY {
                let p = root + right * (a * tip) + fwd * f;
                let inside = |b: &&Aabb| b.max.y > root.y + 0.06 && b.min.y < root.y + 0.6 && p.x > b.min.x - 0.3 && p.x < b.max.x + 0.3 && p.z > b.min.z - 0.3 && p.z < b.max.z + 0.3;
                cost += walls.iter().filter(inside).count() as f32;
                cost += ((ground(p.x, p.z) - root.y).abs() * 4.0).min(2.0);
            }
            if cost < best.0 - 1e-4 {
                best = (cost, (tip, turn));
            }
        }
    }
    best.1
}

// ---- the player: he is never loose --------------------------------------------------------------------------------

/// Roll clock at which a thrown player touches down.
pub const TOUCH_ROLL_S: f32 = 0.12;

/// Thrown player, `t` s in the air and `left` s before he touches down, facing the way he flies: blown open, then over into the
/// tuck of the dodge roll, which takes him from [`TOUCH_ROLL_S`] on.
pub fn player_flight(sk: &Skeleton, t: f32, left: f32) -> Pose {
    let u = (t / (t + left).max(0.05)).clamp(0.0, 1.0);
    let land = crate::roll::fold(TOUCH_ROLL_S);
    let f = arch().lerp(&curl(), smooth(u / 0.45)).lerp(&land, smooth((u - 0.45) / 0.55));
    lay(f.build(sk), Quat::IDENTITY.slerp(crate::roll::turned(TOUCH_ROLL_S), smooth(u)), Vec3::ZERO, &sk.props)
}
