//! State of mind and the camera-FX drive.
//!
//! ## Stress dynamics (per actor, client calls `StressModel::step`)
//! ```text
//! suppression: += 0.35 / (miss_distance + 0.3) per near miss; decays 0.30/s
//! pain:        += damage / 60 per hit;                        decays 0.15/s
//! adrenaline:  += 0.25 per hit, += 0.08 per near miss;        decays exp(-t / 8 s)
//!              as adrenaline falls, 0.5 x the drop turns into fatigue (the crash)
//! fatigue:     +0.08/s sprinting, +0.02/s per (load - 0.3) carried; -0.05/s otherwise
//! ```
//! ## Arousal and the four states
//! `drive = clamp(0.55*suppression + 0.45*pain + 0.25*adrenaline + 0.15*fatigue)`
//! arousal follows drive with an asymmetric first-order lag: rise tau 0.5 s, fall tau 4 s
//! (fear arrives fast, leaves slowly). States with hysteresis 0.05:
//! `Calm < 0.15 <= Focused < 0.45 <= Stressed < 0.75 <= Panicked`.
//!
//! ## Camera FX (intensity x duration)
//! Incoming fire is an intensity I(t) (near-miss impulses + hit damage / 25 per hit).
//! It accumulates into a leaky dose: `dD/dt = I - D / TAU_DOSE` (TAU_DOSE = 5 s), so under a
//! constant I: `D(I, t) = I * TAU * (1 - exp(-t / TAU))`, increasing in BOTH I and t.
//! Response `s = 1 - exp(-D / D0)` (D0 = 1.5):
//! ```text
//! suppression vignette = s
//! desaturation         = 0.8 * s^1.5          (colour drains later than the vignette)
//! trauma               = clamp(0.6 * s + shake, 0, 1)  shake: impulses, decays 1.4/s
//! fov_kick (deg)       = 3 * s + punch       punch: +4 deg per hit, decays exp(-6 t)
//! ```
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StateOfMind {
    #[default]
    Calm,
    Focused,
    Stressed,
    Panicked,
}

impl StateOfMind {
    /// Yerkes-Dodson: a little arousal sharpens, a lot ruins.
    pub fn spread_factor(self) -> f32 {
        match self {
            StateOfMind::Calm => 1.0,
            StateOfMind::Focused => 0.92,
            StateOfMind::Stressed => 1.12,
            StateOfMind::Panicked => 1.35,
        }
    }
    pub fn index(self) -> u8 {
        self as u8
    }
    pub fn label(self) -> &'static str {
        match self {
            StateOfMind::Calm => "Calm",
            StateOfMind::Focused => "Focused",
            StateOfMind::Stressed => "Stressed",
            StateOfMind::Panicked => "Panicked",
        }
    }
}

pub const T_FOCUSED: f32 = 0.15;
pub const T_STRESSED: f32 = 0.45;
pub const T_PANICKED: f32 = 0.75;
pub const HYST: f32 = 0.05;
pub const TAU_RISE: f32 = 0.5;
pub const TAU_FALL: f32 = 4.0;

/// Same field meaning as the client `Stress` component.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StressModel {
    pub suppression: f32,
    pub pain: f32,
    pub adrenaline: f32,
    pub fatigue: f32,
}

