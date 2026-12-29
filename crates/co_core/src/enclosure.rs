//! Wave 8, lane RAIN. R1: how much a place is inside, 0..1.
//! Nine rays look up in a fan, eight look sideways. Each gives a share, never a yes or no for the whole place, so the sum
//! slides through a doorway. The owner may spread the rays over several frames: a share is replaced, the sum stays whole.
use crate::Vec3;

pub const UP_RAYS: usize = 9;
pub const SIDE_RAYS: usize = 8;
pub const RAYS: usize = UP_RAYS + SIDE_RAYS;
/// Metres sideways back from the hit of a leaning ray, so that a coping on a wall is no roof.
const STEP_BACK: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnclosureLaw {
    /// Weight of the roof share, 0.3..0.8. The walls get the rest.
    pub roof_w: f32,
    /// Sum below this is plain outside, 0.05..0.45.
    pub from: f32,
    /// From outside to inside takes this much of the sum, 0.2..0.8.
    pub span: f32,
    /// Lean of the outer up rays from the vertical, rad, 0.2..0.9.
    pub lean: f32,
    /// A roof higher than this is sky, m, 10..40.
    pub roof_far: f32,
    /// A wall counts fully up to here, m, 2..8.
    pub wall_near: f32,
    /// ... and not at all from here, m, `wall_near + 2`..30.
    pub wall_far: f32,
    /// Time constant of the change, s, 0.05..1.
    pub ease_s: f32,
}

impl Default for EnclosureLaw {
    fn default() -> Self {
        Self { roof_w: 0.6, from: 0.25, span: 0.5, lean: 0.6, roof_far: 25.0, wall_near: 6.0, wall_far: 20.0, ease_s: 0.35 }
    }
}

pub fn smooth01(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl EnclosureLaw {
    /// Direction and reach of ray `i` (0 = straight up, then the fan, then the sides).
    pub fn ray(&self, i: usize) -> (Vec3, f32) {
        let turn = |k: usize, n: usize, off: f32| (k as f32 + off) / n as f32 * std::f32::consts::TAU;
        if i == 0 {
            (Vec3::Y, self.roof_far)
        } else if i < UP_RAYS {
            // every second one leans half as far, so the fan has two rings
            let lean = if i % 2 == 0 { self.lean * 0.5 } else { self.lean };
            let (a, (s, c)) = (turn(i - 1, UP_RAYS - 1, 0.0), lean.sin_cos());
            (Vec3::new(a.sin() * s, c, a.cos() * s), self.roof_far / c)
        } else {
            let a = turn(i - UP_RAYS, SIDE_RAYS, 0.5);
            (Vec3::new(a.sin(), 0.0, a.cos()), self.wall_far)
        }
    }
    /// Share 0..1 of ray `i` that met something at `hit` metres.
    pub fn share(&self, i: usize, hit: Option<f32>) -> f32 {
        match hit {
            None => 0.0,
            Some(_) if i < UP_RAYS => 1.0,
            Some(d) => 1.0 - smooth01((d - self.wall_near) / (self.wall_far - self.wall_near).max(0.1)),
        }
    }
    /// 0 outside .. 1 inside.
    pub fn level(&self, shares: &[f32; RAYS]) -> f32 {
        let mean = |s: &[f32]| s.iter().sum::<f32>() / s.len() as f32;
        let sum = mean(&shares[..UP_RAYS]) * self.roof_w + mean(&shares[UP_RAYS..]) * (1.0 - self.roof_w);
        smooth01((sum - self.from) / self.span.max(0.01))
    }
    /// One frame of easing.
    pub fn ease(&self, now: f32, to: f32, dt: f32) -> f32 {
        now + (to - now) * (1.0 - (-dt.max(0.0) / self.ease_s.max(0.01)).exp())
    }
}

/// One measured place. `cast(origin, dir, reach)` = distance to the first solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Probe {
    pub shares: [f32; RAYS],
    /// Height of the roof straight above, 0 = open sky.
    pub roof_m: f32,
    pub now: f32,
    next: usize,
    ready: bool,
}

