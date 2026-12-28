//! B4 barrel heat (ARMS, wave 5b). Pure, deterministic; the client (`plugins/heat.rs`) wires it.
//!
//! ## Model (game-tuned numbers, physical shape)
//! ```text
//! barrel mass   m_b = mass_kg * BARREL_FRAC(class)                     (steel, c = 490 J/(kg K))
//! capacity      C   = m_b * 490                                         J/K
//! heat per shot Q   = HEAT_GAIN * muzzle energy * pellets               J  (propellant heat into the bore)
//! area          A   = BARREL_AREA_PER_KG * m_b                          m^2
//! cooling power P   = h_conv * A * (T - Ta) * air(Ta) * wet * wind  +  eps * sigma * A * (T^4 - Ta^4)  -  alpha * S * A / pi
//!     h_conv = H_REF (still dry air at 20 C)
//!     air(Ta) = (rho(Ta) / rho(20 C))^0.8 = (293.15 / (Ta + 273.15))^0.8    forced/natural convection ~ Re^0.8:
//!               cold air is denser and carries more heat away
//!     wet    = weather multiplier (rain/snow on the barrel evaporates: latent heat)  >= 1
//!     wind   = 1 + WIND_K * wind_ms
//!     S      = solar irradiance on the level (W/m^2: clear day 900, dawn/dusk 300, overcast day 250, night 0);
//!              a cylinder intercepts A/pi of it, absorptivity alpha = 0.9 (dark steel). The sun-baked day level holds
//!              the barrel above ambient and slows the last part of the cool-down.
//! Note: with the same air, ambient alone changes the cool-down only a few % (cold air convects ~12 % better, but a
//! barrel cooling toward a hot ambient sits at a higher absolute temperature and radiates more): the level difference
//! comes mostly from the sun and the weather, which is what the B4 level test measures.
//! dT/dt = -P / C        (Newton cooling toward the level's ambient + radiation), integrated in 0.05 s sub-steps
//! heat01 = (T - Ta) / (T_OVERHEAT_C - Ta)       0 = ambient, 1 = over-heat (absolute steel limit: a hot level has less headroom)
//! over-heat: T >= T_OVERHEAT_C locks firing until heat01 <= RECOVER01
//! spread    += heat_extra_spread_deg(heat01, accuracy) = (0.4 + 1.5 * accuracy_deg) * heat01^2       (barrel warp + mirage)
//! recoil    *= recoil_mult(heat01) = 1 + 0.45 * heat01^1.5                                          (hot grip, worse control)
//! ```
use crate::weapons::{WeaponClass, WeaponDef};
use co_core::Caliber;

pub const STEEL_C: f32 = 490.0;
pub const HEAT_GAIN: f32 = 2.2;
pub const T_OVERHEAT_C: f32 = 350.0;
/// Hard cap (a bot that keeps firing through the lockout: barrel glows, never a runaway number).
pub const T_MAX_C: f32 = 700.0;
/// Lockout releases once the barrel is back under this heat01.
pub const RECOVER01: f32 = 0.45;
/// Convective coefficient, still dry air at 20 C (game-tuned, W/(m^2 K)).
pub const H_REF: f32 = 32.0;
pub const EMISSIVITY: f32 = 0.85;
pub const SIGMA: f32 = 5.670e-8;
/// Exposed barrel area per kg of barrel steel (m^2/kg): game-tuned so a rifle barrel cools 1.0 -> 0.2 in ~40 s at 20 C.
pub const BARREL_AREA_PER_KG: f32 = 0.42;
pub const WIND_K: f32 = 0.08;
pub const SUB_DT: f32 = 0.05;
pub const ABSORPTIVITY: f32 = 0.9;

/// Air the barrel cools into.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climate {
    pub ambient_c: f32,
    /// Weather multiplier on convection (1 dry, rain ~2): water on a hot barrel boils off.
    pub wet: f32,
    pub wind_ms: f32,
    /// Solar irradiance reaching the barrel, W/m^2 (0 at night).
    pub sun_w_m2: f32,
}

