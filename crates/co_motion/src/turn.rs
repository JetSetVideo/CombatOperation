//! MOTION7 (wave 6, ANIM-1): who turns, how far and how fast. Pure helpers shared by the player controller
//! (`player.rs`), the pose (`locomotion.rs`) and BRAIN's `bots.rs` (two yaws per bot).
//!
//! Yaw + = left (radians). "Girdle" = the chest line without the shoulder-blade glide.
use crate::locomotion::ang_diff;
use co_core::Rank;

/// Hard limit of the girdle against the pelvis: 35 deg of spine + 5 of shoulder blade.
pub const GIRDLE_MAX_DEG: f32 = 40.0;
/// Hard limit of the skull against the girdle (= `co_body::face::HEAD_YAW_MAX`, 1.1 rad).
pub const SKULL_MAX_DEG: f32 = 63.0;
/// Share of the girdle yaw carried by SpineLower, SpineMid, Chest, Neck (the lumbar spine has about 5 deg in all).
pub const TWIST_SHARE: [f32; 4] = [0.12, 0.35, 0.75, 1.0];
/// Yaw of the chest against the aim with a long gun in both hands (support shoulder forward).
pub const BLADE_LONG: f32 = -0.55;
/// Peak turn rates, deg/s: eyes + skull, the player's girdle, the player's girdle while he aims or fires.
pub const GAZE_DEG_S: f32 = 400.0;
pub const GIRDLE_DEG_S: f32 = 250.0;
pub const AIMING_DEG_S: f32 = 1200.0;
/// A bot fires only with the muzzle this close to the target.
pub const FIRE_CONE_DEG: f32 = 5.0;

/// Muzzle rate of a bot by rank, deg/s (STEALTH `CHAL_TRACK_DEG_S`).
pub fn muzzle_deg_s(rank: Rank) -> f32 {
    match rank {
        Rank::Recruit => 90.0,
        Rank::Regular => 140.0,
        Rank::Elite => 200.0,
    }
}

/// Move `cur` toward `target` the short way round, never faster than `deg_s` and never past the target.
pub fn track(cur: f32, target: f32, deg_s: f32, dt: f32) -> f32 {
    let max = deg_s.max(0.0).to_radians() * dt.max(0.0);
    cur + ang_diff(target, cur).clamp(-max, max)
}

/// The two yaws of a bot. `gaze` feeds the senses, `muzzle` feeds `AimState.yaw` and the shots.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TwoYaws {
    pub gaze: f32,
    pub muzzle: f32,
}

impl TwoYaws {
    pub fn at(yaw: f32) -> Self {
        Self { gaze: yaw, muzzle: yaw }
    }

    /// One frame toward `gaze_to` (what he looks at) and `muzzle_to` (what the gun follows). The skull waits at its limit
    /// against the girdle, which is the muzzle here.
    pub fn step(&mut self, gaze_to: f32, muzzle_to: f32, rank: Rank, dt: f32) {
        self.muzzle = track(self.muzzle, muzzle_to, muzzle_deg_s(rank), dt);
        let lim = SKULL_MAX_DEG.to_radians();
        let to = self.muzzle + ang_diff(gaze_to, self.muzzle).clamp(-lim, lim);
        self.gaze = track(self.gaze, to, GAZE_DEG_S, dt);
    }

    pub fn may_fire(&self, target: f32) -> bool {
        ang_diff(target, self.muzzle).abs() <= FIRE_CONE_DEG.to_radians()
    }
}

/// Pelvis yaw (world) for somebody who travels toward `travel` and keeps a gun on `aim`: the hips follow the travel only as
/// far as the girdle limit allows, `blade` being the chest yaw against the aim. Walking backward the hips stay on the aim
/// (blended between 100 and 120 deg, so a stick near that angle does not flicker).
pub fn hip_yaw(travel: f32, aim: f32, blade: f32) -> f32 {
    let m = ang_diff(travel, aim);
    let back = ((m.abs().to_degrees() - 100.0) / 20.0).clamp(0.0, 1.0);
    let lim = GIRDLE_MAX_DEG.to_radians();
    aim + (m * (1.0 - back)).clamp(blade - lim, blade + lim)
}

