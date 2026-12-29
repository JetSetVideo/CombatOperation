//! Suspicion, memory and the alert state machine.
//!
//! `level` (0..1) accumulates from the senses:
//! * sight: `+ sight_gain * score * dt` (x `alert_sight_mult` once the bot is
//!   already Searching or above: it is actively looking for you);
//! * hearing: continuous sounds `+ hear_cont_gain * strength * dt`, impulses
//!   (shots, landings, glass) `+ hear_impulse_gain * strength`, capped at
//!   `hearing_cap` (hearing alone never reaches Combat);
//! * corpse / alarm: jump to `>= 0.82` (Alerted); hit: 1.0 + Combat.
//! After `memory_hold` seconds without any stimulus, `level` decays at a
//! per-state rate. States go UP as soon as `level` crosses `enter[state]`
//! (Combat additionally needs the target in sight or a hit) and come DOWN one
//! step at a time only when `level < enter[state] - exit_margin` AND the state
//! has been held `min_hold` seconds (hysteresis). Combat drops to Alerted after
//! `combat_lose` seconds without sight.
use co_core::Vec3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Alert {
    #[default]
    Unaware,
    Suspicious,
    Searching,
    Alerted,
    Combat,
}

impl Alert {
    pub const ALL: [Alert; 5] = [Alert::Unaware, Alert::Suspicious, Alert::Searching, Alert::Alerted, Alert::Combat];
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn from_idx(i: usize) -> Alert {
        Alert::ALL[i.min(4)]
    }
    pub fn name(self) -> &'static str {
        match self {
            Alert::Unaware => "unaware",
            Alert::Suspicious => "suspicious",
            Alert::Searching => "searching",
            Alert::Alerted => "alerted",
            Alert::Combat => "combat",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cause {
    #[default]
    None,
    Sight,
    Hearing,
    Corpse,
    Alarm,
    Hit,
    /// A team-mate's callout.
    Ally,
    /// The agent's shadow moved (D1).
    Shadow,
    /// A dart: a direction, no position.
    Sting,
    /// Wave 8 (N2): a searchlight held him; a room went dark; a door is not as it was left; a siren died; a friend is not at his post.
    Beam,
    Dark,
    Door,
    Siren,
    Missing,
}

impl Cause {
    /// Strings of the `Awareness.cause` contract.
    pub fn as_str(self) -> &'static str {
        match self {
            Cause::None => "",
            Cause::Sight => "sight",
            Cause::Hearing => "hearing",
            Cause::Corpse => "corpse",
            Cause::Alarm => "alarm",
            Cause::Hit => "hit",
            Cause::Ally => "ally",
            Cause::Shadow => "shadow",
            Cause::Sting => "sting",
            Cause::Beam => "beam",
            Cause::Dark => "dark",
            Cause::Door => "door",
            Cause::Siren => "siren",
            Cause::Missing => "missing",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MindParams {
    pub sight_gain: f32,
    /// Sight scores below this are ignored (noise floor).
    pub sight_floor: f32,
    pub alert_sight_mult: f32,
    pub hear_cont_gain: f32,
    pub hear_impulse_gain: f32,
    pub hearing_cap: f32,
    /// Level needed to ENTER each state (index = `Alert::idx`).
    pub enter: [f32; 5],
    pub exit_margin: f32,
    pub min_hold: f32,
    pub memory_hold: f32,
    /// Decay per second per state once the memory hold is over.
    pub decay: [f32; 5],
    pub combat_lose: f32,
    /// Memory confidence time constant (s): `exp(-age / tau)`.
    pub memory_tau: f32,
    /// D2: this guard owes the agent a challenge -> the level stops here and the state never passes Searching.
    pub level_hold: Option<f32>,
    /// D3: a search lasts at least this long (no decay while Searching).
    pub search_hold_s: f32,
}

impl Default for MindParams {
    fn default() -> Self {
        Self {
            sight_gain: 1.3,
            sight_floor: 0.04,
            alert_sight_mult: 3.0,
            hear_cont_gain: 1.0,
            hear_impulse_gain: 0.6,
            hearing_cap: 0.85,
            enter: [0.0, 0.25, 0.5, 0.8, 1.0],
            exit_margin: 0.12,
            min_hold: 2.0,
            memory_hold: 3.0,
            decay: [0.2, 0.08, 0.06, 0.04, 0.0],
            combat_lose: 6.0,
            memory_tau: 20.0,
            level_hold: None,
            search_hold_s: 0.0,
        }
    }
}

/// What reached the bot this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stimuli {
    /// Vision score 0..1 (`senses::see`).
    pub sight: f32,
    pub sight_pos: Option<Vec3>,
    /// Continuous sound strength 0..1 (footsteps), applied per second.
    pub hear_cont: f32,
    /// Impulse sound strength 0..1 (shots, impacts), applied once.
    pub hear_impulse: f32,
    pub hear_pos: Option<Vec3>,
    pub corpse: Option<Vec3>,
    pub alarm: Option<Vec3>,
    pub hit: Option<Vec3>,
    /// Team-mate callout: (their level, where they think the threat is).
    pub ally: Option<(f32, Vec3)>,
    /// D1: score of the agent's cast shadow (`shadow::notice`) and where the guard thinks it leads. Never the agent's position.
    pub shadow: f32,
    pub shadow_pos: Option<Vec3>,
    /// A dart hit him: a point in the direction it came from.
    pub sting: Option<Vec3>,
    /// A man lies there (noticed, not checked yet).
    pub body: Option<Vec3>,
    /// N2: something is not as it should be: at least this level, there, why.
    pub odd: Option<(f32, Vec3, Cause)>,
    /// N1: a friend who searches too told him a better place and how old it is. Changes no level.
    pub word: Option<(Vec3, f32)>,
    /// N1: this place is only a guess, and this is how sure he is. Counts for whatever stimulus names exactly this place.
    pub guess: Option<(Vec3, f32)>,
}

/// A shadow alone never raises the level past this: Searching, not Alerted.
pub const SHADOW_CAP: f32 = 0.65;
pub const STING_LEVEL: f32 = 0.35;
pub const BODY_LEVEL: f32 = 0.55;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mind {
    pub level: f32,
    pub state: Alert,
    pub last_known: Option<Vec3>,
    pub last_known_age: f32,
    pub cause: Cause,
    pub since_stimulus: f32,
    pub state_time: f32,
    /// Continuous seconds the target has been in sight (reaction time gate).
    pub seen_time: f32,
    pub unseen_time: f32,
    pub seeing: bool,
    /// He was hit, found a body or was called by the alarm since he last calmed down: no more challenges.
    pub provoked: bool,
    /// N1: what told him `last_known`; the last place he SAW the agent, how he moved there, how long ago.
    pub known_by: Cause,
    pub seen_at: Option<Vec3>,
    pub seen_v: Vec3,
    pub seen_age: f32,
    /// Where the last footstep he heard fell.
    pub step_at: Option<Vec3>,
    /// `last_known` is a guess: never surer than this.
    pub known_cap: Option<f32>,
}

impl Mind {
    fn learn(&mut self, pos: Vec3, by: Cause) {
        self.last_known = Some(pos);
        self.last_known_age = 0.0;
        self.known_by = by;
        self.known_cap = None;
    }

    /// The challenge is over (or was broken): Combat now.
    pub fn fight(&mut self) {
        self.level = 1.0;
        self.set_state(Alert::Combat);
    }

    /// He cannot or will not go beyond `top`, whatever he sees.
    pub fn at_most(&mut self, top: Alert, p: &MindParams) {
        if let Some(next) = p.enter.get(top.idx() + 1) {
            self.level = self.level.min(next - 0.01);
        }
        if self.state > top {
            self.set_state(top);
        }
    }

    /// 0..1 how much the bot trusts its last known position.
    pub fn memory_confidence(&self, p: &MindParams) -> f32 {
        if self.last_known.is_none() {
            0.0
        } else {
            (-self.last_known_age / p.memory_tau).exp()
        }
    }

    fn set_state(&mut self, s: Alert) {
        if s != self.state {
            self.state = s;
            self.state_time = 0.0;
        }
    }

    pub fn step(&mut self, dt: f32, s: &Stimuli, p: &MindParams) {
        self.state_time += dt;
        self.last_known_age += dt;
        self.seen_age += dt;
        self.since_stimulus += dt;
        self.seeing = s.sight > p.sight_floor;
        if self.seeing {
            let mult = if self.state >= Alert::Searching { p.alert_sight_mult } else { 1.0 };
            self.level += p.sight_gain * mult * s.sight * dt;
            if let Some(pos) = s.sight_pos {
                self.learn(pos, Cause::Sight);
                match self.seen_at {
                    Some(p) if self.seen_age < 0.3 && dt > 0.0 => self.seen_v += ((pos - p) / self.seen_age.max(dt) - self.seen_v) * (1.0 - (-dt / 0.25).exp()),
                    _ => self.seen_v = Vec3::ZERO,
                }
                (self.seen_at, self.seen_age) = (Some(pos), 0.0);
            }
            self.since_stimulus = 0.0;
            self.cause = Cause::Sight;
            self.seen_time += dt;
            self.unseen_time = 0.0;
        } else {
            self.seen_time = 0.0;
            self.unseen_time += dt;
        }
        let heard = s.hear_cont * p.hear_cont_gain * dt + s.hear_impulse * p.hear_impulse_gain;
        if heard > 0.0 {
            if self.level < p.hearing_cap {
                self.level = (self.level + heard).min(p.hearing_cap);
            }
            if let Some(pos) = s.hear_pos {
                if !self.seeing {
                    self.learn(pos, Cause::Hearing);
                    self.cause = Cause::Hearing;
                }
            }
            self.since_stimulus = 0.0;
        }
        if s.shadow > p.sight_floor && !self.seeing {
            if self.level < SHADOW_CAP {
                // Plain gain, never the x3 of a guard who already searches.
                self.level = (self.level + p.sight_gain * s.shadow * dt).min(SHADOW_CAP);
            }
            if self.state <= Alert::Searching {
                if let Some(pos) = s.shadow_pos {
                    self.learn(pos, Cause::Shadow);
                }
                self.cause = Cause::Shadow;
            }
            self.since_stimulus = 0.0;
        }
        for (ev, lvl, cause) in [(s.sting, STING_LEVEL, Cause::Sting), (s.body, BODY_LEVEL, Cause::Corpse)] {
            if let Some(pos) = ev {
                self.level = self.level.max(lvl);
                if !self.seeing {
                    self.learn(pos, cause);
                    self.cause = cause;
                }
                self.since_stimulus = 0.0;
            }
        }
        if let Some((lvl, pos, cause)) = s.odd {
            self.level = self.level.max(lvl);
            // Whoever fights or hunts already has better things to go by, except a searchlight.
            if !self.seeing && (self.state <= Alert::Suspicious || cause == Cause::Beam) {
                self.learn(pos, cause);
                self.cause = cause;
            }
            self.since_stimulus = 0.0;
        }
        if let (Some((pos, age)), false) = (s.word, self.seeing) {
            self.learn(pos, Cause::Ally);
            self.last_known_age = age;
        }
        for (ev, cause) in [(s.corpse, Cause::Corpse), (s.alarm, Cause::Alarm)] {
            if let Some(pos) = ev {
                self.level = self.level.max(0.82);
                if !self.seeing {
                    self.learn(pos, cause);
                }
                self.cause = cause;
                self.since_stimulus = 0.0;
                self.provoked = true;
            }
        }
        if let Some((lvl, pos)) = s.ally {
            let lvl = lvl.min(0.7);
            if lvl > self.level {
                self.level = lvl;
                if !self.seeing {
                    self.learn(pos, Cause::Ally);
                }
                self.cause = Cause::Ally;
                self.since_stimulus = 0.0;
            }
        }
        if let Some(pos) = s.hit {
            self.level = 1.0;
            self.learn(pos, Cause::Hit);
            self.cause = Cause::Hit;
            self.since_stimulus = 0.0;
            self.unseen_time = 0.0;
            self.provoked = true;
            self.set_state(Alert::Combat);
        }
        if let Some((pos, sure)) = s.guess {
            if self.last_known == Some(pos) && self.last_known_age == 0.0 {
                self.known_cap = Some(sure);
            }
        }
        let searching = self.state == Alert::Searching && self.state_time < p.search_hold_s;
        if !self.seeing && self.since_stimulus > p.memory_hold && !searching {
            self.level -= p.decay[self.state.idx()] * dt;
        }
        self.level = self.level.clamp(0.0, 1.0);
        if let (Some(h), false) = (p.level_hold, self.provoked || self.state == Alert::Combat) {
            self.level = self.level.min(h);
            if self.state == Alert::Alerted {
                // Heard him, now he sees him: back under the challenge.
                self.set_state(Alert::Searching);
            }
        }

        // Up: immediate.
        let mut target = Alert::Unaware;
        for a in Alert::ALL {
            if self.level >= p.enter[a.idx()] - 1e-6 {
                target = a;
            }
        }
        if target == Alert::Combat && !self.seeing && self.state != Alert::Combat {
            target = Alert::Alerted;
        }
        if target > self.state {
            self.set_state(target);
            return;
        }
        // Combat -> Alerted after losing sight for a while.
        if self.state == Alert::Combat {
            if self.unseen_time >= p.combat_lose {
                self.level = self.level.min(0.95);
                self.set_state(Alert::Alerted);
            }
            return;
        }
        // Down: one step, with margin and minimum hold.
        if self.state > Alert::Unaware && self.state_time >= p.min_hold && self.level < p.enter[self.state.idx()] - p.exit_margin {
            self.set_state(Alert::from_idx(self.state.idx() - 1));
        }
        if self.state == Alert::Unaware && self.level < 0.05 {
            self.last_known = None;
            (self.known_by, self.seen_at, self.seen_v) = (Cause::None, None, Vec3::ZERO);
            self.cause = Cause::None;
            self.provoked = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn sight_climbs_through_states_to_combat() {
        let p = MindParams::default();
        let mut m = Mind::default();
        let s = Stimuli { sight: 0.5, sight_pos: Some(Vec3::ONE), ..Default::default() };
        let mut seen = vec![m.state];
        for _ in 0..600 {
            m.step(DT, &s, &p);
            if *seen.last().unwrap() != m.state {
                seen.push(m.state);
            }
        }
        assert_eq!(seen, Alert::ALL.to_vec());
        assert_eq!(m.cause, Cause::Sight);
        assert_eq!(m.last_known, Some(Vec3::ONE));
    }

    #[test]
    fn hysteresis_holds_against_flicker() {
        let p = MindParams::default();
        let mut m = Mind { level: 0.49, ..Default::default() };
        m.state = Alert::Suspicious;
        // Level flickers +-0.04 around the Searching threshold (0.5) for 20 s.
        let mut flips = 0;
        let mut prev = m.state;
        for i in 0..1200 {
            m.level = if (i / 10) % 2 == 0 { 0.46 } else { 0.54 };
            m.step(DT, &Stimuli::default(), &p);
            if m.state != prev {
                flips += 1;
                prev = m.state;
            }
        }
        assert!(flips <= 1, "state flipped {flips} times");
        assert_eq!(m.state, Alert::Searching);
        // Level just under the entry threshold does NOT demote (margin).
        let mut h = Mind { level: 0.45, state: Alert::Searching, state_time: 10.0, since_stimulus: 0.0, ..Default::default() };
        h.step(DT, &Stimuli::default(), &p);
        assert_eq!(h.state, Alert::Searching);
        // Below enter - margin, but held < min_hold: still holds.
        let mut q = Mind { level: 0.30, state: Alert::Searching, state_time: 0.5, ..Default::default() };
        q.step(DT, &Stimuli::default(), &p);
        assert_eq!(q.state, Alert::Searching);
        q.state_time = 2.5;
        q.step(DT, &Stimuli::default(), &p);
        assert_eq!(q.state, Alert::Suspicious);
    }

    #[test]
    fn memory_decays_back_to_unaware() {
        let p = MindParams::default();
        let mut m = Mind::default();
        let s = Stimuli { sight: 1.0, sight_pos: Some(Vec3::X), ..Default::default() };
        for _ in 0..120 {
            m.step(DT, &s, &p);
        }
        assert_eq!(m.state, Alert::Combat);
        let mut t = 0.0;
        while m.state != Alert::Unaware && t < 120.0 {
            m.step(DT, &Stimuli::default(), &p);
            t += DT;
        }
        assert_eq!(m.state, Alert::Unaware);
        assert!(t > 12.0 && t < 60.0, "forget time {t}");
        for _ in 0..120 {
            m.step(DT, &Stimuli::default(), &p);
        }
        assert!(m.last_known.is_none() && m.memory_confidence(&p) == 0.0);
    }

    #[test]
    fn hearing_alone_cannot_reach_combat_but_hit_does() {
        let p = MindParams::default();
        let mut m = Mind::default();
        for _ in 0..10 {
            m.step(DT, &Stimuli { hear_impulse: 1.0, hear_pos: Some(Vec3::Z), ..Default::default() }, &p);
        }
        assert_eq!(m.state, Alert::Alerted);
        assert!(m.level <= p.hearing_cap + 1e-6);
        assert_eq!(m.cause, Cause::Hearing);
        m.step(DT, &Stimuli { hit: Some(Vec3::Y), ..Default::default() }, &p);
        assert_eq!(m.state, Alert::Combat);
        assert_eq!(m.cause, Cause::Hit);
    }

    #[test]
    fn corpse_alerts() {
        let p = MindParams::default();
        let mut m = Mind::default();
        m.step(DT, &Stimuli { corpse: Some(Vec3::X), ..Default::default() }, &p);
        assert_eq!(m.state, Alert::Alerted);
        assert_eq!(m.cause.as_str(), "corpse");
        assert_eq!(m.last_known, Some(Vec3::X));
    }

    #[test]
    fn a_shadow_alone_stops_at_searching() {
        let p = MindParams::default();
        let mut m = Mind::default();
        let s = Stimuli { shadow: 0.3, shadow_pos: Some(Vec3::X), ..Default::default() };
        let mut t_search = None;
        for i in 0..3600 {
            m.step(DT, &s, &p);
            if m.state == Alert::Searching && t_search.is_none() {
                t_search = Some(i as f32 * DT);
            }
            assert!(m.state <= Alert::Searching && m.level <= SHADOW_CAP);
        }
        assert!(t_search.unwrap() < 2.5, "{t_search:?}");
        assert_eq!((m.cause.as_str(), m.last_known, m.provoked), ("shadow", Some(Vec3::X), false));
    }

    #[test]
    fn a_guard_who_owes_a_challenge_stays_searching_however_long_he_looks() {
        let p = MindParams { level_hold: Some(0.79), ..Default::default() };
        let mut m = Mind { level: 0.84, state: Alert::Alerted, ..Default::default() };
        for _ in 0..600 {
            m.step(DT, &Stimuli { sight: 1.0, sight_pos: Some(Vec3::X), hear_impulse: 1.0, hear_pos: Some(Vec3::X), ..Default::default() }, &p);
            assert_eq!((m.state, m.level), (Alert::Searching, 0.79));
        }
        m.fight();
        m.step(DT, &Stimuli { sight: 1.0, ..Default::default() }, &p);
        assert_eq!(m.state, Alert::Combat);
        let mut h = Mind::default();
        h.step(DT, &Stimuli { hit: Some(Vec3::X), ..Default::default() }, &p);
        assert_eq!(h.state, Alert::Combat, "a wound ends every courtesy");
    }

    #[test]
    fn a_dart_gives_a_direction_and_no_alarm() {
        let mut m = Mind::default();
        m.step(DT, &Stimuli { sting: Some(Vec3::Z), ..Default::default() }, &MindParams::default());
        assert_eq!((m.state, m.cause, m.provoked), (Alert::Suspicious, Cause::Sting, false));
    }

    #[test]
    fn deterministic() {
        let p = MindParams::default();
        let run = || {
            let mut m = Mind::default();
            for i in 0..900 {
                let x = (i as f32 * 0.37).sin().abs();
                m.step(DT, &Stimuli { sight: x * 0.2, sight_pos: Some(Vec3::splat(x)), hear_cont: 0.1 * x, ..Default::default() }, &p);
            }
            m
        };
        assert_eq!(run(), run());
    }
}
