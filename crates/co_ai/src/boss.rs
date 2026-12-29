//! GOLIATH, the mission-11 robot boss (wave 5 D7, lane TACTICS4). Pure rules + a small state machine; the client
//! (`plugins/bots.rs::boss_brain`) feeds it `RobotState` (CHAR5 writes hp / attached) and turns its output into
//! movement, `ShotFired`s from the arm that still exists, stomp / charge `BodyHit`s and `RobotState.phase`.
//!
//! * Phases (`RobotState.phase`): 0 ARMOURED (all plates on, or < 3 lost), 1 PLATES OFF (>= 3 plates gone),
//!   2 CRIPPLED (a limb severed), 3 CORE EXPOSED / BERSERK (chest plate gone or structure < 35 %), 4 DOWN.
//!   Higher phases win (a robot with its chest open AND an arm lost is 3).
//! * Part loss: arm lost = that arm's cannon is gone (no attack that needs it), leg lost = crawls (no stomp, no
//!   charge, 0.45 m/s), both arms lost = only stomp/charge (or nothing when crawling: it drags itself at you).
//! * Every attack is TELEGRAPHED: a wind-up (0.6-1.4 s, shorter when berserk) before any damage, published as
//!   `Out::attack` + `Out::windup01` (FX6 glow / CHAR5 pose / HUD), then the active part, then a recovery window
//!   in which it does not attack (the player's opening).
use co_core::{RobotPart, Vec3};

pub const N: usize = RobotPart::COUNT;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Attack {
    #[default]
    None,
    /// Left-arm cannon burst (needs ArmL).
    CannonL,
    /// Right-arm cannon burst (needs ArmR).
    CannonR,
    /// Ground stomp shockwave, close range (needs both legs).
    Stomp,
    /// Straight-line charge (needs both legs), locked direction at the end of the wind-up.
    Charge,
    /// Berserk sweep: every remaining arm sprays a 70-degree arc (phase 3, needs an arm).
    Sweep,
}

