//! E4: what a man does whose gun was shot out of his hands (council STEALTH-4 with the round-2 changes). Pure choice; the
//! client walks, picks up and strikes.
use crate::rank::{rules, Rank};

pub const DISARM_SHOCK_S: f32 = 0.6;
pub const DISARM_REPLAN_S: f32 = 0.5;
/// He LOOKS at the gun this long before he runs for it.
pub const REARM_TELL_S: f32 = 0.4;
pub const SURRENDER_M: f32 = 8.0;
pub const SURRENDER_ALLY_M: f32 = 15.0;
pub const SURRENDER_HOLD_S: f32 = 20.0;
pub const BACKUP_DRAW_S: f32 = 1.5;
pub const MELEE_M: f32 = 3.0;
pub const ALLY_M: f32 = 20.0;
pub const REARM_EXPOSED_COST: f32 = 8.0;
pub const RUN_V: f32 = 4.2;
/// What he assumes of the agent.
pub const AGENT_V: f32 = 4.6;
/// Bend down and take it (`co_motion` pickup clock).
pub const PICK_S: f32 = 1.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Surrender,
    Backup,
    Melee,
    /// Index into `Case::guns`.
    Rearm(usize),
    Alarm,
    Ally,
    Flee,
}

/// A gun on the floor nobody has claimed and that is not broken.
#[derive(Clone, Copy, Debug)]
pub struct Gun {
    /// Walked way for him.
    pub path_m: f32,
    /// Straight way for the agent.
    pub agent_m: f32,
    /// Share of the way the agent can see, 0..1.
    pub exposed: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Case<'a> {
    pub rank: Rank,
    /// 0..1, drawn ONCE per disarm: he does not roll again until it comes out as surrender.
    pub roll: f32,
    pub agent_m: f32,
    /// He knows where the agent is and sees him.
    pub agent_seen: bool,
    pub agent_aims: bool,
    /// Nearest armed friend who can fight.
    pub ally_m: f32,
    pub backup: bool,
    pub guns: &'a [Gun],
    /// The alarm is silent, the ticket free, and its way.
    pub alarm_m: Option<f32>,
    /// He has already sat out a surrender: up and to the alarm first.
    pub freed: bool,
}

pub fn choose(c: &Case) -> Plan {
    let k = rules(c.rank);
    if !c.freed && c.agent_aims && c.agent_seen && c.agent_m < SURRENDER_M && c.ally_m > SURRENDER_ALLY_M && c.roll < k.surrender_p {
        return Plan::Surrender;
    }
    // A recruit has no alarm of his own to run for, except when he is alone (`rank::alarm_reach`).
    let alarm = c.alarm_m.is_some_and(|m| m <= k.alarm_path_m.max(crate::rank::LONE_RECRUIT_ALARM_M));
    if c.freed && alarm {
        return Plan::Alarm;
    }
    if c.backup && k.backup_gun {
        return Plan::Backup;
    }
    if c.agent_m < MELEE_M && c.agent_seen && !c.agent_aims {
        return Plan::Melee;
    }
    let cost = |g: &Gun| g.path_m + REARM_EXPOSED_COST * g.exposed;
    let first = |g: &Gun| REARM_TELL_S + g.path_m / RUN_V + PICK_S < g.agent_m / AGENT_V + PICK_S;
    let best = c.guns.iter().enumerate().filter(|(_, g)| g.path_m <= k.rearm_m && first(g)).min_by(|a, b| cost(a.1).total_cmp(&cost(b.1)));
    if let Some((i, _)) = best {
        return Plan::Rearm(i);
    }
    if alarm {
        return Plan::Alarm;
    }
    if c.ally_m < ALLY_M {
        return Plan::Ally;
    }
    Plan::Flee
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEAR: Gun = Gun { path_m: 4.0, agent_m: 12.0, exposed: 0.0 };

    fn case(guns: &[Gun]) -> Case<'_> {
        Case { rank: Rank::Regular, roll: 0.5, agent_m: 12.0, agent_seen: true, agent_aims: false, ally_m: 99.0, backup: false, guns, alarm_m: None, freed: false }
    }

    #[test]
    fn disarmed_tree() {
        let g = [NEAR];
        let c = case(&g);
        let covered = Case { agent_m: 6.0, agent_aims: true, roll: 0.3, ..c };
        assert_eq!(choose(&covered), Plan::Surrender);
        assert_ne!(choose(&Case { ally_m: 10.0, ..covered }), Plan::Surrender, "a friend with a gun is near");
        assert_ne!(choose(&Case { roll: 0.4, ..covered }), Plan::Surrender);
        assert_eq!(choose(&Case { rank: Rank::Recruit, roll: 0.6, ..covered }), Plan::Surrender);
        assert_eq!(choose(&Case { rank: Rank::Elite, backup: true, ..covered }), Plan::Backup);
        assert_ne!(choose(&Case { backup: true, ..c }), Plan::Backup, "only a veteran carries one");
        assert_eq!(choose(&Case { agent_m: 2.0, ..c }), Plan::Melee);
        assert_eq!(choose(&c), Plan::Rearm(0));
        assert_eq!(choose(&Case { guns: &[], alarm_m: Some(20.0), ..c }), Plan::Alarm);
        assert_eq!(choose(&Case { guns: &[], ally_m: 12.0, ..c }), Plan::Ally);
        assert_eq!(choose(&Case { guns: &[], ..c }), Plan::Flee);
        assert_eq!(choose(&Case { freed: true, alarm_m: Some(20.0), ..covered }), Plan::Alarm, "he gave up once");
    }

    #[test]
    fn he_goes_for_the_covered_gun_he_reaches_first() {
        let open = Gun { path_m: 3.0, agent_m: 14.0, exposed: 1.0 };
        let hidden = Gun { path_m: 6.0, agent_m: 14.0, exposed: 0.0 };
        assert_eq!(choose(&case(&[open, hidden])), Plan::Rearm(1));
        // The agent would be there first.
        assert_eq!(choose(&case(&[Gun { agent_m: 3.0, ..NEAR }])), Plan::Flee);
        // Ranks look 6 / 10 / 14 m far.
        let far = [Gun { path_m: 8.0, agent_m: 30.0, exposed: 0.0 }];
        assert_eq!(choose(&Case { rank: Rank::Recruit, ..case(&far) }), Plan::Flee);
        assert_eq!(choose(&case(&far)), Plan::Rearm(0));
    }
}
