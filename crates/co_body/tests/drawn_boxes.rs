//! Row A2: the hit boxes follow the drawn body. 2,000 rays each from the front, the side and the back at the very surface the
//! game draws (the one-piece skin, and the rigid pieces of `CO_RIG=rigid`), against the capsules the bullets use. Hands are
//! left out (they have their own boxes).
use co_body::bodies::{bones, drawn_pieces, index_of, shapes, soldier, Bone, Morph};
use co_body::face::{head_rot, SKULL};
use co_body::soldier_boxes::{hitboxes_with, Fit};
use co_body::co_mesh::figure::{Lod, BELT, JACKET, NECK, TROUSERS};
use co_body::skin::{bind_bones, bones as skin_bones, skin, FOREARM, UPPER_ARM};
use co_body::{hitboxes, relaxed_pose, rest_pose, Joint, Pose, PoseTwist, Proportions, Sex};
use co_core::{BodyPart, BodyRegion, Capsule, Ray};
use glam::{Quat, Vec3};

const MORPHS: [Morph; 4] = [Morph::Lean, Morph::Stocky, Morph::Big, Morph::Hero];
/// `shapes()` by name.
const WHO: [&str; co_body::bodies::BODIES] = ["Lean Male", "Stocky Male", "Big Male", "Lean Female", "Stocky Female", "Big Female", "Hero Male", "Hero Female"];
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

/// Which of the two drawings.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Rig {
    Skin,
    Rigid,
}

