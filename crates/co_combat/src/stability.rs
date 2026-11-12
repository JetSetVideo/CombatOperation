//! Reticle stability: the body and the mind decide where the bullet goes.
//!
//! `stability(&StabilityInput) -> Stability { spread_deg, sway_amp_deg, sway_freq_hz }`
//!
//! ## Spread (cone half-angle, degrees)
//! ```text
//! aim_cone = accuracy + (1 - ads) * hip_extra                (hip_extra = 1.4 + 1.0*L + 0.10*m)
//! F_stance = Stand 1.00 | Crouch 0.75 | Prone 0.50
//! F_motion = 1 + 0.28*speed + 1.8*airborne + 1.2*landing_tension
//! F_body   = 1 + 1.0*(1 - balance) + 0.6*(1 - foot_contact)
//! pain'    = pain * (1 - 0.5*adrenaline)                     (adrenaline masks pain)
//! F_physio = 1 + 0.5*fatigue + 0.7*pain' + 0.9*suppression + 0.8*arm_injury + 0.5*hand_injury
//! F_mass   = 1 + 0.025*m + 0.15*L                             (inertia of the gun in the hands)
//! F_breath = 1 + 0.30*(1 - breath) - (holding && breath > 0 ? 0.15*ads : 0)
//! F_mind   = Calm 1.00 | Focused 0.92 | Stressed 1.12 | Panicked 1.35   (Yerkes-Dodson)
//! spread   = aim_cone * F_stance * F_motion * F_body * F_physio * F_mass * F_breath * F_mind
//!          + bloom * (1 - 0.3*ads)
//! ```
//! Every stressor (speed, airborne, landing tension, 1-balance, 1-foot_contact,
//! fatigue, pain, suppression, arm/hand injury, weapon mass/length, breath debt, bloom)
//! only ever multiplies by >= 1 or adds >= 0, so spread is monotonic in each one.
//! ADS lowers both the aim cone and the bloom term. Adrenaline is NOT a stressor:
//! it masks pain (spread non-increasing in it) but speeds up the tremor (sway freq).
//!
//! ## Sway (reticle wander, Lissajous drawn by the client)
//! ```text
//! amp  = (0.12 + 0.05*m + 0.10*L) * S_stance * (1 - 0.35*ads)
//!        * (1 + 1.6*fatigue + 0.8*pain' + 0.6*suppression + 1.5*arm_injury + 0.6*hand_injury
//!             + 0.12*speed + 0.8*(1 - balance) + 1.0*airborne + 0.8*landing_tension)
//!        * (holding && breath > 0 ? 0.25 : 1) * (1 + 0.8*(1 - breath)) * load_sway
//! S_stance = Stand 1.0 | Crouch 0.7 | Prone 0.4
//! freq = (0.30 + 0.5*fatigue + 0.6*adrenaline + 0.4*suppression + 0.3*pain) * (holding ? 0.5 : 1)
//! ```
use crate::mind::StateOfMind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StanceK {
    #[default]
    Stand,
    Crouch,
    Prone,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StabilityInput {
    pub stance: StanceK,
    /// Horizontal speed, m/s.
    pub speed: f32,
    pub airborne: bool,
    /// 0..1 compression of the legs right after a landing.
    pub landing_tension: f32,
    /// 0..1, 1 = stable.
    pub balance: f32,
    /// 0..1, 1 = both feet planted.
    pub foot_contact: f32,
    pub fatigue: f32,
    pub pain: f32,
    pub suppression: f32,
    pub adrenaline: f32,
    pub arm_injury: f32,
    pub hand_injury: f32,
    /// Breath stamina 0..1 (1 = full lungs).
    pub breath: f32,
    pub holding_breath: bool,
    pub weapon_mass: f32,
    pub weapon_length: f32,
    pub accuracy_deg: f32,
    pub hip_extra_deg: f32,
    pub ads: f32,
    /// Recoil bloom in degrees (from `RecoilState`).
    pub bloom_deg: f32,
    pub mind: StateOfMind,
    /// Loadout sway multiplier (`MovementModifiers::sway`).
    pub load_sway: f32,
}

impl Default for StabilityInput {
    fn default() -> Self {
        Self {
            stance: StanceK::Stand,
            speed: 0.0,
            airborne: false,
            landing_tension: 0.0,
            balance: 1.0,
            foot_contact: 1.0,
            fatigue: 0.0,
            pain: 0.0,
            suppression: 0.0,
            adrenaline: 0.0,
            arm_injury: 0.0,
            hand_injury: 0.0,
            breath: 1.0,
            holding_breath: false,
            weapon_mass: 3.4,
            weapon_length: 0.99,
            accuracy_deg: 0.4,
            hip_extra_deg: 1.4 + 0.99 + 0.34,
            ads: 0.0,
            bloom_deg: 0.0,
            mind: StateOfMind::Calm,
            load_sway: 1.0,
        }
    }
}

impl StabilityInput {
    pub fn with_weapon(mut self, d: &crate::weapons::WeaponDef) -> Self {
        self.weapon_mass = d.mass_kg;
        self.weapon_length = d.length_m;
        self.accuracy_deg = d.accuracy_deg;
        self.hip_extra_deg = d.hip_extra_deg();
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stability {
    pub spread_deg: f32,
    pub sway_amp_deg: f32,
    pub sway_freq_hz: f32,
}

fn c01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

pub fn stability(i: &StabilityInput) -> Stability {
    let ads = c01(i.ads);
    let air = if i.airborne { 1.0 } else { 0.0 };
    let pain = c01(i.pain) * (1.0 - 0.5 * c01(i.adrenaline));
    let (f_stance, s_stance) = match i.stance {
        StanceK::Stand => (1.0, 1.0),
        StanceK::Crouch => (0.75, 0.7),
        StanceK::Prone => (0.5, 0.4),
    };
    let speed = i.speed.max(0.0);
    let lt = c01(i.landing_tension);
    let unbal = 1.0 - c01(i.balance);
    let unfoot = 1.0 - c01(i.foot_contact);
    let breath = c01(i.breath);
    let holding = i.holding_breath && breath > 0.0;

    let aim_cone = i.accuracy_deg.max(0.0) + (1.0 - ads) * i.hip_extra_deg.max(0.0);
    let f_motion = 1.0 + 0.28 * speed + 1.8 * air + 1.2 * lt;
    let f_body = 1.0 + 1.0 * unbal + 0.6 * unfoot;
    let f_physio = 1.0 + 0.5 * c01(i.fatigue) + 0.7 * pain + 0.9 * c01(i.suppression) + 0.8 * c01(i.arm_injury) + 0.5 * c01(i.hand_injury);
    let f_mass = 1.0 + 0.025 * i.weapon_mass.max(0.0) + 0.15 * i.weapon_length.max(0.0);
    let f_breath = 1.0 + 0.30 * (1.0 - breath) - if holding { 0.15 * ads } else { 0.0 };
    let f_mind = i.mind.spread_factor();
    let spread = aim_cone * f_stance * f_motion * f_body * f_physio * f_mass * f_breath * f_mind + i.bloom_deg.max(0.0) * (1.0 - 0.3 * ads);

    let amp_base = (0.12 + 0.05 * i.weapon_mass.max(0.0) + 0.10 * i.weapon_length.max(0.0)) * s_stance * (1.0 - 0.35 * ads);
    let amp_stress = 1.0
        + 1.6 * c01(i.fatigue)
        + 0.8 * pain
        + 0.6 * c01(i.suppression)
        + 1.5 * c01(i.arm_injury)
        + 0.6 * c01(i.hand_injury)
        + 0.12 * speed
        + 0.8 * unbal
        + 1.0 * air
        + 0.8 * lt;
    let amp = amp_base * amp_stress * if holding { 0.25 } else { 1.0 } * (1.0 + 0.8 * (1.0 - breath)) * i.load_sway.max(1.0);
    let freq = (0.30 + 0.5 * c01(i.fatigue) + 0.6 * c01(i.adrenaline) + 0.4 * c01(i.suppression) + 0.3 * c01(i.pain)) * if holding { 0.5 } else { 1.0 };
    Stability { spread_deg: spread + 0.03, sway_amp_deg: amp, sway_freq_hz: freq }
}

/// Lissajous sway offset (deg) at time `t` for the current amplitude/frequency.
/// Integrate the phase in the client (`phase += TAU * freq * dt`) so frequency
/// changes never jump the reticle.
pub fn sway_offset(phase: f32, amp: f32) -> (f32, f32) {
    (phase.sin() * amp, (2.0 * phase + 0.7).sin() * amp * 0.6)
}

// ---------------------------------------------------------------- breath

/// Breath hold: holding drains `breath` at DRAIN/s; releasing (or running dry)
/// refills at REFILL/s, slower while fatigued. Empty lungs force a release and
/// lock the hold until `breath >= RELOCK`.
pub const BREATH_DRAIN: f32 = 1.0 / 6.0;
pub const BREATH_REFILL: f32 = 1.0 / 4.0;
pub const BREATH_RELOCK: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Breath {
    pub stamina: f32,
    pub holding: bool,
    pub locked: bool,
}

impl Default for Breath {
    fn default() -> Self {
        Self { stamina: 1.0, holding: false, locked: false }
    }
}

impl Breath {
    pub fn step(&mut self, want_hold: bool, fatigue: f32, dt: f32) {
        if self.locked && self.stamina >= BREATH_RELOCK {
            self.locked = false;
        }
        self.holding = want_hold && !self.locked && self.stamina > 0.0;
        if self.holding {
            self.stamina -= BREATH_DRAIN * (1.0 + fatigue) * dt;
            if self.stamina <= 0.0 {
                self.stamina = 0.0;
                self.holding = false;
                self.locked = true;
            }
        } else {
            self.stamina = (self.stamina + BREATH_REFILL * (1.0 - 0.5 * fatigue.clamp(0.0, 1.0)) * dt).min(1.0);
        }
    }
}

// ---------------------------------------------------------------- recoil

/// Recoil kick + recovery. `kick` returns the view-pitch/yaw delta to apply now;
/// `recover` returns the delta to give back (RETURN fraction of the offset).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RecoilState {
    /// Current unrecovered view offset, degrees (pitch up, yaw right).
    pub pitch_deg: f32,
    pub yaw_deg: f32,
    pub bloom_deg: f32,
    pub shot_index: u32,
    pub since_shot: f32,
}

pub const RECOIL_RETURN: f32 = 0.8;
pub const BURST_RESET_S: f32 = 0.35;
pub const BLOOM_PER_DEG: f32 = 0.35;
pub const BLOOM_DECAY: f32 = 3.0;

impl RecoilState {
    /// `control` 0..1 how well the shooter holds the gun down (ADS, stance, arm injury).
    pub fn kick(&mut self, p: &crate::weapons::RecoilPattern, ads: f32, arm_injury: f32, stance: StanceK) -> (f32, f32) {
        if self.since_shot > BURST_RESET_S {
            self.shot_index = 0;
        }
        let (v, h) = p.kick(self.shot_index);
        let st = match stance {
            StanceK::Stand => 1.0,
            StanceK::Crouch => 0.85,
            StanceK::Prone => 0.6,
        };
        let k = (1.0 - 0.3 * ads.clamp(0.0, 1.0)) * (1.0 + 0.5 * arm_injury.clamp(0.0, 1.0)) * st;
        let (dv, dh) = (v * k, h * k);
        self.pitch_deg += dv;
        self.yaw_deg += dh;
        self.bloom_deg += dv * BLOOM_PER_DEG;
        self.shot_index += 1;
        self.since_shot = 0.0;
        (dv, dh)
    }

    /// Advance; returns (pitch, yaw) degrees to subtract from the view this frame.
    pub fn recover(&mut self, rate_per_s: f32, dt: f32) -> (f32, f32) {
        self.since_shot += dt;
        let f = 1.0 - (-rate_per_s * dt).exp();
        let dp = self.pitch_deg * f;
        let dy = self.yaw_deg * f;
        self.pitch_deg -= dp;
        self.yaw_deg -= dy;
        self.bloom_deg = (self.bloom_deg - BLOOM_DECAY * dt).max(0.0);
        (dp * RECOIL_RETURN, dy * RECOIL_RETURN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(i: &StabilityInput) -> Stability {
        stability(i)
    }

    /// Apply each stressor at increasing levels; spread and sway must never drop.
    #[test]
    fn spread_monotonic_in_every_stressor() {
        type Set = fn(&mut StabilityInput, f32);
        let stressors: Vec<(&str, Set)> = vec![
            ("speed", |i, x| i.speed = x * 7.0),
            ("airborne", |i, x| i.airborne = x > 0.5),
            ("landing_tension", |i, x| i.landing_tension = x),
            ("imbalance", |i, x| i.balance = 1.0 - x),
            ("foot_lift", |i, x| i.foot_contact = 1.0 - x),
            ("fatigue", |i, x| i.fatigue = x),
            ("pain", |i, x| i.pain = x),
            ("suppression", |i, x| i.suppression = x),
            ("arm_injury", |i, x| i.arm_injury = x),
            ("hand_injury", |i, x| i.hand_injury = x),
            ("breath_debt", |i, x| i.breath = 1.0 - x),
            ("weapon_mass", |i, x| i.weapon_mass = 1.0 + 12.0 * x),
            ("weapon_length", |i, x| i.weapon_length = 0.2 + 1.3 * x),
            ("bloom", |i, x| i.bloom_deg = 3.0 * x),
        ];
        for ads in [0.0, 1.0] {
            for stance in [StanceK::Stand, StanceK::Crouch, StanceK::Prone] {
                for (name, set) in &stressors {
                    let mut prev: Option<Stability> = None;
                    for k in 0..=10 {
                        let mut i = StabilityInput { ads, stance, ..Default::default() };
                        set(&mut i, k as f32 / 10.0);
                        let r = s(&i);
                        if let Some(p) = prev {
                            assert!(r.spread_deg >= p.spread_deg - 1e-6, "{name} ads={ads} {stance:?} k={k}: {} < {}", r.spread_deg, p.spread_deg);
                            assert!(r.sway_amp_deg >= p.sway_amp_deg - 1e-6, "sway {name} k={k}");
                        }
                        prev = Some(r);
                    }
                    // and strictly bigger at the top than at zero
                    let mut lo = StabilityInput { ads, stance, ..Default::default() };
                    let mut hi = lo;
                    set(&mut lo, 0.0);
                    set(&mut hi, 1.0);
                    assert!(s(&hi).spread_deg > s(&lo).spread_deg, "{name} not strictly increasing");
                }
            }
        }
    }

    #[test]
    fn ads_reduces_spread_and_sway_under_any_load() {
        for stressed in [false, true] {
            let mut i = StabilityInput { bloom_deg: 1.0, ..Default::default() };
            if stressed {
                i.speed = 4.0;
                i.pain = 0.6;
                i.suppression = 0.7;
            }
            let hip = s(&i);
            i.ads = 1.0;
            let aimed = s(&i);
            assert!(aimed.spread_deg < hip.spread_deg * 0.6, "{} vs {}", aimed.spread_deg, hip.spread_deg);
            assert!(aimed.sway_amp_deg < hip.sway_amp_deg);
        }
    }

    #[test]
    fn stance_orders_prone_crouch_stand() {
        let st = |stance| s(&StabilityInput { stance, ..Default::default() }).spread_deg;
        assert!(st(StanceK::Prone) < st(StanceK::Crouch) && st(StanceK::Crouch) < st(StanceK::Stand));
    }

    #[test]
    fn breath_hold_steadies_then_runs_out() {
        let mut i = StabilityInput { ads: 1.0, ..Default::default() };
        let base = s(&i);
        i.holding_breath = true;
        let held = s(&i);
        assert!(held.sway_amp_deg < base.sway_amp_deg * 0.5 && held.spread_deg < base.spread_deg);
        let mut b = Breath::default();
        let mut t = 0.0;
        while !b.locked && t < 20.0 {
            b.step(true, 0.0, 1.0 / 60.0);
            t += 1.0 / 60.0;
        }
        assert!((5.5..6.5).contains(&t), "hold lasted {t}s");
        i.breath = b.stamina;
        i.holding_breath = b.holding;
        assert!(s(&i).sway_amp_deg > base.sway_amp_deg, "gasping is worse than normal breathing");
    }

    #[test]
    fn adrenaline_masks_pain_and_speeds_tremor() {
        let i = StabilityInput { pain: 0.8, ..Default::default() };
        let j = StabilityInput { adrenaline: 1.0, ..i };
        assert!(s(&j).spread_deg <= s(&i).spread_deg);
        assert!(s(&j).sway_freq_hz > s(&i).sway_freq_hz);
    }

    #[test]
    fn recoil_kicks_climb_and_recover() {
        let p = crate::weapons::by_id("ar556").unwrap().recoil;
        let mut r = RecoilState::default();
        let (a, _) = r.kick(&p, 0.0, 0.0, StanceK::Stand);
        let (b, _) = r.kick(&p, 0.0, 0.0, StanceK::Stand);
        assert!(b > a);
        let total = r.pitch_deg;
        let mut given = 0.0;
        for _ in 0..120 {
            given += r.recover(p.recovery_per_s, 1.0 / 60.0).0;
        }
        assert!(r.pitch_deg < total * 0.01);
        assert!((given - total * RECOIL_RETURN).abs() < 0.02 * total);
        // ADS + prone kicks less than hip standing.
        let mut r2 = RecoilState::default();
        let (c, _) = r2.kick(&p, 1.0, 0.0, StanceK::Prone);
        assert!(c < a);
    }
}
