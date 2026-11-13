//! Server-side lag compensation + hit validation.
//!
//! The server never trusts a client's hit claim: it re-traces every shot itself
//! from the shooter's SERVER eye position along the client's aim, against
//! (1) the world solids at the current state (walls block) and (2) the hit boxes
//! recorded `rewind` seconds ago in `co_ballistics::HitboxHistory`. The client
//! reports the server time it was drawing remote actors at (`InputCmd::view_ms`);
//! the server accepts that claim only when it agrees within `CLAIM_TOLERANCE` with
//! its own estimate from the MEASURED round trip (`rtt + interp_delay`: the
//! client clock lags by the down-link latency, the command by the up-link one),
//! otherwise it uses the estimate. Either way the rewind is capped at 200 ms, so a
//! client faking an old view time or holding acks back cannot shoot further into
//! the past.
use co_ballistics::HitboxHistory;
use co_core::{Aabb, BodyPart, Capsule, EntityId, Ray, Vec3};
use std::collections::VecDeque;

pub const MAX_REWIND: f64 = 0.2;
/// Remote actors are drawn this far in the past (entity interpolation buffer).
pub const INTERP_DELAY: f64 = 0.1;
pub const SHOT_RANGE: f32 = 400.0;

pub const CLAIM_TOLERANCE: f64 = 0.1;

/// Rewind (s) for a shot: `claimed` = server now - client view time, if any.
pub fn rewind_for(rtt_s: f64, claimed: Option<f64>) -> f64 {
    let est = rtt_s.max(0.0) + INTERP_DELAY;
    let r = match claimed {
        Some(c) if c.is_finite() && (c - est).abs() <= CLAIM_TOLERANCE => c,
        _ => est,
    };
    r.clamp(0.0, MAX_REWIND)
}

/// Ring of (history tick, server time) so a rewind in seconds maps to a tick even
/// when the frame rate varies (the game records one history frame per frame).
#[derive(Clone, Debug, Default)]
pub struct TickClock {
    ring: VecDeque<(u32, f64)>,
}