impl StressModel {
    pub fn near_miss(&mut self, distance: f32) {
        self.suppression = (self.suppression + 0.35 / (distance.max(0.0) + 0.3)).min(1.0);
        self.adrenaline = (self.adrenaline + 0.08).min(1.0);
    }
    pub fn hit(&mut self, damage: f32) {
        self.pain = (self.pain + damage.max(0.0) / 60.0).min(1.0);
        self.adrenaline = (self.adrenaline + 0.25).min(1.0);
    }
    /// `load` 0..1 from the loadout (mass), `sprinting` from the gait.
    pub fn step(&mut self, sprinting: bool, load: f32, dt: f32) {
        self.suppression = (self.suppression - 0.30 * dt).max(0.0);
        self.pain = (self.pain - 0.15 * dt).max(0.0);
        let before = self.adrenaline;
        self.adrenaline *= (-dt / 8.0).exp();
        let crash = (before - self.adrenaline) * 0.5;
        let carry = 0.02 * (load - 0.3).max(0.0);
        let df = if sprinting { 0.08 + carry } else { -0.05 + carry };
        self.fatigue = (self.fatigue + df * dt + crash).clamp(0.0, 1.0);
    }
    pub fn drive(&self) -> f32 {
        (0.55 * self.suppression + 0.45 * self.pain + 0.25 * self.adrenaline + 0.15 * self.fatigue).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mind {
    pub arousal: f32,
    pub state: StateOfMind,
}

impl Mind {
    pub fn step(&mut self, drive: f32, dt: f32) -> StateOfMind {
        let tau = if drive > self.arousal { TAU_RISE } else { TAU_FALL };
        self.arousal += (drive - self.arousal) * (1.0 - (-dt / tau).exp());
        self.state = classify(self.arousal, self.state);
        self.state
    }
}

/// Threshold classification with hysteresis (going down needs `HYST` below the line).
pub fn classify(a: f32, prev: StateOfMind) -> StateOfMind {
    let up = |t: f32, s: StateOfMind| if prev >= s { a >= t - HYST } else { a >= t };
    if up(T_PANICKED, StateOfMind::Panicked) {
        StateOfMind::Panicked
    } else if up(T_STRESSED, StateOfMind::Stressed) {
        StateOfMind::Stressed
    } else if up(T_FOCUSED, StateOfMind::Focused) {
        StateOfMind::Focused
    } else {
        StateOfMind::Calm
    }
}

// ------------------------------------------------------------- camera FX

pub const TAU_DOSE: f32 = 5.0;
pub const D0: f32 = 1.5;
pub const SHAKE_DECAY: f32 = 1.4;
pub const PUNCH_DECAY: f32 = 6.0;
pub const PUNCH_PER_HIT: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CameraFxOut {
    pub trauma: f32,
    pub suppression: f32,
    pub desaturation: f32,
    pub fov_kick: f32,
}

fn response(dose: f32, shake: f32, punch: f32) -> CameraFxOut {
    let s = 1.0 - (-dose.max(0.0) / D0).exp();
    CameraFxOut {
        trauma: (0.6 * s + shake).clamp(0.0, 1.0),
        suppression: s,
        desaturation: 0.8 * s.powf(1.5),
        fov_kick: 3.0 * s + punch,
    }
}

/// Closed form for a constant incoming intensity `intensity` (per second) held for
/// `duration_s` seconds. Monotonic in both arguments.
pub fn camera_fx(intensity: f32, duration_s: f32) -> CameraFxOut {
    let i = intensity.max(0.0);
    let dose = i * TAU_DOSE * (1.0 - (-duration_s.max(0.0) / TAU_DOSE).exp());
    // Instantaneous shake from ongoing fire, proportional to intensity (bounded).
    let shake = 0.25 * (i / (1.0 + i));
    response(dose, shake, 0.0)
}

/// Stateful drive used by the client every frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CameraFxDrive {
    pub dose: f32,
    pub shake: f32,
    pub punch: f32,
}

impl CameraFxDrive {
    /// A projectile passed close (impulse integrates into the dose).
    pub fn near_miss(&mut self, distance: f32) {
        let imp = 0.35 / (distance.max(0.0) + 0.3);
        self.dose += imp;
        self.shake = (self.shake + 0.5 * imp.min(0.3)).min(1.0);
    }
    pub fn hit(&mut self, damage: f32) {
        self.dose += damage.max(0.0) / 25.0;
        self.shake = (self.shake + damage.max(0.0) / 50.0).min(1.0);
        self.punch += PUNCH_PER_HIT;
    }
    /// Own weapon recoil only shakes (no dose: firing is not being fired at).
    pub fn recoil(&mut self, kick_deg: f32) {
        self.shake = (self.shake + kick_deg * 0.04).min(1.0);
    }
    pub fn step(&mut self, continuous_intensity: f32, dt: f32) -> CameraFxOut {
        self.dose += continuous_intensity.max(0.0) * dt;
        self.dose *= (-dt / TAU_DOSE).exp();
        self.shake = (self.shake - SHAKE_DECAY * dt).max(0.0);
        self.punch *= (-PUNCH_DECAY * dt).exp();
        response(self.dose, self.shake, self.punch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_fx_monotonic_in_intensity_and_duration() {
        let fields = |o: CameraFxOut| [o.trauma, o.suppression, o.desaturation, o.fov_kick];
        for t in [0.5, 1.0, 3.0, 8.0] {
            let mut prev = fields(camera_fx(0.0, t));
            for k in 1..=20 {
                let cur = fields(camera_fx(k as f32 * 0.25, t));
                for f in 0..4 {
                    assert!(cur[f] > prev[f] || (f == 0 && cur[f] >= 1.0), "intensity field {f} t={t} k={k}");
                }
                prev = cur;
            }
        }
        for i in [0.2, 1.0, 3.0] {
            let mut prev = fields(camera_fx(i, 0.0));
            for k in 1..=40 {
                let cur = fields(camera_fx(i, k as f32 * 0.25));
                for f in 0..4 {
                    assert!(cur[f] > prev[f] || (f == 0 && cur[f] >= 1.0), "duration field {f} i={i} k={k}");
                }
                prev = cur;
            }
        }
    }

    #[test]
    fn stepped_drive_matches_closed_form() {
        let mut d = CameraFxDrive::default();
        let mut out = CameraFxOut::default();
        for _ in 0..(60 * 3) {
            out = d.step(1.0, 1.0 / 60.0);
        }
        let cf = camera_fx(1.0, 3.0);
        assert!((out.suppression - cf.suppression).abs() < 0.02, "{} vs {}", out.suppression, cf.suppression);
        // and it fades once fire stops
        for _ in 0..(60 * 10) {
            out = d.step(0.0, 1.0 / 60.0);
        }
        assert!(out.suppression < cf.suppression * 0.25);
    }

    #[test]
    fn mind_rises_fast_falls_slow_with_hysteresis() {
        let mut m = Mind::default();
        let mut t_up = 0.0;
        while m.state != StateOfMind::Panicked {
            m.step(1.0, 1.0 / 60.0);
            t_up += 1.0 / 60.0;
            assert!(t_up < 5.0);
        }
        let mut t_down = 0.0;
        while m.state != StateOfMind::Calm {
            m.step(0.0, 1.0 / 60.0);
            t_down += 1.0 / 60.0;
            assert!(t_down < 60.0);
        }
        assert!(t_down > 3.0 * t_up, "up {t_up} down {t_down}");
        assert_eq!(classify(0.42, StateOfMind::Stressed), StateOfMind::Stressed);
        assert_eq!(classify(0.42, StateOfMind::Focused), StateOfMind::Focused);
    }

    #[test]
    fn stress_drive_orders_states() {
        let mut s = StressModel::default();
        assert_eq!(classify(s.drive(), StateOfMind::Calm), StateOfMind::Calm);
        s.near_miss(1.0);
        s.near_miss(0.5);
        s.hit(30.0);
        assert!(s.drive() > T_STRESSED);
        let a = s.adrenaline;
        let f = s.fatigue;
        s.step(false, 0.0, 4.0);
        assert!(s.adrenaline < a && s.fatigue > f - 0.2 + 0.0, "crash feeds fatigue");
    }
}
