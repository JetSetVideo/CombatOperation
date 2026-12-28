//! Row A2: the hit boxes follow the drawn body. 2,000 rays each from the front, the side and the back at the very pieces the
//! rig draws, against the capsules the bullets use. Hands are left out (they keep their wave 5 mesh until row A1).
use co_body::bodies::{bones, drawn_pieces, index_of, shapes, soldier, Bone, Morph};
use co_body::face::{head_rot, SKULL};
use co_body::soldier_boxes::{hitboxes_with, Fit};
use co_body::{hitboxes, relaxed_pose, rest_pose, Joint, Pose, Proportions, Sex};
use co_core::{BodyPart, BodyRegion, Capsule, Ray};
use glam::{Quat, Vec3};

const MORPHS: [Morph; 3] = [Morph::Lean, Morph::Stocky, Morph::Big];
const RAYS: usize = 2000;

type Tri = ([Vec3; 3], BodyRegion);

fn region(b: Bone) -> BodyRegion {
    use Bone::*;
    match b {
        Neck => BodyRegion::Head,
        Pelvis | Belly | Ribs | Chest => BodyRegion::Torso,
        UpperArmL | UpperArmR | ForearmL | ForearmR => BodyRegion::Arm,
        _ => BodyRegion::Leg,
    }
}

/// Every triangle of the drawn man, placed exactly as `plugins/rig.rs` does.
fn drawn(p: &Proportions, pose: &Pose) -> Vec<Tri> {
    let (i, k) = index_of(p).expect("a soldier");
    let at = bones(pose);
    let mut out = vec![];
    for (bone, _, m) in drawn_pieces(i) {
        let (o, q) = at[bone as usize];
        out.extend(m.triangles().iter().map(|t| (t.map(|v| o + q * (m.pos[v as usize] * k)), region(bone))));
    }
    let (o, q, k) = (pose.get(Joint::Head), head_rot(pose), p.height / 1.8 * p.head_scale);
    for (c, r) in SKULL {
        let m = co_body::co_mesh::ellipsoid(Vec3::from(c), Vec3::from(r), 18, 12);
        out.extend(m.triangles().iter().map(|t| (t.map(|v| o + q * (m.pos[v as usize] * k)), BodyRegion::Head)));
    }
    out
}

fn hit(tri: &[Vec3; 3], r: &Ray) -> Option<f32> {
    let (e1, e2) = (tri[1] - tri[0], tri[2] - tri[0]);
    let h = r.dir.cross(e2);
    let det = e1.dot(h);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = r.origin - tri[0];
    let (u, q) = (s.dot(h) / det, s.cross(e1));
    let (v, t) = (r.dir.dot(q) / det, e2.dot(q) / det);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
}

/// Rays spread evenly over the rectangle around the drawn man: front, right side, back.
fn rays(tris: &[Tri]) -> Vec<Ray> {
    let mut out = vec![];
    for yaw in [0.0f32, std::f32::consts::FRAC_PI_2, std::f32::consts::PI] {
        let q = Quat::from_rotation_y(yaw);
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for p in tris.iter().flat_map(|t| t.0) {
            let l = q.inverse() * p;
            (lo, hi) = (lo.min(l), hi.max(l));
        }
        for n in 0..RAYS {
            let (u, v) = ((n as f32 + 0.5) / RAYS as f32, (n as f32 * 0.618_034).fract());
            let p = Vec3::new(lo.x + (hi.x - lo.x) * v, lo.y + (hi.y - lo.y) * u, -5.0);
            out.push(Ray::new(q * p, q * Vec3::Z));
        }
    }
    out
}

fn first(boxes: &[(BodyPart, Capsule)], r: &Ray) -> Option<BodyPart> {
    co_body::first_hit(boxes, r, 20.0, |b| !matches!(b, BodyPart::HandL | BodyPart::HandR | BodyPart::FingersL | BodyPart::FingersR)).map(|h| h.0)
}

