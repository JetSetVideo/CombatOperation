//! Smoke screens as sight blockers (`GameEvent::SmokeDeployed { pos, radius, seconds }`).
//!
//! A cloud is a vertical cylinder standing on `pos` (radius `r`, height `max(2.6, r)`), which is
//! what a grenade cloud looks like a second after it blooms. Its density ramps 0 -> 1 over
//! [`SMOKE_BLOOM_S`], stays opaque, and thins to 0 over the last [`SMOKE_FADE_S`] seconds; the
//! radius grows from 60 % to 100 % during the bloom. Sight transmission through clouds is
//! `exp(-SMOKE_EXTINCTION * sum(chord_m * density))`, snapped to 0 under [`SMOKE_OPAQUE`]:
//! 0.5 m of full smoke already hides a target (transmission 0.22 -> 0.05 after 1 m), so a bot never
//! detects anyone through a cloud, while the thin rim of a fading cloud lets silhouettes through.
//! Sound is not affected (smoke does not muffle footsteps or shots).
use co_core::Vec3;

/// Seconds for a cloud to reach full density and radius.
pub const SMOKE_BLOOM_S: f32 = 0.8;
/// Seconds over which a cloud thins out before it ends.
pub const SMOKE_FADE_S: f32 = 1.5;
/// Extinction per metre of full-density smoke.
pub const SMOKE_EXTINCTION: f32 = 3.0;
/// Transmission below this counts as opaque (0).
pub const SMOKE_OPAQUE: f32 = 0.05;
/// Minimum cloud height (m) above its ground point.
pub const SMOKE_MIN_HEIGHT: f32 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmokeCloud {
    /// Ground point of the cloud.
    pub pos: Vec3,
    pub radius: f32,
    /// Time (s, same clock as `now`) the cloud was deployed.
    pub born: f32,
    pub seconds: f32,
}

impl SmokeCloud {
    /// 0..1 opacity factor at `now`.
    pub fn density(&self, now: f32) -> f32 {
        let age = now - self.born;
        if age < 0.0 || age >= self.seconds {
            return 0.0;
        }
        let up = (age / SMOKE_BLOOM_S).min(1.0);
        let down = ((self.seconds - age) / SMOKE_FADE_S).min(1.0);
        up.min(down).max(0.0)
    }

    pub fn radius_at(&self, now: f32) -> f32 {
        let age = (now - self.born).max(0.0);
        self.radius * (0.6 + 0.4 * (age / SMOKE_BLOOM_S).min(1.0))
    }

    pub fn height(&self) -> f32 {
        self.radius.max(SMOKE_MIN_HEIGHT)
    }

    /// Length (m) of the segment a -> b inside the cloud cylinder at `now`.
    pub fn chord(&self, a: Vec3, b: Vec3, now: f32) -> f32 {
        let r = self.radius_at(now);
        let d = b - a;
        let len = d.length();
        if len < 1e-5 || r <= 0.0 {
            return 0.0;
        }
        // Parameter range [t0, t1] (0..1 along a->b) inside the infinite cylinder (xz circle).
        let (ox, oz) = (a.x - self.pos.x, a.z - self.pos.z);
        let qa = d.x * d.x + d.z * d.z;
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        if qa < 1e-9 {
            if ox * ox + oz * oz > r * r {
                return 0.0;
            }
        } else {
            let qb = 2.0 * (ox * d.x + oz * d.z);
            let qc = ox * ox + oz * oz - r * r;
            let disc = qb * qb - 4.0 * qa * qc;
            if disc <= 0.0 {
                return 0.0;
            }
            let s = disc.sqrt();
            t0 = t0.max((-qb - s) / (2.0 * qa));
            t1 = t1.min((-qb + s) / (2.0 * qa));
        }
        // Clip by the vertical slab [pos.y - 0.2, pos.y + height].
        let (y0, y1) = (self.pos.y - 0.2, self.pos.y + self.height());
        if d.y.abs() < 1e-9 {
            if a.y < y0 || a.y > y1 {
                return 0.0;
            }
        } else {
            let (ta, tb) = ((y0 - a.y) / d.y, (y1 - a.y) / d.y);
            t0 = t0.max(ta.min(tb));
            t1 = t1.min(ta.max(tb));
        }
        if t1 <= t0 {
            0.0
        } else {
            (t1 - t0) * len
        }
    }

