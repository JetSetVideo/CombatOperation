//! Gait tables, loadout influence, stride length and cadence.
//!
//! Stride (one full cycle = two steps) grows with the Froude-normalised speed:
//!   vn = v / sqrt(g * leg),  L = leg * (1.0 + 1.5 * min(vn, 2.3)) * stride_mult
//!   cadence (cycles/s) = v / L.
//! Duty factor (fraction of the cycle a foot is planted) falls continuously with speed, so
//! walk -> run -> sprint never pops: 0.70 sneak .. 0.62 walk .. 0.34 run .. 0.27 sprint.
//! Loadout: load = 0.75 * clamp(mass/50 kg) + 0.25 * bulk  (0..1)
//!   stride_mult = 1 - 0.22 * load, speed_mult = 1 - 0.35 * load, accel and jump drop too,
//!   landing absorption grows (+80%) and the pelvis spring softens (-30% stiffness).
use crate::skeleton::Skeleton;
use co_body::Proportions;

/// Requested locomotion intent (the controller decides; co_motion shapes the body).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Gait {
    #[default]
    Idle,
    Sneak,
    Walk,
    Run,
    Sprint,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Stance {
    #[default]
    Stand,
    Crouch,
    Prone,
}

/// What the body is actually doing (telemetry/debug).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GaitMode {
    #[default]
    Idle,
    Sneak,
    Walk,
    Run,
    Sprint,
    CrouchWalk,
    Crawl,
    Airborne,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionParams {
    pub leg: f32,
    /// 0..1 combined loadout burden.
    pub load: f32,
    pub stride_mult: f32,
    pub speed_mult: f32,
    pub top_sneak: f32,
    pub top_walk: f32,
    pub top_run: f32,
    pub top_sprint: f32,
    pub top_crouch: f32,
    pub top_crawl: f32,
    /// Ground acceleration (1/s response rate of the velocity toward the wish).
    pub accel: f32,
    pub air_accel: f32,
    pub jump_speed: f32,
    /// Pelvis spring natural frequency (rad/s) — "tension".
    pub tension: f32,
    /// Pelvis spring damping ratio — lower = more elastic rebound.
    pub damping: f32,
    /// Landing: pelvis velocity injected per m/s of landing speed.
    pub absorb: f32,
}

/// Loadout multipliers published by COMBAT in `LoadoutView.{speed,accel,jump,stride}_mult`
/// (co_combat::movement_modifiers). 0 = "not filled" = keep co_motion's own load law.
/// Wave 1b switch: when set they REPLACE co_motion's private speed/accel/jump/stride factors;
/// `load` (pelvis spring tension, landing absorb, footstep loudness) still comes from mass/bulk.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LoadMults {
    pub speed: f32,
    pub accel: f32,
    pub jump: f32,
    pub stride: f32,
}

pub fn load_of(mass: f32, bulk: f32) -> f32 {
    ((mass.max(0.0) / 50.0).min(1.0) * 0.75 + bulk.clamp(0.0, 1.0) * 0.25).clamp(0.0, 1.0)
}

impl MotionParams {
    pub fn new(p: &Proportions, mass: f32, bulk: f32) -> Self {
        let sk = Skeleton::new(p);
        Self::from_skeleton(&sk, mass, bulk)
    }

    pub fn from_skeleton(sk: &Skeleton, mass: f32, bulk: f32) -> Self {
        let load = load_of(mass, bulk);
        // Froude scaling: speeds grow with sqrt(leg length).
        let fr = (sk.leg / 0.9).sqrt();
        let speed_mult = 1.0 - 0.35 * load;
        let sm = fr * speed_mult;
        Self {
            leg: sk.leg,
            load,
            stride_mult: 1.0 - 0.22 * load,
            speed_mult,
            top_sneak: 1.5 * sm,
            top_walk: 2.6 * sm,
            top_run: 4.6 * sm,
            top_sprint: 6.8 * fr * (1.0 - 0.42 * load),
            top_crouch: 1.9 * sm,
            top_crawl: 0.65 * sm,
            accel: 14.0 * (1.0 - 0.4 * load),
            air_accel: 2.5,
            jump_speed: 4.6 * (1.0 - 0.3 * load),
            tension: 13.0 * (1.0 - 0.3 * load).sqrt(),
            damping: 0.42 + 0.12 * load,
            absorb: 0.6 * (1.0 + 0.8 * load),
        }
    }

    /// Apply COMBAT's published multipliers (fields <= 0 are ignored = own law kept).
    pub fn with_mults(mut self, m: LoadMults) -> Self {
        if m.speed > 0.0 {
            let k = m.speed / self.speed_mult.max(1e-3);
            self.top_sneak *= k;
            self.top_walk *= k;
            self.top_run *= k;
            self.top_sprint *= k;
            self.top_crouch *= k;
            self.top_crawl *= k;
            self.speed_mult = m.speed;
        }
        if m.accel > 0.0 {
            self.accel = 14.0 * m.accel;
        }
        if m.jump > 0.0 {
            self.jump_speed = 4.6 * m.jump;
        }
        if m.stride > 0.0 {
            self.stride_mult = m.stride;
        }
        self
    }

    pub fn top_speed(&self, gait: Gait, stance: Stance) -> f32 {
        match stance {
            Stance::Prone => self.top_crawl,
            Stance::Crouch => match gait {
                Gait::Idle => 0.0,
                Gait::Sneak => self.top_sneak * 0.8,
                _ => self.top_crouch,
            },
            Stance::Stand => match gait {
                Gait::Idle => 0.0,
                Gait::Sneak => self.top_sneak,
                Gait::Walk => self.top_walk,
                Gait::Run => self.top_run,
                Gait::Sprint => self.top_sprint,
            },
        }
    }

