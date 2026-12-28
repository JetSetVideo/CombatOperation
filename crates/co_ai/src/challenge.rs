//! D2: the challenge. Between "I saw something" and "I shoot" the guard raises his gun, shouts HALT, follows the man with the
//! muzzle and hesitates. A phase INSIDE Searching (`Alert` keeps its five values), so breaking the line of sight is a real
//! second chance. One courtesy per contact: the challenge OR the warning burst, never both.
use crate::rank::{rules, Rank};

/// First aimed round after a recruit's nervous wild shot (every rank on M5).
pub const CHAL_WARN_TO_AIM_S: f32 = 0.6;
pub const CHAL_FIRE_DELAY_S: f32 = 0.15;
pub const CHAL_RANGE_M: f32 = 20.0;
pub const CHAL_FAR_HOLD_S: f32 = 0.6;
pub const CHAL_FREEZE_BONUS_S: f32 = 1.0;
pub const CHAL_FREEZE_V: f32 = 0.2;
/// He must stand still this long before it counts (a turn on the spot is not a surrender).
pub const CHAL_FREEZE_AFTER_S: f32 = 0.25;
pub const CHAL_CLEAR_SCORE: f32 = 0.35;
pub const CHAL_CLARITY_MIN: f32 = 0.8;
pub const CHAL_CLARITY_MAX: f32 = 1.4;
/// While a guard owes a courtesy his level cannot pass this (just under Alerted).
pub const CHAL_LEVEL_HOLD: f32 = 0.79;
pub const CHAL_LOST_S: f32 = 0.5;
pub const CHAL_COVER_CORNER_S: f32 = 2.0;
pub const CHAL_RUSH_M: f32 = 3.0;
pub const CHAL_SKIP_SHOT_S: f32 = 3.0;
pub const CHAL_SKIP_MEMORY_S: f32 = 20.0;
pub const CHAL_MAX_GUARDS: usize = 2;
/// Eyes and skull.
pub const GAZE_DEG_S: f32 = 400.0;
/// Girdle with the gun low (council ANIM-1); with the gun up the rank's `track_deg_s` counts.
pub const CARRY_DEG_S: f32 = 250.0;
/// The skull turns this far off the gun, then waits for it.
pub const HEAD_OFF_GUN_DEG: f32 = 63.0;
/// He fires only with the muzzle this close to the target's bearing.
pub const FIRE_ALIGN_DEG: f32 = 5.0;
/// Loudness of the shout (as today's Combat callout: 32 m in the open).
pub const HALT_LOUD: f32 = 0.55;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Off,
    /// The muzzle travels from low ready to the chest.
    Raise,
    /// On target, feet planted, no shot.
    Hold,
    /// Lost him: gun stays up on the corner.
    Corner,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Challenge {
    pub phase: Phase,
    /// Seconds in this phase.
    pub t: f32,
    pub raise_s: f32,
    pub hold_s: f32,
    /// Beyond `CHAL_RANGE_M`: gun up, no shout; his courtesy is the warning burst.
    pub far: bool,
    /// Gun up 0..1 (`AimState.ads`).
    pub ready: f32,
    pub freeze_used: bool,
    lost_s: f32,
    still_s: f32,
    /// Hold already served before he lost sight (a man who steps back out does not get a new one).
    held_s: f32,
    since_seen: f32,
    /// Seconds since the shout.
    pub since_halt: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct ChalIn {
    pub dt: f32,
    pub rank: Rank,
    /// Level and state say he half sees the agent (level >= Searching, target in sight), and a slot is free.
    pub may_start: bool,
    pub seeing: bool,
    pub score: f32,
    pub distance: f32,
    pub target_speed: f32,
    /// The agent points his gun at him, fires, or anything on the skip list happened meanwhile.
    pub provoked: bool,
    /// A hostage covers the agent: the Hold does not run out.
    pub shield: bool,
    /// M5: every rank fires one round into the air at the end.
    pub warn_all: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Courtesy {
    /// The player HAS been warned: aimed fire.
    Paid,
    /// One wild round first, then aimed.
    WildShot,
    /// No warning yet: today's warning burst.
    Owed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Out {
    #[default]
    None,
    /// "HALT!" (also starts the raise).
    Halt,
    /// Raise without a word (far away).
    Raise,
    /// Combat now.
    Fight(Courtesy),
    /// He broke the line of sight.
    Escaped,
}

impl Challenge {
    /// Raise or Hold: no shot, level held under Alerted, state Searching.
    pub fn active(&self) -> bool {
        matches!(self.phase, Phase::Raise | Phase::Hold)
    }

    pub fn clarity(score: f32) -> f32 {
        (score / CHAL_CLEAR_SCORE).clamp(CHAL_CLARITY_MIN, CHAL_CLARITY_MAX)
    }

    fn enter(&mut self, p: Phase) {
        self.phase = p;
        self.t = 0.0;
        self.lost_s = 0.0;
    }

    pub fn step(&mut self, i: &ChalIn) -> Out {
        self.t += i.dt;
        self.since_halt += i.dt;
        self.since_seen = if i.seeing { 0.0 } else { self.since_seen + i.dt };
        let k = rules(i.rank);
        match self.phase {
            Phase::Off | Phase::Corner => {
                if i.may_start && i.seeing && !i.provoked {
                    // Back in sight during the same contact: the gun is up already, the rest of the Hold counts.
                    let again = self.phase == Phase::Corner;
                    let (held, used, ready) = if again { (self.held_s, self.freeze_used, self.ready) } else { (0.0, false, self.ready) };
                    let far = i.distance > CHAL_RANGE_M;
                    *self = Challenge { raise_s: k.raise_s, far, ready, held_s: held, freeze_used: used, since_halt: if again { self.since_halt } else { 0.0 }, ..Default::default() };
                    self.enter(Phase::Raise);
                    return if again { Out::None } else if far { Out::Raise } else { Out::Halt };
                }
                if self.phase == Phase::Corner {
                    if self.t >= CHAL_COVER_CORNER_S {
                        self.enter(Phase::Off);
                    }
                } else {
                    self.ready = (self.ready - i.dt / k.raise_s).max(0.0);
                }
                Out::None
            }
            Phase::Raise | Phase::Hold => {
                self.lost_s = if i.seeing { 0.0 } else { self.lost_s + i.dt };
                if self.lost_s >= CHAL_LOST_S {
                    self.held_s = if self.phase == Phase::Hold { (self.held_s + self.t - self.lost_s).max(0.0) } else { self.held_s };
                    self.enter(Phase::Corner);
                    return Out::Escaped;
                }
                if i.provoked || i.distance < CHAL_RUSH_M {
                    // He had no time to understand the shout: the warning burst is still owed.
                    let c = if self.phase == Phase::Hold && !self.far { Courtesy::Paid } else { Courtesy::Owed };
                    self.enter(Phase::Off);
                    return Out::Fight(c);
                }
                self.still_s = if i.target_speed < CHAL_FREEZE_V { self.still_s + i.dt } else { 0.0 };
                if self.phase == Phase::Raise {
                    self.ready = self.ready.max((self.t / self.raise_s).min(1.0));
                    if self.t >= self.raise_s {
                        let full = if self.far {
                            CHAL_FAR_HOLD_S
                        } else if i.rank == Rank::Recruit {
                            k.hold_s
                        } else {
                            k.hold_s / Self::clarity(i.score)
                        };
                        // Never less than a moment on target, also after stepping out again.
                        self.hold_s = (full - self.held_s).max(0.4);
                        self.enter(Phase::Hold);
                    }
                    return Out::None;
                }
                self.ready = 1.0;
                if !self.freeze_used && !self.far && self.still_s >= CHAL_FREEZE_AFTER_S {
                    self.freeze_used = true;
                    self.hold_s += CHAL_FREEZE_BONUS_S;
                }
                if self.t >= self.hold_s && !i.shield && i.seeing {
                    let c = if self.far {
                        Courtesy::Owed
                    } else if i.warn_all || i.rank == Rank::Recruit {
                        Courtesy::WildShot
                    } else {
                        Courtesy::Paid
                    };
                    self.enter(Phase::Off);
                    return Out::Fight(c);
                }
                Out::None
            }
        }
    }
}

/// Why this guard does not challenge (council STEALTH-2).
#[derive(Clone, Copy, Debug, Default)]
pub struct SkipIn {
    pub sniper: bool,
    pub alarm_up: bool,
    /// Seconds since a shot in earshot.
    pub shot_age: f32,
    pub ally_fights: bool,
    /// Seconds since this guard himself was last in Combat.
    pub fought_age: f32,
    /// He was hit, found a body or was called by the alarm: he knows there is an enemy.
    pub provoked: bool,
}

pub fn skip(s: &SkipIn) -> bool {
    s.sniper || s.alarm_up || s.ally_fights || s.provoked || s.shot_age < CHAL_SKIP_SHOT_S || s.fought_age < CHAL_SKIP_MEMORY_S
}

/// Turn from `from` toward `to` by at most `max` radians, the short way round.
pub fn turn(from: f32, to: f32, max: f32) -> f32 {
    from + off(from, to).clamp(-max, max)
}

/// Signed shortest angle from `a` to `b`, radians.
pub fn off(a: f32, b: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (b - a + PI).rem_euclid(TAU) - PI
}

/// Eyes and gun of one frame (ANIM-1): the eyes jump ahead at 400 deg/s but wait `HEAD_OFF_GUN_DEG` off the gun; the gun
/// follows at the rank's rate when it is up, at the girdle's rate when it is carried. Returns (gaze, muzzle).
pub fn eyes_and_gun(gaze: f32, muzzle: f32, want_gaze: f32, want_muzzle: f32, gun_up: bool, rank: Rank, dt: f32) -> (f32, f32) {
    let rate = if gun_up { rules(rank).track_deg_s } else { CARRY_DEG_S };
    let m = turn(muzzle, want_muzzle, rate.to_radians() * dt);
    let lim = HEAD_OFF_GUN_DEG.to_radians();
    let want = m + off(m, want_gaze).clamp(-lim, lim);
    (turn(gaze, want, GAZE_DEG_S.to_radians() * dt), m)
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    fn base(rank: Rank) -> ChalIn {
        ChalIn { dt: DT, rank, may_start: true, seeing: true, score: 0.35, distance: 10.0, target_speed: 2.6, provoked: false, shield: false, warn_all: false }
    }

    /// Runs until he fights or `cap` seconds pass: (seconds from the first output to the end, end, shouts).
    fn run(rank: Rank, cap: f32, f: impl Fn(f32, &mut ChalIn)) -> (f32, Out, u32) {
        let (mut c, mut t, mut halts) = (Challenge::default(), 0.0, 0);
        while t < cap {
            let mut i = base(rank);
            f(t, &mut i);
            t += DT;
            match c.step(&i) {
                Out::Halt => halts += 1,
                o @ (Out::Fight(_) | Out::Escaped) => return (t, o, halts),
                _ => {}
            }
        }
        (t, Out::None, halts)
    }

    #[test]
    fn each_rank_hesitates_his_own_time_then_fires_with_one_courtesy() {
        for (r, want, c) in [(Rank::Recruit, 1.8, Courtesy::WildShot), (Rank::Regular, 1.65, Courtesy::Paid), (Rank::Elite, 0.9, Courtesy::Paid)] {
            let (t, o, halts) = run(r, 9.0, |_, _| {});
            assert!((t - want).abs() < 0.06, "{r:?} {t}");
            assert_eq!((o, halts), (Out::Fight(c), 1));
        }
        assert_eq!(run(Rank::Regular, 9.0, |_, i| i.warn_all = true).1, Out::Fight(Courtesy::WildShot), "M5");
    }

    #[test]
    fn standing_still_buys_one_second_once() {
        let moving = run(Rank::Regular, 9.0, |_, _| {}).0;
        let still = run(Rank::Regular, 9.0, |_, i| i.target_speed = 0.0).0;
        let stop_and_go = run(Rank::Regular, 9.0, |t, i| i.target_speed = if (t * 2.0) as u32 % 2 == 0 { 0.0 } else { 2.0 }).0;
        assert!((still - moving - CHAL_FREEZE_BONUS_S).abs() < 0.05 && (stop_and_go - still).abs() < 0.05, "{moving} {still} {stop_and_go}");
    }

    #[test]
    fn breaking_the_line_of_sight_escapes_and_coming_back_gives_no_new_hold() {
        let mut c = Challenge::default();
        let mut i = base(Rank::Regular);
        let mut go = |c: &mut Challenge, see: bool, s: f32| {
            i.seeing = see;
            let mut out = vec![];
            for _ in 0..(s / DT) as usize {
                let o = c.step(&i);
                if o != Out::None {
                    out.push(o);
                }
            }
            out
        };
        assert_eq!(go(&mut c, true, 1.2), vec![Out::Halt]);
        assert_eq!(go(&mut c, false, 0.6), vec![Out::Escaped]);
        assert_eq!((c.phase, c.ready), (Phase::Corner, 1.0), "gun stays on the corner");
        let mut t = 0.0;
        loop {
            t += DT;
            if go(&mut c, true, DT * 1.5).contains(&Out::Fight(Courtesy::Paid)) {
                break;
            }
            assert!(t < 5.0);
        }
        assert!(t < 1.1, "raise 0.45 + the rest of the hold: {t}");
        let mut d = Challenge::default();
        go(&mut d, true, 1.2);
        go(&mut d, false, 3.0);
        assert_eq!((d.phase, d.ready), (Phase::Off, 0.0), "after 2 s he lowers it");
    }

    #[test]
    fn a_rush_or_a_raised_gun_ends_it_and_a_shield_stops_the_clock() {
        assert_eq!(run(Rank::Regular, 9.0, |t, i| i.distance = 10.0 - 12.0 * t).1, Out::Fight(Courtesy::Paid));
        let (t, o, _) = run(Rank::Regular, 9.0, |t, i| i.provoked = t > 0.2);
        assert!(t < 0.3 && o == Out::Fight(Courtesy::Owed), "no time to react: the warning burst is still owed");
        assert_eq!(run(Rank::Recruit, 20.0, |_, i| i.shield = true).1, Out::None);
    }

    #[test]
    fn far_away_he_raises_the_gun_without_a_word() {
        let (t, o, halts) = run(Rank::Regular, 9.0, |_, i| i.distance = 25.0);
        assert_eq!((o, halts), (Out::Fight(Courtesy::Owed), 0));
        assert!((t - 0.45 - CHAL_FAR_HOLD_S).abs() < 0.06);
    }

    #[test]
    fn who_knows_there_is_an_enemy_does_not_shout() {
        let calm = SkipIn { shot_age: 99.0, fought_age: 99.0, ..Default::default() };
        assert!(!skip(&calm));
        for s in [SkipIn { sniper: true, ..calm }, SkipIn { alarm_up: true, ..calm }, SkipIn { shot_age: 1.0, ..calm }, SkipIn { ally_fights: true, ..calm }, SkipIn { fought_age: 10.0, ..calm }, SkipIn { provoked: true, ..calm }] {
            assert!(skip(&s), "{s:?}");
        }
    }

    #[test]
    fn eyes_and_gun_never_jump() {
        for rank in [Rank::Recruit, Rank::Regular, Rank::Elite] {
            for up in [false, true] {
                let (mut g, mut m) = (0.0f32, 0.0f32);
                let want = std::f32::consts::PI * 0.95;
                let mut t = 0.0;
                while off(m, want).abs() > 1e-3 {
                    let (g2, m2) = eyes_and_gun(g, m, want, want, up, rank, DT);
                    let gun = if up { rules(rank).track_deg_s } else { CARRY_DEG_S };
                    assert!(off(m, m2).abs() <= gun.to_radians() * DT + 1e-5 && off(g, g2).abs() <= GAZE_DEG_S.to_radians() * DT + 1e-5);
                    assert!(off(m2, g2).abs() <= HEAD_OFF_GUN_DEG.to_radians() + 1e-3, "the skull waits for the gun");
                    (g, m) = (g2, m2);
                    t += DT;
                    assert!(t < 3.0);
                }
            }
        }
        // Across the seam at 180 degrees, the short way.
        assert!((turn(3.1, -3.1, 1.0) - 3.183).abs() < 0.01);
    }
}
