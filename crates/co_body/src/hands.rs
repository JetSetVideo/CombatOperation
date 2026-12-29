//! Hands (wave 6, row A1): four fingers and a thumb on one set of faces, eight poses.
//!
//! Fingers touch. The line between two of them comes from their round sections, whose normals part at the contact, not from
//! an air gap the outline would swallow. Every pose has the same faces; steps between two poses turn the joints, because a
//! straight blend of the corners would flatten a finger that curls by 200 degrees.
//!
//! Frame (right hand, 1.8 m man): origin = wrist, +Y to the fingertips, +Z the thumb side, the palm looks to -X.
//! Lengths are 1.1 x life size.
use co_mesh::{loft, Cap, Caps, PMesh, Ring, CREASE};
use glam::{Quat, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HandPose {
    /// Firing hand: index straight along the frame, thumb forward.
    Pistol,
    /// Support hand round the firing hand.
    Cup,
    /// Under and beside a handguard.
    Handguard,
    /// Round a shotgun's pump: a fuller, closed grip.
    Pump,
    /// Hammer grip.
    Knife,
    /// Leash, rope, collar.
    Fist,
    /// Thumb against index: syringe, cigarette, plug.
    Pinch,
    Open,
}

impl HandPose {
    pub const ALL: [HandPose; 8] = {
        use HandPose::*;
        [Pistol, Cup, Handguard, Pump, Knife, Fist, Pinch, Open]
    };
}

/// Degrees. Fingers: index, middle, ring, little.
#[derive(Clone, Copy)]
struct Joints {
    /// Bend at knuckle, middle joint, end joint.
    curl: [[f32; 3]; 4],
    /// Sideways, + towards the thumb.
    splay: [f32; 4],
    /// Thumb: across the palm, away from the hand's length, bend of the two joints, fold over the fingers.
    thumb: [f32; 5],
    /// The hand leans back from what it holds: the wrist stays in the cuff, the palm lies against the handle.
    lean: f32,
    /// Millimetres towards the little finger: the firing hand sits under the receiver, not beside it.
    down: f32,
}

fn joints(p: HandPose) -> Joints {
    let all = |c: [f32; 3], step: f32| [0.0, 1.0, 2.0, 3.0].map(|k| [c[0] + step * k, c[1], c[2]]);
    match p {
        HandPose::Pistol => Joints { curl: [[20.0, 14.0, 8.0], [82.0, 86.0, 40.0], [86.0, 86.0, 42.0], [90.0, 84.0, 44.0]], splay: [-2.0, -1.0, -1.0, -3.0], thumb: [66.0, -22.0, -34.0, -10.0, 0.0], lean: 17.0, down: 7.0 },
        HandPose::Cup => Joints { curl: all([62.0, 52.0, 26.0], 2.0), splay: [2.0, 0.0, -2.0, -4.0], thumb: [34.0, 10.0, 4.0, 2.0, 4.0], lean: 20.0, down: 0.0 },
        HandPose::Handguard => Joints { curl: all([64.0, 42.0, 26.0], 2.0), splay: [2.0, 0.0, -2.0, -4.0], thumb: [78.0, 20.0, -4.0, -4.0, -14.0], lean: 5.0, down: 0.0 },
        HandPose::Pump => Joints { curl: all([64.0, 52.0, 34.0], 2.0), splay: [2.0, 0.0, -2.0, -4.0], thumb: [78.0, 16.0, -14.0, -12.0, -10.0], lean: 5.0, down: 0.0 },
        HandPose::Knife => Joints { curl: all([88.0, 88.0, 44.0], 1.0), splay: [2.0, 0.0, -1.0, -3.0], thumb: [66.0, 22.0, 12.0, 8.0, 58.0], lean: 14.0, down: 0.0 },
        HandPose::Fist => Joints { curl: all([86.0, 98.0, 50.0], 1.0), splay: [1.0, 0.0, -1.0, -2.0], thumb: [72.0, 20.0, 12.0, 6.0, 66.0], lean: 8.0, down: 0.0 },
        HandPose::Pinch => Joints { curl: [[68.0, 58.0, 41.0], [62.0, 52.0, 26.0], [66.0, 60.0, 30.0], [72.0, 66.0, 34.0]], splay: [0.0, -1.0, -3.0, -6.0], thumb: [54.0, 26.5, 12.0, 19.0, 8.0], lean: 4.0, down: 0.0 },
        HandPose::Open => Joints { curl: [[12.0, 14.0, 8.0], [14.0, 17.0, 10.0], [17.0, 20.0, 12.0], [20.0, 24.0, 14.0]], splay: [5.0, 1.0, -4.0, -10.0], thumb: [24.0, 40.0, 10.0, 10.0, 12.0], lean: 0.0, down: 0.0 },
    }
}

impl Joints {
    fn towards(&self, o: &Joints, t: f32) -> Joints {
        let f = |a: f32, b: f32| a + (b - a) * t;
        Joints {
            curl: std::array::from_fn(|i| std::array::from_fn(|k| f(self.curl[i][k], o.curl[i][k]))),
            splay: std::array::from_fn(|i| f(self.splay[i], o.splay[i])),
            thumb: std::array::from_fn(|i| f(self.thumb[i], o.thumb[i])),
            lean: f(self.lean, o.lean),
            down: f(self.down, o.down),
        }
    }
}

/// Knuckle row: place across the hand, height above the wrist, length of the three bones, half width.
const FINGERS: [(f32, f32, [f32; 3], f32); 4] = [
    (0.0338, 0.102, [0.053, 0.026, 0.021], 0.0112),
    (0.0113, 0.105, [0.057, 0.030, 0.022], 0.0114),
    (-0.0112, 0.102, [0.054, 0.028, 0.022], 0.0110),
    (-0.0326, 0.096, [0.045, 0.021, 0.020], 0.0100),
];
const THUMB: ([f32; 2], f32) = ([0.040, 0.034], 0.0128);

/// Rings along a chain of bones. Bends are shared by two rings beside each joint, so a joint keeps its thickness.
fn chain(start: Vec3, turns: &[Quat], bones: &[f32], r: f32, tip: f32) -> Vec<Ring> {
    let n = bones.len();
    let mut out = vec![];
    let mut at = start;
    for i in 0..n {
        let q = turns[i];
        let y = q * Vec3::Y;
        let thick = |t: f32| r * (1.0 - (1.0 - tip) * (i as f32 + t) / n as f32);
        // Across the finger is local Z: `Ring` calls x the half width, so the ring is turned a quarter.
        let ring = |c: Vec3, q: Quat, r: f32| Ring::new(c, r, r * 1.02, r * 1.02).turned(q * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)).squared(2.2);
        if i == 0 {
            out.push(ring(at, q, thick(0.0)));
        }
        out.push(ring(at + y * bones[i] * 0.55, q, thick(0.5)));
        at += y * bones[i];
        if i + 1 < n {
            // One ring in the bisecting plane, a little wider: the knuckle.
            out.push(ring(at, q.slerp(turns[i + 1], 0.5), thick(1.0) * 1.07));
        } else {
            out.push(ring(at - y * r * tip * 0.6, q, thick(1.0)));
        }
    }
    out
}

