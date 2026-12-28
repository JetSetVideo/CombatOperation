//! The threat budget (CRITIC-14): however many guards see the agent, at most two of them fire to hit and one of them goes
//! round. The others suppress and hold. One man runs for the alarm (the ticket lives in the client).
use co_core::Vec3;

pub const SHOOTERS_MAX: usize = 2;
pub const FLANKERS_MAX: usize = 1;
/// A shooter who loses sight keeps his place this long (a pillar between the two is not a handover).
pub const TOKEN_GRACE_S: f32 = 1.0;
/// How far behind the agent the flanker waits.
pub const FLANK_M: f32 = 9.0;

#[derive(Clone, Copy, Debug)]
pub struct Cand {
    pub id: u32,
    pub distance: f32,
    /// May leave his post to go round (no sniper, no gunner, no alarm runner).
    pub mobile: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Budget {
    /// (id, seconds since he was last a candidate)
    shooters: Vec<(u32, f32)>,
    pub flanker: Option<u32>,
}

impl Budget {
    /// One frame. `cands` = armed men in Combat who see the agent; `fighting(id)` = still alive and in Combat.
    pub fn step(&mut self, cands: &[Cand], fighting: impl Fn(u32) -> bool, dt: f32) {
        for s in &mut self.shooters {
            s.1 = if cands.iter().any(|c| c.id == s.0) { 0.0 } else { s.1 + dt };
        }
        self.shooters.retain(|s| s.1 <= TOKEN_GRACE_S && fighting(s.0));
        while self.shooters.len() < SHOOTERS_MAX {
            // The man who went round fires only when nobody else has the agent in sight.
            let round = |c: &&Cand| self.flanker == Some(c.id);
            let free = cands.iter().filter(|c| !self.may_hit(c.id));
            let Some(c) = free.min_by(|a, b| round(a).cmp(&round(b)).then(a.distance.total_cmp(&b.distance))) else { break };
            let id = c.id;
            if self.flanker == Some(id) {
                self.flanker = None;
            }
            self.shooters.push((id, 0.0));
        }
        if self.flanker.is_some_and(|f| !fighting(f)) {
            self.flanker = None;
        }
        if self.flanker.is_none() && self.shooters.len() == SHOOTERS_MAX {
            self.flanker = cands.iter().filter(|c| c.mobile && !self.may_hit(c.id)).max_by(|a, b| a.distance.total_cmp(&b.distance)).map(|c| c.id);
        }
    }

    /// This man's rounds may hit.
    pub fn may_hit(&self, id: u32) -> bool {
        self.shooters.iter().any(|s| s.0 == id)
    }

    pub fn shooters(&self) -> usize {
        self.shooters.len()
    }
}

/// Where the agent will leave by: on the far side of him, seen from the men who fire.
pub fn exit_point(agent: Vec3, shooters: &[Vec3]) -> Vec3 {
    if shooters.is_empty() {
        return agent;
    }
    let mid = shooters.iter().sum::<Vec3>() / shooters.len() as f32;
    agent + (agent - mid).with_y(0.0).normalize_or_zero() * FLANK_M
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_men_may_hit_one_goes_round_the_rest_suppress() {
        let mut b = Budget::default();
        let c: Vec<Cand> = (0..8).map(|i| Cand { id: i, distance: 20.0 - i as f32, mobile: i != 0 }).collect();
        for _ in 0..100 {
            b.step(&c, |_| true, 0.016);
            assert_eq!((0..8).filter(|i| b.may_hit(*i)).count(), SHOOTERS_MAX);
        }
        assert!(b.may_hit(7) && b.may_hit(6), "the nearest two");
        assert_eq!(b.flanker, Some(1), "the farthest who may leave his post");
    }

    #[test]
    fn a_place_is_kept_through_a_short_loss_and_passed_on_after_a_death() {
        let mut b = Budget::default();
        let c = |ids: &[u32]| ids.iter().map(|&id| Cand { id, distance: id as f32, mobile: false }).collect::<Vec<_>>();
        b.step(&c(&[1, 2, 3]), |_| true, 0.1);
        for _ in 0..5 {
            b.step(&c(&[2, 3]), |_| true, 0.1);
        }
        assert!(b.may_hit(1) && !b.may_hit(3), "0.5 s behind a pillar");
        b.step(&c(&[2, 3]), |id| id != 1, 0.1);
        assert!(!b.may_hit(1) && b.may_hit(3));
    }

    #[test]
    fn the_exit_is_behind_the_agent() {
        let e = exit_point(Vec3::ZERO, &[Vec3::new(-3.0, 0.0, -10.0), Vec3::new(3.0, 0.0, -10.0)]);
        assert!((e - Vec3::new(0.0, 0.0, FLANK_M)).length() < 1e-4, "{e}");
    }
}
