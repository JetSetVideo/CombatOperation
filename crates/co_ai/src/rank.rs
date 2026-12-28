//! D3: what a rank changes. Role = the job, rank = how well he does it and what he DECIDES (council STEALTH-replies C).
//! `Regular` keeps every wave-5 number, so an unranked level stays the reference.
use crate::skill::{Role, Skill};
pub use co_core::Rank;

/// What a shadow makes him do (D1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowGuess {
    /// Goes to the shadow itself (the wrong place) and shouts at it.
    TheShadow,
    /// Walks from the shadow toward the light.
    TowardLight,
    /// Holds his gun on the corner the agent must come from.
    TheCorner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RankRules {
    pub aim_add: f32,
    pub sight_mult: f32,
    pub react_mult: f32,
    /// Pause on finding the agent when the challenge is SKIPPED.
    pub freeze_s: f32,
    pub raise_s: f32,
    pub hold_s: f32,
    /// Gun up: how fast the muzzle follows, deg/s.
    pub track_deg_s: f32,
    /// Longest WALKED way to an alarm he takes on himself.
    pub alarm_path_m: f32,
    pub alarm_speed: f32,
    /// Seconds in Combat before he may leave the fight for the alarm (infinite = never).
    pub alarm_combat_s: f32,
    /// Follows an armed man within this distance instead of thinking for himself (0 = never).
    pub follow_m: f32,
    pub search_n: usize,
    pub look_behind_p: f32,
    pub search_s: f32,
    pub surrender_p: f32,
    pub rearm_m: f32,
    pub shadow: ShadowGuess,
    /// Uses cover only once he has been hit.
    pub cover_after_hit: bool,
    /// Leaves a cover after this many bursts (0 = stays).
    pub cover_move_bursts: u32,
    pub backup_gun: bool,
}

pub const RANK_AIM_CAP: f32 = 0.90;
pub const REACT_MIN_S: f32 = 0.35;

const RECRUIT: RankRules = RankRules {
    aim_add: -0.15,
    sight_mult: 0.85,
    react_mult: 1.3,
    freeze_s: 1.2,
    raise_s: 0.60,
    hold_s: 1.2,
    track_deg_s: 90.0,
    alarm_path_m: 0.0,
    alarm_speed: 4.2,
    alarm_combat_s: f32::INFINITY,
    follow_m: 15.0,
    search_n: 2,
    look_behind_p: 0.0,
    search_s: 15.0,
    surrender_p: 0.70,
    rearm_m: 6.0,
    shadow: ShadowGuess::TheShadow,
    cover_after_hit: true,
    cover_move_bursts: 0,
    backup_gun: false,
};
const REGULAR: RankRules = RankRules {
    aim_add: 0.0,
    sight_mult: 1.0,
    react_mult: 1.0,
    freeze_s: 0.4,
    raise_s: 0.45,
    hold_s: 1.2,
    track_deg_s: 140.0,
    alarm_path_m: 25.0,
    alarm_speed: 4.2,
    alarm_combat_s: 2.0,
    follow_m: 0.0,
    search_n: 4,
    look_behind_p: 0.33,
    search_s: 25.0,
    surrender_p: 0.35,
    rearm_m: 10.0,
    shadow: ShadowGuess::TowardLight,
    cover_after_hit: false,
    cover_move_bursts: 0,
    backup_gun: false,
};
const VETERAN: RankRules = RankRules {
    aim_add: 0.20,
    sight_mult: 1.2,
    react_mult: 0.8,
    freeze_s: 0.0,
    raise_s: 0.30,
    hold_s: 0.6,
    track_deg_s: 200.0,
    alarm_path_m: 40.0,
    alarm_speed: 5.0,
    alarm_combat_s: 0.0,
    follow_m: 0.0,
    search_n: 6,
    look_behind_p: 1.0,
    search_s: 45.0,
    surrender_p: 0.05,
    rearm_m: 14.0,
    shadow: ShadowGuess::TheCorner,
    cover_after_hit: false,
    cover_move_bursts: 2,
    backup_gun: true,
};

/// A recruit with nobody to follow does run, but only to an alarm this near.
pub const LONE_RECRUIT_ALARM_M: f32 = 25.0;
/// Civilians ring any alarm within this walk.
pub const CIVILIAN_ALARM_M: f32 = 60.0;

pub fn rules(r: Rank) -> &'static RankRules {
    match r {
        Rank::Recruit => &RECRUIT,
        Rank::Regular => &REGULAR,
        Rank::Elite => &VETERAN,
    }
}

/// The role's skill, changed by the rank. A role that is better than the cap already (nobody today) keeps its aim.
pub fn ranked(sk: Skill, r: Rank) -> Skill {
    let k = rules(r);
    Skill { aim: (sk.aim + k.aim_add).clamp(0.0, RANK_AIM_CAP.max(sk.aim)), reaction_mult: sk.reaction_mult * k.react_mult, ..sk }
}

/// Longest walk to the alarm this man takes on himself now, None = he does not go.
/// `friend_m` = distance of the nearest armed friend who is up.
pub fn alarm_reach(role: Role, r: Rank, friend_m: f32) -> Option<f32> {
    let k = rules(r);
    match role {
        Role::Sniper | Role::Heavy | Role::Dog => None,
        Role::Civilian => Some(CIVILIAN_ALARM_M),
        _ if k.follow_m > 0.0 => (friend_m > k.follow_m).then_some(LONE_RECRUIT_ALARM_M),
        _ => Some(k.alarm_path_m),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill::skill;

    #[test]
    fn regular_is_the_wave_5_guard() {
        for role in [Role::Guard, Role::Sentry, Role::Sniper, Role::Officer, Role::Heavy] {
            assert_eq!(ranked(skill(role), Rank::Regular), skill(role));
        }
    }

    #[test]
    fn better_ranks_aim_better_and_react_faster() {
        for role in [Role::Guard, Role::Sentry, Role::Officer, Role::Heavy, Role::Sniper] {
            let [a, b, c] = [Rank::Recruit, Rank::Regular, Rank::Elite].map(|r| ranked(skill(role), r));
            assert!(a.aim < b.aim && b.aim < c.aim && c.aim <= RANK_AIM_CAP, "{role:?}");
            assert!(a.reaction_mult > b.reaction_mult && b.reaction_mult > c.reaction_mult);
        }
    }

    #[test]
    fn ranks_decide_differently_about_the_alarm() {
        let go = |r, friend| alarm_reach(Role::Guard, r, friend);
        assert_eq!(go(Rank::Recruit, 5.0), None, "he follows the other man");
        assert_eq!(go(Rank::Recruit, 40.0), Some(LONE_RECRUIT_ALARM_M));
        assert_eq!((go(Rank::Regular, 5.0), go(Rank::Elite, 5.0)), (Some(25.0), Some(40.0)));
        assert_eq!(alarm_reach(Role::Sniper, Rank::Elite, 5.0), None);
    }
}