struct Case {
    name: String,
    p: Proportions,
    pose: Pose,
    rays: Vec<Ray>,
    seen: Vec<Option<BodyRegion>>,
}

fn case(name: String, p: Proportions, pose: Pose) -> Case {
    let tris = drawn(&p, &pose);
    let rays = rays(&tris);
    let near = |r: &Ray| tris.iter().filter_map(|t| hit(&t.0, r).map(|d| (d, t.1))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1);
    let seen = rays.iter().map(near).collect();
    Case { name, p, pose, rays, seen }
}

/// (rays that hit one and miss the other / all rays, the same / rays that hit either, right region / rays that hit both).
fn compare(c: &Case, boxes: &[(BodyPart, Capsule)]) -> (f32, f32, f32) {
    let (mut off, mut any, mut both, mut same) = (0, 0, 0, 0);
    for (r, seen) in c.rays.iter().zip(&c.seen) {
        let b = first(boxes, r);
        off += (b.is_some() != seen.is_some()) as u32;
        any += (b.is_some() || seen.is_some()) as u32;
        if let (Some(b), Some(s)) = (b, seen) {
            both += 1;
            // Hips, seat and groin are drawn as one piece with the belly.
            let r = if b.region() == BodyRegion::Pelvis { BodyRegion::Torso } else { b.region() };
            same += (r == *s) as u32;
        }
    }
    (off as f32 / c.rays.len() as f32, off as f32 / any as f32, same as f32 / both as f32)
}

/// Share of rays into the trunk from the front that find a front part, and from behind a back part.
fn front_is_front(c: &Case, boxes: &[(BodyPart, Capsule)]) -> f32 {
    use BodyPart::*;
    let (mut n, mut ok) = (0, 0);
    for (view, front) in [(0, true), (2, false)] {
        for r in &c.rays[view * RAYS..(view + 1) * RAYS] {
            let is_front = match first(boxes, r) {
                Some(Chest | Heart | Abdomen | Hips | Groin) => true,
                Some(UpperBack | MiddleBack | LowerBack | Buttocks) => false,
                _ => continue,
            };
            n += 1;
            ok += (is_front == front) as u32;
        }
    }
    ok as f32 / n as f32
}

/// Where MOTION seats a rifle butt: in front of the right shoulder, up to a cheek weld. How much further away the chest and
/// shoulder boxes are than the nearest box of the trunk: if this grows, the butt rests on a box of the back.
fn butt_seat(c: &Case, boxes: &[(BodyPart, Capsule)]) -> f32 {
    use BodyPart::*;
    let f = co_body::BodyFrame::chest(&c.pose);
    let s = c.p.height / 1.8;
    let mut worst = 0.0f32;
    for up in [0.0, 0.04, 0.08] {
        let p = c.pose.get(Joint::ShoulderR) + (f.fwd * 0.07 - f.right * 0.04 + f.up * up) * s;
        let to = |named: bool| {
            let near = boxes.iter().filter(|(b, _)| if named { matches!(b, Chest | ShoulderR) } else { matches!(b, Chest | ShoulderR | UpperBack | MiddleBack) });
            near.map(|(_, k)| (p - k.closest_on_segment(p)).length() - k.radius).fold(f32::MAX, f32::min)
        };
        worst = worst.max(to(true) - to(false));
    }
    worst
}

/// Crouched, aiming, chest turned 35 deg: joints that no standing pose has.
fn crouch(p: &Proportions) -> Pose {
    use Joint::*;
    let mut pose = rest_pose(p);
    let d = co_body::BodyDims::from(p);
    let down = Vec3::NEG_Y * d.thigh * 0.6;
    let spin = Quat::from_rotation_y(0.6);
    for j in Joint::ALL {
        if matches!(j, KneeL | KneeR | AnkleL | AnkleR | HeelL | HeelR | BallL | BallR | ToeTipL | ToeTipR) {
            continue;
        }
        let at = pose.get(j);
        let turns = !matches!(j, Pelvis | HipL | HipR | SpineLower | SpineMid);
        pose.set(j, if turns { spin * at } else { at } + down);
    }
    for (h, k, a) in [(HipL, KneeL, AnkleL), (HipR, KneeR, AnkleR)] {
        let (knee, _) = co_body::two_bone_ik(pose.get(h), pose.get(a), d.thigh, d.shin, Vec3::NEG_Z);
        pose.set(k, knee);
    }
    pose
}

