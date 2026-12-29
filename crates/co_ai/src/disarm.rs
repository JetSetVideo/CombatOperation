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

// ---- bare hands: a two-handed shove. It hurts and it staggers, it never kills.
/// He starts it this near, and it lands if the agent is still this near when the arms come out.
pub const BLOW_FROM_M: f32 = 1.05;
pub const BLOW_LANDS_M: f32 = 1.40;
/// Hands drawn back: the player's moment to step away.
pub const BLOW_WINDUP_S: f32 = 0.45;
pub const BLOW_PUSH_S: f32 = 0.12;
/// From the first move until he may start the next one.
pub const BLOW_S: f32 = 1.70;
pub const BLOW_HP: f32 = 8.0;
/// Bare hands never take the last of these.
pub const BLOW_SPARE_HP: f32 = 25.0;
pub const BLOW_STAGGER_S: f32 = 0.7;
/// Push on the body (the scale of `BodyHit.energy_j`): about 0.6 m/s.
pub const BLOW_J: f32 = 900.0;

/// What a blow costs a man who has `hp` left.
pub fn blow_hp(hp: f32) -> f32 {
    (hp - BLOW_SPARE_HP).clamp(0.0, BLOW_HP)
}

/// Clock of one shove.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Blow {
    /// Seconds into it; None = he runs.
    pub t: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fist {
    /// Not near enough: run on.
    Run,
    /// Busy with his arms, he stands.
    Swing,
    /// This frame the hands are out: hit or air.
    Land { hit: bool },
}

impl Blow {
    /// `near` = distance feet to feet, `open` = nothing between them and the same floor.
    pub fn step(&mut self, dt: f32, near: f32, open: bool) -> Fist {
        let Some(t) = self.t.as_mut() else {
            if near > BLOW_FROM_M || !open {
                return Fist::Run;
            }
            self.t = Some(0.0);
            return Fist::Swing;
        };
        let (was, at) = (*t, BLOW_WINDUP_S + BLOW_PUSH_S);
        *t += dt;
        if *t >= BLOW_S {
            self.t = None;
        }
        if was < at && was + dt >= at { Fist::Land { hit: near <= BLOW_LANDS_M && open } } else { Fist::Swing }
    }

    /// For the pose: (hands drawn back, hands out), 0..1 each.
    pub fn arms(&self) -> Option<(f32, f32)> {
        let t = self.t?;
        let s = |a: f32, b: f32| {
            let u = ((t - a) / (b - a)).clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        };
        let out = s(BLOW_WINDUP_S, BLOW_WINDUP_S + BLOW_PUSH_S) * (1.0 - s(BLOW_WINDUP_S + 0.30, BLOW_WINDUP_S + 0.75));
        Some((s(0.0, BLOW_WINDUP_S * 0.7) * (1.0 - s(BLOW_WINDUP_S + 0.30, BLOW_WINDUP_S + 0.75)), out))
    }
}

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
    fn a_shove_warns_lands_once_and_never_kills() {
        let dt = 1.0 / 60.0;
        // (distance when he starts, distance when it lands) -> hits in 5 s
        let run = |start: f32, later: f32| {
            let (mut b, mut hits, mut first, mut air) = (Blow::default(), 0, None, 0);
            for k in 0..300 {
                let d = if b.t.is_some_and(|t| t > 0.2) { later } else { start };
                match b.step(dt, d, true) {
                    Fist::Land { hit: true } => {
                        hits += 1;
                        first.get_or_insert(k as f32 * dt);
                    }
                    Fist::Land { hit: false } => air += 1,
                    _ => {}
                }
            }
            (hits, first, air)
        };
        let (hits, first, _) = run(0.9, 0.9);
        assert!(hits == 3 && first.is_some_and(|t| (0.5..0.7).contains(&t)), "{hits} {first:?}");
        assert_eq!(run(0.9, 1.6), (0, None, 3), "a step back in the wind-up is a miss");
        assert_eq!(run(1.2, 1.2), (0, None, 0), "out of reach he runs, he does not box the air");
        assert_eq!(Blow::default().step(dt, 0.5, false), Fist::Run, "not through a wall");
        let mut hp = 100.0;
        (0..50).for_each(|_| hp -= blow_hp(hp));
        assert_eq!((hp, blow_hp(10.0)), (BLOW_SPARE_HP, 0.0));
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
