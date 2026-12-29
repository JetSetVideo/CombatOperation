//! Leaves between two people (wave 6, row S3): what hides a guard from the player hides the player from the guard.
//!
//! A drawn plant is an ellipsoid ([`Clump`]). Sight through it fades with the metres of leaves on the way,
//! `exp(-LEAF_EXTINCTION * m)`, so a man at the rim is a man behind a few twigs and one two metres in is gone. Two limits keep
//! it honest: nobody hides from a man who stands closer than [`LEAF_NEAR_M`], and a guard in Combat keeps his eyes on the spot.
//! Leaves stop neither bullets nor sound.
use co_core::{Quat, Vec3};

/// Extinction per metre of leaves: 1 m lets 37 % through, 2 m 14 %.
pub const LEAF_EXTINCTION: f32 = 1.0;
/// Less than this counts as nothing seen (3 m of leaves).
pub const LEAF_OPAQUE: f32 = 0.05;
/// From closer than this leaves hide nobody.
pub const LEAF_NEAR_M: f32 = 3.0;

/// One plant as the eye meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clump {
    pub center: Vec3,
    /// Half axes before the turn, metres.
    pub half: Vec3,
    pub rot: Quat,
}

impl Clump {
    /// Metres of the segment a -> b inside the plant.
    pub fn chord(&self, a: Vec3, b: Vec3) -> f32 {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return 0.0;
        }
        // Far from the line: the common case, no turn needed.
        let r = self.half.max_element();
        let t = ((self.center - a).dot(d) / (len * len)).clamp(0.0, 1.0);
        if (a + d * t).distance_squared(self.center) >= r * r {
            return 0.0;
        }
        // Unit sphere.
        let inv = self.rot.inverse();
        let h = self.half.max(Vec3::splat(1e-3));
        let (o, v) = (inv * (a - self.center) / h, inv * d / h);
        let (qa, qb, qc) = (v.length_squared(), o.dot(v), o.length_squared() - 1.0);
        let disc = qb * qb - qa * qc;
        if disc <= 0.0 {
            return 0.0;
        }
        let s = disc.sqrt();
        let (t0, t1) = (((-qb - s) / qa).max(0.0), ((-qb + s) / qa).min(1.0));
        (t1 - t0).max(0.0) * len
    }
}

/// All plants of a level that can hide a man.
#[derive(Clone, Debug, Default)]
pub struct Foliage(pub Vec<Clump>);

impl Foliage {
    /// Metres of leaves on the way. Plants that grow into each other count once each, capped by the way itself.
    pub fn depth(&self, a: Vec3, b: Vec3) -> f32 {
        self.0.iter().map(|c| c.chord(a, b)).sum::<f32>().min(a.distance(b))
    }

    /// Share of sight that gets through, 1 = nothing in the way, 0 = hidden.
    pub fn transmission(&self, a: Vec3, b: Vec3) -> f32 {
        let t = (-LEAF_EXTINCTION * self.depth(a, b)).exp();
        if t < LEAF_OPAQUE { 0.0 } else { t }
    }

    /// The rule for a guard: `m` = metres between him and the man he looks at.
    pub fn hides(&self, m: f32, in_combat: bool) -> bool {
        !in_combat && m >= LEAF_NEAR_M && !self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mound 6 m across and 2 m high, 10 m ahead.
    fn mound() -> Foliage {
        Foliage(vec![Clump { center: Vec3::new(0.0, 0.6, -10.0), half: Vec3::new(3.0, 1.4, 3.0), rot: Quat::from_rotation_y(0.7) }])
    }

    #[test]
    fn concealment_grows_with_depth_and_is_the_same_both_ways() {
        let f = mound();
        let eye = Vec3::new(0.0, 1.62, 0.0);
        let mut last = 1.0;
        for step in 0..=30 {
            // From the near rim to the far side.
            let man = Vec3::new(0.0, 0.8, -6.9 - step as f32 * 0.2);
            let t = f.transmission(eye, man);
            assert!(t <= last + 1e-6, "{t} after {last} at {man}");
            assert!((t - f.transmission(man, eye)).abs() < 1e-4, "one way only at {man}");
            last = t;
        }
        assert_eq!((f.transmission(eye, Vec3::new(0.0, 0.8, -6.9)), last), (1.0, 0.0));
        let half = f.transmission(eye, Vec3::new(0.0, 0.8, -8.0));
        assert!((0.2..0.6).contains(&half), "a metre in: {half}");
        assert_eq!(f.transmission(eye, Vec3::new(6.0, 0.8, -10.0)), 1.0, "beside it");
        assert_eq!(f.transmission(Vec3::new(0.0, 6.0, 0.0), Vec3::new(0.0, 6.0, -20.0)), 1.0, "over it");
    }

    #[test]
    fn never_from_near_and_never_in_combat() {
        let f = mound();
        assert!(f.hides(3.0, false) && f.hides(20.0, false));
        assert!(!f.hides(2.99, false) && !f.hides(20.0, true));
        assert!(!Foliage::default().hides(20.0, false));
    }

    #[test]
    fn chord_matches_a_walk_through_the_plant() {
        let c = Clump { center: Vec3::new(1.0, 0.5, -4.0), half: Vec3::new(2.5, 1.2, 1.4), rot: Quat::from_rotation_y(1.1) };
        for i in 0..40 {
            let a = Vec3::new(-4.0 + i as f32 * 0.2, 1.6, 1.0);
            let b = Vec3::new(3.0 - i as f32 * 0.1, 0.3 + 0.02 * i as f32, -8.0);
            let n = 4000;
            let inside = (0..n).filter(|k| (c.rot.inverse() * (a.lerp(b, (*k as f32 + 0.5) / n as f32) - c.center) / c.half).length() < 1.0).count();
            let walked = inside as f32 / n as f32 * a.distance(b);
            assert!((c.chord(a, b) - walked).abs() < 0.01, "{i}: {} {walked}", c.chord(a, b));
        }
    }
}