impl Default for Probe {
    fn default() -> Self {
        Self { shares: [0.0; RAYS], roof_m: 0.0, now: 0.0, next: 0, ready: false }
    }
}

impl Probe {
    /// `rays` rays from `at`, then one step of easing. The first call measures everything and does not ease.
    pub fn step(&mut self, law: &EnclosureLaw, at: Vec3, rays: usize, dt: f32, mut cast: impl FnMut(Vec3, Vec3, f32) -> Option<f32>) -> f32 {
        for _ in 0..if self.ready { rays.min(RAYS) } else { RAYS } {
            let (d, reach) = law.ray(self.next);
            let mut hit = cast(at, d, reach);
            // a leaning ray that met a tall wall found no roof: a step before the wall the sky is open
            if (1..UP_RAYS).contains(&self.next) {
                hit = hit.filter(|t| cast(at + d * (t - STEP_BACK / d.with_y(0.0).length().max(0.05)).max(0.0), Vec3::Y, law.roof_far).is_some());
            }
            self.shares[self.next] = law.share(self.next, hit);
            if self.next == 0 {
                self.roof_m = hit.unwrap_or(0.0);
            }
            self.next = (self.next + 1) % RAYS;
        }
        let to = law.level(&self.shares);
        self.now = if self.ready { law.ease(self.now, to, dt) } else { to };
        self.ready = true;
        self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Aabb, Ray};

    /// A 6 x 6 x 3 m room with a 1.2 m doorway in the +Z wall.
    fn room() -> Vec<Aabb> {
        let b = |a: [f32; 3], c: [f32; 3]| Aabb::new(a.into(), c.into());
        vec![
            b([-3.0, 2.8, -3.0], [3.0, 3.0, 3.0]),
            b([-3.0, 0.0, -3.0], [3.0, 2.8, -2.8]),
            b([-3.0, 0.0, -3.0], [-2.8, 2.8, 3.0]),
            b([2.8, 0.0, -3.0], [3.0, 2.8, 3.0]),
            b([-3.0, 0.0, 2.8], [-0.6, 2.8, 3.0]),
            b([0.6, 0.0, 2.8], [3.0, 2.8, 3.0]),
            b([-0.6, 2.2, 2.8], [0.6, 2.8, 3.0]),
        ]
    }
    fn cast(w: &[Aabb], o: Vec3, d: Vec3, m: f32) -> Option<f32> {
        w.iter().filter_map(|b| b.ray(&Ray::new(o, d), m)).filter(|h| h.t_enter >= 0.0).map(|h| h.t_enter).min_by(f32::total_cmp)
    }
    fn raw(l: &EnclosureLaw, w: &[Aabb], at: Vec3) -> f32 {
        Probe::default().step(l, at, RAYS, 0.0, |o, d, m| cast(w, o, d, m))
    }

    fn laws() -> [EnclosureLaw; 3] {
        let d = EnclosureLaw::default();
        [
            EnclosureLaw { roof_w: 0.3, from: 0.05, span: 0.2, lean: 0.2, roof_far: 10.0, wall_near: 2.0, wall_far: 4.0, ease_s: 0.05 },
            d,
            EnclosureLaw { roof_w: 0.8, from: 0.45, span: 0.8, lean: 0.9, roof_far: 40.0, wall_near: 8.0, wall_far: 30.0, ease_s: 1.0 },
        ]
    }

    #[test]
    fn enclosure_in_range_for_every_legal_law() {
        for l in laws() {
            for a in 0..=10 {
                for b in 0..=10 {
                    let mut s = [a as f32 / 10.0; RAYS];
                    s[UP_RAYS..].fill(b as f32 / 10.0);
                    let e = l.level(&s);
                    assert!(e.is_finite() && (0.0..=1.0).contains(&e));
                }
            }
            for i in 0..RAYS {
                let (d, r) = l.ray(i);
                assert!((d.length() - 1.0).abs() < 1e-5 && r.is_finite() && r > 0.0 && d.y > -1e-6);
            }
            assert!(raw(&l, &[], Vec3::Y * 1.6) == 0.0, "an empty field is outside");
        }
    }

