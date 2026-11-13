//! MOTION3 (wave 2): per-shot body recoil scaled by caliber, the "shoulder it when firing"
//! blend, and the weight-shifted idle (contrapposto, breathing, look-around).
//!
//! Recoil: a critically damped spring (exact solution, stable at any dt) kicked by the shot's
//! momentum p = projectile mass x muzzle velocity x pellets (N s). Peak amplitude a = p / 4 N s
//! (9 mm 0.74, 5.56 0.94, .357 1.12, 7.62x51 2.0, 12 ga 3.15, .50 capped 4.0) reached 1/w = 33 ms
//! after the shot, ~80 % recovered at 130 ms. Pose effect per unit amplitude (locomotion.rs):
//! chest rocks back `ROCK` rad, hands/shoulder pushed back `BACK` m along the bore, muzzle rises
//! `RISE_HANDGUN` / `RISE_LONG` rad.
use co_core::Caliber;

pub const RECOIL_OMEGA: f32 = 30.0;
/// Momentum (N s) that gives amplitude 1.
pub const RECOIL_REF: f32 = 4.0;
pub const ROCK: f32 = 0.06;
pub const BACK: f32 = 0.035;
pub const RISE_HANDGUN: f32 = 0.09;
pub const RISE_LONG: f32 = 0.05;
/// Seconds after the last shot during which the weapon stays shouldered / at the eye line.
/// MOTION4 (G2, J20 "low ready only when not engaging"): 0.8 -> 2.5 s so a frame BETWEEN two aimed
/// shots (harness `engage` fires every ~0.5-1.5 s) shows the shouldered rifle / isosceles pistol.
pub const SHOULDER_HOLD: f32 = 2.5;

/// Recoil momentum of one shot, N s.
pub fn shot_momentum(c: Caliber) -> f32 {
    let p = c.props();
    p.mass * p.muzzle_velocity * p.pellets.max(1) as f32
}

/// Exact critically damped step: x'' = -w^2 x - 2 w x'.
pub fn crit_step(x: &mut f32, v: &mut f32, w: f32, dt: f32) {
    let e = (-w * dt).exp();
    let c = *v + w * *x;
    let nx = (*x + c * dt) * e;
    let nv = (*v - w * c * dt) * e;
    *x = nx;
    *v = nv;
}

/// Initial velocity that makes a critically damped spring at rest peak at `amp`.
pub fn crit_kick(amp: f32, w: f32) -> f32 {
    amp * w * std::f32::consts::E
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Recoil {
    /// Amplitude (dimensionless, 1 = a 4 N s shot) and its rate.
    pub x: f32,
    pub v: f32,
    /// Amplitude of the last kick (telemetry).
    pub last: f32,
}

impl Recoil {
    pub fn kick(&mut self, momentum: f32) {
        let a = (momentum / RECOIL_REF).clamp(0.05, 4.0);
        self.v += crit_kick(a, RECOIL_OMEGA);
        self.last = a;
    }

    pub fn step(&mut self, dt: f32) {
        crit_step(&mut self.x, &mut self.v, RECOIL_OMEGA, dt);
        self.x = self.x.clamp(-1.0, 5.0);
    }
}

/// Weight-shifted idle at time `t` for an actor with `seed` in [0, 1):
/// (weight side -1 left .. +1 right, held as plateaus with ~1 s transitions,
///  breath -1..1 at ~0.25 Hz, look-around yaw in radians).
pub fn idle_shift(t: f32, seed: f32) -> (f32, f32, f32) {
    use std::f32::consts::TAU;
    let fr = |x: f32| x - x.floor();
    let period = 6.5 + 2.5 * fr(seed * 7.31);
    let u = fr(t / period + seed);
    let side = ((u * TAU).sin() * 2.4).clamp(-1.0, 1.0);
    let breath = (t * TAU / (3.8 + 0.6 * fr(seed * 3.17)) + seed * 11.0).sin();
    let look = 0.16 * (t * TAU / (8.7 + 2.0 * fr(seed * 5.3)) + seed * 6.1).sin() * (t * TAU / 13.1 + seed * 2.0).sin().max(0.0);
    (side, breath, look)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crit_spring_peaks_at_one_over_w() {
        let (mut x, mut v) = (0.0f32, crit_kick(1.0, RECOIL_OMEGA));
        let mut peak = (0.0f32, 0.0f32);
        let mut t = 0.0;
        for _ in 0..600 {
            crit_step(&mut x, &mut v, RECOIL_OMEGA, 0.001);
            t += 0.001;
            if x > peak.0 {
                peak = (x, t);
            }
        }
        assert!((peak.0 - 1.0).abs() < 0.01, "peak {}", peak.0);
        assert!((peak.1 - 1.0 / RECOIL_OMEGA).abs() < 0.003, "t {}", peak.1);
        // Large dt stays stable (exact solution).
        let (mut x, mut v) = (0.0f32, crit_kick(1.0, RECOIL_OMEGA));
        for _ in 0..20 {
            crit_step(&mut x, &mut v, RECOIL_OMEGA, 0.05);
            assert!(x.is_finite() && x < 1.01);
        }
    }

    #[test]
    fn momentum_orders_357_over_556_over_9mm() {
        let (m357, m556, m9) = (shot_momentum(Caliber::Magnum357), shot_momentum(Caliber::Nato556), shot_momentum(Caliber::Para9));
        assert!(m357 > m556 && m556 > m9, "{m357} {m556} {m9}");
        assert!(shot_momentum(Caliber::Bmg50) > shot_momentum(Caliber::Nato762));
    }

    #[test]
    fn idle_shifts_weight_both_ways() {
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        let mut t = 0.0;
        while t < 20.0 {
            let (s, b, l) = idle_shift(t, 0.37);
            lo = lo.min(s);
            hi = hi.max(s);
            assert!(b.abs() <= 1.0 && l.abs() <= 0.17);
            t += 0.05;
        }
        assert!(lo <= -0.99 && hi >= 0.99);
    }
}