impl Climate {
    pub fn dry(ambient_c: f32) -> Self {
        Self { ambient_c, wet: 1.0, wind_ms: 0.0, sun_w_m2: 0.0 }
    }
    /// Full level climate: weather name + time of day name (`format!("{:?}", co_world::TimeOfDay).to_lowercase()`).
    pub fn from_level(ambient_c: f32, weather: &str, time_of_day: &str) -> Self {
        let mut c = Self::from_weather(ambient_c, weather);
        let sky = match weather {
            "clear" => 1.0,
            "overcast" | "fog" => 0.28,
            "rain" | "snow" => 0.2,
            "storm" => 0.1,
            _ => 1.0,
        };
        let tod = match time_of_day {
            "day" => 900.0,
            "dawn" | "dusk" => 300.0,
            _ => 0.0,
        };
        c.sun_w_m2 = tod * sky;
        c
    }
    /// Level climate from the weather name (`format!("{:?}", co_world::Weather).to_lowercase()`):
    /// wet = convection multiplier from water on the barrel, wind m/s. Unknown names = dry still air.
    pub fn from_weather(ambient_c: f32, weather: &str) -> Self {
        let (wet, wind_ms) = match weather {
            "rain" => (2.0, 4.0),
            "storm" => (2.4, 12.0),
            "snow" => (1.6, 3.0),
            "fog" => (1.15, 1.0),
            "overcast" => (1.0, 3.0),
            "clear" => (1.0, 2.0),
            _ => (1.0, 0.0),
        };
        Self { ambient_c, wet, wind_ms, sun_w_m2: 0.0 }
    }
    pub fn air_factor(&self) -> f32 {
        (293.15 / (self.ambient_c + 273.15).max(150.0)).powf(0.8)
    }
    pub fn convection_mult(&self) -> f32 {
        self.air_factor() * self.wet.max(1.0) * (1.0 + WIND_K * self.wind_ms.max(0.0))
    }
}

/// Thermal description of one barrel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarrelSpec {
    pub capacity_j_k: f32,
    pub heat_per_shot_j: f32,
    pub area_m2: f32,
}

impl BarrelSpec {
    /// Kelvin added by one shot.
    pub fn k_per_shot(&self) -> f32 {
        self.heat_per_shot_j / self.capacity_j_k.max(1.0)
    }
}

fn barrel_frac(class: WeaponClass) -> f32 {
    match class {
        WeaponClass::Pistol | WeaponClass::Revolver => 0.28,
        WeaponClass::Smg => 0.24,
        WeaponClass::BattleRifle | WeaponClass::AssaultRifle => 0.30,
        WeaponClass::Sniper => 0.36,
        WeaponClass::Shotgun => 0.30,
        WeaponClass::Crossbow | WeaponClass::Throwable => 0.30,
    }
}

fn spec_from(mass_kg: f32, class: WeaponClass, caliber: Option<Caliber>, launcher_heat_j: f32) -> BarrelSpec {
    let mb = (mass_kg * barrel_frac(class)).max(0.15);
    let q = match caliber {
        // Crossbows have no propellant.
        Some(Caliber::Bolt) => 0.0,
        Some(c) => {
            let p = c.props();
            HEAT_GAIN * p.muzzle_energy() * p.pellets.max(1) as f32
        }
        None => launcher_heat_j,
    };
    BarrelSpec { capacity_j_k: mb * STEEL_C, heat_per_shot_j: q, area_m2: mb * BARREL_AREA_PER_KG }
}

/// Barrel of a catalogue weapon (launchers use `LauncherSpec::barrel_heat_j`).
pub fn barrel_spec(def: &WeaponDef) -> BarrelSpec {
    spec_from(def.mass_kg, def.class, def.caliber, def.launcher.map(|l| l.barrel_heat_j).unwrap_or(0.0))
}

/// Barrel for a shooter we only know the calibre of (bots): a typical weapon of that calibre.
pub fn barrel_spec_for_caliber(c: Caliber) -> BarrelSpec {
    use Caliber::*;
    let (mass, class) = match c {
        Lr22 | Acp32 | Para9 | Acp45 => (1.0, WeaponClass::Pistol),
        Magnum357 => (1.1, WeaponClass::Revolver),
        Nato556 | Soviet762x39 => (3.5, WeaponClass::AssaultRifle),
        Nato762 => (4.4, WeaponClass::BattleRifle),
        Lapua338 | Bmg50 => (7.0, WeaponClass::Sniper),
        Gauge12 => (3.4, WeaponClass::Shotgun),
        Bolt => (3.0, WeaponClass::Crossbow),
    };
    spec_from(mass, class, Some(c), 0.0)
}

/// Cooling power (W) at barrel temperature `temp_c`.
pub fn cooling_power_w(spec: &BarrelSpec, temp_c: f32, cl: &Climate) -> f32 {
    let dt = temp_c - cl.ambient_c;
    let conv = H_REF * spec.area_m2 * dt * cl.convection_mult();
    let tk = temp_c + 273.15;
    let ta = cl.ambient_c + 273.15;
    let rad = EMISSIVITY * SIGMA * spec.area_m2 * (tk.powi(4) - ta.powi(4));
    let sun = ABSORPTIVITY * cl.sun_w_m2.max(0.0) * spec.area_m2 / std::f32::consts::PI;
    conv + rad - sun
}