/// Where the player's body wants to face (world yaw). `blade` = Some for a weapon in both hands, None for empty hands or a
/// weapon on the sling: then the whole body turns into the travel. `on_aim`: aiming, firing, standing or prone.
pub fn body_yaw(travel: f32, aim: f32, blade: Option<f32>, sprint: bool, on_aim: bool) -> f32 {
    match blade {
        _ if on_aim => aim,
        Some(b) if !sprint => hip_yaw(travel, aim, b),
        _ => travel,
    }
}

/// Girdle yaw against the pelvis for a chest that wants to stand at `want`, and the part it cannot reach.
pub fn girdle(want: f32) -> (f32, f32) {
    let lim = GIRDLE_MAX_DEG.to_radians();
    let t = want.clamp(-lim, lim);
    (t, want - t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{PI, TAU};

    #[test]
    fn hips_keep_the_girdle_inside_its_limit_in_every_direction() {
        for blade in [BLADE_LONG, 0.0] {
            for i in 0..360 {
                let travel = (i as f32).to_radians();
                for aim in [0.0f32, 2.9, -3.0] {
                    let p = hip_yaw(travel, aim, blade);
                    let t = (ang_diff(aim, p) + blade).to_degrees();
                    assert!(t.abs() <= GIRDLE_MAX_DEG + 0.01, "travel {i} blade {blade}: girdle {t}");
                }
            }
        }
        let d = |m: f32, b: f32| hip_yaw(m.to_radians(), 0.0, b).to_degrees();
        assert!((d(90.0, BLADE_LONG) - 8.5).abs() < 0.1, "rifle, strafe left: a true side step ({})", d(90.0, BLADE_LONG));
        assert!((d(-90.0, BLADE_LONG) + 71.5).abs() < 0.1, "rifle, strafe right: looks over the gun");
        assert!((d(90.0, 0.0) - 40.0).abs() < 0.01 && (d(-90.0, 0.0) + 40.0).abs() < 0.01 && d(180.0, 0.0).abs() < 1e-3);
    }

    #[test]
    fn track_is_rate_limited_and_takes_the_short_way() {
        let (mut y, dt) = (3.0f32, 1.0 / 60.0);
        let mut n = 0;
        while ang_diff(-3.0, y).abs() > 1e-4 {
            let next = track(y, -3.0, 90.0, dt);
            assert!(ang_diff(next, y).abs().to_degrees() <= 1.5 + 1e-3);
            y = next;
            n += 1;
            assert!(n < 60, "goes through PI, not back through 0");
        }
        assert_eq!(n, ((TAU - 6.0).to_degrees() / 1.5).ceil() as i32);
    }

    #[test]
    fn eyes_lead_the_muzzle_and_wait_at_the_neck_limit() {
        for (rank, rate) in [(Rank::Recruit, 90.0f32), (Rank::Regular, 140.0), (Rank::Elite, 200.0)] {
            let mut b = TwoYaws::at(0.0);
            let (target, dt) = (170f32.to_radians(), 1.0 / 60.0);
            let (mut t, mut seen, mut fire) = (0.0f32, None, None);
            while fire.is_none() {
                let was = b;
                b.step(target, target, rank, dt);
                t += dt;
                assert!((b.gaze - was.gaze).abs() <= GAZE_DEG_S.to_radians() * dt + 1e-5);
                assert!((b.muzzle - was.muzzle).abs() <= rate.to_radians() * dt + 1e-5);
                assert!((b.gaze - b.muzzle).abs().to_degrees() <= SKULL_MAX_DEG + 0.01);
                if seen.is_none() && (target - b.gaze).abs() < 0.02 {
                    seen = Some(t);
                }
                if b.may_fire(target) {
                    fire = Some(t);
                }
            }
            assert!(seen.unwrap() < fire.unwrap(), "{rank:?}");
            assert!((fire.unwrap() - 165.0 / rate).abs() < 0.03, "{rank:?}: {fire:?}");
        }
        assert!(!TwoYaws::at(0.0).may_fire(PI));
    }
}