fn cases() -> Vec<Case> {
    let mut v = vec![];
    for m in MORPHS {
        for sex in [Sex::Male, Sex::Female] {
            let p = soldier(m, sex, if sex == Sex::Male { 1.0 } else { 0.97 });
            for (n, pose) in [("hanging", relaxed_pose(&p)), ("rifle", rest_pose(&p)), ("crouch", crouch(&p))] {
                v.push(case(format!("{m:?} {sex:?} {n}"), p, pose));
            }
        }
    }
    v
}

#[test]
fn boxes_follow_the_drawn_body() {
    let mut worst = (0.0f32, 1.0f32, 1.0f32);
    for c in cases() {
        let (all, either, right) = compare(&c, &hitboxes(&c.pose, &c.p));
        // The crouch turns the chest away from the camera, so front and back mean nothing there.
        let face = if c.name.ends_with("crouch") { 1.0 } else { front_is_front(&c, &hitboxes(&c.pose, &c.p)) };
        println!("{:<24} disagree {:.2} % of all rays, {:.2} % of rays on the body; right region {:.1} %, right side of the trunk {:.1} %", c.name, all * 100.0, either * 100.0, right * 100.0, face * 100.0);
        worst = (worst.0.max(all), worst.1.min(right), worst.2.min(face));
    }
    println!("worst: {:.2} % disagree, {:.1} % right region, {:.1} % right side", worst.0 * 100.0, worst.1 * 100.0, worst.2 * 100.0);
    assert!(worst.0 <= 0.03, "SCULPT-6 allows 3 %");
    assert!(worst.1 >= 0.94);
    // Front or back only names the hit: `BodyPart` gives chest and upper back, belly and lower back the same damage. The wave
    // 5 girth names 91 to 95 % rightly but misses the drawn body three times as often.
    assert!(worst.2 >= 0.84);
}

/// The comparison must be able to fail: the boxes of another body and boxes 15 % too thin are both caught.
#[test]
fn wrong_boxes_are_caught() {
    for m in MORPHS {
        let p = soldier(m, Sex::Male, 1.0);
        let c = case(format!("{m:?}"), p, relaxed_pose(&p));
        let good = compare(&c, &hitboxes(&c.pose, &p)).0;
        // Same joints with the girth of the wave 5 formula: printed for the record.
        let old = Proportions { head_scale: p.head_scale + 0.001, ..p };
        assert!(index_of(&old).is_none());
        let mut thin = Fit::BEST;
        [1, 4, 7, 10, 13, 16, 19, 22, 24, 25, 26, 28, 29].iter().for_each(|i| thin.0[*i] *= 0.85);
        let other = soldier(MORPHS[(m as usize + 1) % 3], Sex::Male, 1.0);
        let got = [hitboxes(&c.pose, &old), hitboxes_with(&c.pose, &p, &thin), hitboxes(&c.pose, &other)].map(|b| compare(&c, &b).0);
        println!("{m:?}: right side of the trunk: own {:.1} %, wave 5 girth {:.1} %", front_is_front(&c, &hitboxes(&c.pose, &p)) * 100.0, front_is_front(&c, &hitboxes(&c.pose, &old)) * 100.0);
        println!("{m:?}: own {:.2} %, wave 5 girth {:.2} %, 15 % thinner {:.2} %, another body {:.2} %", good * 100.0, got[0] * 100.0, got[1] * 100.0, got[2] * 100.0);
        assert!(got[1] > 0.03 && got[2] > 0.03, "{got:?}");
    }
}

