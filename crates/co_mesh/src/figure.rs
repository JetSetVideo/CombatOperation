//! Builds a soldier from the tables of `body.rs`: one closed skin, or closed rigid pieces for today's rig.
use crate::body::{BodyShape, Row, ARM_T};
use crate::make::{push, skin_rows, strip_cap};
use crate::{Cap, Caps, Face, PMesh, Ring, CREASE};
use glam::{Quat, Vec2, Vec3};

/// Joint places of a shape, metres. Same formulas as `co_body::BodyDims::from`; BODY should pin that with a test.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joints {
    pub pelvis_y: f32,
    pub neck_y: f32,
    pub head_y: f32,
    pub head_len: f32,
    pub shoulder: Vec3,
    pub hip: Vec3,
    pub knee: Vec3,
    pub ankle: Vec3,
    pub upper_arm: f32,
    pub forearm: f32,
    pub hand: f32,
}

impl BodyShape {
    pub fn joints(&self) -> Joints {
        let [h, build, wide, leg, arm, head, _] = self.props;
        let head_len = 0.125 * h * head;
        let neck_y = h - head_len - 0.045 * h;
        let sh = h * (0.098 + 0.03 * wide + 0.01 * build) * self.shoulder_k;
        let reach = (h * arm - 2.0 * sh) * 0.5;
        let hip = Vec3::new(h * 0.05 * (0.9 + 0.2 * build), h * leg, 0.0);
        let ankle = Vec3::new(hip.x * 1.05, 0.045 * h, 0.0);
        Joints {
            pelvis_y: hip.y + 0.03 * h,
            neck_y,
            head_y: h - head_len,
            head_len,
            shoulder: Vec3::new(sh, neck_y - 0.022 * h, 0.0),
            hip,
            knee: hip.lerp(ankle, 0.52),
            ankle,
            upper_arm: reach * 0.43,
            forearm: reach * 0.36,
            hand: reach * 0.21,
        }
    }
    /// Women: `resized(0.93, 0.85, 1.06)`. Period: 0.970 for 1954, 0.985 for 1972 on all heights, nothing else.
    pub fn resized(mut self, height: f32, shoulders: f32, hips: f32) -> Self {
        let j = self.joints();
        self.props[0] *= height;
        self.eye *= height;
        self.mass_kg *= height.powi(3);
        self.shoulder_k *= shoulders;
        for r in &mut self.torso {
            let up = ((r.0 * 0.01 - j.pelvis_y) / (j.shoulder.y - 0.08 - j.pelvis_y)).clamp(0.0, 1.0);
            let neck = ((r.0 * 0.01 - j.shoulder.y) / (j.neck_y + 0.03 - j.shoulder.y)).clamp(0.0, 1.0);
            let wide = hips + (shoulders - hips) * up;
            *r = Row(r.0 * height, r.1 * height * (wide + (1.0 - wide) * neck), r.2 * height, r.3 * height);
        }
        self.leg.iter_mut().for_each(|r| *r = Row(r.0 * height, r.1 * height, r.2 * height, r.3 * height));
        self.arm.iter_mut().for_each(|r| *r *= height);
        self.leg_out *= height;
        self
    }
}

/// Detail: < 8 m, 8-25 m, > 25 m.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lod {
    Near,
    Mid,
    Far,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Torso,
    LegL,
    LegR,
    ArmL,
    ArmR,
}

/// One table row in the mesh: vertices `first..first + count`. Give each ring its bones and the skin is weighted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingRef {
    pub part: Part,
    /// Row in `BodyShape::torso`, `leg` or `arm`.
    pub row: u8,
    pub first: u32,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub mesh: PMesh,
    pub rings: Vec<RingRef>,
}

/// Face tags of a figure.
pub const JACKET: u8 = 1;
pub const TROUSERS: u8 = 2;
pub const BELT: u8 = 3;
pub const BOOTS: u8 = 4;
pub const NECK: u8 = 5;
pub(crate) const COLOURS: [(u8, [u8; 3]); 5] = [(JACKET, [104, 112, 82]), (TROUSERS, [124, 118, 92]), (BELT, [62, 48, 36]), (BOOTS, [52, 46, 44]), (NECK, [214, 164, 130])];

