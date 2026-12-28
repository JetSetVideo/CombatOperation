//! MOTION7 (wave 6, D2): the guard raises his weapon and holds it on you. The driver (BRAIN) only ramps `AimState.ads` from 0
//! to 1 over the rank's raise time and keeps it at 1 for the hold; this module turns that number into the beats of the manual:
//! first half port arms (long gun: bore 45 deg up across the chest, support hand at chin height; pistol: muzzle 60 deg up
//! beside the right shoulder), second half the bore swings down onto the chest while the head is already still. An Elite skips
//! port arms. A Recruit's muzzle trembles in the hold.
use co_core::Rank;
use glam::Vec3;

/// Raise time by rank, s (STEALTH `CHAL_RAISE_S`).
pub fn raise_s(rank: Rank) -> f32 {
    match rank {
        Rank::Recruit => 0.60,
        Rank::Regular => 0.45,
        Rank::Elite => 0.30,
    }
}
/// Weapon back down after the hold.
pub const LOWER_S: f32 = 0.40;

/// `AimState.ads` one frame later: up over the rank's raise time, down over [`LOWER_S`]. For BRAIN.
pub fn ramp(ads: f32, up: bool, rank: Rank, dt: f32) -> f32 {
    if up {
        (ads + dt / raise_s(rank)).min(1.0)
    } else {
        (ads - dt / LOWER_S).max(0.0)
    }
}

/// Lead (left) foot ahead of the other, m (x scale), and extra trunk lean, rad.
pub const FRONT_FOOT: f32 = 0.35;
pub const TRUNK: f32 = 0.175;
/// Bore at port arms: long gun (forward, up, left) at 45 deg, pistol 60 deg up.
pub const PORT_LONG: [f32; 3] = [0.5, std::f32::consts::FRAC_1_SQRT_2, 0.5];
pub const PORT_PISTOL_PITCH: f32 = std::f32::consts::FRAC_PI_3;
/// Recruit's tremor: amplitude (rad) and frequency (Hz).
pub const TREMOR: f32 = 0.026;
pub const TREMOR_HZ: f32 = 6.0;
/// Fastest change of the two blends, 1/s (an interrupted raise does not pop).
const RATE: f32 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Raise {
    pub last: f32,
    pub rising: bool,
    pub t: f32,
    /// 0..1: bore on the target.
    pub aim: f32,
    /// 0..1: port arms.
    pub port: f32,
    /// 0..1: head down on the stock, ahead of the gun.
    pub weld: f32,
    /// 0..1: front foot, trunk.
    pub stance: f32,
    /// Muzzle tremor (yaw, pitch), rad.
    pub tremor: [f32; 2],
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Raise {
    pub fn step(&mut self, ads: f32, rank: Rank, dt: f32) {
        let ads = ads.clamp(0.0, 1.0);
        if ads > self.last + 1e-5 {
            self.rising = true;
        } else if ads < self.last - 1e-5 {
            self.rising = false;
        }
        self.last = ads;
        self.t += dt;
        let two_beats = self.rising && rank != Rank::Elite;
        let (aim, port) = if two_beats {
            let a = smooth((ads - 0.5) / 0.5);
            (a, smooth(ads / 0.42) * (1.0 - a))
        } else {
            (smooth(ads), 0.0)
        };
        let max = RATE * dt;
        self.aim += (aim - self.aim).clamp(-max, max);
        self.port += (port - self.port).clamp(-max, max);
        let weld = if self.rising { smooth(ads / 0.5) } else { smooth(ads) };
        self.weld += (weld - self.weld).clamp(-max, max);
        self.stance = smooth(ads);
        let w = if rank == Rank::Recruit { TREMOR * smooth((self.aim - 0.8) / 0.2) } else { 0.0 };
        let ph = self.t * std::f32::consts::TAU * TREMOR_HZ;
        self.tremor = [w * ph.sin(), 0.6 * w * (ph * 0.83 + 1.0).sin()];
    }
}

/// Bore direction at port arms in a frame (right, up, forward).
pub fn port_dir(handgun: bool, right: Vec3, up: Vec3, fwd: Vec3) -> Vec3 {
    if handgun {
        (fwd * PORT_PISTOL_PITCH.cos() + up * PORT_PISTOL_PITCH.sin()).normalize_or(up)
    } else {
        (fwd * PORT_LONG[0] + up * PORT_LONG[1] - right * PORT_LONG[2]).normalize_or(up)
    }
}