/// Right hand of a 1.8 m man; `mirror_x` gives the left one. Every pose has the same faces.
pub fn hand(p: HandPose) -> PMesh {
    build(&joints(p))
}

fn build(j: &Joints) -> PMesh {
    let deg = |x: f32| x.to_radians();
    // Palm: a wedge from the wrist to the knuckles, thicker at the ball of the thumb. Half width along Z.
    let quarter = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let row = |y: f32, z: f32, w: f32, palm: f32, back: f32| Ring::new(Vec3::new(0.0, y, z), w, palm, back).turned(quarter).squared(2.8);
    // After the quarter turn the ring's front (-Z) looks to -X, the palm.
    let mut m = loft(
        &[row(-0.014, 0.0, 0.027, 0.019, 0.019), row(0.010, 0.001, 0.029, 0.017, 0.021), row(0.040, 0.002, 0.040, 0.016, 0.021), row(0.076, 0.001, 0.0435, 0.015, 0.016), row(0.103, 0.0, 0.0420, 0.013, 0.012)],
        12,
        Caps { start: Cap::Dome(0.012, 1), end: Cap::Dome(0.006, 0) },
    );
    m.set_tag(&m.all(), 1);
    for (i, (z, y, bones, r)) in FINGERS.iter().enumerate() {
        let side = Quat::from_rotation_x(deg(j.splay[i]));
        let mut bend = 0.0;
        let turns: Vec<Quat> = j.curl[i].iter().map(|c| {
            bend += deg(*c);
            side * Quat::from_rotation_z(bend)
        }).collect();
        let mut f = loft(&chain(Vec3::new(0.0035, *y - 0.016, *z), &turns, bones, *r, 0.82), 8, Caps { start: Cap::Dome(0.004, 0), end: Cap::Dome(*r * 0.75, 1) });
        f.set_tag(&f.all(), 2 + i as u8);
        m.append(f);
    }
    let base = Quat::from_rotation_x(deg(j.thumb[1])) * Quat::from_rotation_z(deg(j.thumb[0]));
    let turns = [base, base * Quat::from_rotation_x(-deg(j.thumb[4])) * Quat::from_rotation_z(deg(j.thumb[2]))];
    let mut bones = THUMB.0.to_vec();
    let mut q = turns.to_vec();
    bones.push(0.020);
    q.push(turns[1] * Quat::from_rotation_x(-deg(j.thumb[4] * 0.4)) * Quat::from_rotation_z(deg(j.thumb[3])));
    let mut t = loft(&chain(Vec3::new(-0.004, 0.030, 0.034), &q, &bones, THUMB.1, 0.8), 8, Caps { start: Cap::Dome(0.008, 1), end: Cap::Dome(0.009, 1) });
    t.set_tag(&t.all(), 6);
    m.append(t);
    m.transform(glam::Affine3A::from_translation(Vec3::NEG_Z * j.down * 0.001) * glam::Affine3A::from_rotation_z(-deg(j.lean)));
    // No split anywhere: eight-sided fingers bend 45 deg from side to side and would get lines along their length.
    m.soften_where(CREASE, |_, _| false);
    m.quiet();
    m
}

