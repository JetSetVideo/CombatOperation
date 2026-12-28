//! One wind for the whole game (gate 6.0, H2). A gust is a FRONT that crosses the map, so the speed depends on where you
//! stand: everything here is a pure function of the parameters, the place and the time. Writer of the parameters:
//! `plugins/world.rs` (resource `Environment`); nobody keeps a private wind.
use crate::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindParams {
    /// Unit horizontal direction the wind blows TOWARD.
    pub dir: Vec3,
    /// 10-minute mean and 2-second gust peak, m/s.
    pub mean: f32,
    pub peak: f32,
    /// Mean time between two gusts, seconds.
    pub gap_s: f32,
    pub seed: u32,
}

impl Default for WindParams {
    fn default() -> Self {
        Self { dir: Vec3::X, mean: 0.0, peak: 0.0, gap_s: 24.0, seed: 1 }
    }
}

/// Slowest gust front, m/s.
pub const FRONT_MIN: f32 = 6.0;

fn hash01(seed: u32, i: i64, k: u32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B9) ^ seed.wrapping_mul(0x85EB_CA6B) ^ k.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h as f32 / u32::MAX as f32
}

impl WindParams {
    pub fn front_speed(&self) -> f32 {
        self.mean.max(FRONT_MIN)
    }
    /// Local clock of a place: the front reaches places downwind later.
    fn local(&self, pos: Vec3, t: f32) -> f32 {
        t - pos.dot(self.dir) / self.front_speed()
    }
    /// Start (local time) and length of gust `i`: one per `gap_s` slot, so gaps run from about 0.5 to 1.5 slots.
    fn gust(&self, i: i64) -> (f32, f32) {
        let len = 2.5 + 1.5 * hash01(self.seed, i, 1);
        let room = (self.gap_s - len).max(0.0);
        (i as f32 * self.gap_s + room * (0.25 + 0.5 * hash01(self.seed, i, 2)), len)
    }
}

/// (0..1 strength of the gust at `pos`, id of that gust or the last one).
pub fn gust_at(p: &WindParams, pos: Vec3, t: f32) -> (f32, i64) {
    let l = p.local(pos, t);
    let i = (l / p.gap_s.max(1.0)).floor() as i64;
    let (s, len) = p.gust(i);
    if l < s {
        return (0.0, i - 1);
    }
    if l > s + len {
        return (0.0, i);
    }
    (0.5 * (1.0 - (std::f32::consts::TAU * (l - s) / len).cos()), i)
}

/// Wind velocity at a place and time, m/s (`mean + (peak - mean) * 0.5 (1 - cos)`, the standard discrete gust).
pub fn wind_at(p: &WindParams, pos: Vec3, t: f32) -> Vec3 {
    p.dir * (p.mean + (p.peak - p.mean).max(0.0) * gust_at(p, pos, t).0)
}

/// Seconds until the next gust starts at `pos` (0 while one blows).
pub fn gust_eta_s(p: &WindParams, pos: Vec3, t: f32) -> f32 {
    let l = p.local(pos, t);
    let i = (l / p.gap_s.max(1.0)).floor() as i64;
    for k in i..i + 2 {
        let (s, len) = p.gust(k);
        if l < s {
            return s - l;
        }
        if l <= s + len {
            return 0.0;
        }
    }
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: WindParams = WindParams { dir: Vec3::X, mean: 8.0, peak: 14.0, gap_s: 24.0, seed: 8 };

    #[test]
    fn continuous_bounded_and_repeatable() {
        let (mut prev, mut top) = (wind_at(&W, Vec3::ZERO, 0.0).x, 0.0f32);
        for i in 1..12_000 {
            let v = wind_at(&W, Vec3::ZERO, i as f32 * 0.02).x;
            assert!((v - prev).abs() < 0.2 && (8.0 - 1e-3..=14.0 + 1e-3).contains(&v), "{prev} -> {v}");
            assert_eq!(v, wind_at(&W, Vec3::ZERO, i as f32 * 0.02).x);
            (prev, top) = (v, top.max(v));
        }
        assert!(top > 13.9, "{top}");
    }

    #[test]
    fn the_front_crosses_the_map_and_is_announced() {
        // 80 m downwind the same gust arrives 10 s later (front = mean = 8 m/s).
        let eta = gust_eta_s(&W, Vec3::ZERO, 0.0);
        assert!(eta > 0.0 && (gust_eta_s(&W, Vec3::X * 80.0, 0.0) - eta - 10.0).abs() < 1e-3);
        let peak = |x: f32| (0..6000).map(|i| i as f32 * 0.01).max_by(|a, b| wind_at(&W, Vec3::X * x, *a).x.total_cmp(&wind_at(&W, Vec3::X * x, *b).x)).unwrap();
        assert!(gust_at(&W, Vec3::ZERO, eta + 0.5).0 > 0.0 && gust_at(&W, Vec3::ZERO, eta - 0.1).0 == 0.0);
        assert!(peak(0.0) > eta);
    }
}