    #[test]
    fn enclosure_reads_the_places_a_player_knows() {
        let (l, w) = (EnclosureLaw::default(), room());
        let y = Vec3::Y * 1.6;
        assert!(raw(&l, &w, y) > 0.95, "middle of the room");
        assert!(raw(&l, &w, y + Vec3::Z * 9.0) < 0.05, "street");
        // a market roof on posts is in between, a yard with walls stays outside
        let porch = raw(&l, &w[..1], y);
        assert!((0.35..0.9).contains(&porch), "{porch}");
        let yard = raw(&l, &w[1..], y);
        assert!(yard < 0.35, "{yard}");
    }

    #[test]
    fn enclosure_a_narrow_court_is_outside() {
        // the wells of M1, M6, M9: 12 m walls all round, 4 to 10 m apart, nothing overhead
        for half in [2.0f32, 3.0, 5.0] {
            let wall = |x: f32, z: f32, hx: f32, hz: f32| Aabb::from_center_half(Vec3::new(x, 6.0, z), Vec3::new(hx, 6.0, hz));
            let coping = Aabb::from_center_half(Vec3::new(half, 12.1, 0.0), Vec3::new(0.12, 0.1, half));
            let mut w = vec![wall(half + 0.2, 0.0, 0.2, half), wall(-half - 0.2, 0.0, 0.2, half), wall(0.0, half + 0.2, half, 0.2), wall(0.0, -half - 0.2, half, 0.2), coping];
            for p in [Vec3::new(0.0, 1.6, 0.0), Vec3::new(half - 0.7, 1.6, 0.0), Vec3::new(half - 0.7, 1.6, 0.7 - half)] {
                let e = raw(&EnclosureLaw::default(), &w, p);
                assert!(e < 0.25, "court of {half} m at {p}: {e}");
            }
            w.push(Aabb::from_center_half(Vec3::Y * 12.1, Vec3::new(half, 0.1, half)));
            assert!(raw(&EnclosureLaw::default(), &w, Vec3::Y * 1.6) > 0.95, "the same with a lid is a hall");
        }
    }

    #[test]
    fn enclosure_a_roof_begins_before_you_are_under_it() {
        // only a slab on posts: one ray straight up would know two values, the fan knows the way in between
        let (l, w) = (EnclosureLaw::default(), room());
        let up = |z: f32| {
            let mut p = Probe::default();
            p.step(&l, Vec3::new(0.0, 1.2, z), RAYS, 0.0, |o, d, m| cast(&w[..1], o, d, m));
            p.shares[..UP_RAYS].iter().sum::<f32>()
        };
        let mut seen: Vec<i32> = (0..60).map(|i| up(i as f32 * 0.1) as i32).collect();
        assert!(seen.windows(2).all(|p| p[1] <= p[0]), "the roof share only falls on the way out: {seen:?}");
        seen.dedup();
        assert!(seen.len() >= 4 && seen[0] == 9 && *seen.last().unwrap() == 0, "{seen:?}");
    }

    #[test]
    fn enclosure_slides_through_the_doorway() {
        let (l, w) = (EnclosureLaw::default(), room());
        // walk out at 1.5 m/s and 60 Hz with six rays a frame, as the game does
        let (mut p, mut z, mut last, mut seen) = (Probe::default(), 0.0, 1.0f32, vec![]);
        while z < 8.0 {
            let e = p.step(&l, Vec3::new(0.1, 1.6, z), 6, 1.0 / 60.0, |o, d, m| cast(&w, o, d, m));
            assert!((e - last).abs() < 0.06, "jump at z {z}: {last} -> {e}");
            assert!(e <= last + 0.02, "it never turns back on the way out: z {z} {last} -> {e}");
            last = e;
            seen.push(e);
            z += 1.5 / 60.0;
        }
        assert!(seen[0] > 0.95 && last < 0.05);
        let mid = seen.iter().filter(|e| (0.2..0.8).contains(*e)).count();
        assert!(mid >= 15, "at least a quarter of a second in between, got {mid} frames");
    }
}
