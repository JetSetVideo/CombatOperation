//! Fallen bodies vs the floor (CHAR4, wave 4, H7 "fallen bodies don't clip props"): the ragdoll
//! (co_motion) collides JOINT points with small radii (wrists/ankles 3.5 cm, skull base 10 cm) while the
//! rig draws limbs and a skull much thicker than that, so a body at rest sinks its drawn thighs, skull,
//! helmet and boots 3-5 cm into the ground or a crate top. `drawn_radius` is the rig's girth per joint
//! (reference 1.8 m body); `settle` lifts each drawn joint out of the support under it.
use crate::{Joint, Pose, Proportions};
use glam::Vec3;

/// Drawn half-thickness around each joint for the 1.8 m reference body, and the joint whose lift a
/// joint copies (finger tips follow the wrist, foot points the ankle, the crown the skull).
pub fn drawn_radius(j: Joint) -> (f32, Joint) {
    use Joint::*;
    match j {
        Pelvis | SpineLower => (0.12, j),
        SpineMid => (0.125, j),
        Chest => (0.13, j),
        Neck => (0.06, j),
        // Skull base: the skull centre sits ~0.12 m up the head axis with a ~0.1 m radius (+ hat brim).
        Head => (0.1, j),
        HeadTop => (0.1, j),
        ClavicleL | ClavicleR => (0.07, j),
        ShoulderL | ShoulderR => (0.075, j),
        ElbowL | ElbowR => (0.055, j),
        WristL | WristR => (0.045, j),
        FingerTipL => (0.0, WristL),
        FingerTipR => (0.0, WristR),
        HipL | HipR => (0.09, j),
        KneeL | KneeR => (0.068, j),
        // Boot sole sits ~0.08 m under the ankle joint.
        AnkleL | AnkleR => (0.08, j),
        HeelL | BallL | ToeTipL => (0.0, AnkleL),
        HeelR | BallR | ToeTipR => (0.0, AnkleR),
    }
}

/// [`drawn_radius`] of this very body, metres: a soldier's comes from the ring table he is drawn from, the others scale with
/// height. Used for the lift below and, by MOTION, for the contact radii of the ragdoll.
pub fn girth(j: Joint, p: &Proportions) -> f32 {
    use Joint::*;
    let k = p.height / 1.8;
    let Some((s, h)) = crate::bodies::shape_of(p) else { return drawn_radius(j).0 * k };
    let d = crate::BodyDims::from(p);
    let trunk = |t: f32| {
        let c = crate::bodies::row_at(&s.torso, (d.pelvis_y + (d.neck_y - d.pelvis_y) * t) / h);
        (c.2 + c.3) * 0.5 * h
    };
    let leg = |i: usize| (2.0 * s.leg[i].1 + s.leg[i].2 + s.leg[i].3) * 0.0025 * h;
    match j {
        Pelvis => trunk(0.0),
        SpineLower => trunk(0.22),
        SpineMid => trunk(0.48),
        Chest => trunk(0.74),
        Neck => s.torso[14].1 * 0.01 * h,
        Head | HeadTop => 0.1 * k * p.head_scale,
        ClavicleL | ClavicleR | ShoulderL | ShoulderR => s.arm[1] * 0.01 * h,
        ElbowL | ElbowR => s.arm[5] * 0.01 * h,
        WristL | WristR => s.arm[10] * 0.01 * h,
        HipL | HipR => leg(0),
        KneeL | KneeR => leg(3),
        AnkleL | AnkleR => d.ankle_y,
        FingerTipL | FingerTipR | HeelL | HeelR | BallL | BallR | ToeTipL | ToeTipR => 0.0,
    }
}

/// Lift every drawn joint of a WORLD-space pose out of the support under it (`ground(p)` = floor or
/// collider top under point `p`), at most `max` metres. `body` = whose girth. Returns the deepest drawn
/// penetration found BEFORE the lift (m), for telemetry.
pub fn settle(pose: &mut Pose, body: &Proportions, max: f32, ground: impl Fn(Vec3) -> f32) -> f32 {
    let mut lift = [0.0f32; Joint::COUNT];
    let mut worst = 0.0f32;
    for j in Joint::ALL {
        let r = girth(j, body);
        if r <= 0.0 {
            continue;
        }
        let p = pose.get(j);
        let pen = ground(p) + r - p.y;
        if pen > 0.0 {
            worst = worst.max(pen);
            lift[j.index()] = pen.min(max);
        }
    }
    for j in Joint::ALL {
        let (_, src) = drawn_radius(j);
        let l = lift[src.index()];
        if l > 0.0 {
            let p = pose.get(j);
            pose.set(j, p + Vec3::Y * l);
        }
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rest_pose;
    use glam::Quat;

    #[test]
    fn body_lying_on_the_floor_is_lifted_to_its_drawn_girth() {
        // A rest pose laid on its back with every joint at ragdoll-contact height (radius 0.035).
        let mut p = rest_pose(&Proportions::default());
        for j in p.joints.iter_mut() {
            *j = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * *j;
            j.y = 0.035;
        }
        let worst = settle(&mut p, &Proportions::default(), 0.1, |_| 0.0);
        assert!(worst > 0.08, "sink before {worst}");
        for j in Joint::ALL {
            let (r, src) = drawn_radius(j);
            if r > 0.0 {
                assert!(p.get(j).y >= r - 1e-4, "{j:?} at {}", p.get(j).y);
            }
            // Derived joints move with their source.
            assert!((p.get(j).y - p.get(src).y).abs() < 1e-4 || r > 0.0);
        }
        // A standing body is untouched.
        let mut s = rest_pose(&Proportions::default());
        let before = s.clone();
        let w = settle(&mut s, &Proportions::default(), 0.1, |_| -1.0);
        assert_eq!(w, 0.0);
        assert_eq!(s, before);
    }
}
