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

/// A careful shot. The cone of an aimed pistol (about 1.2 deg, 6 cm at 3 m) is wider than a hand (4 cm), so a disarm was a matter of
/// luck, while CRITIC-7 asks for a rule without dice. Whoever rests the reticle on the gun or the hand that holds it, sights up,
/// standing (almost) still, for `CAREFUL_S`, shoots where he looks; the next shot has to be aimed again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Careful {
    rest_s: f32,
    off_s: f32,
}

pub const CAREFUL_S: f32 = 0.35;
/// Cone and wander left: 2 cm at 4 m, a hand's width at 8 m. Farther out it is luck again.
pub const CAREFUL_DEG: f32 = 0.30;
pub const CAREFUL_SWAY: f32 = 0.25;
/// The slowest walk is still careful.
pub const CAREFUL_MS: f32 = 0.7;
/// The gun moves with the man: off it this long does not count, and the round goes to the gun if the reticle is this near to it (m).
/// He starts to walk, the hand swings 5 cm a frame: without this the reticle was closed and the click still went wide.
const OFF_S: f32 = 0.12;
pub const CAREFUL_NEAR_M: f32 = 0.10;

impl Careful {
    /// `on_gun` = the first thing under the reticle is a held gun or the hand on it. True = the next round is careful.
    pub fn step(&mut self, on_gun: bool, ads: f32, speed: f32, dt: f32) -> bool {
        self.off_s = if on_gun { 0.0 } else { self.off_s + dt };
        if ads < 0.95 || speed > CAREFUL_MS || self.off_s > OFF_S {
            self.rest_s = 0.0;
        } else if on_gun {
            self.rest_s += dt;
        }
        self.rest_s >= CAREFUL_S
    }
    pub fn fired(&mut self) {
        self.rest_s = 0.0;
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

    #[test]
    fn care_takes_time_stillness_and_the_sights() {
        let dt = 1.0 / 60.0;
        let wait = |on: bool, ads: f32, speed: f32| {
            let mut c = Careful::default();
            (0..60).position(|_| c.step(on, ads, speed, dt)).map(|k| (k + 1) as f32 * dt)
        };
        assert!(wait(true, 1.0, 0.0).is_some_and(|t| (t - CAREFUL_S).abs() < 0.03));
        assert_eq!((wait(true, 0.6, 0.0), wait(true, 1.0, 2.0), wait(false, 1.0, 0.0)), (None, None, None));
        // He sways: off the gun for five frames is nothing, for ten it starts again. A shot starts it again too.
        let mut c = Careful::default();
        (0..30).for_each(|_| { c.step(true, 1.0, 0.0, dt); });
        (0..5).for_each(|_| assert!(c.step(false, 1.0, 0.0, dt), "a closed reticle stays closed for a moment"));
        assert!(c.step(true, 1.0, 0.0, dt));
        (0..10).for_each(|_| { c.step(false, 1.0, 0.0, dt); });
        assert!(!c.step(true, 1.0, 0.0, dt));
        (0..30).for_each(|_| { c.step(true, 1.0, 0.0, dt); });
        c.fired();
        assert!(!c.step(true, 1.0, 0.0, dt));
    }
}
