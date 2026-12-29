//! Wave 8, lane CAM. C1: a swept sphere against boxes and turned boxes (door leaves), and the spring arm of the camera.
//!
//! The squared distance of a moving point to a box is convex and quadratic between the six moments where the point crosses a
//! slab of the box. Solving each piece gives the exact stretch of the way on which the sphere touches the box.
use crate::{Aabb, Quat, Vec3};

/// A box with a turn: a door leaf, a leaning board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obb {
    pub center: Vec3,
    /// Half sizes along its own axes, metres.
    pub half: Vec3,
    pub rot: Quat,
}

impl From<Aabb> for Obb {
    fn from(b: Aabb) -> Self {
        Obb { center: b.center(), half: b.half(), rot: Quat::IDENTITY }
    }
}

impl Obb {
    pub fn local(&self, p: Vec3) -> Vec3 {
        self.rot.inverse() * (p - self.center)
    }
    /// Metres from `p` to the box, 0 inside.
    pub fn distance(&self, p: Vec3) -> f32 {
        let l = self.local(p);
        (l - l.clamp(-self.half, self.half)).length()
    }
    /// The upright box around it.
    pub fn bounds(&self) -> Aabb {
        let m = crate::Mat3::from_quat(self.rot);
        let h = m.x_axis.abs() * self.half.x + m.y_axis.abs() * self.half.y + m.z_axis.abs() * self.half.z;
        Aabb::from_center_half(self.center, h)
    }
}

/// The stretch `[t0, t1]` (metres from `a`, within the way to `b`) on which a sphere of radius `r` touches the box.
pub fn sweep_sphere_obb(o: &Obb, a: Vec3, b: Vec3, r: f32) -> Option<(f32, f32)> {
    let len = a.distance(b);
    let p = o.local(a);
    let d = if len > 1e-6 { (o.local(b) - p) / len } else { Vec3::ZERO };
    let r2 = r * r;
    // moments where the point crosses a slab
    let mut cut = [0.0f32; 8];
    cut[1] = len;
    let mut n = 2;
    for i in 0..3 {
        if d[i].abs() > 1e-9 {
            for w in [-o.half[i], o.half[i]] {
                let t = (w - p[i]) / d[i];
                if t > 0.0 && t < len {
                    cut[n] = t;
                    n += 1;
                }
            }
        }
    }
    let cut = &mut cut[..n];
    cut.sort_by(f32::total_cmp);
    let mut out: Option<(f32, f32)> = None;
    let mut add = |t0: f32, t1: f32| out = Some(out.map_or((t0, t1), |(x, y)| (x.min(t0), y.max(t1))));
    for w in cut.windows(2) {
        let q = p + d * ((w[0] + w[1]) * 0.5);
        // |p + d t - wall|^2 over the axes on which the point is outside: qa t^2 + 2 qb t + qc
        let (mut qa, mut qb, mut qc) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..3 {
            let wall = q[i].clamp(-o.half[i], o.half[i]);
            if wall != q[i] {
                let e = p[i] - wall;
                qa += d[i] * d[i];
                qb += d[i] * e;
                qc += e * e;
            }
        }
        qc -= r2;
        if qa < 1e-12 {
            if qc <= 0.0 {
                add(w[0], w[1]);
            }
            continue;
        }
        let disc = qb * qb - qa * qc;
        if disc >= 0.0 {
            let s = disc.sqrt();
            let (t0, t1) = (((-qb - s) / qa).max(w[0]), ((-qb + s) / qa).min(w[1]));
            if t0 <= t1 {
                add(t0, t1);
            }
        }
    }
    out
}

pub fn sweep_sphere_aabb(b: &Aabb, from: Vec3, to: Vec3, r: f32) -> Option<(f32, f32)> {
    sweep_sphere_obb(&Obb::from(*b), from, to, r)
}

/// How far (metres) a sphere of radius `r` gets from `a` toward `b`. Next to a wall it starts no thicker than the room it has:
/// a head that touches a wall still has a camera behind it. A box that holds the start is no wall between the two.
pub fn free_way(boxes: &[Obb], a: Vec3, b: Vec3, r: f32) -> f32 {
    let mut free = a.distance(b);
    for o in boxes {
        let room = (o.distance(a) - 0.005).min(r);
        if room <= 0.0 {
            continue;
        }
        if let Some((t, _)) = sweep_sphere_obb(o, a, b, room) {
            free = free.min(t);
        }
    }
    free
}

/// A lens nearer to him than this shows nothing of him, m: his body is faded out by then.
pub const NO_PICTURE_M: f32 = 0.6;

