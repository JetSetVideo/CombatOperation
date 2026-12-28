//! Era weapon catalogue (1950s..2010s) and handling times derived from physics.
//!
//! Names are generic, era-flavoured descriptions (game content, not a gun manual).
//! Masses and lengths are game-tuned round numbers.
//!
//! ## Handling-time formula (documented, tested)
//! Moving a weapon from where it is carried to the shooting position is a mass
//! accelerated by a bounded arm force over a distance, plus the time to swing its
//! length through the arc, plus a fixed reaction/grip time:
//!
//! ```text
//! draw_s    = T_GRIP + sqrt(2 * d_carry * mass / F_ARM) + K_SWING * length
//! holster_s = HOLSTER_RATIO * draw_s            (putting away still needs a reach and a re-grip)
//! stow_s    = long guns only (length >= LONG_GUN_M): STOW_BASE + STOW_PER_M * length
//!             (slinging a long gun on the back / clearing it from the arms)
//! ads_s     = ADS_BASE + ADS_PER_KG * mass + ADS_PER_M * length   (front-heavy guns settle slower)
//! switch_time(from, to) = holster_s(from) + stow_s(from) + draw_s(to)
//! ```
//! with `d_carry` = 0.50 m (pouch/holster, short weapons) or 0.85 m (sling, long guns),
//! `F_ARM` = 55 N, `T_GRIP` = 0.18 s, `K_SWING` = 0.22 s/m. Bigger = slower both ways.
use co_core::Caliber;
use serde::{Deserialize, Serialize};