const TORSO: [&[u8]; 3] = [&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 15], &[0, 2, 3, 4, 6, 7, 9, 11, 13, 15]];
const LEG: [&[u8]; 3] = [&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14], &[0, 2, 3, 5, 6, 7, 9, 10, 11, 13, 14], &[0, 3, 6, 9, 11, 14]];
const ARM: [&[u8]; 3] = [&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], &[0, 1, 2, 4, 5, 6, 7, 10], &[0, 1, 2, 5, 10]];

pub(crate) fn torso_ring(r: &Row, i: usize) -> Ring {
    let sq = if i <= 6 { 2.4 } else if i <= 11 { 2.7 } else { 2.0 };
    Ring::new(Vec3::Y * r.0 * 0.01, r.1 * 0.01, r.2 * 0.01, r.3 * 0.01).squared(sq)
}
pub(crate) fn leg_ring(s: &BodyShape, j: &Joints, i: usize) -> Ring {
    let r = &s.leg[i];
    let y = r.0 * 0.01;
    let t = ((j.hip.y - y) / (j.hip.y - j.ankle.y)).clamp(0.0, 1.0);
    let out = s.leg_out * 0.01 * (1.0 - t / 0.52).max(0.0);
    let c = Vec3::new(j.hip.x + (j.ankle.x - j.hip.x) * t + out, y, 0.0);
    Ring::new(c, r.1 * 0.01, r.2 * 0.01, r.3 * 0.01).squared(if i >= 10 { 2.5 } else { 2.2 })
}
/// `out` = angle of the straight arm from the vertical. Local +Y of an arm ring points back to the shoulder.
pub(crate) fn arm_ring(s: &BodyShape, j: &Joints, i: usize, out: f32) -> Ring {
    let (t, r) = (ARM_T[i], s.arm[i] * 0.01);
    let d = Vec3::new(out.sin(), -out.cos(), 0.0);
    let far = if t <= 1.0 { t * j.upper_arm } else { j.upper_arm + (t - 1.0) * j.forearm };
    // Two rings turn the armhole (facing sideways) into the arm: the deltoid. Hanging, its outline is a flat quarter of an egg that
    // goes on from the slope of the neck: the top lies 0.2 radii above the joint, not a whole one.
    let (turn, inward, tall) = match i {
        0 => (0.66, Vec3::new(0.07, -0.57, 0.0) * r, 0.92),
        1 => (0.16, Vec3::new(0.09, -0.11, 0.0) * r, 0.90),
        _ => (0.0, Vec3::ZERO, 1.0),
    };
    let turn = out + (std::f32::consts::FRAC_PI_2 - out) * turn;
    Ring::new(j.shoulder + d * far + inward, r * tall, r, r).turned(Quat::from_rotation_z(turn))
}