/// Every triangle of the drawn man, placed exactly as `plugins/skin.rs` or `plugins/rig.rs` does.
fn drawn(p: &Proportions, pose: &Pose, rig: Rig) -> Vec<Tri> {
    let (i, k) = index_of(p).expect("a soldier");
    let mut out = vec![];
    if rig == Rig::Skin {
        let m = skin(i, Lod::Near);
        // The bones carry the size (`scale: k`), so the skin is posed at table size round each bone.
        let (from, to) = (bind_bones(i), skin_bones(pose, &PoseTwist::default()));
        let at: Vec<Vec3> = (0..m.pos.len()).map(|v| m.skin[v].iter().map(|(b, w)| {
            let (f, t) = (from[*b as usize], to[*b as usize]);
            (t.0 + t.1 * (f.1.inverse() * (m.pos[v] - f.0)) * k) * *w
        }).sum()).collect();
        for f in &m.faces {
            let where_ = match f.tag {
                NECK => BodyRegion::Head,
                // The collar stands round the neck box.
                JACKET if f.ids().iter().all(|v| m.pos[*v as usize].y >= shapes()[i].torso[13].0 * 0.01 - 1e-4) => BodyRegion::Head,
                UPPER_ARM | FOREARM => BodyRegion::Arm,
                JACKET | BELT => BodyRegion::Torso,
                // One skin has no cut between trunk and leg: the line of the groin, from the crotch up to the hip joint.
                TROUSERS if {
                    let (c, n) = (f.ids().iter().map(|v| m.pos[*v as usize]).sum::<Vec3>(), f.ids().len() as f32);
                    let (low, hip) = (shapes()[i].torso[0].0 * 0.01, shapes()[i].joints().hip.y);
                    c.y / n > low + (hip - low) * (c.x.abs() / n / (shapes()[i].torso[0].1 * 0.01)).min(1.0)
                } => BodyRegion::Torso,
                _ => BodyRegion::Leg,
            };
            let ids = f.ids();
            out.extend((1..ids.len() - 1).map(|n| ([ids[0], ids[n], ids[n + 1]].map(|v| at[v as usize]), where_)));
        }
    } else {
        let at = bones(pose);
        for (bone, _, m) in drawn_pieces(i) {
            let (o, q) = at[bone as usize];
            out.extend(m.triangles().iter().map(|t| (t.map(|v| o + q * (m.pos[v as usize] * k)), region(bone))));
        }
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

fn case(name: String, p: Proportions, pose: Pose, rig: Rig) -> Case {
    let tris = drawn(&p, &pose, rig);
    let rays = rays(&tris);
    let near = |r: &Ray, some: &[&Tri]| some.iter().filter_map(|t| hit(&t.0, r).map(|d| (d, t.1))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1);
    // All rays are level, so a ray can only meet triangles that span its height: rows of 1 cm, a hair wider than the triangle.
    let low = tris.iter().flat_map(|t| t.0).fold(f32::MAX, |m, p| m.min(p.y));
    let row = |y: f32| ((y - low) * 100.0).floor().max(0.0) as usize;
    let mut rows: Vec<Vec<&Tri>> = vec![];
    for t in &tris {
        let (a, b) = t.0.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
        let (a, b) = (row(a - 1e-3), row(b + 1e-3));
        rows.resize(rows.len().max(b + 1), vec![]);
        rows[a..=b].iter_mut().for_each(|r| r.push(t));
    }
    let seen: Vec<_> = rays.iter().map(|r| near(r, rows.get(row(r.origin.y)).map_or(&[], |v| v))).collect();
    // The shortcut against the full search, on every 97th ray.
    let all: Vec<&Tri> = tris.iter().collect();
    assert!(rays.iter().zip(&seen).step_by(97).all(|(r, s)| near(r, &all) == *s), "rows lose a triangle");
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

fn cases(rig: Rig) -> Vec<Case> {
    let mut v = vec![];
    for m in MORPHS {
        for sex in [Sex::Male, Sex::Female] {
            let p = soldier(m, sex, if sex == Sex::Male { 1.0 } else { 0.97 });
            for (n, pose) in [("hanging", relaxed_pose(&p)), ("rifle", rest_pose(&p)), ("crouch", crouch(&p))] {
                v.push(case(format!("{m:?} {sex:?} {n}"), p, pose, rig));
            }
        }
    }
    v.extend(in_motion(rig, include_str!("motion_poses.txt")));
    v
}

/// What men really do: walk, aim, crouch-walk and lie, as MOTION poses them (joints written down on 29 Dec 2026; this crate
/// cannot call `co_motion`).
fn in_motion(rig: Rig, lines: &str) -> Vec<Case> {
    lines.lines().map(|l| {
        let mut w = l.split(' ');
        let (i, name) = (w.next().unwrap().parse::<usize>().unwrap(), w.next().unwrap());
        let x: Vec<f32> = w.map(|x| x.parse().unwrap()).collect();
        assert_eq!(x.len(), 3 * Joint::COUNT);
        let mut pose = Pose::default();
        for (j, x) in Joint::ALL.into_iter().zip(x.chunks(3)) {
            pose.set(j, Vec3::new(x[0], x[1], x[2]));
        }
        case(format!("{} {name}", WHO[i]), co_body::bodies::props_of(i), pose, rig)
    }).collect()
}

/// Turned to the side: "front" and "back" mean nothing against the camera.
fn turned(c: &Case) -> bool {
    !(c.name.ends_with("hanging") || c.name.ends_with("rifle"))
}

fn follow(rig: Rig, most: f32, region: f32, face_min: f32) {
    let (mut worst, mut prone) = ((0.0f32, 1.0f32, 1.0f32), 1.0f32);
    for c in cases(rig) {
        let (all, either, right) = compare(&c, &hitboxes(&c.pose, &c.p));
        // Aiming and moving turn the chest away from the camera, so front and back mean nothing there.
        let face = if turned(&c) { 1.0 } else { front_is_front(&c, &hitboxes(&c.pose, &c.p)) };
        println!("{rig:?} {:<24} disagree {:.2} % of all rays, {:.2} % of rays on the body; right region {:.1} %, right side of the trunk {:.1} %", c.name, all * 100.0, either * 100.0, right * 100.0, face * 100.0);
        // A man on his belly shows the axis views his feet and his crown: thigh and seat lie behind each other there.
        if c.name.ends_with("prone") {
            prone = prone.min(right);
        } else {
            worst.1 = worst.1.min(right);
        }
        (worst.0, worst.2) = (worst.0.max(all), worst.2.min(face));
    }
    println!("{rig:?} worst: {:.2} % disagree, {:.1} % right region (prone {:.1} %), {:.1} % right side", worst.0 * 100.0, worst.1 * 100.0, prone * 100.0, worst.2 * 100.0);
    assert!(prone >= 0.89);
    assert!(worst.0 <= most, "SCULPT-6 allows 3 %");
    assert!(worst.1 >= region);
    // Front or back only names the hit: `BodyPart` gives chest and upper back, belly and lower back the same damage. The wave
    // 5 girth names 91 to 95 % rightly but misses the drawn body three times as often.
    assert!(worst.2 >= face_min);
}

#[test]
fn boxes_follow_the_drawn_body() {
    follow(Rig::Skin, 0.03, 0.94, 0.84);
}

/// The agent in 36 poses the tuner never saw (walk, run, aim, crouch, lie at other moments and pitches).
#[test]
fn boxes_follow_the_agent_in_unseen_poses() {
    let (mut worst, mut sum, mut over) = ((0.0f32, String::new()), 0.0, 0);
    let all = in_motion(Rig::Skin, include_str!("motion_poses_unseen.txt"));
    for c in &all {
        let (off, _, right) = compare(c, &hitboxes(&c.pose, &c.p));
        println!("{:<24} {:.2} % right region {:.1} %", c.name, off * 100.0, right * 100.0);
        sum += off;
        over += (off > 0.03) as u32;
        if off > worst.0 {
            worst = (off, c.name.clone());
        }
    }
    println!("unseen: {} poses, mean {:.2} %, worst {:.2} % ({}), {over} over 3 %", all.len(), sum / all.len() as f32 * 100.0, worst.0 * 100.0, worst.1);
    assert!(all.len() == 36 && worst.0 <= 0.035);
}

/// The boxes are laid for the skin; the rigid fallback is allowed a little more.
#[test]
fn boxes_follow_the_rigid_fallback() {
    follow(Rig::Rigid, 0.035, 0.935, 0.84);
}

/// The comparison must be able to fail: the boxes of another body and boxes 15 % too thin are both caught.
#[test]
fn wrong_boxes_are_caught() {
    for m in MORPHS {
        let p = soldier(m, Sex::Male, 1.0);
        let c = case(format!("{m:?}"), p, relaxed_pose(&p), Rig::Skin);
        let good = compare(&c, &hitboxes(&c.pose, &p)).0;
        // Same joints with the girth of the wave 5 formula: printed for the record.
        let old = Proportions { head_scale: p.head_scale + 0.001, ..p };
        assert!(index_of(&old).is_none());
        let mut thin = Fit::BEST[Fit::slot(index_of(&p).unwrap().0)];
        [1, 4, 7, 10, 13, 16, 19, 22, 24, 25, 26, 28, 29].iter().for_each(|i| thin.0[*i] *= 0.85);
        let other = soldier(MORPHS[(m as usize + 1) % 4], Sex::Male, 1.0);
        let got = [hitboxes(&c.pose, &old), hitboxes_with(&c.pose, &p, &thin), hitboxes(&c.pose, &other)].map(|b| compare(&c, &b).0);
        println!("{m:?}: right side of the trunk: own {:.1} %, wave 5 girth {:.1} %", front_is_front(&c, &hitboxes(&c.pose, &p)) * 100.0, front_is_front(&c, &hitboxes(&c.pose, &old)) * 100.0);
        println!("{m:?}: own {:.2} %, wave 5 girth {:.2} %, 15 % thinner {:.2} %, another body {:.2} %", good * 100.0, got[0] * 100.0, got[1] * 100.0, got[2] * 100.0);
        assert!(got[1] > 0.03 && got[2] > 0.03, "{got:?}");
    }
}

/// Finds `Fit::BEST`: `cargo test --release -p co_body --test drawn_boxes tune -- --ignored --nocapture`.
#[test]
#[ignore]
fn tune() {
    std::thread::scope(|t| {
        // `SLOTS=3,4` tunes the two agents only.
        let want: Vec<usize> = std::env::var("SLOTS").map_or((0..Fit::BEST.len()).collect(), |v| v.split(',').map(|x| x.parse().unwrap()).collect());
        let runs: Vec<_> = want.into_iter().map(|m| t.spawn(move || tune_one(m))).collect();
        for r in runs {
            println!("{}", r.join().unwrap());
        }
    });
}

fn tune_one(m: usize) -> String {
    let cases: Vec<Case> = cases(Rig::Skin).into_iter().filter(|c| Fit::slot(index_of(&c.p).unwrap().0) == m).collect();
    let cost = |f: &Fit| {
        let e: Vec<(f32, f32, Option<f32>, f32)> = cases.iter().map(|c| {
            let hb = hitboxes_with(&c.pose, &c.p, f);
            let (off, _, right) = compare(c, &hb);
            (off, right, (!turned(c)).then(|| front_is_front(c, &hb)), butt_seat(c, &hb))
        }).collect();
        let n = e.len() as f32;
        let mean = e.iter().map(|x| x.0 + 0.3 * (1.0 - x.1)).sum::<f32>() / n;
        let side: Vec<f32> = e.iter().filter_map(|x| x.2).map(|x| 1.0 - x).collect();
        // The 3 % is a wall for every pose; inside it the right part counts most.
        let over = e.iter().map(|x| (x.0 - 0.0285).max(0.0)).sum::<f32>();
        let lost = e.iter().zip(&cases).map(|(x, c)| (if c.name.ends_with("prone") { 0.92 } else { 0.945 } - x.1).max(0.0)).sum::<f32>();
        // The parts a bullet must find in a standing man (`parts_sit_where_a_body_has_them`).
        let swapped = cases.iter().filter(|c| c.name.ends_with("hanging")).map(|c| misplaced(&hitboxes_with(&c.pose, &c.p, f), &c.pose).len()).sum::<usize>();
        mean + 0.5 * swapped as f32 + 20.0 * over + 1.5 * lost + 0.2 * side.iter().map(|x| (x - 0.10).max(0.0) + 8.0 * (x - 0.155).max(0.0)).sum::<f32>() + 0.8 * e.iter().map(|x| (x.3 - 0.004).max(0.0)).sum::<f32>()
    };
    let mut best = (cost(&Fit::BEST[m]), Fit::BEST[m]);
    let mut out = format!("{m:?} start {:.4}", best.0);
    for step in if std::env::var_os("FINE").is_some() { [0.02f32, 0.01, 0.006, 0.003] } else { [0.05, 0.02, 0.01, 0.004] } {
        for _ in 0..std::env::var("PASSES").map_or(3, |v| v.parse().unwrap()) {
            let before = best.0;
            for i in 0..best.1 .0.len() {
                for s in [step, -step] {
                    let mut f = best.1;
                    f.0[i] += if i >= 47 && i < 52 || i == 44 { s * 0.25 } else { s };
                    // The front thigh box must not swallow the back one (`parts_sit_where_a_body_has_them`).
                    if f.0[25] > f.0[26] + 0.05 {
                        continue;
                    }
                    let c = cost(&f);
                    if c < best.0 {
                        best = (c, f);
                    }
                }
            }
            if best.0 >= before {
                break;
            }
        }
        out += &format!(" | {step}: {:.4}", best.0);
    }
    for c in &cases {
        let hb = hitboxes_with(&c.pose, &c.p, &best.1);
        out += &format!("\n{} {:.4?} {:.3} seat {:.1} cm", c.name, compare(c, &hb), front_is_front(c, &hb), butt_seat(c, &hb) * 100.0);
    }
    out + &format!("\nFIT {m:?} {:.3?}", best.1 .0)
}

/// Middle of the trunk of a standing man, height and side against the part a ray finds there. Empty = all right.
fn misplaced(hb: &[(BodyPart, Capsule)], pose: &Pose) -> Vec<(f32, bool, Option<BodyPart>)> {
    use BodyPart::*;
    let (pel, neck) = (pose.get(Joint::Pelvis).y, pose.get(Joint::Neck).y);
    [(0.3, true, Abdomen), (0.88, false, UpperBack), (0.58, false, MiddleBack), (0.3, false, LowerBack), (-0.1, false, Buttocks), (-0.2, true, Groin)].into_iter().filter_map(|(t, front, want)| {
        let (z, d) = if front { (-5.0, Vec3::Z) } else { (5.0, Vec3::NEG_Z) };
        let got = first(hb, &Ray::new(Vec3::new(0.0, pel + (neck - pel) * t, z), d));
        (got != Some(want)).then_some((t, front, got))
    }).collect()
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
            assert!(misplaced(&hb, &pose).is_empty(), "{m:?} {sex:?}: {:?}", misplaced(&hb, &pose));
            let thigh = pose.get(Joint::HipL).lerp(knee, 0.5);
            assert_eq!((shoot(thigh.x, thigh.y, true), shoot(thigh.x, thigh.y, false)), (B::UpperLegFrontL, B::UpperLegBackL), "{m:?} {sex:?}");
            assert_eq!(shoot(0.0, p.height - 0.08, true), B::Head);
        }
    }
}

#[test]
fn eight_bodies_and_nobody_else() {
    use Morph::*;
    use Sex::*;
    for (i, (m, sex)) in [(Lean, Male), (Stocky, Male), (Big, Male), (Lean, Female), (Stocky, Female), (Big, Female), (Hero, Male), (Hero, Female)].into_iter().enumerate() {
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

/// The agent changes his flesh and nothing else here: every bone length and the height stay. (MOTION then holds the gun round the
/// new flesh: arms up to 12 cm, head 2.5 cm lower at the sights, legs and steps the same.)
#[test]
fn the_agent_keeps_his_bones() {
    use co_body::{bodies::hero, Archetype, BodyDims};
    for (n, sex) in [Sex::Male, Sex::Female].into_iter().enumerate() {
        // As `player.rs` casts him from `NeedsRig::default()`.
        let old = Archetype::derive_cast(1.8, 0.5, Some((Archetype::Agent, sex)), 1, true).2;
        let new = hero(&old).unwrap_or_else(|| panic!("{sex:?}: not known as the agent"));
        assert_eq!(index_of(&new), Some((co_body::bodies::HERO_MAN + n, 1.0)));
        assert_eq!(BodyDims::from(&old), BodyDims::from(&new));
        assert_eq!((rest_pose(&old), relaxed_pose(&old)), (rest_pose(&new), relaxed_pose(&new)));
        assert!(hero(&new).is_none(), "asked twice");
        // How much of him a shooter sees, old boxes against new.
        for (name, pose) in [("hanging", relaxed_pose(&old)), ("rifle", rest_pose(&old)), ("crouch", crouch(&old))] {
            let c = case(String::new(), new, pose, Rig::Skin);
            let seen = |p: &Proportions| {
                let hb = hitboxes(&c.pose, p);
                c.rays.iter().filter(|r| first(&hb, r).is_some()).count() as f32
            };
            println!("{sex:?} {name}: target area new / old {:.3}", seen(&new) / seen(&old));
        }
    }
    assert!([Archetype::Guard, Archetype::Civilian].iter().all(|a| hero(&a.proportions(Sex::Male)).is_none()));
}

/// Which box names the wrong region.
#[test]
#[ignore]
fn wrong_regions() {
    let mut n = std::collections::BTreeMap::<String, u32>::new();
    for c in cases(Rig::Skin) {
        let hb = hitboxes(&c.pose, &c.p);
        for (r, seen) in c.rays.iter().zip(&c.seen) {
            if let (Some(b), Some(s)) = (first(&hb, r), seen) {
                let g = if b.region() == BodyRegion::Pelvis { BodyRegion::Torso } else { b.region() };
                if g != *s {
                    *n.entry(format!("{b:?} on {s:?}")).or_default() += 1;
                }
            }
        }
    }
    let mut n: Vec<_> = n.into_iter().collect();
    n.sort_by_key(|x| -(x.1 as i32));
    println!("{:?}", &n[..20]);
}

/// Where the two disagree, as height bands: `cargo test -p co_body --test drawn_boxes where_ -- --ignored --nocapture`.
#[test]
#[ignore]
fn where_they_differ() {
    for c in cases(Rig::Skin).into_iter().filter(|c| c.name.contains(" Male") && (c.name.contains("hang") || c.name.contains("prone") || c.name.contains("walk"))) {
        let (p, m) = (c.p, &c.name);
        let hb = hitboxes(&c.pose, &p);
        for (v, view) in ["front", "side", "back"].iter().enumerate() {
            let mut band = std::collections::BTreeMap::<(i32, String), (u32, u32)>::new();
            for n in v * RAYS..(v + 1) * RAYS {
                let (r, seen, b) = (&c.rays[n], c.seen[n], first(&hb, &c.rays[n]));
                if seen.is_some() != b.is_some() {
                    let who = seen.map(|x| format!("{:?} not boxed", x)).unwrap_or_else(|| format!("{:?} too fat", b.unwrap()));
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
