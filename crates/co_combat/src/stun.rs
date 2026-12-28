//! Stun rules (CRITIC-8, wave 6 ARMS). One state for everyone, two rules, no dice.
//!
//! * Enemy: 2.5 s; again within 10 s of its END = half; a third time = nothing, and immune for 10 s.
//! * Player: 1.2 s at most, then immune for 8 s. A blast that THROWS him starts the same immunity, so one blast costs him
//!   control once.
use serde::{Deserialize, Serialize};

pub const ENEMY_STUN_S: f32 = 2.5;
pub const REPEAT_WINDOW_S: f32 = 10.0;
pub const ENEMY_IMMUNE_S: f32 = 10.0;
pub const PLAYER_STUN_S: f32 = 1.2;
pub const PLAYER_IMMUNE_S: f32 = 8.0;
/// Requests this close together come from one event.
pub const SAME_EVENT_S: f32 = 0.25;
/// Walking speed of a stunned player.
pub const PLAYER_STUN_SPEED: f32 = 0.5;

/// Per-actor memory of the stuns he took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StunMemory {
    count: u8,
    last_end: f32,
    /// When the last accepted stun began: flash and blast of ONE explosion are one stun.
    last_ask: Option<f32>,
    immune_until: f32,
}

impl StunMemory {
    /// Seconds of stun this hit is worth at sim time `now` (0 = refused). `asked` caps it from below and above.
    pub fn ask(&mut self, now: f32, asked: f32, player: bool) -> f32 {
        if now < self.immune_until || asked <= 0.0 {
            return 0.0;
        }
        if self.last_ask.is_some_and(|t| now - t < SAME_EVENT_S) {
            return 0.0;
        }
        self.last_ask = Some(now);
        if player {
            let s = asked.min(PLAYER_STUN_S);
            self.immune_until = now + s + PLAYER_IMMUNE_S;
            return s;
        }
        if self.count > 0 && now - self.last_end > REPEAT_WINDOW_S {
            self.count = 0;
        }
        let s = match self.count {
            0 => asked.min(ENEMY_STUN_S),
            1 => asked.min(ENEMY_STUN_S) * 0.5,
            _ => {
                self.immune_until = now + ENEMY_IMMUNE_S;
                self.count = 0;
                return 0.0;
            }
        };
        self.count += 1;
        self.last_end = now + s;
        s
    }

    /// Something else took his control away for `seconds` (thrown by a blast).
    pub fn lost_control(&mut self, now: f32, seconds: f32) {
        self.immune_until = self.immune_until.max(now + seconds + PLAYER_IMMUNE_S);
    }

    pub fn immune(&self, now: f32) -> bool {
        now < self.immune_until
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_core::Rng;

    /// Stunned intervals produced by hits at `times`, merged the way `ConditionC` merges them (the longer clock wins).
    fn stunned(times: &[f32], player: bool) -> Vec<(f32, f32)> {
        let mut m = StunMemory::default();
        let mut out: Vec<(f32, f32)> = Vec::new();
        for &t in times {
            let s = m.ask(t, 99.0, player);
            if s > 0.0 {
                match out.last_mut() {
                    Some(l) if l.1 >= t => l.1 = l.1.max(t + s),
                    _ => out.push((t, t + s)),
                }
            }
        }
        out
    }

    fn worst(iv: &[(f32, f32)], window: f32) -> f32 {
        iv.iter().map(|&(a, _)| iv.iter().map(|&(x, y)| (y.min(a + window) - x.max(a)).max(0.0)).sum()).fold(0.0, f32::max)
    }

    #[test]
    fn full_half_immune() {
        let mut m = StunMemory::default();
        assert_eq!((m.ask(0.0, 9.0, false), m.ask(4.0, 9.0, false), m.ask(8.0, 9.0, false)), (2.5, 1.25, 0.0));
        assert!(m.immune(17.9) && m.ask(17.9, 9.0, false) == 0.0 && m.ask(18.1, 9.0, false) == 2.5);
        let mut p = StunMemory::default();
        assert_eq!((p.ask(0.0, 9.0, true), p.ask(9.1, 9.0, true), p.ask(9.3, 9.0, true)), (1.2, 0.0, 1.2));
        let mut q = StunMemory::default();
        q.lost_control(0.0, 1.2);
        assert_eq!(q.ask(9.0, 9.0, true), 0.0, "thrown = one loss of control per blast");
    }

    #[test]
    fn one_explosion_is_one_stun() {
        let mut m = StunMemory::default();
        assert_eq!((m.ask(5.0, 9.0, false), m.ask(5.0, 9.0, false), m.ask(5.1, 9.0, false)), (2.5, 0.0, 0.0));
        assert_eq!(m.ask(9.0, 9.0, false), 1.25, "the second blast is the second stun, not the fourth");
    }

    /// CRITIC-8: no sequence of kicks holds one man over 4 s in any 12 s.
    #[test]
    fn no_sequence_of_kicks_locks_a_man() {
        let mut r = Rng::new(8);
        let mut top = 0.0f32;
        for _ in 0..4000 {
            let gap = r.range(0.9, 12.0);
            let mut t = 0.0;
            let times: Vec<f32> = (0..40).map(|_| { t += r.range(0.9, gap.max(0.95)); t }).collect();
            top = top.max(worst(&stunned(&times, false), 12.0));
            assert!(worst(&stunned(&times, true), 9.0) <= 1.2 + 1e-3);
        }
        assert!(top <= 4.0, "{top}");
        assert!(top > 3.0, "the test must reach the limit it checks: {top}");
    }
}
