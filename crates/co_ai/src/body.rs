//! E6, bodies: a man on the floor is a clue. A guard notices him, walks to him, kneels and checks, and only then knows
//! whether he is dead or asleep. The player's window is the walk plus the check.
use co_core::Vec3;

pub const BODY_NOTICE_SCORE: f32 = 0.05;
pub const BODY_NOTICE_S: f32 = 0.5;
pub const BODY_APPROACH_V: f32 = 2.2;
pub const BODY_CHECK_M: f32 = 1.2;
pub const BODY_CHECK_S: f32 = 2.0;
pub const WAKE_SHAKE_S: f32 = 3.0;
pub const WAKE_GROGGY_S: f32 = 3.0;

/// One guard looking after one body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    pub id: u32,
    pub pos: Vec3,
    /// Seconds on his knees.
    pub t: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Walk,
    Kneel,
    /// Dead: he shouts, everybody in earshot is Alerted.
    Dead,
    /// Two fingers on the neck: he breathes. Shaking him now.
    Shake,
    Woken,
}

impl Check {
    pub fn new(id: u32, pos: Vec3) -> Self {
        Check { id, pos, t: 0.0 }
    }

    pub fn step(&mut self, me: Vec3, asleep: bool, dt: f32) -> Step {
        if me.distance(self.pos) > BODY_CHECK_M && self.t == 0.0 {
            return Step::Walk;
        }
        self.t += dt;
        match (self.t >= BODY_CHECK_S, asleep) {
            (false, _) => Step::Kneel,
            (true, false) => Step::Dead,
            (true, true) if self.t < BODY_CHECK_S + WAKE_SHAKE_S => Step::Shake,
            (true, true) => Step::Woken,
        }
    }
}

/// Half-seen bodies: seconds each one has been in sight without a break.
#[derive(Clone, Debug, Default)]
pub struct Noticing(Vec<(u32, f32)>);

impl Noticing {
    /// True on the frame he realises what lies there.
    pub fn see(&mut self, id: u32, score: f32, dt: f32) -> bool {
        let k = self.0.iter().position(|n| n.0 == id);
        if score <= BODY_NOTICE_SCORE {
            if let Some(k) = k {
                self.0.swap_remove(k);
            }
            return false;
        }
        let k = k.unwrap_or_else(|| {
            self.0.push((id, 0.0));
            self.0.len() - 1
        });
        self.0[k].1 += dt;
        if self.0[k].1 < BODY_NOTICE_S {
            return false;
        }
        self.0.swap_remove(k);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn body_notice_needs_time() {
        let mut n = Noticing::default();
        let mut t = 0.0;
        while !n.see(7, 0.2, DT) {
            t += DT;
        }
        assert!((t - BODY_NOTICE_S).abs() < 0.03, "{t}");
        // A glimpse of 0.4 s, a look away, another glimpse: nothing.
        for _ in 0..3 {
            assert!((0..24).all(|_| !n.see(8, 0.2, DT)) && !n.see(8, 0.0, DT));
        }
    }

    fn run(asleep: bool) -> (f32, Vec<Step>) {
        let mut c = Check::new(7, Vec3::ZERO);
        let (mut me, mut t, mut seen) = (Vec3::new(5.0, 0.0, 0.0), 0.0, vec![]);
        loop {
            let s = c.step(me, asleep, DT);
            if seen.last() != Some(&s) {
                seen.push(s);
            }
            match s {
                Step::Walk => me.x -= BODY_APPROACH_V * DT,
                Step::Dead | Step::Woken => return (t, seen),
                _ => {}
            }
            t += DT;
        }
    }

    #[test]
    fn asleep_is_woken_dead_is_not() {
        let (t, s) = run(false);
        assert_eq!(s, [Step::Walk, Step::Kneel, Step::Dead]);
        assert!((t - 3.8 / BODY_APPROACH_V - BODY_CHECK_S).abs() < 0.05, "the player's window from 5 m: {t}");
        let (u, s) = run(true);
        assert_eq!(s, [Step::Walk, Step::Kneel, Step::Shake, Step::Woken]);
        assert!((u - t - WAKE_SHAKE_S).abs() < 0.05);
    }
}