/// Where the lens may stand on the way `a -> b`, metres from `a`. Walls end the way. Things (posts, crates, props) may stand
/// BETWEEN the two, but the lens never stands in one: from the outside it stops before it, inside it leaves by the nearer
/// end; a thing right beside his head is passed. `r` = clearance to walls and to things, `len` = where it stands now. Returns (longest way allowed, where it must stand at once: `len` or the end of the thing).
pub fn arm_way(walls: &[Obb], things: &[Obb], a: Vec3, b: Vec3, (r, r_thing): (f32, f32), len: f32) -> (f32, f32) {
    let wall = free_way(walls, a, b, r);
    let mut cuts: Vec<(f32, f32)> = things
        .iter()
        .filter_map(|o| {
            let room = (o.distance(a) - 0.005).min(r_thing);
            if room <= 0.0 { None } else { sweep_sphere_obb(o, a, b, room) }
        })
        .collect();
    cuts.sort_by(|x, y| x.0.total_cmp(&y.0));
    // things that touch each other are one obstacle
    let mut at = len.min(wall);
    if at <= 0.0 {
        at = wall;
    }
    let mut i = 0;
    while i < cuts.len() {
        let (t0, mut t1) = cuts[i];
        while i + 1 < cuts.len() && cuts[i + 1].0 <= t1 + 1e-3 {
            i += 1;
            t1 = t1.max(cuts[i].1);
        }
        i += 1;
        let out = t1 + 2e-3;
        // before a thing that begins this near he has no picture at all: the lens goes past it, whatever the way there
        if t0 < NO_PICTURE_M && out < wall {
            at = at.max(out);
            continue;
        }
        if t0 >= at {
            return (wall.min(t0), at);
        }
        // a cut that ends with the way itself (`t1 == at`) still holds the lens
        if t1 >= at - 1e-3 {
            if out < wall && out - at < at - t0 {
                at = out;
            } else {
                return (t0, t0);
            }
        }
    }
    (wall, at)
}

/// The arm between his head and the lens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmLaw {
    /// Radius of the lens as a ball, m. 0.08..0.30.
    pub radius_m: f32,
    /// The same beside posts, crates and props, m. 0.06..0.30.
    pub thing_m: f32,
    /// Seconds to do 95 % of the way in when a wall comes without warning. 0.02..0.20.
    pub in_s: f32,
    /// Seconds to do 95 % of the way out. 0.2..1.5.
    pub out_s: f32,
    /// Seconds the way must stay free before the arm grows, s. 0..0.4.
    pub hold_s: f32,
    /// How far ahead in his turn the arm looks, s. 0..0.3.
    pub ahead_s: f32,
    /// Widest look ahead, rad. 0..0.9.
    pub ahead_max: f32,
    /// Coefficient of the speed in, 0.25..4.
    pub k_in: f32,
    /// Coefficient of the speed out, 0.25..4.
    pub k_out: f32,
}

impl Default for ArmLaw {
    fn default() -> Self {
        ArmLaw { radius_m: 0.18, thing_m: 0.09, in_s: 0.06, out_s: 0.45, hold_s: 0.12, ahead_s: 0.25, ahead_max: 0.9, k_in: 1.0, k_out: 1.0 }
    }
}