/// Finds `Fit::BEST`: `cargo test -p co_body --test drawn_boxes tune -- --ignored --nocapture`.
#[test]
#[ignore]
fn tune() {
    let cases = cases();
    let cost = |f: &Fit| {
        let e: Vec<(f32, f32, Option<f32>, f32)> = std::thread::scope(|t| {
            let run: Vec<_> = cases.iter().map(|c| t.spawn(move || {
                let hb = hitboxes_with(&c.pose, &c.p, f);
                let (off, _, right) = compare(c, &hb);
                (off, right, (!c.name.ends_with("crouch")).then(|| front_is_front(c, &hb)), butt_seat(c, &hb))
            })).collect();
            run.into_iter().map(|r| r.join().unwrap()).collect()
        });
        let n = e.len() as f32;
        let (mean, worst) = (e.iter().map(|x| x.0 + 0.3 * (1.0 - x.1)).sum::<f32>() / n, e.iter().map(|x| x.0).fold(0.0, f32::max));
        let side: Vec<f32> = e.iter().filter_map(|x| x.2).map(|x| 1.0 - x).collect();
        let bad = side.iter().fold(0.0, |a: f32, b| a.max(*b));
        // The 3 % is a wall; inside it the right part counts most.
        mean + 10.0 * (worst - 0.0285).max(0.0) + 0.3 * side.iter().sum::<f32>() / side.len() as f32 + 0.3 * bad + 1.5 * e.iter().map(|x| (x.3 - 0.005).max(0.0)).sum::<f32>() / n
    };
    let mut best = (cost(&Fit::BEST), Fit::BEST);
    println!("start {:.4}", best.0);
    for step in [0.04f32, 0.02, 0.01, 0.02, 0.006] {
        for _ in 0..3 {
            for i in 0..best.1 .0.len() {
                for s in [step, -step] {
                    let mut f = best.1;
                    f.0[i] += if i >= 47 && i < 52 || i == 44 { s * 0.25 } else { s };
                    let c = cost(&f);
                    if c < best.0 {
                        best = (c, f);
                    }
                }
            }
        }
        println!("step {step}: {:.4}", best.0);
    }
    for c in &cases {
        let hb = hitboxes_with(&c.pose, &c.p, &best.1);
        println!("{} {:.4?} {:.3} seat {:.1} cm", c.name, compare(c, &hb), front_is_front(c, &hb), butt_seat(c, &hb) * 100.0);
    }
    println!("{:.3?}", best.1 .0);
}

/// What a bullet finds, body by body: the heart lies inside the chest box, on the left, and the named parts sit where they should.
#[test]
fn parts_sit_where_a_body_has_them() {
    use BodyPart as B;
    for m in MORPHS {
        for sex in [Sex::Male, Sex::Female] {
            let p = soldier(m, sex, 0.97);
            let pose = relaxed_pose(&p);
            let hb = hitboxes(&pose, &p);
            assert!(hb.len() == BodyPart::COUNT && hb.iter().enumerate().all(|(i, (b, c))| b.index() == i && c.radius > 0.0 && c.a.is_finite() && c.b.is_finite()));
            let (heart, chest) = (hb[B::Heart.index()].1, hb[B::Chest.index()].1);
            assert!((heart.a - chest.closest_on_segment(heart.a)).length() + heart.radius <= chest.radius + 1e-4, "{m:?} {sex:?}");
            assert!(heart.a.x < -0.01);
            let (pel, neck, knee) = (pose.get(Joint::Pelvis).y, pose.get(Joint::Neck).y, pose.get(Joint::KneeL));
            let at = |t: f32| pel + (neck - pel) * t;
            let shoot = |x: f32, y: f32, front: bool| {
                let (z, d) = if front { (-5.0, Vec3::Z) } else { (5.0, Vec3::NEG_Z) };
                first(&hb, &Ray::new(Vec3::new(x, y, z), d)).unwrap_or_else(|| panic!("{m:?} {sex:?}: nothing at {x} {y}"))
            };
            assert!(matches!(shoot(-0.03, at(0.74), true), B::Chest | B::Heart));
            assert_eq!(shoot(0.0, at(0.3), true), B::Abdomen);
            assert_eq!(shoot(0.0, at(0.88), false), B::UpperBack);
            assert_eq!(shoot(0.0, at(0.58), false), B::MiddleBack);
            assert_eq!(shoot(0.0, at(0.3), false), B::LowerBack);
            assert_eq!(shoot(0.0, at(-0.1), false), B::Buttocks);
            assert_eq!(shoot(0.0, at(-0.2), true), B::Groin);
            let thigh = pose.get(Joint::HipL).lerp(knee, 0.5);
            assert_eq!((shoot(thigh.x, thigh.y, true), shoot(thigh.x, thigh.y, false)), (B::UpperLegFrontL, B::UpperLegBackL));
            assert_eq!(shoot(0.0, p.height - 0.08, true), B::Head);
        }
    }
}