impl Attack {
    /// Telemetry / FX code (0 none .. 5 sweep).
    pub fn code(self) -> u8 {
        match self {
            Attack::None => 0,
            Attack::CannonL => 1,
            Attack::CannonR => 2,
            Attack::Stomp => 3,
            Attack::Charge => 4,
            Attack::Sweep => 5,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Attack::None => "none",
            Attack::CannonL => "cannon L",
            Attack::CannonR => "cannon R",
            Attack::Stomp => "stomp",
            Attack::Charge => "charge",
            Attack::Sweep => "sweep",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mobility {
    Walk,
    /// A leg is gone: drags itself on its arms / stump.
    Crawl,
}

pub fn alive(attached: &[bool; N], hp: &[f32; N]) -> bool {
    // CHAR5's death signal is the core coming off (`attached[Core] == false`); hp is the backup.
    attached[RobotPart::Core.index()] && hp[RobotPart::Core.index()] > 0.0 && hp[RobotPart::Torso.index()] > 0.0
}

pub fn has(attached: &[bool; N], p: RobotPart) -> bool {
    attached[p.index()]
}

pub fn plates_lost(attached: &[bool; N]) -> usize {
    RobotPart::ALL.iter().filter(|p| p.is_plate() && !attached[p.index()]).count()
}

pub fn health01(hp: &[f32; N]) -> f32 {
    let (mut left, mut total) = (0.0, 0.0);
    for p in RobotPart::ALL.into_iter().filter(|p| !p.is_plate()) {
        left += hp[p.index()].max(0.0);
        total += p.base_hp();
    }
    if total > 0.0 { left / total } else { 0.0 }
}

pub fn phase(attached: &[bool; N], hp: &[f32; N]) -> u8 {
    if !alive(attached, hp) {
        4
    } else if health01(hp) < 0.35 || (!has(attached, RobotPart::PlateChest) && (limb_lost(attached) || plates_lost(attached) >= 3)) {
        // Core open AFTER the armour stage is broken (a chest plate shot off first only exposes the weak point).
        3
    } else if limb_lost(attached) {
        2
    } else if plates_lost(attached) >= 3 {
        1
    } else {
        0
    }
}

pub fn limb_lost(attached: &[bool; N]) -> bool {
    RobotPart::ALL.iter().any(|p| p.is_limb() && !attached[p.index()])
}

pub fn phase_name(p: u8) -> &'static str {
    match p {
        0 => "ARMOURED",
        1 => "PLATES OFF",
        2 => "CRIPPLED",
        3 => "CORE EXPOSED",
        _ => "DOWN",
    }
}

pub fn mobility(attached: &[bool; N]) -> Mobility {
    if has(attached, RobotPart::LegL) && has(attached, RobotPart::LegR) { Mobility::Walk } else { Mobility::Crawl }
}

/// Ground speed while closing in (m/s).
pub fn move_speed(m: Mobility, phase: u8) -> f32 {
    match m {
        Mobility::Crawl => 0.6,
        Mobility::Walk if phase >= 3 => 2.0,
        Mobility::Walk => 1.3,
    }
}

/// Structural parts the player can damage directly right now (their plate is gone): FX6 marks them, HUD lists them.
/// The core and head are always the real weak points; limbs become targets once their plate is gone.
pub fn weak_points(attached: &[bool; N]) -> Vec<RobotPart> {
    RobotPart::ALL
        .into_iter()
        .filter(|p| !p.is_plate() && attached[p.index()] && p.plate().is_some_and(|pl| !attached[pl.index()]))
        .collect()
}

/// Suggested damage multiplier for CHAR5's damage path: a weak point (exposed core / head) takes x2.5, an exposed
/// limb x1.4, a part still under its plate x0 (the plate absorbs), everything else x1.
pub fn damage_mult(part: RobotPart, attached: &[bool; N]) -> f32 {
    if part.is_plate() {
        return 1.0;
    }
    match part.plate() {
        Some(pl) if attached[pl.index()] => 0.0,
        Some(_) if matches!(part, RobotPart::Core | RobotPart::Head) => 2.5,
        Some(_) => 1.4,
        None => 1.0,
    }
}

pub fn can_use(a: Attack, attached: &[bool; N], phase: u8) -> bool {
    let legs = mobility(attached) == Mobility::Walk;
    match a {
        Attack::None => true,
        Attack::CannonL => has(attached, RobotPart::ArmL),
        Attack::CannonR => has(attached, RobotPart::ArmR),
        Attack::Stomp | Attack::Charge => legs,
        Attack::Sweep => phase >= 3 && (has(attached, RobotPart::ArmL) || has(attached, RobotPart::ArmR)),
    }
}

/// Wind-up (telegraph) seconds; berserk (phase 3) is 30 % quicker but never under 0.55 s.
pub fn windup_s(a: Attack, phase: u8) -> f32 {
    let base: f32 = match a {
        Attack::None => 0.0,
        Attack::CannonL | Attack::CannonR => 0.9,
        Attack::Stomp => 1.1,
        Attack::Charge => 1.0,
        Attack::Sweep => 1.4,
    };
    if phase >= 3 { (base * 0.7).max(0.55) } else { base }
}

/// Active seconds (firing / charging / the stomp itself).
pub fn active_s(a: Attack) -> f32 {
    match a {
        Attack::None => 0.0,
        Attack::CannonL | Attack::CannonR => 0.84,
        Attack::Stomp => 0.15,
        Attack::Charge => 1.6,
        Attack::Sweep => 1.8,
    }
}

/// Recovery seconds after an attack (the player's opening).
pub fn recover_s(a: Attack, phase: u8) -> f32 {
    let base = match a {
        Attack::None => 0.0,
        Attack::CannonL | Attack::CannonR => 1.0,
        Attack::Stomp => 1.3,
        Attack::Charge => 1.8,
        Attack::Sweep => 1.6,
    };
    if phase >= 3 { base * 0.75 } else { base }
}

/// Seconds between rounds while a cannon / the sweep fires.
pub const ROUND_S: f32 = 0.12;
/// Stomp shockwave radius (m) and charge contact radius (m).
pub const STOMP_R: f32 = 5.0;
pub const CHARGE_HIT_R: f32 = 1.4;
pub const CHARGE_SPEED: f32 = 6.5;
/// Engage ranges.
pub const STOMP_MAX: f32 = 4.5;
pub const CHARGE_MIN: f32 = 6.0;
pub const CHARGE_MAX: f32 = 18.0;
pub const CANNON_MAX: f32 = 45.0;

/// Pick the next attack: deterministic given `roll` in [0, 1). `last` avoids repeating the same attack 3 times.
pub fn choose(dist: f32, los: bool, attached: &[bool; N], phase: u8, roll: f32, last: Attack, repeats: u32) -> Attack {
    let ok = |a: Attack| can_use(a, attached, phase) && !(a == last && repeats >= 2);
    if dist <= STOMP_MAX && ok(Attack::Stomp) {
        return Attack::Stomp;
    }
    if los && phase >= 3 && ok(Attack::Sweep) && roll < 0.45 {
        return Attack::Sweep;
    }
    if (CHARGE_MIN..=CHARGE_MAX).contains(&dist) && ok(Attack::Charge) && roll > 0.7 {
        return Attack::Charge;
    }
    if los && dist <= CANNON_MAX {
        let (first, second) = if roll < 0.5 { (Attack::CannonL, Attack::CannonR) } else { (Attack::CannonR, Attack::CannonL) };
        // Alternate arms when both exist (no 3rd repeat).
        for a in [first, second] {
            if ok(a) {
                return a;
            }
        }
    }
    if (CHARGE_MIN..=CHARGE_MAX).contains(&dist) && ok(Attack::Charge) {
        return Attack::Charge;
    }
    Attack::None
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Stage {
    #[default]
    Approach,
    Windup,
    Active,
    Recover,
}

/// Beyond this his sensors do not make a man out, m.
pub const SEE_MAX: f32 = 45.0;
/// What he saw himself counts more than a hit or an alarm for this long, s.
const FRESH_S: f32 = 2.0;
/// He stands at the place and sees nobody: after this long it is only a place again, s.
const GIVE_UP_S: f32 = 2.5;

/// Where he thinks the agent is (gate 8.2). `boss_brain` steers and aims by this and never by the true position.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Belief {
    pub at: Option<Vec3>,
    /// Seconds since he learned it.
    pub age: f32,
    /// He has him before his eyes now.
    pub sees: bool,
}

impl Belief {
    /// One frame. `seen` = the agent's place, only if there is a clear line; `heard` = the place of a noise of his; `told` = a
    /// guess or somebody else's word (the way a round came from, the alarm).
    pub fn step(&mut self, dt: f32, me: Vec3, seen: Option<Vec3>, heard: Option<Vec3>, told: Option<Vec3>) {
        self.age += dt;
        self.sees = seen.is_some();
        let old = self.at.is_none() || self.age > FRESH_S;
        if let Some(p) = seen.or(heard).or(told.filter(|_| old)) {
            (self.at, self.age) = (Some(p), 0.0);
        } else if self.age > GIVE_UP_S && self.at.is_some_and(|p| p.distance(me) < STOMP_MAX) {
            self.at = None;
        }
    }
}

/// Per-frame input for the state machine.
#[derive(Clone, Copy, Debug)]
pub struct In {
    pub dt: f32,
    pub pos: Vec3,
    pub target: Vec3,
    /// Clear line from the robot's sensor head to the target.
    pub los: bool,
    /// The boss has noticed the player (intro over).
    pub engaged: bool,
    pub roll: f32,
}

/// Per-frame output.
#[derive(Clone, Copy, Debug, Default)]
pub struct Out {
    pub stage: Stage,
    pub attack: Attack,
    /// 0..1 progress of the telegraph (1 = about to hit); 0 outside the wind-up.
    pub windup01: f32,
    /// Fire this many rounds this frame (cannon / sweep), from the arms that exist.
    pub rounds: u32,
    /// The stomp lands this frame (shockwave at the robot's feet, `STOMP_R`).
    pub stomp: bool,
    /// Desired ground velocity direction (unit, horizontal) and speed this frame.
    pub move_dir: Vec3,
    pub speed: f32,
    /// Sweep yaw offset (radians, -0.6..0.6) for this frame's rounds.
    pub sweep: f32,
}

/// GOLIATH's brain memory.
#[derive(Clone, Copy, Debug, Default)]
pub struct Brain {
    pub stage: Stage,
    pub attack: Attack,
    pub t: f32,
    pub last: Attack,
    pub repeats: u32,
    pub round_acc: f32,
    /// Charge direction locked at the end of the wind-up.
    pub charge_dir: Vec3,
    /// Attack counts by code (telemetry / tests).
    pub done: [u32; 6],
    pub windups: u32,
}

impl Brain {
    pub fn step(&mut self, i: &In, attached: &[bool; N], hp: &[f32; N]) -> Out {
        let ph = phase(attached, hp);
        let mut o = Out { stage: self.stage, attack: self.attack, ..Default::default() };
        if ph >= 4 {
            *self = Brain { done: self.done, windups: self.windups, ..Default::default() };
            return Out::default();
        }
        let to = (i.target - i.pos).with_y(0.0);
        let dist = to.length();
        let dir = to.normalize_or_zero();
        let mob = mobility(attached);
        self.t += i.dt;
        match self.stage {
            Stage::Approach => {
                if !i.engaged {
                    return o;
                }
                let a = choose(dist, i.los, attached, ph, i.roll, self.last, self.repeats);
                if a != Attack::None {
                    self.repeats = if a == self.last { self.repeats + 1 } else { 0 };
                    self.last = a;
                    self.attack = a;
                    self.stage = Stage::Windup;
                    self.t = 0.0;
                    self.windups += 1;
                } else {
                    // Close in (cannon range / line of sight), slower when crawling.
                    o.move_dir = dir;
                    o.speed = if dist > 3.0 { move_speed(mob, ph) } else { 0.0 };
                }
            }
            Stage::Windup => {
                let w = windup_s(self.attack, ph);
                o.windup01 = (self.t / w.max(1e-3)).min(1.0);
                // The part needed for the attack was shot off mid-telegraph: the attack fizzles.
                if !can_use(self.attack, attached, ph) {
                    self.stage = Stage::Recover;
                    self.t = 0.0;
                } else if self.t >= w {
                    self.stage = Stage::Active;
                    self.t = 0.0;
                    self.round_acc = ROUND_S; // first round on the first active frame
                    self.charge_dir = dir;
                }
            }
            Stage::Active => {
                let a = self.attack;
                if !can_use(a, attached, ph) {
                    self.stage = Stage::Recover;
                    self.t = 0.0;
                } else {
                    match a {
                        Attack::CannonL | Attack::CannonR | Attack::Sweep => {
                            self.round_acc += i.dt;
                            while self.round_acc >= ROUND_S {
                                self.round_acc -= ROUND_S;
                                o.rounds += 1;
                            }
                            if a == Attack::Sweep {
                                o.sweep = -0.6 + 1.2 * (self.t / active_s(a)).min(1.0);
                            }
                        }
                        Attack::Stomp => {
                            if self.t - i.dt <= 0.0 {
                                o.stomp = true;
                            }
                        }
                        Attack::Charge => {
                            o.move_dir = self.charge_dir;
                            o.speed = CHARGE_SPEED;
                        }
                        Attack::None => {}
                    }
                    if self.t >= active_s(a) {
                        self.done[a.code() as usize] += 1;
                        self.stage = Stage::Recover;
                        self.t = 0.0;
                    }
                }
            }
            Stage::Recover => {
                // Keeps coming between attacks (slower than the approach): a walking threat, never a turret.
                if dist > 6.0 && i.engaged {
                    o.move_dir = dir;
                    o.speed = move_speed(mob, ph) * 0.6;
                }
                if self.t >= recover_s(self.attack, ph) {
                    self.stage = Stage::Approach;
                    self.attack = Attack::None;
                    self.t = 0.0;
                }
            }
        }
        o.stage = self.stage;
        o.attack = self.attack;
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> ([bool; N], [f32; N]) {
        ([true; N], RobotPart::ALL.map(|p| p.base_hp()))
    }
    fn off(a: &mut [bool; N], hp: &mut [f32; N], p: RobotPart) {
        a[p.index()] = false;
        hp[p.index()] = 0.0;
    }

    #[test]
    fn phases_follow_part_loss() {
        let (mut a, mut hp) = fresh();
        assert_eq!(phase(&a, &hp), 0);
        off(&mut a, &mut hp, RobotPart::PlateHead);
        off(&mut a, &mut hp, RobotPart::PlateShoulderL);
        assert_eq!(phase(&a, &hp), 0);
        off(&mut a, &mut hp, RobotPart::PlateThighR);
        assert_eq!(phase(&a, &hp), 1);
        off(&mut a, &mut hp, RobotPart::ArmL);
        assert_eq!(phase(&a, &hp), 2);
        off(&mut a, &mut hp, RobotPart::PlateChest);
        assert_eq!(phase(&a, &hp), 3);
        // Chest plate first (CHAR5's test order): weak point open, but still the armoured phase.
        let (mut a2, mut hp2) = fresh();
        off(&mut a2, &mut hp2, RobotPart::PlateChest);
        assert_eq!(phase(&a2, &hp2), 0);
        assert_eq!(weak_points(&a2), vec![RobotPart::Core]);
        hp[RobotPart::Core.index()] = 0.0;
        assert_eq!(phase(&a, &hp), 4);
        assert_eq!(phase_name(3), "CORE EXPOSED");
    }

    #[test]
    fn he_believes_his_eyes_first_and_forgets_an_empty_place() {
        let (a, b, c) = (Vec3::X * 20.0, Vec3::Z * 20.0, Vec3::X * -20.0);
        let mut m = Belief::default();
        m.step(0.1, Vec3::ZERO, None, None, None);
        assert_eq!(m.at, None);
        m.step(0.1, Vec3::ZERO, Some(a), Some(b), Some(c));
        assert_eq!((m.at, m.sees), (Some(a), true));
        m.step(0.1, Vec3::ZERO, None, None, Some(c));
        assert_eq!((m.at, m.sees), (Some(a), false), "a guess does not beat what he just saw");
        m.step(0.1, Vec3::ZERO, None, Some(b), None);
        assert_eq!(m.at, Some(b), "a sound does");
        m.step(3.0, Vec3::ZERO, None, None, Some(c));
        assert_eq!(m.at, Some(c));
        m.step(60.0, Vec3::ZERO, None, None, None);
        assert_eq!(m.at, Some(c), "he has not been there yet");
        m.step(0.1, c + Vec3::X * 2.0, None, None, None);
        assert_eq!(m.at, None, "nobody here");
    }

    #[test]
    fn lost_arm_loses_its_weapon_and_lost_leg_crawls() {
        let (mut a, mut hp) = fresh();
        assert!(can_use(Attack::CannonL, &a, 0) && can_use(Attack::Stomp, &a, 0));
        off(&mut a, &mut hp, RobotPart::ArmL);
        assert!(!can_use(Attack::CannonL, &a, 2) && can_use(Attack::CannonR, &a, 2));
        for r in 0..20 {
            let at = choose(20.0, true, &a, 2, r as f32 / 20.0, Attack::None, 0);
            assert_ne!(at, Attack::CannonL);
        }
        off(&mut a, &mut hp, RobotPart::LegR);
        assert_eq!(mobility(&a), Mobility::Crawl);
        assert!(move_speed(Mobility::Crawl, 2) <= 0.6);
        assert!(!can_use(Attack::Stomp, &a, 2) && !can_use(Attack::Charge, &a, 2));
        assert_eq!(choose(2.0, true, &a, 2, 0.1, Attack::None, 0), Attack::CannonR, "crawling: no stomp, shoots");
        off(&mut a, &mut hp, RobotPart::ArmR);
        assert_eq!(choose(10.0, true, &a, 2, 0.9, Attack::None, 0), Attack::None, "no arms, no legs: nothing left");
    }

    #[test]
    fn weak_points_open_when_plates_fall() {
        let (mut a, mut hp) = fresh();
        assert!(weak_points(&a).is_empty());
        assert_eq!(damage_mult(RobotPart::Core, &a), 0.0);
        off(&mut a, &mut hp, RobotPart::PlateChest);
        assert_eq!(weak_points(&a), vec![RobotPart::Core]);
        assert_eq!(damage_mult(RobotPart::Core, &a), 2.5);
        off(&mut a, &mut hp, RobotPart::PlateThighL);
        assert!(weak_points(&a).contains(&RobotPart::LegL));
        assert_eq!(damage_mult(RobotPart::LegL, &a), 1.4);
    }

    #[test]
    fn every_attack_is_telegraphed_before_damage_and_followed_by_an_opening() {
        let (a, hp) = fresh();
        let mut b = Brain::default();
        let mut first_damage = None;
        let mut windup_seen = 0.0f32;
        let mut t = 0.0;
        let mut stages = Vec::new();
        for f in 0..900 {
            let i = In { dt: 1.0 / 60.0, pos: Vec3::ZERO, target: Vec3::new(0.0, 0.0, -15.0), los: true, engaged: true, roll: ((f * 37) % 100) as f32 / 100.0 };
            let o = b.step(&i, &a, &hp);
            t += i.dt;
            if o.windup01 > 0.0 {
                windup_seen = windup_seen.max(o.windup01);
            }
            if (o.rounds > 0 || o.stomp) && first_damage.is_none() {
                first_damage = Some(t);
                assert!(windup_seen > 0.95, "damage before a full telegraph");
            }
            if stages.last() != Some(&o.stage) {
                stages.push(o.stage);
            }
        }
        assert!(first_damage.unwrap() >= windup_s(Attack::CannonL, 0) - 0.02);
        // Approach -> Windup -> Active -> Recover cycles repeat.
        assert!(stages.windows(4).any(|w| w == [Stage::Approach, Stage::Windup, Stage::Active, Stage::Recover]));
        assert!(b.done.iter().sum::<u32>() >= 3, "{:?}", b.done);
        // It closes in between attacks.
        let o = Brain { stage: Stage::Recover, attack: Attack::CannonL, ..Default::default() }.step(&In { dt: 0.016, pos: Vec3::ZERO, target: Vec3::new(0.0, 0.0, -20.0), los: true, engaged: true, roll: 0.5 }, &a, &hp);
        assert!(o.speed > 0.5 && o.move_dir.z < -0.9);
    }

    #[test]
    fn arm_shot_off_mid_windup_fizzles() {
        let (mut a, mut hp) = fresh();
        let mut b = Brain::default();
        let i = In { dt: 0.05, pos: Vec3::ZERO, target: Vec3::new(0.0, 0.0, -20.0), los: true, engaged: true, roll: 0.1 };
        b.step(&i, &a, &hp);
        assert_eq!(b.stage, Stage::Windup);
        let arm = if b.attack == Attack::CannonL { RobotPart::ArmL } else { RobotPart::ArmR };
        off(&mut a, &mut hp, arm);
        let o = b.step(&i, &a, &hp);
        assert_eq!(o.stage, Stage::Recover);
        assert_eq!(o.rounds, 0);
    }

    #[test]
    fn berserk_is_faster_but_still_readable() {
        for at in [Attack::CannonL, Attack::Stomp, Attack::Charge, Attack::Sweep] {
            assert!(windup_s(at, 3) < windup_s(at, 0));
            assert!(windup_s(at, 3) >= 0.55);
        }
    }
}
