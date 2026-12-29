//! Wave 8, lane RAIN. R2 R3: runoff, beads, drops, rings, puddles.
//! Everything that repeats is a pure function of the clock and of its place: no state per drop, the same drop from the same
//! bead to the same spot, in every run. Runoff is conserved: rain x roof strip x bead spacing = drops x drop size.
use crate::{Aabb, Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterLaw {
    /// Volume at which a bead lets go, cm3, 1..20. One drawn drop stands for a few real ones.
    pub drop_cm3: f32,
    /// Shortest and longest time between two drops of one bead, s (0.15 and 4).
    pub period: [f32; 2],
    /// Mean distance between beads, m, 0.25..1.5.
    pub spacing: f32,
    /// Wave speed on a puddle, m/s, 0.1..1.
    pub wave_v: f32,
    /// Time in which a ring loses 63 % of its height, s, 0.1..2.
    pub ring_tau: f32,
    /// What a ring keeps when the edge sends it back, 0..0.9.
    pub echo: f32,
    /// A puddle fills to 63 % of what is missing in this time, s, 30..900.
    pub fill_tau: f32,
    /// How full it is when the mission starts, 0.2..1.
    pub fill0: f32,
}

impl Default for WaterLaw {
    fn default() -> Self {
        Self { drop_cm3: 8.0, period: [0.15, 4.0], spacing: 0.55, wave_v: 0.35, ring_tau: 0.5, echo: 0.55, fill_tau: 240.0, fill0: 0.55 }
    }
}

pub const G: f32 = 9.81;

/// 0..1 from a place in a list.
pub fn hash01(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ 0x27D4_EB2F;
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// What one bead does now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bead {
    /// Radius of the hanging bead, m, and its length / width: 1 round, 1.8 just before it lets go.
    pub r: f32,
    pub stretch: f32,
    /// Seconds since the last drop let go, and its number.
    pub since: f32,
    pub nth: i64,
}

/// A drop `t` seconds after it let go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fall {
    /// Metres fallen and speed, m/s.
    Air(f32, f32),
    /// Seconds since it landed.
    Down(f32),
}

impl WaterLaw {
    /// Water one bead gets, cm3/s, from rain in mm/h over a roof strip `strip` metres deep.
    pub fn supply_cm3(&self, rain_mm_h: f32, strip: f32) -> f32 {
        // 1 mm/h on 1 m2 = 1000 cm3 / 3600 s
        rain_mm_h.max(0.0) * strip.max(0.0) * self.spacing * (1000.0 / 3600.0)
    }
    /// Seconds between two drops. None = this roof is dry.
    pub fn drip_period(&self, rain_mm_h: f32, strip: f32) -> Option<f32> {
        let q = self.supply_cm3(rain_mm_h, strip);
        (q > 1e-4).then(|| (self.drop_cm3 / q).clamp(self.period[0], self.period[1]))
    }
    /// More water than the fastest drops can carry: a thread runs from the edge.
    pub fn pours(&self, rain_mm_h: f32, strip: f32) -> bool {
        self.supply_cm3(rain_mm_h, strip) * self.period[0] > self.drop_cm3
    }
    /// Radius of a full bead, m.
    pub fn drop_r(&self) -> f32 {
        (self.drop_cm3 * 1e-6 * 0.75 / std::f32::consts::PI).cbrt()
    }
    /// The bead of a place: it grows with the cube root of its water, sags in the last third, lets go, and starts again.
    pub fn bead(&self, t: f32, period: f32, phase: f32) -> Bead {
        let c = t / period.max(1e-3) + phase;
        let u = c - c.floor();
        // a rest of the water stays: the next drop hangs at the same place
        let vol = 0.12 + 0.88 * u;
        let sag = ((u - 0.65) / 0.35).clamp(0.0, 1.0);
        Bead { r: self.drop_r() * vol.cbrt(), stretch: 1.0 + 0.8 * sag * sag, since: u * period, nth: c.floor() as i64 }
    }
    /// Free fall over `h` metres.
    pub fn fall(&self, t: f32, h: f32) -> Fall {
        let land = fall_s(h);
        if t < land { Fall::Air(0.5 * G * t * t, G * t) } else { Fall::Down(t - land) }
    }
    /// Radius and height (0..1 of the first height) of a ring, `t` seconds old.
    pub fn ring(&self, t: f32) -> (f32, f32) {
        let r = self.wave_v * t.max(0.0);
        (r, (-t.max(0.0) / self.ring_tau).exp() / (1.0 + r).sqrt())
    }
    /// 0..1 how full a puddle is after `t` seconds of rain (`rain` false: it stays as it was).
    pub fn fill(&self, t: f32, rain: bool) -> f32 {
        if rain { 1.0 - (1.0 - self.fill0) * (-t.max(0.0) / self.fill_tau).exp() } else { self.fill0 }
    }
}