    pub fn froude(&self, speed: f32) -> f32 {
        speed / (9.81 * self.leg).sqrt()
    }

    /// Full-cycle stride length (two steps) at `speed`, metres.
    pub fn stride_length(&self, speed: f32, sneak: bool, crouch: f32) -> f32 {
        let vn = self.froude(speed).min(2.3);
        let mut l = self.leg * (1.0 + 1.5 * vn) * self.stride_mult;
        if sneak {
            l *= 0.8;
        }
        l *= 1.0 - 0.25 * crouch.clamp(0.0, 1.0);
        // Very slow shuffles: keep at least 0.55 cycles/s.
        l.min(speed / 0.55).max(0.05)
    }

    pub fn cadence(&self, speed: f32, sneak: bool, crouch: f32) -> f32 {
        speed / self.stride_length(speed, sneak, crouch)
    }
}

fn lerp_table(t: &[(f32, f32)], x: f32) -> f32 {
    if x <= t[0].0 {
        return t[0].1;
    }
    for w in t.windows(2) {
        let (a, b) = (w[0], w[1]);
        if x <= b.0 {
            let u = (x - a.0) / (b.0 - a.0);
            return a.1 + (b.1 - a.1) * u;
        }
    }
    t[t.len() - 1].1
}

/// Speed-continuous gait shape at `vn` (Froude-normalised speed).
#[derive(Clone, Copy, Debug)]
pub struct GaitShape {
    pub duty: f32,
    /// Swing-foot clearance, metres (before scale).
    pub clearance: f32,
    /// Heel rise at toe-off, radians.
    pub heel_rise: f32,
    /// Forward torso lean, radians.
    pub lean: f32,
}

pub fn shape(vn: f32, sneak: bool, crouch: f32) -> GaitShape {
    let duty = lerp_table(&[(0.0, 0.68), (0.5, 0.62), (0.9, 0.58), (1.15, 0.38), (1.55, 0.33), (2.3, 0.27)], vn);
    let clearance = lerp_table(&[(0.0, 0.05), (0.5, 0.07), (1.2, 0.13), (2.3, 0.22)], vn);
    let heel_rise = lerp_table(&[(0.0, 0.35), (0.5, 0.5), (1.2, 0.85), (2.3, 1.0)], vn);
    let lean = lerp_table(&[(0.0, 0.03), (0.5, 0.06), (1.5, 0.16), (2.3, 0.26)], vn);
    let mut g = GaitShape { duty, clearance, heel_rise, lean };
    if sneak {
        g.duty = (g.duty + 0.06).min(0.75);
        g.clearance *= 0.7;
        g.lean += 0.12;
    }
    let c = crouch.clamp(0.0, 1.0);
    g.duty = g.duty + (0.7 - g.duty).max(0.0) * c * 0.5;
    g.clearance *= 1.0 - 0.3 * c;
    g
}

pub fn classify(speed: f32, prm: &MotionParams, grounded: bool, sneak: bool, crouch: f32, prone: f32) -> GaitMode {
    if !grounded {
        return GaitMode::Airborne;
    }
    if speed < 0.12 {
        return GaitMode::Idle;
    }
    if prone > 0.5 {
        return GaitMode::Crawl;
    }
    if crouch > 0.5 {
        return GaitMode::CrouchWalk;
    }
    if sneak {
        return GaitMode::Sneak;
    }
    if speed > (prm.top_run + prm.top_sprint) * 0.5 {
        GaitMode::Sprint
    } else if speed > (prm.top_walk + prm.top_run) * 0.5 {
        GaitMode::Run
    } else {
        GaitMode::Walk
    }
}

/// MOTION7 (ANIM-3): what a landing does to the body: peak knee angle (deg), seconds down, seconds of recovery, trunk lean
/// (deg), for an impact of `v` m/s. A full load adds 10 % knee and 15 % time.
pub fn landing(v: f32, load: f32) -> [f32; 4] {
    const TABLE: [(f32, [f32; 4]); 5] = [(0.0, [25.0, 0.08, 0.12, 0.0]), (2.0, [45.0, 0.10, 0.20, 0.0]), (3.4, [75.0, 0.14, 0.30, 15.0]), (4.6, [95.0, 0.18, 0.40, 25.0]), (6.0, [115.0, 0.22, 0.65, 40.0])];
    let i = TABLE.windows(2).position(|w| v < w[1].0).unwrap_or(TABLE.len() - 2);
    let (a, b) = (&TABLE[i], &TABLE[i + 1]);
    let u = ((v - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let mut out: [f32; 4] = std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * u);
    let load = load.clamp(0.0, 1.0);
    out[0] = (out[0] * (1.0 + 0.10 * load)).min(125.0);
    out[1] *= 1.0 + 0.15 * load;
    out[2] *= 1.0 + 0.15 * load;
    out
}

/// MOTION7 (ANIM-3): one leg in the air: thigh forward, knee, ankle (toe up = +), deg. `lead` = the leg that goes up first;
/// `vy` tells rising from falling, so walking off an edge goes straight to the reach for the ground.
pub fn in_the_air(lead: bool, t: f32, vy: f32) -> (f32, f32, f32) {
    let mix = |a: (f32, f32, f32), b: (f32, f32, f32), u: f32| (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u, a.2 + (b.2 - a.2) * u);
    let s = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let off = if lead { (60.0, 80.0, -5.0) } else { (-12.0, 6.0, -44.0) };
    let rise = if lead { (62.0, 90.0, -10.0) } else { (4.0, 45.0, -25.0) };
    let fall = if lead { (20.0, 26.0, -20.0) } else { (10.0, 24.0, -20.0) };
    mix(mix(off, rise, s((t - 0.08) / 0.2)), fall, s((1.8 - vy) / 3.4))
}
