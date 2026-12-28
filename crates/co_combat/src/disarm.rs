//! Shooting the gun out of a hand (CRITIC-7, wave 6 ARMS row E3). Deterministic, no dice.
//!
//! * Pistol round on the gun or the gun hand: a one-handed gun drops at once; a long gun needs a second hit within 2 s.
//! * Rifle, shotgun or .357: any gun drops, and it is BROKEN.
//! * The same man can be disarmed once. The player never (the caller asks only for bots).
use co_core::Caliber;

pub const SECOND_HIT_S: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisarmMemory {
    done: bool,
    first: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing special: the round does what rounds do.
    None,
    /// First pistol hit on a long gun: it is jolted, he keeps it.
    Jolt,
    Drop {
        broken: bool,
    },
}

/// Does this round break a gun?
pub fn breaks(c: Caliber) -> bool {
    !matches!(c, Caliber::Lr22 | Caliber::Acp32 | Caliber::Para9 | Caliber::Acp45)
}

impl DisarmMemory {
    pub fn hit(&mut self, now: f32, c: Caliber, long_gun: bool) -> Outcome {
        if self.done {
            return Outcome::None;
        }
        let second = self.first.is_some_and(|t| now - t <= SECOND_HIT_S);
        if breaks(c) || !long_gun || second {
            self.done = true;
            return Outcome::Drop { broken: breaks(c) };
        }
        self.first = Some(now);
        Outcome::Jolt
    }
    pub fn done(&self) -> bool {
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn critic_7_table() {
        use Outcome::*;
        let m = DisarmMemory::default;
        assert_eq!(m().hit(1.0, Caliber::Para9, false), Drop { broken: false });
        assert_eq!(m().hit(1.0, Caliber::Magnum357, false), Drop { broken: true });
        assert_eq!(m().hit(1.0, Caliber::Nato556, true), Drop { broken: true });
        let mut a = m();
        assert_eq!((a.hit(1.0, Caliber::Para9, true), a.hit(2.9, Caliber::Para9, true)), (Jolt, Drop { broken: false }));
        assert_eq!(a.hit(3.0, Caliber::Nato556, true), None, "once per man");
        let mut b = m();
        assert_eq!((b.hit(1.0, Caliber::Lr22, true), b.hit(3.1, Caliber::Lr22, true)), (Jolt, Jolt), "too late");
        assert_eq!(b.hit(4.0, Caliber::Lr22, true), Drop { broken: false }, "the late hit counts as a first");
    }
}