pub fn fall_s(h: f32) -> f32 {
    (2.0 * h.max(0.0) / G).sqrt()
}

/// Way of a wave from `c` over the edge of a round puddle (middle 0, radius `big_r`) back to `p`. The edge point is the one
/// nearest to `p`; for a drop in the middle this is exact.
pub fn echo_path(c: Vec2, p: Vec2, big_r: f32) -> f32 {
    let b = p.normalize_or(Vec2::X) * big_r;
    c.distance(b) + b.distance(p)
}

// ---------------------------------------------------------------- roof edges

/// One piece of roof. Solids are `Slab`s; the drawn roofs over them are the other two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Roof {
    /// Flat: water leaves over all four sides.
    Slab(Aabb),
    /// Sloped: water leaves over the low edge `a`..`b`, away along `out`, after `run` metres.
    Slope { a: Vec3, b: Vec3, out: Vec3, run: f32 },
    /// Cone: water leaves all round.
    Cone { c: Vec3, r: f32 },
}

/// A line water drips from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eave {
    pub a: Vec3,
    pub b: Vec3,
    /// Level, away from the roof.
    pub out: Vec3,
    /// Depth of the roof strip that feeds it, m.
    pub strip: f32,
    /// Index of the roof piece it belongs to.
    pub roof: usize,
}

/// Thickest thing that is still a roof and not a block, m.
pub const ROOF_THICK: f32 = 0.65;
/// Water needs this much air under the edge, m.
pub const FALL_MIN: f32 = 0.7;

/// The edges of one roof piece, before anybody asked whether they lie open.
pub fn edges(i: usize, r: &Roof, out: &mut Vec<Eave>) {
    let mut push = |a: Vec3, b: Vec3, n: Vec3, strip: f32| out.push(Eave { a, b, out: n, strip, roof: i });
    match *r {
        Roof::Slab(b) => {
            let (lo, hi, y) = (b.min, b.max, b.min.y);
            let s = hi - lo;
            if s.y > ROOF_THICK || s.x < 0.8 || s.z < 0.8 {
                return;
            }
            let p = |x: f32, z: f32| Vec3::new(x, y, z);
            push(p(lo.x, hi.z), p(hi.x, hi.z), Vec3::Z, s.z * 0.5);
            push(p(lo.x, lo.z), p(hi.x, lo.z), Vec3::NEG_Z, s.z * 0.5);
            push(p(hi.x, lo.z), p(hi.x, hi.z), Vec3::X, s.x * 0.5);
            push(p(lo.x, lo.z), p(lo.x, hi.z), Vec3::NEG_X, s.x * 0.5);
        }
        Roof::Slope { a, b, out, run } => push(a, b, out, run),
        Roof::Cone { c, r } => {
            let n = ((r * std::f32::consts::TAU / 0.9).round() as usize).clamp(6, 24);
            let at = |k: usize| {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                Vec3::new(a.sin(), 0.0, a.cos())
            };
            for k in 0..n {
                let (p, q) = (at(k), at(k + 1));
                push(c + p * r, c + q * r, (p + q).normalize_or(p), r * 0.5);
            }
        }
    }
}

/// One place where water hangs, and the spot under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drip {
    pub at: Vec3,
    pub land_y: f32,
    pub strip: f32,
    pub roof: usize,
    /// 0..1, its own number.
    pub seed: f32,
}