/// Temperature the barrel settles at (cooling power = 0): ambient, or above it in the sun.
pub fn equilibrium_c(spec: &BarrelSpec, cl: &Climate) -> f32 {
    let (mut lo, mut hi) = (cl.ambient_c, cl.ambient_c + 200.0);
    if cooling_power_w(spec, lo, cl) >= 0.0 {
        return lo;
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if cooling_power_w(spec, mid, cl) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// Advances a barrel temperature by `dt` (sub-stepped, never crosses ambient).
pub fn cool(spec: &BarrelSpec, temp_c: f32, cl: &Climate, dt: f32) -> f32 {
    let mut t = temp_c;
    let n = ((dt / SUB_DT).ceil() as usize).max(1);
    let h = dt / n as f32;
    let eq = if cl.sun_w_m2 > 0.0 { equilibrium_c(spec, cl) } else { cl.ambient_c };
    for _ in 0..n {
        let above = t > eq;
        let next = t - cooling_power_w(spec, t, cl) / spec.capacity_j_k.max(1.0) * h;
        // Never overshoot the equilibrium (either direction).
        t = if above { next.max(eq) } else { next.min(eq) };
    }
    t
}

pub fn heat01(temp_c: f32, ambient_c: f32) -> f32 {
    ((temp_c - ambient_c) / (T_OVERHEAT_C - ambient_c).max(1.0)).clamp(0.0, 1.0)
}

/// Temperature at a given heat01 (inverse of [`heat01`]).
pub fn temp_at(h01: f32, ambient_c: f32) -> f32 {
    ambient_c + h01 * (T_OVERHEAT_C - ambient_c)
}

/// Extra cone half-angle (deg) from a hot barrel.
pub fn heat_extra_spread_deg(h01: f32, accuracy_deg: f32) -> f32 {
    (0.4 + 1.5 * accuracy_deg.max(0.0)) * h01.clamp(0.0, 1.0).powi(2)
}

/// Mechanical accuracy (deg) of a typical weapon of this calibre: lets the reticle (heat.rs) and the projectile spawn
/// (ballistics.rs) add the SAME heat cone from `WeaponHeat.heat01` alone.
pub fn typical_accuracy_deg(c: Caliber) -> f32 {
    use Caliber::*;
    match c {
        Lr22 | Acp32 | Para9 | Acp45 => 0.9,
        Magnum357 => 0.7,
        Nato556 | Nato762 => 0.4,
        Soviet762x39 => 0.55,
        Lapua338 | Bmg50 => 0.07,
        Gauge12 => 1.0,
        Bolt => 0.25,
    }
}

/// Heat cone (deg) for a calibre at heat01 (see `heat_extra_spread_deg`).
pub fn heat_spread_deg(h01: f32, c: Caliber) -> f32 {
    heat_extra_spread_deg(h01, typical_accuracy_deg(c))
}

pub fn recoil_mult(h01: f32) -> f32 {
    1.0 + 0.45 * h01.clamp(0.0, 1.0).powf(1.5)
}

/// Seconds to cool from heat01 `from` to `to` (simulated with the same integrator the game uses).
pub fn time_to_cool(spec: &BarrelSpec, cl: &Climate, from: f32, to: f32) -> f32 {
    let mut t = temp_at(from, cl.ambient_c);
    let goal = temp_at(to, cl.ambient_c);
    let mut s = 0.0;
    while t > goal && s < 3600.0 {
        t = cool(spec, t, cl, SUB_DT);
        s += SUB_DT;
    }
    s
}

/// One barrel's state (temperature + lockout).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarrelHeat {
    pub temp_c: f32,
    pub overheated: bool,
}

impl BarrelHeat {
    pub fn at_ambient(ambient_c: f32) -> Self {
        Self { temp_c: ambient_c, overheated: false }
    }
    /// A shot: adds heat; returns true when this shot tripped the over-heat lockout.
    pub fn shot(&mut self, spec: &BarrelSpec) -> bool {
        self.temp_c = (self.temp_c + spec.k_per_shot()).min(T_MAX_C);
        if !self.overheated && self.temp_c >= T_OVERHEAT_C {
            self.overheated = true;
            return true;
        }
        false
    }
    pub fn step(&mut self, spec: &BarrelSpec, cl: &Climate, dt: f32) {
        self.temp_c = cool(spec, self.temp_c, cl, dt);
        if self.overheated && heat01(self.temp_c, cl.ambient_c) <= RECOVER01 {
            self.overheated = false;
        }
    }
    pub fn heat01(&self, ambient_c: f32) -> f32 {
        heat01(self.temp_c, ambient_c)
    }
    /// Seconds until firing unlocks (0 if not locked).
    pub fn lockout_left_s(&self, spec: &BarrelSpec, cl: &Climate) -> f32 {
        if !self.overheated {
            return 0.0;
        }
        // From the real temperature (heat01 clamps at 1, the barrel may be hotter than the threshold).
        let goal = temp_at(RECOVER01, cl.ambient_c);
        let (mut t, mut s) = (self.temp_c, 0.0);
        while t > goal && s < 3600.0 {
            t = cool(spec, t, cl, SUB_DT);
            s += SUB_DT;
        }
        s
    }
}

/// Rounds of sustained fire (at `rpm`, with cooling between shots) until the lockout trips; None if never (<= 600 rounds).
pub fn rounds_to_overheat(spec: &BarrelSpec, cl: &Climate, rpm: f32) -> Option<u32> {
    let mut b = BarrelHeat::at_ambient(cl.ambient_c);
    let gap = 60.0 / rpm.max(1.0);
    for n in 1..=600 {
        if b.shot(spec) {
            return Some(n);
        }
        b.step(spec, cl, gap);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weapons::by_id;

    #[test]
    fn newton_cooling_converges_to_ambient_and_never_overshoots() {
        let s = barrel_spec(&by_id("ar556").unwrap());
        for amb in [-9.0, 18.0, 33.0] {
            let cl = Climate::dry(amb);
            let mut t = 300.0;
            let mut prev = t;
            for _ in 0..2000 {
                t = cool(&s, t, &cl, 0.25);
                assert!(t <= prev + 1e-4 && t >= amb - 1e-4);
                prev = t;
            }
            assert!((t - amb).abs() < 0.5, "{amb}: {t}");
        }
    }

    #[test]
    fn rain_and_wind_cool_faster_than_dry_still_air() {
        let s = barrel_spec(&by_id("ar556").unwrap());
        let dry = time_to_cool(&s, &Climate::dry(20.0), 1.0, 0.2);
        let rain = time_to_cool(&s, &Climate { wet: 2.0, ..Climate::dry(20.0) }, 1.0, 0.2);
        let wind = time_to_cool(&s, &Climate { wind_ms: 10.0, ..Climate::dry(20.0) }, 1.0, 0.2);
        let sun = time_to_cool(&s, &Climate { sun_w_m2: 900.0, ..Climate::dry(20.0) }, 1.0, 0.2);
        println!("ar556 1.0->0.2 @20C: dry {dry:.1}s rain {rain:.1}s wind10 {wind:.1}s sun900 {sun:.1}s (sun equilibrium {:.1} C)", equilibrium_c(&s, &Climate { sun_w_m2: 900.0, ..Climate::dry(20.0) }));
        assert!(rain < 0.8 * dry && wind < 0.8 * dry && sun > 1.03 * dry);
    }

    #[test]
    fn heat_raises_spread_and_recoil_monotonic() {
        let mut last = (0.0, 1.0);
        for i in 0..=10 {
            let h = i as f32 / 10.0;
            let s = heat_extra_spread_deg(h, 0.4);
            let r = recoil_mult(h);
            assert!(s >= last.0 && r >= last.1);
            last = (s, r);
        }
        assert_eq!(heat_extra_spread_deg(0.0, 0.4), 0.0);
        assert!(heat_extra_spread_deg(1.0, 0.4) > 0.9 && recoil_mult(1.0) > 1.4);
    }

    #[test]
    fn overheat_locks_then_recovers() {
        let d = by_id("ar556").unwrap();
        let s = barrel_spec(&d);
        let cl = Climate::dry(20.0);
        let n = rounds_to_overheat(&s, &cl, d.rpm).expect("full auto overheats");
        println!("ar556 rounds to overheat @750rpm 20C: {n} ({:.2} K/shot)", s.k_per_shot());
        assert!((40..=120).contains(&n), "{n}");
        let mut b = BarrelHeat { temp_c: T_OVERHEAT_C + 1.0, overheated: true };
        let lock = b.lockout_left_s(&s, &cl);
        let mut t = 0.0;
        while b.overheated {
            b.step(&s, &cl, 0.1);
            t += 0.1;
        }
        assert!((t - lock).abs() < 0.3, "{t} vs {lock}");
        assert!((3.0..30.0).contains(&t), "lockout {t}s");
        // Semi-auto pistols at a sane pace never lock; crossbow has no propellant heat.
        assert!(rounds_to_overheat(&barrel_spec(&by_id("p9").unwrap()), &cl, 60.0).is_none());
        assert_eq!(barrel_spec(&by_id("xbow").unwrap()).heat_per_shot_j, 0.0);
    }

    #[test]
    fn hot_level_has_less_headroom() {
        let s = barrel_spec(&by_id("smg9c").unwrap());
        let cold = rounds_to_overheat(&s, &Climate::dry(-9.0), 800.0).unwrap();
        let hot = rounds_to_overheat(&s, &Climate::dry(33.0), 800.0).unwrap();
        println!("smg9c rounds to overheat: -9C {cold}, 33C {hot}");
        assert!(hot < cold);
    }
}
