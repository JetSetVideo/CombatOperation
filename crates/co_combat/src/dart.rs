//! Sleep darts (CRITIC-6 with STEALTH's table, wave 6 ARMS row E6). Scarce, slow, silent; never a `BodyHit`.
//!
//! * Head or neck 3 s, torso 6 s, limb 8 s; twice that when he is already fighting. A second dart halves what is left;
//!   never under 1.8 s. A heavy needs two darts before his clock starts. Sleep lasts 75 s.
use co_core::BodyRegion;

pub const SLEEP_S: f32 = 75.0;
pub const ONSET_MIN_S: f32 = 1.8;
pub const COMBAT_MULT: f32 = 2.0;

/// Mission -> (weapon that makes room, darts carried). MIL-15: the louder sidearm goes, the specialist gun stays.
pub fn issue(mission: u32) -> Option<(&'static str, u32)> {
    match mission {
        4 => Some(("p765", 3)),
        5 => Some(("p9", 3)),
        10 => Some(("p9", 2)),
        _ => None,
    }
}

/// Seconds to sleep of a first dart.
pub fn onset_s(region: BodyRegion, in_combat: bool) -> f32 {
    let s = match region {
        BodyRegion::Head => 3.0,
        BodyRegion::Torso => 6.0,
        _ => 8.0,
    };
    s * if in_combat { COMBAT_MULT } else { 1.0 }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dose {
    pub darts: u32,
    /// Seconds until he sleeps; None = not enough in him yet.
    pub left: Option<f32>,
}

impl Dose {
    /// A dart went in. Returns the seconds to sleep from now, if his clock runs.
    pub fn dart(&mut self, region: BodyRegion, in_combat: bool, heavy: bool) -> Option<f32> {
        self.darts += 1;
        if heavy && self.darts < 2 {
            return None;
        }
        let fresh = onset_s(region, in_combat);
        self.left = Some(match self.left {
            Some(l) => (l * 0.5).max(ONSET_MIN_S).min(l),
            None => fresh,
        });
        self.left
    }
    /// True on the frame he falls asleep (the dose is spent).
    pub fn tick(&mut self, dt: f32) -> bool {
        let Some(l) = self.left.as_mut() else { return false };
        *l -= dt;
        if *l > 0.0 {
            return false;
        }
        *self = Dose::default();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onset_table_and_second_dart() {
        use BodyRegion::*;
        assert_eq!([Head, Torso].map(|r| onset_s(r, false)), [3.0, 6.0]);
        assert_eq!((onset_s(Arm, false), onset_s(Leg, false), onset_s(Torso, true)), (8.0, 8.0, 12.0));
        let mut d = Dose::default();
        assert_eq!(d.dart(Torso, false, false), Some(6.0));
        assert!(!d.tick(1.0));
        assert_eq!(d.dart(Torso, false, false), Some(2.5));
        assert_eq!(d.dart(Torso, false, false), Some(ONSET_MIN_S));
        assert!(!d.tick(1.7) && d.tick(0.2) && d == Dose::default());
        // Nearly asleep already: another dart never wakes him up a little.
        let mut n = Dose { darts: 1, left: Some(0.4) };
        assert_eq!(n.dart(Head, false, false), Some(0.4));
    }

    #[test]
    fn heavy_needs_two_and_combat_is_no_escape() {
        let mut h = Dose::default();
        assert_eq!((h.dart(BodyRegion::Head, false, true), h.tick(99.0)), (None, false));
        assert_eq!(h.dart(BodyRegion::Head, false, true), Some(3.0));
        // CRITIC-6: one dart fired in Combat saves no one within 6 s.
        assert!([BodyRegion::Head, BodyRegion::Torso, BodyRegion::Arm, BodyRegion::Leg].iter().all(|r| onset_s(*r, true) >= 6.0));
    }

    #[test]
    fn issued_weapons_exist_in_those_loadouts_only() {
        assert_eq!((1..=11).filter(|m| issue(*m).is_some()).count(), 3);
        assert_eq!(issue(10).unwrap().1, 2);
        assert!((1..=11).filter_map(issue).all(|(id, _)| crate::by_id(id).is_some()));
    }
}