/// One closed skin: torso, arms, legs, boots. Arms straight, `arms_out_deg` away from the body (45 = bind pose; below
/// about 20 the armpit cuts into the ribs). Ends flat at the neck and the wrists: head and hands are separate parts.
pub fn figure(s: &BodyShape, lod: Lod, arms_out_deg: f32) -> Figure {
    let (k, seg, limb, wide) = match lod {
        Lod::Near => (0, 28usize, 16usize, 2usize),
        Lod::Mid => (1, 20, 12, 1),
        Lod::Far => (2, 12, 8, 1),
    };
    let j = s.joints();
    let (mut m, mut rings) = (PMesh::default(), vec![]);
    // uv: u = share of the way round, v = metres down from the neck or the shoulder.
    let mut row = |m: &mut PMesh, part: Part, i: u8, r: Ring, n: usize, v: f32| -> Vec<u32> {
        let first = m.pos.len() as u32;
        let side = if matches!(part, Part::ArmL | Part::LegL) { -1.0 } else { 1.0 };
        for a in 0..n {
            let p = r.point(a as f32 / n as f32 * std::f32::consts::TAU);
            push(m, Vec3::new(p.x * side, p.y, p.z), Vec2::new(a as f32 / n as f32, v));
        }
        rings.push(RingRef { part, row: i, first, count: n as u32 });
        (first..first + n as u32).collect()
    };
    let look = |tag: u8| Face { tag, rgb: COLOURS[tag as usize - 1].1, smooth: crate::WRAP_U, ..Face::tri(0, 0, 0) };

    // Torso, bottom to top, with a hole of (rows 7 to 11) x (2 * wide columns) on each side.
    let top = s.torso[15].0 * 0.01;
    let torso: Vec<Vec<u32>> = TORSO[k].iter().map(|i| {
        let r = torso_ring(&s.torso[*i as usize], *i as usize);
        row(&mut m, Part::Torso, *i, r, seg, top - r.c.y)
    }).collect();
    let at = |i: u8| TORSO[k].iter().position(|x| *x == i).unwrap_or(0);
    let (low, high) = (at(7), at(11));
    let side = 3 * seg / 4;
    for b in 0..torso.len() - 1 {
        let (i, up) = (TORSO[k][b], TORSO[k][b + 1]);
        let tag = if i < 3 { TROUSERS } else if up <= 4 { BELT } else if up <= 14 { JACKET } else { NECK };
        for c in 0..seg {
            let d = (c + 1) % seg;
            let hole = |c: usize| c >= side - wide && c < side + wide;
            if b >= low && b < high && (hole(c) || hole(seg - 1 - c)) {
                continue;
            }
            m.faces.extend(look(tag).with(&[torso[b][c], torso[b + 1][c], torso[b + 1][d], torso[b][d]]));
        }
    }
    let mut lid = torso[torso.len() - 1].clone();
    lid[1..].reverse();
    strip_cap(&mut m, &lid, look(NECK));

    let other = |c: usize| (seg - c) % seg;
    let crotch = push(&mut m, Vec3::new(0.0, s.torso[0].0 * 0.01 - 0.006, 0.0), Vec2::ZERO);
    for right in [true, false] {
        let on = |c: usize| if right { c } else { other(c) };
        // Leg: the bottom ring of the torso is cut in two by the crotch point.
        let mut start = vec![0u32; limb];
        start[limb / 4 - 1] = torso[0][0];
        start[limb / 4] = crotch;
        (0..seg / 2).for_each(|a| start[(limb / 4 + 1 + a) % limb] = torso[0][on(seg / 2 + a)]);
        let part = if right { Part::LegR } else { Part::LegL };
        let mut last = start;
        for (n, i) in LEG[k].iter().enumerate() {
            let r = leg_ring(s, &j, *i as usize);
            let next = row(&mut m, part, *i, r, limb, top - r.c.y);
            let tag = if n > 0 && LEG[k][n - 1] >= 6 { BOOTS } else { TROUSERS };
            skin_rows(&mut m, &[last, next.clone()], true, right, &|_| look(tag));
            last = next;
        }
        if !right {
            last[1..].reverse();
        }
        strip_cap(&mut m, &last, look(BOOTS));
        // Arm: the rim of the hole, read back, bottom, front, top, like the rings of a hanging arm.
        let mid = (low + high) / 2;
        let half = high - mid;
        let mut rim = vec![];
        for a in 0..limb {
            let q = (a + half) % limb;
            let (b, c) = match q {
                q if q <= 2 * half => (high - q, side + wide),
                q if q <= 2 * half + 2 * wide => (low, side + wide - (q - 2 * half)),
                q if q <= 4 * half + 2 * wide => (low + (q - 2 * half - 2 * wide), side - wide),
                q => (high, side - wide + (q - 4 * half - 2 * wide)),
            };
            rim.push(torso[b][on(c % seg)]);
        }
        let part = if right { Part::ArmR } else { Part::ArmL };
        let out = arms_out_deg.to_radians();
        let mut last = rim;
        for i in ARM[k] {
            let r = arm_ring(s, &j, *i as usize, out);
            let next = row(&mut m, part, *i, r, limb, r.c.distance(j.shoulder));
            skin_rows(&mut m, &[last, next.clone()], true, right, &|_| look(JACKET));
            last = next;
        }
        if !right {
            last[1..].reverse();
        }
        strip_cap(&mut m, &last, look(JACKET));
    }
    // Lines run around the body (hems, soles), never along it: eight-sided limbs bend 45 deg from side to side.
    let of = |v: u32| rings.partition_point(|r: &RingRef| r.first <= v);
    let hems: Vec<u32> = (0..m.pos.len() as u32).map(|v| of(v) as u32).collect();
    m.soften_where(CREASE, |a, b| hems[a as usize] == hems[b as usize]);
    Figure { mesh: m, rings }
}