impl TickClock {
    pub fn record(&mut self, tick: u32, time: f64) {
        self.ring.push_back((tick, time));
        while self.ring.len() > 256 {
            self.ring.pop_front();
        }
    }
    /// Newest tick recorded at or before `time` (oldest known if older than all).
    pub fn tick_at(&self, time: f64) -> Option<u32> {
        let mut best = self.ring.front().map(|r| r.0);
        for &(t, at) in &self.ring {
            if at <= time + 1e-9 {
                best = Some(t);
            } else {
                break;
            }
        }
        best
    }
    pub fn latest(&self) -> Option<(u32, f64)> {
        self.ring.back().copied()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShotVerdict {
    Hit { victim: EntityId, part: BodyPart, dist: f32, point: Vec3 },
    /// A solid was closer than any body.
    Wall { dist: f32 },
    Miss,
}

/// First solid along the ray (slab test on every box).
pub fn first_solid(solids: &[Aabb], ray: &Ray, max_t: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for b in solids {
        if let Some(h) = b.ray(ray, max_t) {
            if h.t_enter >= 0.0 && best.is_none_or(|t| h.t_enter < t) {
                best = Some(h.t_enter);
            }
        }
    }
    best
}

/// Re-traces a shot at history tick `tick`. Walls (current solids) stop it.
pub fn validate_shot(history: &HitboxHistory, tick: u32, origin: Vec3, dir: Vec3, solids: &[Aabb], shooter: EntityId) -> ShotVerdict {
    let dir = dir.normalize_or_zero();
    if dir == Vec3::ZERO || !origin.is_finite() {
        return ShotVerdict::Miss;
    }
    let ray = Ray::new(origin, dir);
    let wall = first_solid(solids, &ray, SHOT_RANGE);
    let bodies = history.trace_at(tick, &ray, SHOT_RANGE, shooter);
    let body = bodies.iter().filter(|b| b.hit.t_enter >= 0.0).min_by(|a, b| a.hit.t_enter.partial_cmp(&b.hit.t_enter).unwrap_or(std::cmp::Ordering::Equal));
    match (body, wall) {
        (Some(b), Some(w)) if w < b.hit.t_enter => ShotVerdict::Wall { dist: w },
        (Some(b), _) => ShotVerdict::Hit { victim: b.actor, part: b.part, dist: b.hit.t_enter, point: origin + dir * b.hit.t_enter },
        (None, Some(w)) => ShotVerdict::Wall { dist: w },
        (None, None) => ShotVerdict::Miss,
    }
}

/// Simple 6-capsule body for tests and for headless servers (no rig): feet at `pos`.
pub fn simple_hitboxes(pos: Vec3) -> Vec<(BodyPart, Capsule)> {
    let p = |x: f32, y: f32| pos + Vec3::new(x, y, 0.0);
    vec![
        (BodyPart::Head, Capsule::new(p(0.0, 1.62), p(0.0, 1.72), 0.11)),
        (BodyPart::Chest, Capsule::new(p(-0.12, 1.32), p(0.12, 1.32), 0.17)),
        (BodyPart::LowerBack, Capsule::new(p(-0.1, 1.05), p(0.1, 1.05), 0.16)),
        (BodyPart::UpperLegFrontL, Capsule::new(p(-0.1, 0.9), p(-0.1, 0.5), 0.08)),
        (BodyPart::UpperLegFrontR, Capsule::new(p(0.1, 0.9), p(0.1, 0.5), 0.08)),
        (BodyPart::FootL, Capsule::new(p(-0.1, 0.45), p(-0.1, 0.05), 0.07)),
    ]
}

/// Damage a validated NET hit deals (no armour model on this path).
pub fn hit_damage(part: BodyPart) -> f32 {
    34.0 * part.damage_multiplier()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewind_capped() {
        assert!((rewind_for(0.05, None) - 0.15).abs() < 1e-9);
        assert!((rewind_for(0.05, Some(0.17)) - 0.17).abs() < 1e-9, "consistent claim used");
        assert!((rewind_for(0.05, Some(1.0)) - 0.15).abs() < 1e-9, "wild claim ignored");
        assert_eq!(rewind_for(5.0, Some(5.0)), MAX_REWIND);
    }

    #[test]
    fn rewinds_to_where_the_target_was() {
        // target strafes +X at 5 m/s, history at 60 Hz
        let mut h = HitboxHistory::new(64);
        let mut clock = TickClock::default();
        for tick in 0..60u32 {
            let t = tick as f64 / 60.0;
            h.begin(tick).push_actor(EntityId(7), &simple_hitboxes(Vec3::new(5.0 * t as f32, 0.0, -20.0)), None, None);
            clock.record(tick, t);
        }
        let now = 59.0 / 60.0;
        // the shooter saw the target 150 ms ago at x = 5 * (now - 0.15)
        let seen_x = 5.0 * (now - 0.15) as f32;
        let origin = Vec3::new(seen_x, 1.32, 0.0);
        let dir = Vec3::new(0.0, 0.0, -1.0);
        let tick = clock.tick_at(now - rewind_for(0.05, None)).unwrap();
        assert!(matches!(validate_shot(&h, tick, origin, dir, &[], EntityId(1)), ShotVerdict::Hit { victim: EntityId(7), .. }));
        // without rewind the same shot misses (target moved 0.75 m)
        assert_eq!(validate_shot(&h, 59, origin, dir, &[], EntityId(1)), ShotVerdict::Miss);
    }

    #[test]
    fn walls_block() {
        let mut h = HitboxHistory::new(4);
        h.begin(0).push_actor(EntityId(7), &simple_hitboxes(Vec3::new(0.0, 0.0, -20.0)), None, None);
        let wall = Aabb::new(Vec3::new(-2.0, 0.0, -11.0), Vec3::new(2.0, 3.0, -10.0));
        let v = validate_shot(&h, 0, Vec3::new(0.0, 1.32, 0.0), -Vec3::Z, &[wall], EntityId(1));
        assert_eq!(v, ShotVerdict::Wall { dist: 10.0 });
    }
}
