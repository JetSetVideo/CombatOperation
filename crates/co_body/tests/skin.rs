//! SCULPT-3 and -4: the one-piece skin stays closed and keeps its thickness in every pose a man can take.
use co_body::bodies::{props_of, shapes};
use co_body::co_mesh::figure::{figure, Lod, Part};
use co_body::skin::{bind_bones, posed, skin, BONES};
use co_body::{relaxed_pose, BodyDims, Joint, Pose, PoseTwist, Proportions};
use glam::{Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

struct Dice(u64);
impl Dice {
    fn deg(&mut self, a: f32, b: f32) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (a + (b - a) * (self.0 % 10_000) as f32 / 10_000.0).to_radians()
    }
}

/// Any pose inside human limits (ANIM-1, SCULPT-4).
fn random(p: &Proportions, d: &mut Dice) -> (Pose, PoseTwist) {
    use Joint as J;
    let (mut pose, dims) = (relaxed_pose(p), BodyDims::from(p));
    // Trunk above the pelvis turns and bends in three steps.
    let (yaw, bend, side) = (d.deg(-40.0, 40.0), d.deg(-20.0, 50.0), d.deg(-25.0, 25.0));
    let rest = pose.clone();
    let part = |t: f32| Quat::from_rotation_y(yaw * t) * Quat::from_rotation_x(-bend * t) * Quat::from_rotation_z(side * t);
    let mut at = rest.get(J::SpineLower);
    for (a, b, t) in [(J::SpineLower, J::SpineMid, 0.33), (J::SpineMid, J::Chest, 0.66), (J::Chest, J::Neck, 1.0), (J::Neck, J::Head, 1.0)] {
        at += part(t) * (rest.get(b) - rest.get(a));
        pose.set(b, at);
    }
    let chest = part(1.0);
    for (k, [sh, el, wr, tip], [hip, kn, an, heel, ball, toe]) in [
        (-1.0, [J::ShoulderL, J::ElbowL, J::WristL, J::FingerTipL], [J::HipL, J::KneeL, J::AnkleL, J::HeelL, J::BallL, J::ToeTipL]),
        (1.0, [J::ShoulderR, J::ElbowR, J::WristR, J::FingerTipR], [J::HipR, J::KneeR, J::AnkleR, J::HeelR, J::BallR, J::ToeTipR]),
    ] {
        let s = pose.get(J::Neck) + chest * (rest.get(sh) - rest.get(J::Neck));
        pose.set(sh, s);
        let upper = chest * Quat::from_rotation_y(k * d.deg(-20.0, 60.0)) * Quat::from_rotation_z(k * d.deg(0.0, 100.0)) * Quat::from_rotation_x(d.deg(-30.0, 120.0));
        let fore = upper * Quat::from_rotation_y(d.deg(-60.0, 60.0)) * Quat::from_rotation_x(d.deg(0.0, 140.0));
        let e = s + upper * Vec3::NEG_Y * dims.upper_arm;
        let w = e + fore * Vec3::NEG_Y * dims.forearm;
        pose.set(el, e);
        pose.set(wr, w);
        pose.set(tip, w + fore * Vec3::NEG_Y * dims.hand);
        let thigh = Quat::from_rotation_z(k * d.deg(-10.0, 35.0)) * Quat::from_rotation_x(d.deg(-15.0, 120.0));
        let shin = thigh * Quat::from_rotation_x(-d.deg(0.0, 138.0));
        let foot = shin * Quat::from_rotation_x(d.deg(-40.0, 20.0));
        let kn_at = rest.get(hip) + thigh * Vec3::NEG_Y * rest.get(hip).distance(rest.get(kn));
        let an_at = kn_at + shin * Vec3::NEG_Y * rest.get(kn).distance(rest.get(an));
        pose.set(kn, kn_at);
        pose.set(an, an_at);
        for j in [heel, ball, toe] {
            pose.set(j, an_at + foot * (rest.get(j) - rest.get(an)));
        }
    }
    let mut two = |a: f32| [d.deg(-a, a), d.deg(-a, a)];
    let tw = PoseTwist { neck: 0.0, forearm: two(90.0), thigh: two(30.0), shin: two(15.0), foot_roll: two(20.0) };
    (pose, tw)
}

