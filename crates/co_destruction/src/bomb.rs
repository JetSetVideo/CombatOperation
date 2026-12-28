//! The timed charge of M8 (rows E1 and G2, CRITIC section 6.4): one clock, one plug, no choice of wires. Pure.
//!
//! The clock starts when somebody walks onto the floor, never at the start of the mission, and it does not stop while the
//! agent works. Pulling the plug in time ends it; zero ends it the other way. Both ends are final.
use co_core::{Aabb, Vec3};

/// Seconds on the clock (MIL-13, CRITIC-15).
pub const CLOCK_S: f32 = 90.0;
/// Demolition charge in a case: windows and people of the room, not the building.
pub const BLAST_RADIUS: f32 = 9.0;
pub const BLAST_ENERGY: f32 = 4.0e6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BombState {
    /// Nobody has come yet: silent.
    Waiting,
    Running,
    Defused,
    Blown,
}

#[derive(Clone, Debug)]
pub struct Bomb {
    pub pos: Vec3,
    /// Stepping into this box starts the clock.
    pub room: Aabb,
    pub left_s: f32,
    pub total_s: f32,
    pub state: BombState,
}

impl Bomb {
    pub fn new(pos: Vec3, room: Aabb, total_s: f32) -> Self {
        Self { pos, room, left_s: total_s, total_s, state: BombState::Waiting }
    }

    /// Advance; returns the new state in the frame it changes. `plug_out` = the defuse work is finished.
    pub fn step(&mut self, dt: f32, agent: Option<Vec3>, plug_out: bool) -> Option<BombState> {
        let next = match self.state {
            BombState::Waiting | BombState::Running if plug_out => BombState::Defused,
            BombState::Waiting if agent.is_some_and(|p| self.room.contains(p)) => BombState::Running,
            BombState::Running => {
                self.left_s = (self.left_s - dt).max(0.0);
                if self.left_s > 0.0 {
                    return None;
                }
                BombState::Blown
            }
            _ => return None,
        };
        self.state = next;
        Some(next)
    }

    /// The one hand of the dial: turns left to go, 1 at the start, 0 = twelve o'clock = the end.
    pub fn hand_turn(&self) -> f32 {
        self.left_s / self.total_s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bomb() -> Bomb {
        Bomb::new(Vec3::ZERO, Aabb::from_center_half(Vec3::ZERO, Vec3::splat(10.0)), CLOCK_S)
    }
    const IN: Option<Vec3> = Some(Vec3::ONE);
    const OUT: Option<Vec3> = Some(Vec3::new(30.0, 0.0, 0.0));

    #[test]
    fn it_waits_for_the_agent_and_then_never_stops_by_itself() {
        let mut b = bomb();
        for _ in 0..6000 {
            assert_eq!(b.step(0.1, OUT, false), None);
        }
        assert_eq!((b.state, b.left_s), (BombState::Waiting, CLOCK_S), "ten minutes elsewhere cost nothing");
        assert_eq!(b.step(0.1, IN, false), Some(BombState::Running));
        // Leaving the room does not stop it.
        let mut t = 0.0;
        loop {
            t += 0.05;
            match b.step(0.05, OUT, false) {
                None => assert!(t < CLOCK_S + 0.1),
                Some(s) => {
                    assert_eq!(s, BombState::Blown);
                    break;
                }
            }
        }
        assert!((t - CLOCK_S).abs() < 0.15, "{t}");
        assert_eq!(b.step(1.0, IN, true), None, "too late is too late");
    }

    #[test]
    fn standing_beside_it_changes_nothing_and_the_plug_ends_it() {
        let mut b = bomb();
        b.step(0.1, IN, false);
        for _ in 0..100 {
            assert_eq!(b.step(0.1, IN, false), None);
        }
        assert!((b.left_s - 80.0).abs() < 0.01 && b.state == BombState::Running, "10 s beside it: still live, {}", b.left_s);
        assert_eq!(b.step(0.1, IN, true), Some(BombState::Defused));
        let left = b.left_s;
        for _ in 0..2000 {
            assert_eq!(b.step(0.1, IN, false), None);
        }
        assert_eq!((b.state, b.left_s), (BombState::Defused, left));
    }
}
