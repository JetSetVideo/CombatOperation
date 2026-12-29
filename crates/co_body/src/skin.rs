//! One closed skin per soldier (wave 6, SCULPT-3 and -4): weights for the mesh of `co_mesh::figure`, and where its bones are.
//!
//! Every knee and elbow has two helper bones at 1/3 and 2/3 of the bend, shoulder and hip one at half of it, so no ring is
//! ever mixed between two far apart turns: that is what makes a plain skin collapse.
use crate::bodies::{bones_turned, props_of, shapes, toe_yaw, Bone};
use crate::{BodyDims, Joint, Pose, PoseTwist, Proportions};
use co_mesh::body::{ARM_T, BodyShape};
use co_mesh::figure::{self, Lod, Part, BOOTS};
use co_mesh::PMesh;
use glam::{Quat, Vec3};

/// Bones: 5 of the trunk, then per arm (left, right) and per leg.
pub const BONES: usize = 5 + 2 * ARM + 2 * LEG;
const ARM: usize = 7;
const LEG: usize = 9;
/// Offsets inside an arm.
const SHOULDER: u8 = 0;
const UPPER: u8 = 1;
const ELBOW: u8 = 2;
const FORE: u8 = 4;
/// Offsets inside a leg.
const HIP: u8 = 0;
const THIGH: u8 = 1;
const THIGH_END: u8 = 2;
const KNEE: u8 = 3;
const SHIN: u8 = 5;
const SHIN_END: u8 = 7;
const FOOT: u8 = 8;

/// More face tags than `figure`: a sleeve may be short and a shoe low.
pub const UPPER_ARM: u8 = 6;
pub const FOREARM: u8 = 7;
pub const SHOE: u8 = 8;

/// Arms of the bind pose, degrees away from the body.
const OUT: f32 = 45.0;

fn arm(right: bool) -> u8 {
    (5 + right as usize * ARM) as u8
}
fn leg(right: bool) -> u8 {
    (5 + 2 * ARM + right as usize * LEG) as u8
}

/// The pose the skin is modelled in.
fn bind(p: &Proportions) -> Pose {
    use Joint as J;
    let (mut pose, d) = (crate::bodies::bind_pose(p), BodyDims::from(p));
    for (side, chain) in [(-1.0, [J::ShoulderL, J::ElbowL, J::WristL, J::FingerTipL]), (1.0, [J::ShoulderR, J::ElbowR, J::WristR, J::FingerTipR])] {
        let way = Quat::from_rotation_z(side * OUT.to_radians()) * Vec3::NEG_Y;
        let mut at = pose.get(chain[0]);
        for (j, l) in chain[1..].iter().zip([d.upper_arm, d.forearm, d.hand]) {
            at += way * l;
            pose.set(*j, at);
        }
    }
    pose
}

/// Place and turn of every bone of the skin, in the space of the pose.
pub fn bones(p: &Pose, tw: &PoseTwist) -> [(Vec3, Quat); BONES] {
    let b = bones_turned(p, tw, 0.0);
    let mut out = [(Vec3::ZERO, Quat::IDENTITY); BONES];
    out[..5].copy_from_slice(&b[..5]);
    let roll = Quat::from_rotation_y;
    for (n, (up, fore, thigh, shin, foot)) in [
        (Bone::UpperArmL, Bone::ForearmL, Bone::ThighL, Bone::ShinL, Bone::FootL),
        (Bone::UpperArmR, Bone::ForearmR, Bone::ThighR, Bone::ShinR, Bone::FootR),
    ].into_iter().enumerate() {
        let side = if n == 0 { -1.0 } else { 1.0 };
        let g = |x: Bone| b[x as usize];
        let (u, f) = (g(up), g(fore));
        let unmoved = b[Bone::Chest as usize].1 * Quat::from_rotation_z(side * OUT.to_radians());
        let a = arm(n == 1) as usize;
        let r = tw.forearm[n];
        out[a..a + ARM].copy_from_slice(&[
            (u.0, unmoved.slerp(u.1, 0.5)),
            u,
            (f.0, u.1.slerp(f.1, 1.0 / 3.0)),
            (f.0, u.1.slerp(f.1, 2.0 / 3.0)),
            f,
            (f.0, f.1 * roll(r * 0.5)),
            (f.0, f.1 * roll(r)),
        ]);
        let (t, s) = (g(thigh), g(shin));
        let end = t.1 * roll(tw.thigh[n]);
        let turned = tw.shin[n] + toe_yaw(s.1 * roll(tw.shin[n]), g(foot).1 * Vec3::NEG_Z);
        let l = leg(n == 1) as usize;
        out[l..l + LEG].copy_from_slice(&[
            (t.0, b[0].1.slerp(t.1, 0.5)),
            t,
            (t.0, end),
            (s.0, end.slerp(s.1, 1.0 / 3.0)),
            (s.0, end.slerp(s.1, 2.0 / 3.0)),
            s,
            (s.0, s.1 * roll(turned * 0.5)),
            (s.0, s.1 * roll(turned)),
            g(foot),
        ]);
    }
    out
}

/// Bones of the bind pose of `shapes()[i]`, unscaled: their inverse goes to the renderer.
pub fn bind_bones(i: usize) -> [(Vec3, Quat); BONES] {
    bones(&bind(&props_of(i)), &PoseTwist::default())
}

type On = [(u8, f32); 4];