/// Plain head on its neck, in place. A stand-in for outlines and sheets until the real heads exist.
pub fn blank_head(s: &BodyShape) -> PMesh {
    let j = s.joints();
    let (l, w) = (j.head_len, j.head_len * 0.36);
    let neck = &s.torso[15];
    let rows = [(-0.24, neck.1 * 0.0098, 0.0, 2.0), (0.02, neck.1 * 0.0095, -0.02, 2.0), (0.03, w * 0.55, -0.12, 2.2), (0.16, w * 0.82, -0.08, 2.4), (0.36, w * 0.95, -0.04, 2.3), (0.6, w, 0.0, 2.2), (0.82, w * 0.88, 0.02, 2.1), (0.95, w * 0.52, 0.03, 2.0), (1.0, w * 0.15, 0.03, 2.0)];
    let r: Vec<Ring> = rows.iter().map(|(t, x, z, sq)| Ring::new(Vec3::new(0.0, j.head_y + t * l, z * l), *x, x * 1.22, x * 1.18).squared(*sq)).collect();
    let mut m = crate::loft(&r, 16, Caps::FLAT);
    m.faces.iter_mut().for_each(|f| (f.tag, f.rgb) = (NECK, COLOURS[4].1));
    m.quiet();
    m
}

/// Plain right hand at the end of the straight arm; `mirror_x` gives the left one. Stand-in like `blank_head`.
pub fn blank_hand(s: &BodyShape, arms_out_deg: f32) -> PMesh {
    let j = s.joints();
    let out = arms_out_deg.to_radians();
    let q = Quat::from_rotation_z(out);
    let wrist = j.shoulder + q * Vec3::NEG_Y * (j.upper_arm + j.forearm);
    let r: Vec<Ring> = [(-0.03, 0.10, 0.13), (0.15, 0.12, 0.16), (0.45, 0.14, 0.24), (0.75, 0.12, 0.21), (0.97, 0.07, 0.12)].iter()
        .map(|(t, x, z)| Ring::new(wrist + q * Vec3::NEG_Y * j.hand * *t, x * j.hand, z * j.hand, z * j.hand).turned(q)).collect();
    let mut m = crate::loft(&r, 12, Caps { start: Cap::Flat, end: Cap::Dome(j.hand * 0.03, 1) });
    m.faces.iter_mut().for_each(|f| (f.tag, f.rgb) = (NECK, COLOURS[4].1));
    m.quiet();
    m
}

/// Whole man for measuring: figure, blank head, blank hands.
pub fn whole(s: &BodyShape, lod: Lod, arms_out_deg: f32) -> PMesh {
    let mut m = figure(s, lod, arms_out_deg).mesh;
    let hand = blank_hand(s, arms_out_deg);
    m.append(hand.mirror_x());
    m.append(hand);
    m.append(blank_head(s));
    m
}

/// Rigid parts for today's rig, one closed mesh each, in place in the standing body with hanging arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    /// Crotch to SpineLower, SpineLower to SpineMid, SpineMid to Chest, Chest to the collar, collar to the jaw.
    Pelvis,
    Belly,
    Ribs,
    Chest,
    Neck,
    UpperArm,
    Forearm,
    Thigh,
    /// Knee to ankle, boot shaft included: only the foot below turns with the ankle.
    Shin,
    Boot,
}

/// Cross-section of the torso at a height (metres), straight between the table rows, clamped at both ends.
pub fn torso_at(s: &BodyShape, y: f32) -> Ring {
    let i = s.torso.partition_point(|r| r.0 * 0.01 <= y).clamp(1, 15);
    let (a, b) = (torso_ring(&s.torso[i - 1], i - 1), torso_ring(&s.torso[i], i));
    let k = ((y - a.c.y) / (b.c.y - a.c.y)).clamp(0.0, 1.0);
    Ring { c: Vec3::Y * y, half: a.half.lerp(b.half, k), back: a.back + (b.back - a.back) * k, sq: a.sq + (b.sq - a.sq) * k, ..a }
}

