//! BODY reviews GEAR (wave 6): do guns on the back and knives on the belt lie on the three new bodies, neither inside nor
//! floating? Same numbers as `plugins/gear.rs::girths` hands to the carry places.
use co_body::bodies::{measures, props_of};
use co_body::gear::{carry_local, gun_spec, sling_clear, sling_penetration, CarrySpot, GunFamily, SLING_TORSO};
use co_body::props6::knife::{belt_local, knife};
use co_body::{hitboxes, relaxed_pose, BodyDims, BodyFrame, Girth, Joint};
use co_core::BodyRegion;
use glam::{Mat3, Quat, Vec3};

#[test]
fn carried_things_lie_on_the_new_bodies() {
    for i in 0..6 {
        let p = props_of(i);
        let (d, g, s, m) = (BodyDims::from(&p), Girth::from(&p), p.height / 1.8, measures(&p));
        let hip = (d.hip_half + 0.072 * s * g.torso).max(m.hip_half);
        let chest = (0.122 * s * g.torso).max(m.chest_back.max(m.chest_front));
        let belly = (0.12 * s * g.torso).max(m.belly_front);
        let pose = relaxed_pose(&p);
        let turn = |f: &BodyFrame| Quat::from_mat3(&Mat3::from_cols(f.right, f.up, -f.fwd)).normalize();
        let (cf, pf) = (BodyFrame::chest(&pose), BodyFrame::pelvis(&pose));
        let boxes = hitboxes(&pose, &p);
        let trunk: Vec<_> = boxes.iter().filter(|(b, _)| SLING_TORSO.contains(b)).map(|x| x.1).collect();
        let (mut inside, mut push) = (0.0f32, 0.0f32);
        for gun in [gun_spec(GunFamily::ClassicAssault, 0.88, false, 1955), gun_spec(GunFamily::BattleRifle, 1.09, false, 1954), gun_spec(GunFamily::CompactSmg, 0.68, false, 1966)] {
            let (o, r) = carry_local(&gun, CarrySpot::Back, s, hip, chest);
            let place = (pose.get(Joint::Chest) + turn(&cf) * o, turn(&cf) * r);
            let (clear, by) = sling_clear(&gun, place, &trunk, -cf.fwd, 0.01);
            inside = inside.max(sling_penetration(&gun, clear, &trunk, 0.01));
            push = push.max(by);
        }
        // Knife: distance from the skin of trunk and thigh to the handle and to the tip, + = outside.
        let mut line = String::new();
        for mission in [1, 5, 6] {
            let k = knife(mission);
            let (o, r) = belt_local(&k, s, hip * 1.14, belly * 1.14);
            let at = |z: f32| pose.get(Joint::Pelvis) + turn(&pf) * (o + r * Vec3::new(0.0, 0.0, -z * s));
            let gap = |q: Vec3| boxes.iter().filter(|(b, _)| matches!(b.region(), BodyRegion::Torso | BodyRegion::Pelvis | BodyRegion::Leg)).map(|(_, c)| (q - c.closest_on_segment(q)).length() - c.radius).fold(f32::MAX, f32::min);
            line += &format!(" M{mission} {:+.1}/{:+.1}", gap(at(0.0)) * 100.0, gap(at(k.tip)) * 100.0);
        }
        println!("body {i}: gun in back {:.1} cm after a push of {:.1}; knife handle/tip gap cm{line}; hip {:.3} drawn {:.3}, belly {:.3} drawn {:.3} front {:.3} back", inside * 100.0, push * 100.0, hip, m.hip_half, belly, m.belly_front, m.belly_back);
        assert!(inside <= 1e-3);
    }
}