/// What the world around a roof answers.
pub trait Around {
    /// Is there anything over this point?
    fn covered(&self, p: Vec3) -> bool;
    /// Is this point in something solid?
    fn filled(&self, p: Vec3) -> bool;
    /// What a drop from here lands on.
    fn floor(&self, p: Vec3) -> f32;
}

/// The beads along an edge: only where the edge lies under the open sky, hangs clear of a wall, and has air below.
pub fn drips(law: &WaterLaw, e: &Eave, key: u32, w: &impl Around, out: &mut Vec<Drip>) {
    let along = e.b - e.a;
    let n = (along.length() / law.spacing.max(0.1)).floor().max(1.0) as u32;
    for k in 0..n {
        let j = (hash01(key, k * 2) - 0.5) * 0.7;
        let p = e.a + along * ((k as f32 + 0.5 + j) / n as f32);
        // the drop hangs a hand's breadth before the edge, so that it never falls through a wall
        let at = p + e.out * 0.03;
        let inner = p - e.out * 0.12 - Vec3::Y * 0.2;
        if w.covered(at) || w.filled(at) || w.filled(inner) {
            continue;
        }
        let land_y = w.floor(at);
        if at.y - land_y >= FALL_MIN {
            out.push(Drip { at, land_y, strip: e.strip, roof: e.roof, seed: hash01(key, k * 2 + 1) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laws() -> [WaterLaw; 3] {
        let d = WaterLaw::default();
        [
            WaterLaw { drop_cm3: 1.0, spacing: 0.25, wave_v: 0.1, ring_tau: 0.1, echo: 0.0, fill_tau: 30.0, fill0: 0.2, ..d },
            d,
            WaterLaw { drop_cm3: 20.0, spacing: 1.5, wave_v: 1.0, ring_tau: 2.0, echo: 0.9, fill_tau: 900.0, fill0: 1.0, ..d },
        ]
    }

    #[test]
    fn water_laws_stay_in_bounds() {
        for l in laws() {
            assert_eq!(l.drip_period(0.0, 5.0), None);
            for rain in [0.5, 1.0, 5.0, 20.0, 60.0, 200.0] {
                for strip in [0.1, 0.5, 2.0, 10.0, 60.0] {
                    let p = l.drip_period(rain, strip).unwrap();
                    assert!((0.15..=4.0).contains(&p));
                    assert!(l.drip_period(rain * 2.0, strip).unwrap() <= p, "more rain never drips slower");
                }
            }
            for i in 0..400 {
                let t = i as f32 * 0.05;
                let b = l.bead(t, 0.7, 0.3);
                assert!(b.r > 0.0 && b.r <= l.drop_r() * 1.0001 && (1.0..=1.81).contains(&b.stretch) && (0.0..=0.7001).contains(&b.since));
                let (r, a) = l.ring(t);
                assert!(r >= 0.0 && (0.0..=1.0).contains(&a));
                assert!((l.fill0 - 1e-5..=1.0).contains(&l.fill(t * 100.0, true)));
            }
        }
    }

    fn l_pours(strip: f32) -> bool {
        WaterLaw::default().pours(60.0, strip)
    }

    #[test]
    fn water_in_is_water_out() {
        assert!(!l_pours(2.0) && l_pours(8.0), "a door canopy drips in a typhoon, a hall roof pours");
        // unclamped middle of the range: what the strip catches in a minute is what the drops carry in a minute
        let l = WaterLaw::default();
        let (rain, strip) = (20.0, 1.0);
        let caught = rain / 60.0 * strip * l.spacing * 1000.0;
        let dropped = 60.0 / l.drip_period(rain, strip).unwrap() * l.drop_cm3;
        assert!((caught / dropped - 1.0).abs() < 0.01, "{caught} {dropped} cm3");
    }

    #[test]
    fn water_bead_grows_lets_go_and_lands_on_time() {
        let l = WaterLaw::default();
        let p = 1.0;
        let r: Vec<f32> = (0..60).map(|i| l.bead(i as f32 / 60.0, p, 0.0).r).collect();
        assert!(r.windows(2).all(|w| w[1] > w[0]), "it only grows");
        assert!(l.bead(1.001, p, 0.0).r < r[59] * 0.6 && l.bead(1.001, p, 0.0).nth == 1);
        // 2.7 m of thatch: 0.74 s of air, 7.3 m/s
        assert!(matches!(l.fall(0.73, 2.7), Fall::Air(d, v) if d < 2.7 && v > 7.0));
        assert!(matches!(l.fall(0.76, 2.7), Fall::Down(t) if t < 0.05));
    }

    #[test]
    fn water_ring_comes_back_from_the_edge() {
        // a drop in the middle of a 1 m puddle: the echo reaches half way back after 1.5 m
        assert!((echo_path(Vec2::ZERO, Vec2::new(0.5, 0.0), 1.0) - 1.5).abs() < 1e-5);
        // never shorter than the straight way
        for i in 0..200 {
            let v = |k| Vec2::from_angle(hash01(i, k) * 6.283) * hash01(i, k + 1).sqrt();
            let (c, p) = (v(0), v(2));
            assert!(echo_path(c, p, 1.0) + 1e-4 >= c.distance(p));
        }
    }

    struct Yard(Vec<Aabb>);
    impl Around for Yard {
        fn covered(&self, p: Vec3) -> bool {
            self.0.iter().any(|b| p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z && b.max.y > p.y + 0.02)
        }
        fn filled(&self, p: Vec3) -> bool {
            self.0.iter().any(|b| b.contains(p))
        }
        fn floor(&self, p: Vec3) -> f32 {
            self.0.iter().filter(|b| p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z && b.max.y < p.y).map(|b| b.max.y).fold(0.0, f32::max)
        }
    }

    fn all(w: &Yard) -> Vec<Drip> {
        let (l, mut es, mut ds) = (WaterLaw::default(), vec![], vec![]);
        for (i, b) in w.0.iter().enumerate() {
            edges(i, &Roof::Slab(*b), &mut es);
        }
        for (k, e) in es.iter().enumerate() {
            drips(&l, e, k as u32, w, &mut ds);
        }
        ds
    }

    #[test]
    fn water_drips_only_from_edges_open_to_the_sky() {
        let b = |a: [f32; 3], c: [f32; 3]| Aabb::new(a.into(), c.into());
        let roof = b([-2.0, 2.5, -2.0], [2.0, 2.7, 2.0]);
        let free = all(&Yard(vec![roof]));
        assert!(free.len() > 20 && free.iter().all(|d| d.land_y == 0.0 && (d.at.y - 2.5).abs() < 1e-4));
        // under a larger roof nothing drips from the small one
        assert!(all(&Yard(vec![roof, b([-5.0, 5.0, -5.0], [5.0, 5.2, 5.0])])).iter().all(|d| d.at.y > 4.0));
        // a wall flush with the edge takes the water down its face: nothing hangs on that side
        let wall = all(&Yard(vec![roof, b([-2.0, 0.0, 1.8], [2.0, 2.5, 2.0])]));
        assert!(wall.iter().all(|d| d.at.z < 2.0) && wall.len() < free.len());
        // a table under it catches the drop
        let table = all(&Yard(vec![roof, b([-3.0, 0.0, 1.9], [3.0, 0.9, 2.5])]));
        assert!(table.iter().any(|d| d.at.z > 2.0 && d.land_y == 0.9));
        // a crate on the ground is no roof
        assert!(all(&Yard(vec![b([0.0, 0.0, 0.0], [1.0, 0.5, 1.0])])).is_empty());
    }

    #[test]
    fn water_same_place_every_run() {
        let w = Yard(vec![Aabb::new(Vec3::new(-2.0, 2.5, -2.0), Vec3::new(2.0, 2.7, 2.0))]);
        assert_eq!(all(&w), all(&w));
        let l = WaterLaw::default();
        assert_eq!(l.bead(12.34, 0.6, 0.2), l.bead(12.34, 0.6, 0.2));
    }
}