    /// Is `p` inside the cloud at `now` (with any density)?
    pub fn contains(&self, p: Vec3, now: f32) -> bool {
        let r = self.radius_at(now);
        self.density(now) > 0.0 && (p.x - self.pos.x).powi(2) + (p.z - self.pos.z).powi(2) < r * r && p.y > self.pos.y - 0.2 && p.y < self.pos.y + self.height()
    }
}

/// Every live cloud of the level (re-used buffer).
#[derive(Clone, Debug, Default)]
pub struct SmokeField {
    pub clouds: Vec<SmokeCloud>,
}

impl SmokeField {
    pub fn add(&mut self, pos: Vec3, radius: f32, seconds: f32, now: f32) {
        self.clouds.push(SmokeCloud { pos, radius: radius.max(0.1), born: now, seconds: seconds.max(0.0) });
    }

    /// Drop finished clouds.
    pub fn prune(&mut self, now: f32) {
        self.clouds.retain(|c| now - c.born < c.seconds);
    }

    /// Clouds with a non-zero density at `now`.
    pub fn active(&self, now: f32) -> usize {
        self.clouds.iter().filter(|c| c.density(now) > 0.0).count()
    }

    pub fn is_empty(&self) -> bool {
        self.clouds.is_empty()
    }

    /// Optical depth (density x metres) along a -> b.
    pub fn depth(&self, a: Vec3, b: Vec3, now: f32) -> f32 {
        let mut s = 0.0;
        for c in &self.clouds {
            let k = c.density(now);
            if k > 0.0 {
                s += k * c.chord(a, b, now);
            }
        }
        s
    }

    /// Sight transmission 0..1 along a -> b (1 = clear, 0 = opaque).
    pub fn transmission(&self, a: Vec3, b: Vec3, now: f32) -> f32 {
        if self.clouds.is_empty() {
            return 1.0;
        }
        let t = (-SMOKE_EXTINCTION * self.depth(a, b, now)).exp();
        if t < SMOKE_OPAQUE {
            0.0
        } else {
            t
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> SmokeField {
        let mut f = SmokeField::default();
        f.add(Vec3::new(0.0, 0.0, -10.0), 3.0, 8.0, 0.0);
        f
    }

    #[test]
    fn opaque_through_the_middle_clear_beside_and_over() {
        let f = field();
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let behind = Vec3::new(0.0, 1.2, -20.0);
        assert_eq!(f.transmission(eye, behind, 2.0), 0.0, "straight through a full cloud");
        // 6 m chord at full density.
        assert!((f.clouds[0].chord(eye, behind, 2.0) - 6.0).abs() < 0.05);
        // Beside the cloud (line passes 3.7 m from its axis): clear.
        assert_eq!(f.transmission(eye, Vec3::new(8.0, 1.2, -20.0), 2.0), 1.0);
        // Over the top (both points above 3 m height... cloud height 3 m).
        assert_eq!(f.transmission(Vec3::new(0.0, 6.0, 0.0), Vec3::new(0.0, 6.0, -20.0), 2.0), 1.0);
    }

    #[test]
    fn blooms_holds_and_thins() {
        let f = field();
        let c = f.clouds[0];
        assert_eq!(c.density(-0.1), 0.0);
        assert!(c.density(0.4) > 0.4 && c.density(0.4) < 0.6);
        assert_eq!(c.density(4.0), 1.0);
        assert!(c.density(7.5) > 0.0 && c.density(7.5) < 0.5);
        assert_eq!(c.density(8.0), 0.0);
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let behind = Vec3::new(0.0, 1.2, -20.0);
        assert_eq!(f.transmission(eye, behind, 8.5), 1.0, "cloud gone");
        let mut g = f.clone();
        g.prune(8.5);
        assert!(g.is_empty());
        assert_eq!(f.active(4.0), 1);
    }

    #[test]
    fn target_inside_the_cloud_is_hidden_unless_at_the_rim() {
        let f = field();
        let eye = Vec3::new(0.0, 1.6, 0.0);
        // Target 1.5 m inside the cloud (chord ~1.5 m): hidden.
        assert_eq!(f.transmission(eye, Vec3::new(0.0, 1.2, -8.5), 3.0), 0.0);
        // Target 0.1 m inside the rim: mostly visible.
        assert!(f.transmission(eye, Vec3::new(0.0, 1.2, -7.1), 3.0) > 0.6);
        assert!(f.clouds[0].contains(Vec3::new(0.0, 1.0, -10.0), 3.0));
        assert!(!f.clouds[0].contains(Vec3::new(0.0, 1.0, -10.0), 9.0));
    }
}