#[test]
fn closed_weighted_and_still_in_the_bind_pose() {
    for i in 0..shapes().len() {
        let mut faces = vec![];
        for lod in [Lod::Near, Lod::Mid, Lod::Far] {
            let m = skin(i, lod);
            let r = m.check();
            assert!(r.solid(), "{i} {lod:?} {r:?}");
            assert_eq!(m.skin.len(), m.pos.len());
            assert!(m.skin.iter().all(|w| (w.iter().map(|x| x.1).sum::<f32>() - 1.0).abs() < 1e-4 && w.iter().all(|x| (x.0 as usize) < BONES && x.1 >= 0.0)));
            faces.push(r.tris);
        }
        println!("body {i}: {faces:?} triangles");
        assert!(faces[0] <= 4000 && faces[1] <= 1600 && faces[2] <= 600);
        assert!(bind_bones(i).iter().all(|b| b.0.is_finite() && b.1.is_finite()));
    }
}

/// Smallest width of a ring over all pairs of opposite points, against the same pair at rest.
#[test]
fn rings_keep_their_thickness() {
    let mut d = Dice(0x5DEECE66D);
    let mut worst = vec![(1.0f32, String::new()); 5];
    for i in 0..3 {
        let p = props_of(i);
        let m = skin(i, Lod::Near);
        let rings = figure(&shapes()[i], Lod::Near, 45.0).rings;
        for n in 0..200 {
            let (pose, tw) = random(&p, &mut d);
            let now = posed(i, &m, &pose, &tw);
            assert!(now.pos.iter().all(|p| p.is_finite()));
            for r in &rings {
                let (a, h) = (r.first as usize, r.count as usize / 2);
                let thin = (0..h).map(|k| now.pos[a + k].distance(now.pos[a + k + h]) / m.pos[a + k].distance(m.pos[a + k + h])).fold(f32::MAX, f32::min);
                let slot = match r.part { Part::Torso if r.row <= 1 => 0, Part::Torso => 1, Part::ArmL | Part::ArmR if r.row <= 2 => 2, Part::ArmL | Part::ArmR => 3, _ => 4 };
                if thin < worst[slot].0 {
                    worst[slot] = (thin, format!("body {i} pose {n} {:?} row {}", r.part, r.row));
                }
            }
        }
    }
    for (name, w) in ["seat", "trunk", "shoulder", "arm", "leg"].iter().zip(&worst) {
        println!("{name}: {:.2} of the thickness at rest ({})", w.0, w.1);
    }
    // The seat ring lies between two thighs that can stand 135 deg apart here: it is pulled askew, it does not close.
    assert!(worst[0].0 >= 0.60 && worst[1..].iter().all(|w| w.0 >= 0.90));
}

/// The rolls reach the end of their limb and nothing else.
#[test]
fn twist_is_drawn() {
    let (p, m) = (props_of(0), skin(0, Lod::Near));
    let pose = relaxed_pose(&p);
    let still = posed(0, &m, &pose, &PoseTwist::default());
    let turned = posed(0, &m, &pose, &PoseTwist { forearm: [0.0, FRAC_PI_2], ..Default::default() });
    let rings = figure(&shapes()[0], Lod::Near, 45.0).rings;
    let moved = |part: Part, row: u8| {
        let r = rings.iter().find(|r| r.part == part && r.row == row).unwrap();
        (r.first..r.first + r.count).map(|v| still.pos[v as usize].distance(turned.pos[v as usize])).fold(0.0, f32::max)
    };
    let quarter = shapes()[0].arm[10] * 0.01 * std::f32::consts::SQRT_2;
    println!("wrist {:.3} (a quarter turn = {quarter:.3}), elbow {:.3}, left {:.3}", moved(Part::ArmR, 10), moved(Part::ArmR, 5), moved(Part::ArmL, 10));
    assert!((moved(Part::ArmR, 10) - quarter).abs() < 0.003 && moved(Part::ArmR, 5) < 1e-4 && moved(Part::ArmL, 10) < 1e-4);
    // Rigid pieces take half.
    let q = |tw: &PoseTwist| co_body::bodies::bones_turned(&pose, tw, 0.5)[co_body::bodies::Bone::ForearmR as usize].1;
    let a = q(&PoseTwist::default()).angle_between(q(&PoseTwist { forearm: [0.0, 1.0], ..Default::default() }));
    assert!((a - 0.5).abs() < 1e-3, "{a}");
}