impl ArmLaw {
    /// Every number inside its bounds.
    pub fn lawful(self) -> Self {
        ArmLaw {
            radius_m: self.radius_m.clamp(0.08, 0.30),
            thing_m: self.thing_m.clamp(0.06, 0.30),
            in_s: self.in_s.clamp(0.02, 0.20),
            out_s: self.out_s.clamp(0.2, 1.5),
            hold_s: self.hold_s.clamp(0.0, 0.4),
            ahead_s: self.ahead_s.clamp(0.0, 0.3),
            ahead_max: self.ahead_max.clamp(0.0, 0.9),
            k_in: self.k_in.clamp(0.25, 4.0),
            k_out: self.k_out.clamp(0.25, 4.0),
        }
    }
    /// Angle (rad) to look ahead for a turn of `rate` rad/s.
    pub fn ahead(&self, rate: f32) -> f32 {
        (rate * self.ahead_s).clamp(-self.ahead_max, self.ahead_max)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringArm {
    /// m; 0 = not used yet.
    pub len: f32,
    wait: f32,
}

impl SpringArm {
    /// One frame. `hard` = the way that is free now (never exceeded). `soon` = (in how many seconds, the way free then): the
    /// arm goes in at the even speed that is just enough to be there in time, and never faster than `in_s` allows.
    pub fn step(&mut self, law: &ArmLaw, hard: f32, soon: &[(f32, f32)], dt: f32) -> f32 {
        let dt = dt.max(0.0);
        if self.len <= 0.0 {
            self.len = hard;
        }
        let least = soon.iter().fold(hard, |m, s| m.min(s.1));
        let speed = soon.iter().map(|(t, l)| (self.len - l) / t.max(law.in_s / (3.0 * law.k_in))).fold(0.0, f32::max);
        if least < self.len - 1e-4 {
            self.wait = law.hold_s;
            self.len = (self.len - speed * dt).max(least);
        } else if self.wait > 0.0 {
            self.wait -= dt;
        } else {
            self.len += (least - self.len) * (1.0 - (-3.0 * law.k_out * dt / law.out_s).exp());
        }
        self.len = self.len.min(hard);
        self.len
    }
}

/// Is a box of this size a thing that may be drawn as an outline, and not part of the building (which pushes the camera)?
/// Things: posts, rails and beams (second longest side under 0.9 m), and whatever fits into a 2.2 m cube.
pub fn is_thing_size(size: Vec3) -> bool {
    let mut s = size.abs().to_array();
    s.sort_by(f32::total_cmp);
    s[1] < 0.9 || s[2] <= 2.2
}

/// Which of these boxes are things: the right size, and not a piece of a wall. A piece of a wall stands beside a big upright
/// box, or in a row between two others (rubble, a wall built from blocks). Boxes that only touch above or below do not count.
pub fn things(boxes: &[Aabb]) -> Vec<bool> {
    boxes
        .iter()
        .enumerate()
        .map(|(i, a)| {
            let (sa, grown) = (a.half() * 2.0, Aabb::new(a.min - Vec3::splat(0.03), a.max + Vec3::splat(0.03)));
            if !is_thing_size(sa) {
                return false;
            }
            let mut row = 0;
            for (j, b) in boxes.iter().enumerate() {
                if i == j || !grown.intersects(b) {
                    continue;
                }
                let beside = a.max.y.min(b.max.y) - a.min.y.max(b.min.y);
                if beside < 0.5 * sa.y {
                    continue;
                }
                let sb = b.half() * 2.0;
                if !is_thing_size(sb) && sb.y > 1.2 {
                    return false;
                }
                row += 1;
            }
            row < 2
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rng;

    fn rv(r: &mut Rng, lo: f32, hi: f32) -> Vec3 {
        Vec3::new(r.range(lo, hi), r.range(lo, hi), r.range(lo, hi))
    }

    /// Dense sampling is the judge: 4,000 ways past boxes, turned boxes and thin door leaves, 2 mm steps.
    #[test]
    fn sweep_agrees_with_dense_sampling() {
        let mut r = Rng::new(81);
        let (mut hits, mut miss) = (0, 0);
        for i in 0..4000 {
            let half = if i % 3 == 0 { Vec3::new(0.6, 1.1, 0.025) } else { rv(&mut r, 0.02, 1.2) };
            let rot = match i % 4 {
                0 => Quat::IDENTITY,
                1 | 2 => Quat::from_rotation_y(r.range(-3.1, 3.1)),
                _ => Quat::from_euler(glam::EulerRot::YXZ, r.range(-3.1, 3.1), r.range(-1.5, 1.5), r.range(-1.5, 1.5)),
            };
            let o = Obb { center: rv(&mut r, -1.0, 1.0), half, rot };
            // every seventh way runs along one axis of the box, every ninth has no length
            let a = rv(&mut r, -3.0, 3.0);
            let b = if i % 7 == 0 { a + rot * Vec3::X * 3.0 } else if i % 9 == 0 { a } else if i % 2 == 0 { a + (o.center + rv(&mut r, -0.6, 0.6) - a) * 1.6 } else { rv(&mut r, -3.0, 3.0) };
            let rad = r.range(0.05, 0.3);
            let len = a.distance(b);
            let n = (len / 0.002).ceil() as usize;
            let mut seen: Option<(f32, f32)> = None;
            let mut nearest = f32::MAX;
            for k in 0..=n {
                let t = if n == 0 { 0.0 } else { len * k as f32 / n as f32 };
                let d = o.distance(if len > 0.0 { a + (b - a) * (t / len) } else { a });
                nearest = nearest.min(d);
                if d <= rad {
                    seen = Some(seen.map_or((t, t), |s| (s.0, t)));
                }
            }
            match (sweep_sphere_obb(&o, a, b, rad), seen) {
                (Some(x), Some(y)) => {
                    hits += 1;
                    assert!((x.0 - y.0).abs() < 0.004 && (x.1 - y.1).abs() < 0.004, "{i}: {x:?} sampled {y:?}");
                }
                (None, None) => miss += 1,
                // only a touch thinner than the sampling may differ
                (x, y) => assert!((nearest - rad).abs() < 2e-4, "{i}: {x:?} sampled {y:?}, nearest {nearest} radius {rad}"),
            }
        }
        assert!(hits > 800 && miss > 800, "hits {hits} miss {miss}");
    }

    #[test]
    fn the_free_end_is_clear_of_every_box() {
        let mut r = Rng::new(5);
        let mut n = 0;
        for _ in 0..2000 {
            let boxes: Vec<Obb> = (0..12).map(|_| Obb { center: rv(&mut r, -4.0, 4.0), half: rv(&mut r, 0.03, 0.9), rot: Quat::from_rotation_y(r.range(-3.0, 3.0)) }).collect();
            let (a, b) = (rv(&mut r, -0.5, 0.5), rv(&mut r, -4.0, 4.0));
            if boxes.iter().any(|o| o.distance(a) <= 0.01) {
                continue;
            }
            n += 1;
            let t = free_way(&boxes, a, b, 0.18);
            let end = a + (b - a).normalize_or_zero() * t;
            for o in &boxes {
                let room = (o.distance(a) - 0.005).min(0.18);
                assert!(o.distance(end) >= room - 1e-3, "end {} from a box, room {room}", o.distance(end));
            }
        }
        assert!(n > 500, "{n}");
    }

    /// 3,000 rooms, the lens walks along a turning arm: never in a wall, never in a thing.
    #[test]
    fn the_lens_never_stands_in_a_wall_or_a_thing() {
        let mut r = Rng::new(17);
        let (mut behind, mut stops, mut n) = (0, 0, 0);
        for _ in 0..3000 {
            let mut mk = |k: usize, lo: f32, hi: f32| -> Vec<Obb> { (0..k).map(|_| Obb { center: rv(&mut r, -4.0, 4.0), half: rv(&mut r, lo, hi), rot: Quat::from_rotation_y(r.range(-3.0, 3.0)) }).collect() };
            let (walls, things) = (mk(3, 0.3, 1.5), mk(8, 0.05, 0.5));
            let a = Vec3::ZERO;
            if walls.iter().chain(&things).any(|o| o.distance(a) < 0.2) {
                continue;
            }
            n += 1;
            let mut arm = SpringArm::default();
            let yaw0 = r.range(-3.0, 3.0);
            for k in 0..60 {
                let yaw = yaw0 + k as f32 * 0.03;
                let b = Vec3::new(yaw.sin() * 3.5, 0.6, yaw.cos() * 3.5);
                let (free, at) = arm_way(&walls, &things, a, b, (0.18, 0.09), arm.len);
                arm.len = at;
                let l = arm.step(&ArmLaw::default(), free, &[(0.0, free)], 1.0 / 60.0);
                let p = b.normalize() * l;
                for (o, clear) in walls.iter().map(|o| (o, 0.17)).chain(things.iter().map(|o| (o, 0.085))) {
                    assert!(o.distance(p) > clear, "lens {l} is {} from a box", o.distance(p));
                }
                behind += things.iter().any(|o| sweep_sphere_obb(o, a, p, 0.01).is_some()) as u32;
                stops += (l < 3.0) as u32;
            }
        }
        assert!(n > 500 && behind > 500 && stops > 500, "rooms {n}, lens behind a thing {behind}, short arm {stops}");
    }

    /// All low, all default, all high: never past the wall. Default: in fast, out slowly, alike at 30 and 240 Hz.
    #[test]
    fn arm_law_over_its_bounds() {
        let d = ArmLaw::default();
        let low = ArmLaw { radius_m: 0.0, thing_m: 0.0, in_s: 0.0, out_s: 0.0, hold_s: 0.0, ahead_s: 0.0, ahead_max: 0.0, k_in: 0.0, k_out: 0.0 }.lawful();
        let high = ArmLaw { radius_m: 9.0, thing_m: 9.0, in_s: 9.0, out_s: 9.0, hold_s: 9.0, ahead_s: 9.0, ahead_max: 9.0, k_in: 9.0, k_out: 9.0 }.lawful();
        for (name, law) in [("low", low), ("default", d.lawful()), ("high", high)] {
            assert!(law.ahead(1e6) <= 0.9 && law.ahead(-1e6) >= -0.9);
            for hz in [30.0, 60.0, 240.0] {
                let mut arm = SpringArm::default();
                for i in 0..(8.0 * hz) as i32 {
                    let t = i as f32 / hz;
                    let hard = if t < 1.0 { 3.6 } else if t < 2.0 { 0.8 } else { 3.6 };
                    let l = arm.step(&law, hard, &[(0.0, hard)], 1.0 / hz);
                    assert!(l.is_finite() && l > 0.0 && l <= hard, "{name} {hz} {t} {l}");
                }
            }
        }
        assert_eq!(d, d.lawful());
        for hz in [30.0f32, 60.0, 240.0] {
            // a wall at once: in within about 0.06 s
            let mut arm = SpringArm { len: 3.6, wait: 0.0 };
            for _ in 0..(0.0667 * hz).ceil() as i32 {
                arm.step(&d, 3.6, &[(0.0, 0.8)], 1.0 / hz);
            }
            assert!(arm.len < 0.8 + 0.05 * 2.8 + 0.01, "{hz}: {}", arm.len);
            // a wall that comes in 0.25 s: no frame moves further than its share
            let (mut far, mut most) = (SpringArm { len: 3.6, wait: 0.0 }, 0.0f32);
            for i in 0..(0.25 * hz) as i32 {
                let was = far.len;
                most = most.max(was - far.step(&d, 3.6, &[(0.25 - i as f32 / hz, 0.8)], 1.0 / hz));
            }
            assert!(most <= 2.8 / (0.25 * hz) * 1.35 && far.len < 1.4, "{hz}: {most} {}", far.len);
            // out again: 95 % at 0.45 s after the hold, and far from it at a quarter of that
            let mut t = 0.0;
            while t < 0.12 {
                arm.step(&d, 3.6, &[], 1.0 / hz);
                t += 1.0 / hz;
            }
            assert!(arm.len < 1.9, "{hz}: {}", arm.len);
            while t < 0.12 + 0.45 + 2.0 / hz {
                arm.step(&d, 3.6, &[], 1.0 / hz);
                t += 1.0 / hz;
            }
            assert!((3.3..=3.6).contains(&arm.len), "{hz}: {}", arm.len);
        }
    }

    /// Four pillars pass in one second. The old arm (in at once, out at 4 per second) pumped at every one.
    #[test]
    fn the_arm_does_not_pump_past_pillars() {
        let way = |t: f32| if (t * 4.0).fract() < 0.4 { 1.2 } else { 3.6 };
        let travel = |f: &mut dyn FnMut(f32) -> f32| {
            let (mut last, mut sum) = (f(0.0), 0.0);
            for i in 1..240 {
                let l = f(i as f32 / 60.0);
                sum += (l - last).abs();
                last = l;
            }
            sum
        };
        let mut old = 3.6f32;
        let o = travel(&mut |t| {
            let a = way(t);
            old = if a < old { a } else { old + (a - old) * (4.0 / 60.0) };
            old
        });
        let mut arm = SpringArm::default();
        let n = travel(&mut |t| arm.step(&ArmLaw::default(), way(t), &[(0.1, way(t + 0.1)), (0.2, way(t + 0.2))], 1.0 / 60.0));
        assert!(n < 0.6 * o, "metres pumped: old {o:.1}, new {n:.1}");
    }

    #[test]
    fn posts_and_crates_are_things_and_walls_are_not() {
        let bx = |x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32| Aabb::from_center_half(Vec3::new(x, y, z), Vec3::new(sx, sy, sz) * 0.5);
        let boxes = [
            bx(0.0, -0.1, 0.0, 20.0, 0.2, 20.0), // floor
            bx(0.0, 1.5, 5.0, 6.0, 3.0, 0.2),    // wall
            bx(3.4, 1.5, 5.0, 0.8, 3.0, 0.2),    // its last piece, beside a door
            bx(-5.0, 1.5, 0.0, 0.5, 3.0, 0.5),   // pillar on the floor
            bx(5.0, 0.5, 0.0, 1.0, 1.0, 1.0),    // crate
            bx(0.0, 0.5, -5.0, 6.0, 1.0, 0.3),   // garden wall
            bx(-5.0, 0.5, -5.0, 0.5, 1.0, 0.2),  // rubble in a row of three
            bx(-4.5, 0.5, -5.0, 0.5, 1.0, 0.2),
            bx(-4.0, 0.5, -5.0, 0.5, 1.0, 0.2),
        ];
        let t = things(&boxes);
        assert_eq!(&t[..6], &[false, false, false, true, true, false]);
        assert!(!t[7], "the middle of a row belongs to a wall");
    }
}
