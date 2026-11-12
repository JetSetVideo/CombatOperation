//! Health: delayed regeneration toward a cap that drops a little after every full
//! recovery (owner's rule: "health recovers after a while but a little less each time"),
//! and region injuries that outlive the hit (leg -> limp, arm/hand -> sway).
//!
//! ```text
//! regen starts when since_damage >= delay_s, hp += rate_hp_s * dt, clamped to regen_cap
//! a CYCLE completes when a regen that healed >= min_heal_hp reaches the cap:
//!     regen_cap = max(regen_cap - cap_drop_frac * max, cap_floor_frac * max), regen_cycles += 1
//! (scratches below min_heal_hp heal without costing the cap)
//! injury[region] += damage * INJURY_PER_HP[region] (clamped 0..1); injuries heal at
//!     injury_heal_per_s only while regenerating, down to scar = 0.25 * peak
//! limp_speed = 1 - 0.45 * leg_injury
//! ```
use co_core::{BodyPart, BodyRegion};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegenConfig {
    pub delay_s: f32,
    pub rate_hp_s: f32,
    pub cap_drop_frac: f32,
    pub cap_floor_frac: f32,
    pub min_heal_hp: f32,
    pub injury_heal_per_s: f32,
}

impl Default for RegenConfig {
    fn default() -> Self {
        Self { delay_s: 5.0, rate_hp_s: 10.0, cap_drop_frac: 0.06, cap_floor_frac: 0.45, min_heal_hp: 8.0, injury_heal_per_s: 0.03 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vitals {
    pub hp: f32,
    pub max: f32,
    pub regen_cap: f32,
    pub regen_cycles: u32,
    pub since_damage: f32,
    pub alive: bool,
    /// HP healed so far in the current regen run.
    pub healed_this_run: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self { hp: 100.0, max: 100.0, regen_cap: 100.0, regen_cycles: 0, since_damage: 99.0, alive: true, healed_this_run: 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VitalEvent {
    None,
    Died,
    CycleComplete,
}

impl Vitals {
    pub fn damage(&mut self, dmg: f32) -> VitalEvent {
        if !self.alive || dmg <= 0.0 {
            return VitalEvent::None;
        }
        self.hp -= dmg;
        self.since_damage = 0.0;
        self.healed_this_run = 0.0;
        if self.hp <= 0.0 {
            self.hp = 0.0;
            self.alive = false;
            return VitalEvent::Died;
        }
        VitalEvent::None
    }

    pub fn regenerating(&self, cfg: &RegenConfig) -> bool {
        self.alive && self.since_damage >= cfg.delay_s && self.hp < self.regen_cap
    }

    pub fn step(&mut self, cfg: &RegenConfig, dt: f32) -> VitalEvent {
        self.since_damage += dt;
        if !self.regenerating(cfg) {
            return VitalEvent::None;
        }
        let before = self.hp;
        self.hp = (self.hp + cfg.rate_hp_s * dt).min(self.regen_cap);
        self.healed_this_run += self.hp - before;
        if self.hp >= self.regen_cap {
            let counted = self.healed_this_run >= cfg.min_heal_hp;
            self.healed_this_run = 0.0;
            if counted {
                self.regen_cycles += 1;
                self.regen_cap = (self.regen_cap - cfg.cap_drop_frac * self.max).max(cfg.cap_floor_frac * self.max);
                return VitalEvent::CycleComplete;
            }
        }
        VitalEvent::None
    }
}

/// Lingering injuries per region, 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Injuries {
    pub leg: f32,
    pub arm: f32,
    pub hand: f32,
    pub head: f32,
    pub torso: f32,
    peak_leg: f32,
    peak_arm: f32,
    peak_hand: f32,
}

impl Injuries {
    pub fn hit(&mut self, part: BodyPart, damage: f32) {
        use BodyPart::*;
        let d = damage.max(0.0);
        match part {
            HandL | HandR | FingersL | FingersR => {
                self.hand = (self.hand + d / 30.0).min(1.0);
                self.peak_hand = self.peak_hand.max(self.hand);
            }
            _ => match part.region() {
                BodyRegion::Leg => {
                    self.leg = (self.leg + d / 40.0).min(1.0);
                    self.peak_leg = self.peak_leg.max(self.leg);
                }
                BodyRegion::Arm => {
                    self.arm = (self.arm + d / 40.0).min(1.0);
                    self.peak_arm = self.peak_arm.max(self.arm);
                }
                BodyRegion::Head => self.head = (self.head + d / 30.0).min(1.0),
                BodyRegion::Torso | BodyRegion::Pelvis => self.torso = (self.torso + d / 60.0).min(1.0),
            },
        }
    }

    /// Heal while regenerating; leaves a scar of 25% of the worst value.
    pub fn heal(&mut self, rate: f32, dt: f32) {
        let h = rate * dt;
        self.leg = (self.leg - h).max(0.25 * self.peak_leg);
        self.arm = (self.arm - h).max(0.25 * self.peak_arm);
        self.hand = (self.hand - h).max(0.25 * self.peak_hand);
        self.head = (self.head - h).max(0.0);
        self.torso = (self.torso - h).max(0.0);
    }

    pub fn limp_speed(&self) -> f32 {
        1.0 - 0.45 * self.leg.clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Damage -> full recovery, repeated: the cap must strictly drop each cycle until
    /// it reaches the floor, then stay there.
    #[test]
    fn regen_cap_strictly_decreasing_and_floored() {
        let cfg = RegenConfig::default();
        let mut v = Vitals::default();
        let mut caps = vec![v.regen_cap];
        for _cycle in 0..15 {
            v.damage(30.0);
            let mut done = false;
            for _ in 0..(60 * 30) {
                if v.step(&cfg, 1.0 / 60.0) == VitalEvent::CycleComplete {
                    done = true;
                    break;
                }
            }
            let floored = (v.regen_cap - cfg.cap_floor_frac * v.max).abs() < 1e-4;
            assert!(done || floored, "cycle did not complete");
            caps.push(v.regen_cap);
        }
        let floor = cfg.cap_floor_frac * 100.0;
        for w in caps.windows(2) {
            if w[0] > floor + 1e-4 {
                assert!(w[1] < w[0], "cap not strictly decreasing: {caps:?}");
            } else {
                assert!((w[1] - floor).abs() < 1e-4, "cap went below/above floor: {caps:?}");
            }
        }
        assert!((caps.last().unwrap() - floor).abs() < 1e-4);
        assert!(caps.iter().all(|c| *c >= floor - 1e-4));
    }

    #[test]
    fn regen_waits_for_delay_and_scratches_are_free() {
        let cfg = RegenConfig::default();
        let mut v = Vitals::default();
        v.damage(5.0);
        for _ in 0..(60 * 4) {
            v.step(&cfg, 1.0 / 60.0);
        }
        assert_eq!(v.hp, 95.0, "no regen before delay");
        for _ in 0..(60 * 3) {
            v.step(&cfg, 1.0 / 60.0);
        }
        assert_eq!(v.hp, 100.0);
        assert_eq!(v.regen_cap, 100.0, "a 5 hp scratch does not cost the cap");
    }

    #[test]
    fn injuries_by_region() {
        let mut i = Injuries::default();
        i.hit(BodyPart::KneeL, 20.0);
        assert!(i.limp_speed() < 1.0 && i.arm == 0.0);
        i.hit(BodyPart::LowerArmR, 20.0);
        i.hit(BodyPart::FingersL, 10.0);
        assert!(i.arm > 0.0 && i.hand > 0.0);
        let leg = i.leg;
        i.heal(0.03, 100.0);
        assert!((i.leg - 0.25 * leg).abs() < 1e-6, "scar stays");
    }
}