#[test]
fn six_soldiers_and_nobody_else() {
    for (i, m) in MORPHS.into_iter().chain(MORPHS).enumerate() {
        let sex = if i < 3 { Sex::Male } else { Sex::Female };
        for period in [1.0, 0.985, 0.97] {
            let (n, k) = index_of(&soldier(m, sex, period)).unwrap();
            assert!(n == i && (k - period).abs() < 1e-5);
        }
        // The table's joints are the joints every other crate computes from `Proportions`.
        let (j, d) = (shapes()[i].joints(), co_body::BodyDims::from(&soldier(m, sex, 1.0)));
        for (a, b) in [(j.pelvis_y, d.pelvis_y), (j.neck_y, d.neck_y), (j.head_y, d.head_y), (j.shoulder.x, d.shoulder_half), (j.hip.x, d.hip_half), (j.hip.y, d.hip_y), (j.ankle.y, d.ankle_y), (j.upper_arm, d.upper_arm), (j.forearm, d.forearm), (j.hand, d.hand)] {
            assert!((a - b).abs() < 1e-5, "{m:?} {sex:?}: {a} against {b}");
        }
    }
    for a in co_body::Archetype::ALL {
        for s in [Sex::Male, Sex::Female] {
            assert!(index_of(&a.proportions(s)).is_none(), "{a:?} {s:?}");
        }
    }
    assert!(index_of(&Proportions::default()).is_none());
}

/// Where the two disagree, as height bands: `cargo test -p co_body --test drawn_boxes where_ -- --ignored --nocapture`.
#[test]
#[ignore]
fn where_they_differ() {
    for m in MORPHS {
        let p = soldier(m, Sex::Male, 1.0);
        let c = case(format!("{m:?}"), p, relaxed_pose(&p));
        let hb = hitboxes(&c.pose, &p);
        for (v, view) in ["front", "side", "back"].iter().enumerate() {
            let mut band = std::collections::BTreeMap::<(i32, String), (u32, u32)>::new();
            for n in v * RAYS..(v + 1) * RAYS {
                let (r, seen, b) = (&c.rays[n], c.seen[n], first(&hb, &c.rays[n]));
                if seen.is_some() != b.is_some() {
                    let who = seen.map(|x| format!("{x:?} not boxed")).unwrap_or_else(|| format!("{:?} too fat", b.unwrap()));
                    let e = band.entry(((r.origin.y / p.height * 20.0) as i32, who)).or_default();
                    e.0 += 1;
                }
            }
            let mut l: Vec<_> = band.into_iter().filter(|x| x.1 .0 >= 3).collect();
            l.sort_by_key(|x| -(x.0 .0));
            println!("{m:?} {view}: {}", l.iter().map(|((h, w), n)| format!("{:.2} {w} {}", *h as f32 / 20.0, n.0)).collect::<Vec<_>>().join(" | "));
        }
    }
}