pub const T_GRIP: f32 = 0.18;
pub const F_ARM: f32 = 55.0;
pub const K_SWING: f32 = 0.22;
pub const D_SHORT: f32 = 0.50;
pub const D_LONG: f32 = 0.85;
pub const HOLSTER_RATIO: f32 = 0.8;
pub const LONG_GUN_M: f32 = 0.6;
pub const STOW_BASE: f32 = 0.10;
pub const STOW_PER_M: f32 = 0.15;
pub const ADS_BASE: f32 = 0.12;
pub const ADS_PER_KG: f32 = 0.035;
pub const ADS_PER_M: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeaponClass {
    Pistol,
    Revolver,
    Smg,
    BattleRifle,
    AssaultRifle,
    Shotgun,
    Sniper,
    Crossbow,
    Throwable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FireMode {
    Semi,
    Auto,
    /// Pump/bolt/lever: one shot per press, long cycle (low rpm).
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Throwable {
    Frag,
    Flash,
    Smoke,
}

/// Recoil pattern. Kick per shot k (0-based, in a burst):
/// `vertical(k) = vertical_deg * (1 + CLIMB * min(k, 8))`,
/// `horizontal(k) = horizontal_deg * sin(1.7 * k + seed)` (deterministic wander),
/// recovery: the offset decays as `exp(-recovery_per_s * t)`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecoilPattern {
    pub vertical_deg: f32,
    pub horizontal_deg: f32,
    pub recovery_per_s: f32,
    pub seed: f32,
}

pub const RECOIL_CLIMB: f32 = 0.08;

impl RecoilPattern {
    pub fn kick(&self, k: u32) -> (f32, f32) {
        let v = self.vertical_deg * (1.0 + RECOIL_CLIMB * (k.min(8) as f32));
        let h = self.horizontal_deg * (1.7 * k as f32 + self.seed).sin();
        (v, h)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeaponDef {
    pub id: &'static str,
    pub name: &'static str,
    pub class: WeaponClass,
    /// First year the weapon fits the setting.
    pub era_from: u16,
    pub caliber: Option<Caliber>,
    pub throwable: Option<Throwable>,
    pub mass_kg: f32,
    pub length_m: f32,
    /// 0..1 how cumbersome: derived `clamp((length - 0.15) / 1.3 + mass / 40)`.
    pub bulk: f32,
    pub rpm: f32,
    pub mag: u32,
    pub mode: FireMode,
    pub suppressed: bool,
    /// Mechanical cone half-angle when fully aimed, degrees.
    pub accuracy_deg: f32,
    pub recoil: RecoilPattern,
    /// B1 (ARMS): grenade-launcher ballistics; `Some` only for launchers (caliber is None, no `ShotFired`).
    pub launcher: Option<LauncherSpec>,
}

/// 40 mm low-velocity grenade round fired by a break-action launcher (B1, ARMS). Game-tuned round numbers in the
/// range of the 1960s 40x46 mm family: ~76 m/s, ~230 g, ~32 g of HE (~0.045 kg TNT eq.), arming after a few metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LauncherSpec {
    pub muzzle_velocity: f32,
    pub round_mass_kg: f32,
    pub diameter_mm: f32,
    /// Quadratic drag factor k (1/m): a = g - k |v| v.
    pub drag_k: f32,
    /// Fuse arms after this flight distance (m); an unarmed round bounces.
    pub arm_m: f32,
    /// Self-destruct / time fuse (s after firing).
    pub fuse_s: f32,
    /// TNT-equivalent charge (kg) -> `Explosion.energy_j = tnt_kg * 4.184e6`.
    pub tnt_kg: f32,
    /// Lethal blast radius (m) -> `Explosion.radius`.
    pub radius_m: f32,
    /// Steel fragments thrown on detonation.
    pub fragments: u32,
    /// Heat into the barrel per shot (J): low-pressure round, little heat.
    pub barrel_heat_j: f32,
    /// Muzzle climb per shot (deg): the launcher has no calibre, so its kick is explicit.
    pub recoil_deg: f32,
}

pub const GL40: LauncherSpec = LauncherSpec {
    muzzle_velocity: 76.0,
    round_mass_kg: 0.23,
    diameter_mm: 40.0,
    drag_k: 0.0009,
    arm_m: 8.0,
    fuse_s: 9.0,
    tnt_kg: 0.045,
    radius_m: 8.0,
    fragments: 120,
    barrel_heat_j: 900.0,
    recoil_deg: 7.0,
};

impl WeaponDef {
    pub fn is_launcher(&self) -> bool {
        self.launcher.is_some()
    }
    pub fn is_dart(&self) -> bool {
        self.id == DART_ID
    }
}

/// Recoil derivation: momentum of the ejecta (projectile x 1.5 for gases) over the
/// weapon mass gives the recoil velocity; shoulder-fired guns transfer less into
/// muzzle climb. `vertical_deg = 0.35 * (1.5 * m_b * v) / M * shoulder`.
pub fn derive_recoil(caliber: Option<Caliber>, mass_kg: f32, class: WeaponClass, seed: f32) -> RecoilPattern {
    let Some(c) = caliber else {
        return RecoilPattern { vertical_deg: 0.0, horizontal_deg: 0.0, recovery_per_s: 8.0, seed };
    };
    let p = c.props();
    let impulse = 1.5 * p.mass * p.pellets as f32 * p.muzzle_velocity;
    let shoulder = match class {
        WeaponClass::Pistol | WeaponClass::Revolver => 1.0,
        _ => 0.8,
    };
    let vertical = 0.35 * impulse / mass_kg.max(0.3) * shoulder;
    RecoilPattern {
        vertical_deg: vertical,
        horizontal_deg: vertical * 0.35,
        recovery_per_s: 9.0 / (1.0 + 0.08 * mass_kg),
        seed,
    }
}

pub fn derive_bulk(mass_kg: f32, length_m: f32) -> f32 {
    ((length_m - 0.15) / 1.3 + mass_kg / 40.0).clamp(0.0, 1.0)
}

impl WeaponDef {
    pub fn is_long_gun(&self) -> bool {
        self.length_m >= LONG_GUN_M
    }
    pub fn carry_distance(&self) -> f32 {
        if self.is_long_gun() {
            D_LONG
        } else {
            D_SHORT
        }
    }
    /// Seconds to bring the weapon from its carry spot to ready.
    pub fn draw_s(&self) -> f32 {
        T_GRIP + (2.0 * self.carry_distance() * self.mass_kg / F_ARM).sqrt() + K_SWING * self.length_m
    }
    /// Seconds to put it away (without the long-gun stow penalty).
    pub fn holster_s(&self) -> f32 {
        HOLSTER_RATIO * self.draw_s()
    }
    /// Extra seconds to sling a long gun when switching away from it.
    pub fn stow_penalty_s(&self) -> f32 {
        if self.is_long_gun() {
            STOW_BASE + STOW_PER_M * self.length_m
        } else {
            0.0
        }
    }
    pub fn ads_s(&self) -> f32 {
        ADS_BASE + ADS_PER_KG * self.mass_kg + ADS_PER_M * self.length_m
    }
    /// Cone added when firing from the hip (not aimed): longer/heavier = harder to point.
    pub fn hip_extra_deg(&self) -> f32 {
        1.4 + 1.0 * self.length_m + 0.10 * self.mass_kg
    }
    pub fn cycle_s(&self) -> f32 {
        60.0 / self.rpm.max(1.0)
    }
    pub fn reload_s(&self) -> f32 {
        // Bigger magazines and longer guns take longer; manual actions load one round at a time.
        let base = 1.1 + 0.6 * self.bulk;
        if self.is_dart() {
            return DART_RELOAD_S;
        }
        if self.launcher.is_some() {
            // Break open, extract the case, insert a round, close (B3: MOTION6 animates it over this time).
            return 2.4;
        }
        match self.mode {
            FireMode::Manual if self.mag > 1 && self.class == WeaponClass::Shotgun => base + 0.35 * self.mag as f32,
            _ => base,
        }
    }
    pub fn loudness(&self) -> f32 {
        if self.is_dart() {
            return DART_LOUDNESS;
        }
        let l = self.caliber.map(|c| c.props().loudness).unwrap_or(0.1);
        match self.class {
            _ if !self.suppressed => l,
            WeaponClass::Crossbow => l * 0.15,
            // No silencer is silent (MIL-12): 0.20 is heard at ~9 m, a little further than a walk.
            _ => l.min(SILENCED_LOUDNESS),
        }
    }
}

/// Loudness of a suppressed firearm (caliber scale, gunshot = 1).
pub const SILENCED_LOUDNESS: f32 = 0.20;

/// `switch_time(from, to) = holster(from) + stow(from) + draw(to)`. Same weapon = 0.
pub fn switch_time(from: &WeaponDef, to: &WeaponDef) -> f32 {
    if from.id == to.id {
        return 0.0;
    }
    from.holster_s() + from.stow_penalty_s() + to.draw_s()
}

#[allow(clippy::too_many_arguments)]
fn w(
    id: &'static str,
    name: &'static str,
    class: WeaponClass,
    era_from: u16,
    caliber: Option<Caliber>,
    mass_kg: f32,
    length_m: f32,
    rpm: f32,
    mag: u32,
    mode: FireMode,
    suppressed: bool,
    accuracy_deg: f32,
) -> WeaponDef {
    let seed = id.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) as f32 % 6.283;
    WeaponDef {
        id,
        name,
        class,
        era_from,
        caliber,
        throwable: None,
        mass_kg,
        length_m,
        bulk: derive_bulk(mass_kg, length_m),
        rpm,
        mag,
        mode,
        suppressed,
        accuracy_deg,
        recoil: derive_recoil(caliber, mass_kg, class, seed),
        launcher: None,
    }
}

/// Break-action 40 mm launcher (B1). Class `Shotgun` on purpose: a break-open single-shot shoulder weapon handles like
/// the sawn double for camera/AI/gear fallbacks, and no new `WeaponClass` variant breaks other lanes' exhaustive matches.
fn launcher(id: &'static str, name: &'static str, era_from: u16, spec: LauncherSpec, mass_kg: f32, length_m: f32) -> WeaponDef {
    let mut d = w(id, name, WeaponClass::Shotgun, era_from, None, mass_kg, length_m, 12.0, 1, FireMode::Manual, false, 0.9);
    d.launcher = Some(spec);
    d.recoil = RecoilPattern { vertical_deg: spec.recoil_deg, horizontal_deg: spec.recoil_deg * 0.3, recovery_per_s: 6.0, seed: d.recoil.seed };
    d
}

fn throwable(id: &'static str, name: &'static str, kind: Throwable, era_from: u16, mass_kg: f32) -> WeaponDef {
    let mut d = w(id, name, WeaponClass::Throwable, era_from, None, mass_kg, 0.12, 40.0, 1, FireMode::Manual, false, 2.5);
    d.throwable = Some(kind);
    d
}

/// The full era catalogue (22 entries). Ids are stable keys.
pub fn catalogue() -> Vec<WeaponDef> {
    use Caliber::*;
    use FireMode::*;
    use WeaponClass::*;
    vec![
        // Pistols
        w("p22s", "Silenced .22 spy pistol", Pistol, 1950, Some(Lr22), 1.0, 0.30, 400.0, 10, Semi, true, 0.9),
        w("p765", "7.65 pocket pistol", Pistol, 1950, Some(Acp32), 0.7, 0.17, 400.0, 8, Semi, false, 1.1),
        w("p9", "9mm service pistol", Pistol, 1950, Some(Para9), 0.95, 0.20, 420.0, 15, Semi, false, 0.8),
        w("p45", ".45 service pistol", Pistol, 1950, Some(Acp45), 1.1, 0.22, 380.0, 7, Semi, false, 0.8),
        // Revolvers
        w("r357", ".357 six-shot revolver", Revolver, 1955, Some(Magnum357), 1.2, 0.28, 180.0, 6, Semi, false, 0.6),
        w("r357s", ".357 snub revolver", Revolver, 1960, Some(Magnum357), 0.75, 0.18, 180.0, 5, Semi, false, 1.2),
        // SMGs
        w("smg9s", "9mm stamped-steel SMG", Smg, 1950, Some(Para9), 3.6, 0.62, 550.0, 32, Auto, false, 1.4),
        w("smg45", ".45 drum SMG", Smg, 1950, Some(Acp45), 4.9, 0.85, 700.0, 50, Auto, false, 1.6),
        w("smg9c", "9mm compact SMG", Smg, 1965, Some(Para9), 2.6, 0.55, 800.0, 30, Auto, false, 1.1),
        // Battle / assault rifles
        w("br762", "7.62 battle rifle", BattleRifle, 1950, Some(Nato762), 4.4, 1.05, 650.0, 20, Auto, false, 0.35),
        w("ar762", "7.62x39 assault rifle", AssaultRifle, 1955, Some(Soviet762x39), 3.9, 0.88, 600.0, 30, Auto, false, 0.55),
        w("ar556", "5.56 assault rifle", AssaultRifle, 1965, Some(Nato556), 3.4, 0.99, 750.0, 30, Auto, false, 0.4),
        w("cb556", "5.56 short carbine", AssaultRifle, 1995, Some(Nato556), 2.9, 0.80, 800.0, 30, Auto, false, 0.45),
        // Shotguns
        w("sg12p", "12ga pump shotgun", Shotgun, 1950, Some(Gauge12), 3.6, 1.0, 60.0, 6, Manual, false, 2.8),
        w("sg12d", "12ga sawn double", Shotgun, 1950, Some(Gauge12), 2.7, 0.65, 240.0, 2, Semi, false, 3.6),
        // Sniper
        w("sn762", "7.62 bolt sniper rifle", Sniper, 1955, Some(Nato762), 5.0, 1.12, 45.0, 5, Manual, false, 0.08),
        w("sn338", ".338 long-range rifle", Sniper, 1990, Some(Lapua338), 6.8, 1.25, 40.0, 5, Manual, false, 0.05),
        w("am50", ".50 anti-materiel rifle", Sniper, 1985, Some(Bmg50), 13.0, 1.45, 35.0, 10, Semi, false, 0.07),
        // Crossbow (XIII homage)
        w("xbow", "Pistol-grip crossbow", Crossbow, 1950, Some(Bolt), 3.0, 0.80, 8.0, 1, Manual, true, 0.25),
        // Grenade launcher (B1, wave 5): break-action 40 mm, 1961+.
        launcher("gl40", "40mm break-action launcher", 1961, GL40, 2.7, 0.73),
        // Throwables
        throwable("frag", "Frag grenade", self::Throwable::Frag, 1950, 0.45),
        // First public use: Mogadishu, October 1977.
        throwable("flash", "Flash grenade", self::Throwable::Flash, 1977, 0.35),
        throwable("smoke", "Smoke grenade", self::Throwable::Smoke, 1950, 0.55),
    ]
}

/// Wave 6 E6: the dart pistol. NOT in `catalogue()`: the range table and the codex list what the player may always take,
/// and this one is issued on three missions only (`dart::issue`). `by_id` / `by_name` do find it.
pub fn dart_pistol() -> WeaponDef {
    w(DART_ID, "Tranquilliser dart pistol", WeaponClass::Pistol, 1960, None, 1.1, 0.34, 60.0, 1, FireMode::Semi, true, 0.5)
}
pub const DART_ID: &str = "dart";
/// Gas pop: heard at about 5 m.
pub const DART_LOUDNESS: f32 = 0.08;
pub const DART_RELOAD_S: f32 = 2.5;

pub fn by_id(id: &str) -> Option<WeaponDef> {
    catalogue().into_iter().chain([dart_pistol()]).find(|d| d.id == id)
}

/// Lookup by id OR display name (case-insensitive) — `MissionDef::loadout` may use either.
pub fn by_name(name: &str) -> Option<WeaponDef> {
    let n = name.trim().to_ascii_lowercase();
    catalogue().into_iter().chain([dart_pistol()]).find(|d| d.id == n || d.name.to_ascii_lowercase() == n)
}

/// Markdown table of the catalogue with every derived number (for notes/boards).
pub fn table_markdown() -> String {
    let mut s = String::from("| id | name | class | from | kg | m | bulk | rpm | mag | draw s | holster s | stow s | ads s | recoil v deg |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for d in catalogue() {
        s += &format!(
            "| {} | {} | {:?} | {} | {:.2} | {:.2} | {:.2} | {:.0} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |\n",
            d.id, d.name, d.class, d.era_from, d.mass_kg, d.length_m, d.bulk, d.rpm, d.mag, d.draw_s(), d.holster_s(), d.stow_penalty_s(), d.ads_s(), d.recoil.vertical_deg
        );
    }
    s
}

/// Five era-appropriate slots (keys 1..5): sidearm, compact, rifle, specialist, throwable.
pub fn era_loadout(year: u32) -> [&'static str; 5] {
    match year {
        0..=1959 => ["p22s", "smg9s", "br762", "xbow", "frag"],
        // B1 (ARMS, wave 5): the 40 mm break-action launcher is the 1960s specialist (1961+). Levels without a mission
        // loadout (Proving Ground 1965, the range) carry it in slot 4.
        1960..=1969 => ["p765", "smg9c", "ar762", "gl40", "smoke"],
        1970..=1979 => ["r357", "smg9c", "ar556", "sn762", "frag"],
        1980..=1989 => ["p9", "smg9c", "ar556", "sg12d", "flash"],
        1990..=1999 => ["p45", "smg9c", "cb556", "sn338", "smoke"],
        _ => ["p9", "smg9c", "cb556", "sn338", "frag"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(id: &str) -> WeaponDef {
        by_id(id).unwrap()
    }

    #[test]
    fn catalogue_has_16_plus_unique_era_entries() {
        let c = catalogue();
        assert!(c.len() >= 16, "{}", c.len());
        let mut ids: Vec<_> = c.iter().map(|d| d.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), c.len());
        for class in [WeaponClass::Pistol, WeaponClass::Revolver, WeaponClass::Smg, WeaponClass::BattleRifle, WeaponClass::AssaultRifle, WeaponClass::Shotgun, WeaponClass::Sniper, WeaponClass::Crossbow, WeaponClass::Throwable] {
            assert!(c.iter().any(|d| d.class == class), "{class:?}");
        }
        assert!(c.iter().any(|d| d.caliber == Some(Caliber::Lr22) && d.suppressed));
        for t in [Throwable::Frag, Throwable::Flash, Throwable::Smoke] {
            assert!(c.iter().any(|d| d.throwable == Some(t)));
        }
        assert!(c.iter().all(|d| (1950..=2015).contains(&d.era_from)));
        // B1: exactly one launcher, single-shot, no calibre (fire() never emits ShotFired for it).
        let gl: Vec<_> = c.iter().filter(|d| d.is_launcher()).collect();
        assert_eq!(gl.len(), 1);
        assert!(gl[0].caliber.is_none() && gl[0].mag == 1 && gl[0].throwable.is_none() && gl[0].era_from >= 1961);
        assert!(gl[0].recoil.vertical_deg > 0.0 && gl[0].reload_s() > 2.0);
    }

    #[test]
    fn switch_time_ordering_sniper_to_rifle_beats_pistol_to_smg() {
        let a = switch_time(&d("sn338"), &d("ar556"));
        let b = switch_time(&d("p9"), &d("smg9c"));
        assert!(a > b, "sniper->rifle {a} vs pistol->smg {b}");
    }

    #[test]
    fn switch_counts_both_directions_and_long_gun_stow() {
        let p = d("p9");
        let r = d("ar556");
        assert!((switch_time(&r, &p) - (r.holster_s() + r.stow_penalty_s() + p.draw_s())).abs() < 1e-6);
        assert!(r.stow_penalty_s() > 0.0 && p.stow_penalty_s() == 0.0);
        assert_eq!(switch_time(&p, &p), 0.0);
        // Swapping in either direction is longer than a small-to-small swap.
        let p2 = d("p45");
        assert!(switch_time(&r, &p) > switch_time(&p2, &p));
        assert!(switch_time(&p, &r) > switch_time(&p2, &p));
    }

    #[test]
    fn draw_is_monotonic_in_mass_and_length() {
        let mut a = d("p9");
        let base = a.draw_s();
        a.mass_kg += 1.0;
        assert!(a.draw_s() > base);
        let mut b = d("p9");
        b.length_m += 0.2;
        assert!(b.draw_s() > base);
        assert!(d("am50").ads_s() > d("ar556").ads_s() && d("ar556").ads_s() > d("p9").ads_s());
    }

    #[test]
    fn recoil_scales_with_caliber_momentum_and_inverse_mass() {
        assert!(d("p45").recoil.vertical_deg > d("p22s").recoil.vertical_deg);
        let (v0, _) = d("ar556").recoil.kick(0);
        let (v5, _) = d("ar556").recoil.kick(5);
        assert!(v5 > v0);
        assert!(d("xbow").recoil.vertical_deg > 0.0);
    }

    #[test]
    fn print_table_and_switch_matrix() {
        // `cargo test -p co_combat print_table -- --nocapture` dumps the derived numbers.
        println!("{}", table_markdown());
        for (a, b) in [("sn338", "ar556"), ("p9", "smg9c"), ("ar556", "p9"), ("p9", "ar556"), ("am50", "p9"), ("p22s", "frag")] {
            println!("switch {a}->{b} = {:.3}s", switch_time(&d(a), &d(b)));
        }
        assert!(by_name("Silenced .22 spy pistol").is_some() && by_name("XBOW").is_some());
    }

    #[test]
    fn era_loadouts_resolve() {
        assert!(era_loadout(1965).contains(&"gl40"));
        assert_eq!(d("flash").era_from, 1977);
        assert!((d("p22s").loudness() - 0.20).abs() < 1e-6 && d("xbow").loudness() < 0.05 && d("p9").loudness() > 0.6);
        for y in [1950, 1965, 1972, 1984, 1995, 2010] {
            for id in era_loadout(y) {
                let def = by_id(id).unwrap();
                assert!(def.era_from as u32 <= y.max(1950), "{id} in {y}");
            }
        }
    }
}