/// `t` of the way along a row of bones.
fn along(b: &[u8], t: f32) -> On {
    let x = t.clamp(0.0, 1.0) * (b.len() - 1) as f32;
    let i = (x as usize).min(b.len() - 2);
    [(b[i], 1.0 - (x - i as f32)), (b[i + 1], x - i as f32), (0, 0.0), (0, 0.0)]
}

fn trunk(y: f32, cuts: &[f32; 3]) -> On {
    // 5 cm each side of a cut both neighbours share.
    let t = cuts.iter().map(|c| ((y - c) / 0.10 + 0.5).clamp(0.0, 1.0)).sum::<f32>() / 3.0;
    along(&[0, 1, 2, 3], t)
}

/// Skin of `shapes()[i]`: closed, weighted, tagged. Draw it two-sided: a limb folded hard turns a few faces of the armpit or the
/// groin over.
pub fn skin(i: usize, lod: Lod) -> PMesh {
    let s: &BodyShape = &shapes()[i];
    let j = s.joints();
    let f = figure::figure(s, lod, OUT);
    let mut m = f.mesh;
    let spine = |t: f32| j.pelvis_y + (j.neck_y - j.pelvis_y) * t;
    let cuts = [spine(0.22), spine(0.48), spine(0.74)];
    let mut on: Vec<On> = m.pos.iter().map(|p| trunk(p.y, &cuts)).collect();
    // Part and row of every vertex; the crotch point has none.
    let mut row = vec![None; m.pos.len()];
    for r in &f.rings {
        row[r.first as usize..(r.first + r.count) as usize].fill(Some((r.part, r.row)));
    }
    for (v, w) in on.iter_mut().enumerate() {
        let p = m.pos[v];
        let Some((part, n)) = row[v] else { continue };
        let right = matches!(part, Part::ArmR | Part::LegR);
        match part {
            Part::Torso => {
                let (x, side) = (p.x.abs(), p.x > 0.0);
                if n <= 1 {
                    // The seat gives way to the thigh, so a raised thigh starts with a slope and not with a shelf. The middle,
                    // between two legs that go apart, stays with the pelvis.
                    let l = leg(side);
                    let out = (x / 0.08).min(1.0);
                    *w = along(&[0, l + HIP, l + THIGH], if n == 0 { 0.45 } else { 0.20 } * out * out * (3.0 - 2.0 * out));
                } else if (14..=15).contains(&n) {
                    *w = along(&[3, 4], if n == 14 { 0.35 } else { 1.0 });
                }
            }
            Part::ArmL | Part::ArmR => {
                let (a, t) = (arm(right), ARM_T[n as usize]);
                *w = match n {
                    0 => along(&[a + SHOULDER, a + UPPER], 0.0),
                    1 => along(&[a + SHOULDER, a + UPPER], 1.0),
                    // 4 cm each side of the elbow.
                    _ if t < 1.2 => along(&[a + UPPER, a + ELBOW, a + ELBOW + 1, a + FORE], 0.5 + (t - 1.0) * if t < 1.0 { j.upper_arm } else { j.forearm } / 0.08),
                    _ => along(&[a + FORE, a + FORE + 1, a + FORE + 2], t - 1.0),
                };
            }
            Part::LegL | Part::LegR => {
                let l = leg(right);
                let y = s.leg[n as usize].0 * 0.01;
                *w = match n {
                    0 => along(&[l + HIP, l + THIGH], 0.85),
                    1 => along(&[l + THIGH, l + THIGH_END], (j.hip.y - y) / (j.hip.y - j.knee.y)),
                    2..=4 => along(&[l + THIGH_END, l + KNEE, l + KNEE + 1, l + SHIN], 0.5 + (j.knee.y - y) / 0.10),
                    5..=8 => along(&[l + SHIN, l + SHIN + 1, l + SHIN_END], (j.knee.y - y) / (j.knee.y - j.ankle.y)),
                    9 => along(&[l + SHIN_END, l + FOOT], 0.5),
                    _ => along(&[l + FOOT, l + FOOT], 0.0),
                };
            }
        }
    }
    m.skin = on;
    for k in 0..m.faces.len() {
        // A face belongs to the lowest row it touches.
        let far = m.faces[k].ids().iter().filter_map(|v| row[*v as usize]).max_by_key(|r| (r.0 != Part::Torso, r.1));
        let tag = match far {
            Some((Part::ArmL | Part::ArmR, n)) => if ARM_T[n as usize] <= 1.0 { UPPER_ARM } else { FOREARM },
            Some((Part::LegL | Part::LegR, n)) if n >= 10 => SHOE,
            _ => m.faces[k].tag,
        };
        debug_assert!(tag != SHOE || m.faces[k].tag == BOOTS);
        m.faces[k].tag = tag;
    }
    m
}

/// The skin in a pose: what the graphics card does, for tests.
pub fn posed(i: usize, m: &PMesh, p: &Pose, tw: &PoseTwist) -> PMesh {
    let (from, to) = (bind_bones(i), bones(p, tw));
    let mut out = m.clone();
    for (v, x) in out.pos.iter_mut().enumerate() {
        *x = m.skin[v].iter().map(|(b, w)| {
            let (f, t) = (from[*b as usize], to[*b as usize]);
            (t.0 + t.1 * (f.1.inverse() * (m.pos[v] - f.0))) * *w
        }).sum();
    }
    out
}