/// The hand on its way from `a` (t = 0) to `b` (t = 1).
pub fn between(a: HandPose, b: HandPose, t: f32) -> PMesh {
    build(&joints(a).towards(&joints(b), t))
}

/// Wrist and turn of a free hand, in the space of the pose: +Y to the fingertips, the thumb (+Z) and the palm (right hand -X, left
/// hand +X) by the chest.
pub fn frame(pose: &crate::Pose, left: bool) -> (Vec3, Quat) {
    use crate::Joint::*;
    let (w, t) = if left { (WristL, FingerTipL) } else { (WristR, FingerTipR) };
    let f = crate::BodyFrame::from_axes(crate::BodyFrame::chest(pose).right, pose.get(t) - pose.get(w));
    (pose.get(w), Quat::from_mat3(&glam::Mat3::from_cols(f.right, f.up, -f.fwd)).normalize())
}

/// Turn of a hand on a long gun: `axis` = wrist to fingertips, `bore` = the way the muzzle points. The roll of the hand comes
/// from the gun and not from the chest: the firing thumb looks to the sights, the support palm looks up at the handguard.
pub fn on_gun(left: bool, axis: Vec3, bore: Vec3) -> Quat {
    let gun = crate::gear::look_rot(bore, Vec3::Y);
    let y = axis.normalize_or(gun * Vec3::NEG_Z);
    let side = if left { gun * Vec3::Y } else { gun * Vec3::X };
    let x = (side - y * side.dot(y)).normalize_or(y.any_orthonormal_vector());
    Quat::from_mat3(&glam::Mat3::from_cols(x, y, x.cross(y))).normalize()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The support palm looks up at the handguard and its thumb points forward on his left; the firing thumb is up at the sights,
    /// its palm on the grip. Whatever the chest does.
    #[test]
    fn hands_sit_on_the_gun_and_not_on_the_chest() {
        for (yaw, pitch) in [(0.0f32, 0.0f32), (0.7, -0.5), (-1.2, 0.4)] {
            let q = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch);
            let bore = q * Vec3::NEG_Z;
            let l = on_gun(true, q * Vec3::new(0.75, 0.05, -0.65).normalize(), bore);
            assert!((l * Vec3::X).dot(q * Vec3::Y) > 0.99, "palm up");
            assert!((l * Vec3::Z).dot(bore) > 0.6 && (l * Vec3::Z).dot(q * Vec3::X) < -0.5, "thumb forward, on his left");
            let r = on_gun(false, bore, bore);
            assert!((r * Vec3::Z).dot(q * Vec3::Y) > 0.99 && (r * Vec3::NEG_X).dot(q * Vec3::NEG_X) > 0.99);
            assert!((l.length() - 1.0).abs() < 1e-5 && (r.length() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn eight_poses_one_set_of_faces() {
        let first = hand(HandPose::Open);
        for p in HandPose::ALL {
            let m = hand(p);
            let r = m.check();
            println!("{p:?} {r:?}");
            assert!(r.solid() && r.lawful(), "{p:?} {r:?}");
            assert!(r.tris <= 900, "{p:?}: {} triangles", r.tris);
            assert_eq!(m.faces, first.faces, "{p:?}");
            for q in HandPose::ALL {
                for t in [1.0 / 3.0, 2.0 / 3.0] {
                    let m = between(p, q, t);
                    assert!(m.check().solid() && m.check().lawful() && m.faces == first.faces, "{p:?} to {q:?} at {t}");
                }
            }
        }
    }
}