/// Closed garment round the torso from `y0` up to `y1` (metres): the body section plus `ease`, and `flare` more at the bottom.
/// Vests, jacket hems, coat skirts. Below the hips the hip section goes on, so a skirt never follows the crotch.
pub fn garment(s: &BodyShape, y0: f32, y1: f32, ease: f32, flare: f32) -> PMesh {
    let hips = s.torso[1].0 * 0.01;
    let n = (((y1 - y0) / 0.05).ceil() as usize).clamp(1, 12);
    let rings: Vec<Ring> = (0..=n).map(|i| {
        let t = i as f32 / n as f32;
        let y = y0 + (y1 - y0) * t;
        let r = torso_at(s, y.max(hips));
        let e = ease + flare * (1.0 - t);
        Ring { c: Vec3::Y * y, half: r.half + Vec2::splat(e), back: r.back + e, ..r }
    }).collect();
    crate::loft(&rings, 24, Caps::FLAT)
}

/// Five torso pieces (three cuts and the collar) and the RIGHT limbs; `mirror_x` gives the left ones. Move a piece by minus its joint to
/// get it into the joint's frame. Hidden ends are domed and reach into the neighbour.
/// `round` = 0..1 makes the torso sections near a cut rounder: smaller steps when the spine turns, but a pinched outline
/// at rest. 0 is seamless at rest. See the numbers in `tests/bodies.rs`.
pub fn pieces(s: &BodyShape, round: f32) -> Vec<(Piece, PMesh)> {
    let j = s.joints();
    let spine = |t: f32| j.pelvis_y + (j.neck_y - j.pelvis_y) * t;
    let cuts = [spine(0.22), spine(0.48), spine(0.74)];
    let mut torso: Vec<Ring> = s.torso.iter().enumerate().map(|(i, r)| torso_ring(r, i)).collect();
    // Without the sleeves bridged on, the chest itself has to reach under the shoulder caps.
    // It slopes from the neck to the top of the sleeve, so the shoulder is one line and the arm does not stand on it.
    for (i, less) in [(8, 0.0), (9, 0.004), (10, 0.018), (11, 0.050), (12, 0.092)] {
        torso[i].half.x = torso[i].half.x.max(j.shoulder.x - less);
    }
    let section = |y: f32| {
        let i = torso.partition_point(|r| r.c.y <= y).clamp(1, torso.len() - 1);
        let (a, b) = (torso[i - 1], torso[i]);
        let k = ((y - a.c.y) / (b.c.y - a.c.y)).clamp(0.0, 1.0);
        let r = Ring { c: Vec3::Y * y, half: a.half.lerp(b.half, k), back: a.back + (b.back - a.back) * k, sq: a.sq + (b.sq - a.sq) * k, ..a };
        // Round the section where a cut is near: fully at the cut, not at all 5 cm away.
        let near = cuts.iter().map(|c| (c - y).abs()).fold(f32::MAX, f32::min);
        let keep = 1.0 - round * (1.0 - (near / 0.05).min(1.0));
        let mean = (2.0 * r.half.x + r.half.y + r.back) / 4.0;
        let f = |x: f32| mean + (x - mean) * keep;
        Ring { half: Vec2::new(f(r.half.x), f(r.half.y)), back: f(r.back), sq: 2.0 + (r.sq - 2.0) * keep, ..r }
    };
    let look = |m: &mut PMesh, belt: bool| {
        for i in 0..m.faces.len() {
            let v = m.faces[i].ids().iter().map(|v| m.pos[*v as usize].y).sum::<f32>() / m.faces[i].ids().len() as f32 * 100.0;
            let tag = match v {
                y if !belt && y < s.leg[6].0 => BOOTS,
                _ if !belt => TROUSERS,
                y if y < s.torso[3].0 => TROUSERS,
                y if y < s.torso[4].0 => BELT,
                y if y > s.torso[14].0 => NECK,
                _ => JACKET,
            };
            (m.faces[i].tag, m.faces[i].rgb) = (tag, COLOURS[tag as usize - 1].1);
        }
    };
    let mut out = vec![];
    let ends = [torso[0].c.y + 0.03, cuts[0], cuts[1], cuts[2], torso[14].c.y];
    for (n, p) in [Piece::Pelvis, Piece::Belly, Piece::Ribs, Piece::Chest].into_iter().enumerate() {
        let (lo, hi) = (ends[n], ends[n + 1]);
        let mut y: Vec<f32> = [lo, lo + 0.02, lo + 0.05, hi - 0.05, hi - 0.02, hi].to_vec();
        y.extend(torso.iter().map(|r| r.c.y).filter(|y| *y > lo + 0.05 && *y < hi - 0.05));
        y.sort_by(f32::total_cmp);
        y.dedup_by(|a, b| *a - *b < 0.004);
        let rings: Vec<Ring> = y.iter().map(|y| section(*y)).collect();
        let start = if n == 0 { Cap::Dome(0.05, 3) } else { Cap::Dome(0.02, 0) };
        let mut m = crate::loft(&rings, 24, Caps { start, end: if n == 3 { Cap::Flat } else { Cap::Dome(0.02, 0) } });
        look(&mut m, true);
        out.push((p, m));
    }
    // The neck turns with the head: it starts inside the collar and ends inside the skull.
    let (lo, hi) = (torso[13].c.y, torso[15].c.y);
    let thin = |y: f32| Ring { c: Vec3::Y * y, ..Ring::new(Vec3::ZERO, torso[15].half.x, torso[15].half.y, torso[15].back) };
    let mut neck = crate::loft(&[thin(lo), thin(hi)], 12, Caps::FLAT);
    neck.faces.iter_mut().for_each(|f| (f.tag, f.rgb) = (NECK, COLOURS[4].1));
    out.push((Piece::Neck, neck));
    let arm = |i: usize| Ring { q: Quat::from_rotation_z(0.0), ..arm_ring(s, &j, i, 0.0) };
    let cap = Ring::new(j.shoulder, s.arm[1] * 0.0093, s.arm[1] * 0.01, s.arm[1] * 0.01).turned(Quat::from_rotation_z(0.36 * std::f32::consts::FRAC_PI_2));
    let leg = |i: usize| leg_ring(s, &j, i);
    let hip = Ring { c: Vec3::new(leg(0).c.x, j.hip.y, 0.0), ..leg(0) };
    // Ends at a joint are half balls of the ring's own radius: two of them fill the outside of a bent knee or elbow.
    let ball = |r: &Ring, k: f32| (2.0 * r.half.x + r.half.y + r.back) / 4.0 * k;
    let sets: [(Piece, Vec<Ring>, f32, f32); 5] = [
        (Piece::UpperArm, vec![cap, arm(2), arm(3), arm(4), arm(5)], 0.5, 0.95),
        (Piece::Forearm, (5..11).map(arm).collect(), 0.95, 0.0),
        (Piece::Thigh, vec![hip, leg(0), leg(1), leg(2), leg(3)], 0.5, 0.95),
        (Piece::Shin, (3..10).map(leg).collect(), 0.95, 0.4),
        (Piece::Boot, (9..15).map(leg).collect(), 0.3, 0.0),
    ];
    for (p, rings, k0, k1) in sets {
        let end = if k1 > 0.0 { Cap::Dome(ball(&rings[rings.len() - 1], k1), 1) } else { Cap::Flat };
        let start = Cap::Dome(ball(&rings[0], k0), if p == Piece::Boot { 0 } else { 1 });
        let mut m = crate::loft(&rings, 16, Caps { start, end });
        if matches!(p, Piece::UpperArm | Piece::Forearm) {
            m.faces.iter_mut().for_each(|f| (f.tag, f.rgb) = (JACKET, COLOURS[0].1));
        } else if p == Piece::Boot {
            m.faces.iter_mut().for_each(|f| (f.tag, f.rgb) = (BOOTS, COLOURS[3].1));
        } else {
            look(&mut m, false);
        }
        out.push((p, m));
    }
    out
}
