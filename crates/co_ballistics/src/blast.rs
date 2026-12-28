//! B1 (ARMS, wave 5b): blast physics for every `Explosion` (launcher round, barrels, fuel tanks, crates, robot).
//!
//! ```text
//! W     = energy_j / 4.184e6                         TNT-equivalent kg
//! Z     = d / W^(1/3)                                scaled distance (m/kg^(1/3))
//! P(Z)  = 101.3 kPa * 808 (1 + (Z/4.5)^2) / sqrt((1 + (Z/0.048)^2)(1 + (Z/0.32)^2)(1 + (Z/1.35)^2))   Kinney & Graham peak overpressure
//! i(Z)  = 100 Pa s * W^(1/3) * 0.067 sqrt(1 + (Z/0.23)^4) / (Z^2 (1 + (Z/1.55)^3)^(1/3))              scaled positive impulse (bar ms -> Pa s)
//! damage = BLAST_DMG * min(1, P / P_FULL)^0.8 * taper(d / radius) * (cover ? COVER_MULT : 1)
//!     taper(x) = max(0, 1 - x^4)                      (contract: falls to 0 at `Explosion.radius`)
//! knockback impulse (N s) = min(KNOCK_GAIN * i * FRONTAL_AREA, KNOCK_MAX) * taper * cover
//!     KNOCK_GAIN = 12: game-tuned (fragment + gas momentum and the comic push; the bare air impulse of 45 g TNT moves
//!     an 80 kg body only ~0.2 m/s at 1 m)
//! fragments: N steel fragments, ~0.4 g at 900-1300 m/s, isotropic (hemisphere away from the struck surface);
//!            they are ordinary `Projectile`s (`ProjectileKind::Fragment(Steel)`): cover stops them, bodies take wounds.
//! ```
use crate::projectile::{Construction, Projectile, ProjectileKind};
use co_core::{Caliber, EntityId, MaterialId, Rng, Vec3};

pub const TNT_J_PER_KG: f32 = 4.184e6;
pub const BLAST_DMG: f32 = 140.0;
pub const P_FULL_KPA: f32 = 60.0;
pub const COVER_MULT: f32 = 0.25;
pub const FRONTAL_AREA_M2: f32 = 0.7;
pub const KNOCK_MAX_NS: f32 = 400.0;
pub const KNOCK_GAIN: f32 = 12.0;
pub const FRAG_MASS_KG: f32 = 0.0004;
pub const FRAG_DRAG_K: f32 = 0.012;
pub const FRAG_LIFE_S: f32 = 0.2;

pub fn tnt_kg(energy_j: f32) -> f32 {
    (energy_j / TNT_J_PER_KG).max(1e-6)
}

fn scaled(d: f32, w: f32) -> f32 {
    d.max(0.05) / w.cbrt()
}

/// Peak incident overpressure (kPa) at distance `d` (m) of `w` kg TNT.
pub fn overpressure_kpa(d: f32, w: f32) -> f32 {
    let z = scaled(d, w);
    let num = 808.0 * (1.0 + (z / 4.5).powi(2));
    let den = ((1.0 + (z / 0.048).powi(2)) * (1.0 + (z / 0.32).powi(2)) * (1.0 + (z / 1.35).powi(2))).sqrt();
    101.325 * num / den
}

/// Positive-phase impulse (Pa s) at `d` of `w` kg TNT.
pub fn impulse_pa_s(d: f32, w: f32) -> f32 {
    let z = scaled(d, w);
    let i = 0.067 * (1.0 + (z / 0.23).powi(4)).sqrt() / (z * z * (1.0 + (z / 1.55).powi(3)).cbrt());
    100.0 * w.cbrt() * i
}

pub fn taper(d: f32, radius: f32) -> f32 {
    if radius <= 0.0 {
        return 0.0;
    }
    (1.0 - (d / radius).powi(4)).max(0.0)
}

/// Blast damage (HP-like, same scale as `BodyHit.damage`) at distance `d`.
pub fn blast_damage(d: f32, energy_j: f32, radius: f32, covered: bool) -> f32 {
    let p = overpressure_kpa(d, tnt_kg(energy_j));
    let c = if covered { COVER_MULT } else { 1.0 };
    BLAST_DMG * (p / P_FULL_KPA).min(1.0).powf(0.8) * taper(d, radius) * c
}

/// Knockback impulse (N s) on a standing body at `d`.
pub fn knockback_ns(d: f32, energy_j: f32, radius: f32, covered: bool) -> f32 {
    let c = if covered { COVER_MULT } else { 1.0 };
    (KNOCK_GAIN * impulse_pa_s(d, tnt_kg(energy_j)) * FRONTAL_AREA_M2).min(KNOCK_MAX_NS) * taper(d, radius) * c
}

/// ANIM-5's ladder on dv = impulse / mass.
pub const FALL_DV: f32 = 1.4;
pub const THROW_DV: f32 = 2.5;
pub const THROW_GAIN: f32 = 1.3;
pub const THROW_MAX: f32 = 6.5;
/// The player is thrown at 60 % (ANIM-5).
pub const PLAYER_THROW: f32 = 0.6;

/// A blast takes a body off its feet: launch velocity (m/s) and spin (rad/s). `away` = body centre minus blast, `low` = the
/// blast is below the hips (legs swept out first), `side` = -1..1 offset. None below 1.4 m/s: he only staggers.
pub fn launch(impulse_ns: f32, mass_kg: f32, away: Vec3, low: bool, side: f32) -> Option<(Vec3, Vec3)> {
    let dv = impulse_ns / mass_kg.max(1.0);
    if dv < FALL_DV {
        return None;
    }
    let v = if dv >= THROW_DV { (dv * THROW_GAIN).min(THROW_MAX) } else { dv };
    let flat = Vec3::new(away.x, 0.0, away.z).normalize_or(Vec3::X);
    let lift = away.normalize_or(Vec3::Y).y.asin().clamp(30f32.to_radians(), 55f32.to_radians());
    // Legs first = the feet go with the blast, the head stays behind: backwards about the axis across the launch.
    let across = Vec3::Y.cross(flat);
    let spin = (90.0 * dv).min(400.0).to_radians() * if low { -1.0 } else { 1.0 };
    Some(((flat * lift.cos() + Vec3::Y * lift.sin()) * v, across * spin + Vec3::Y * 60f32.to_radians() * side.clamp(-1.0, 1.0)))
}

/// Steel fragments for a detonation at `pos`. `normal` = struck surface normal (ZERO = air burst: full sphere).
pub fn fragments(pos: Vec3, normal: Vec3, n: u32, shooter: EntityId, seed: u64) -> Vec<Projectile> {
    let mut rng = Rng::new(seed ^ 0xF4A6_0000_0000_0001);
    let nrm = normal.normalize_or_zero();
    (0..n)
        .map(|i| {
            let mut d = Vec3::new(rng.gauss(), rng.gauss(), rng.gauss()).normalize_or(Vec3::Y);
            if nrm != Vec3::ZERO && d.dot(nrm) < 0.0 {
                d -= 2.0 * d.dot(nrm) * nrm;
            }
            let v = rng.range(900.0, 1300.0);
            let mut p = Projectile::new(i, shooter, Caliber::Lr22, pos + d * 0.05, d, seed.wrapping_add(i as u64));
            p.kind = ProjectileKind::Fragment(MaterialId::Steel);
            p.vel = d * v;
            p.mass = FRAG_MASS_KG;
            p.diameter_mm = 4.0;
            p.drag_k = FRAG_DRAG_K;
            p.construction = Construction::Bolt;
            p.max_age = FRAG_LIFE_S;
            p
        })
        .collect()
}

/// Fragments thrown per source kind (index = `ExplosionSource` order: Grenade, Barrel, FuelTank, AmmoCrate, Robot).
pub const FRAGMENTS_BY_SOURCE: [u32; 5] = [120, 60, 40, 80, 30];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockWorld;
    use crate::step::{step, BallisticEvent};

    const GL40_J: f32 = 0.045 * TNT_J_PER_KG;

    #[test]
    fn overpressure_matches_kinney_graham_reference_points() {
        // Kinney & Graham, 1 kg TNT: Z = 1 -> ~10 bar, Z = 5 -> ~0.3 bar, Z = 10 -> ~0.1 bar (free air).
        let p1 = overpressure_kpa(1.0, 1.0);
        let p5 = overpressure_kpa(5.0, 1.0);
        let p10 = overpressure_kpa(10.0, 1.0);
        println!("1 kg TNT: P(1 m) {p1:.0} kPa, P(5 m) {p5:.1} kPa, P(10 m) {p10:.1} kPa");
        assert!(p1 > 300.0 && p1 < 1500.0);
        assert!(p5 > 15.0 && p5 < 60.0);
        assert!(p10 > 5.0 && p10 < 20.0);
    }

    #[test]
    fn gl40_blast_falloff_table() {
        let r = 8.0;
        let mut last = f32::INFINITY;
        println!("| d m | P kPa | damage | covered | knock N s |");
        for d in [0.5f32, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0] {
            let dmg = blast_damage(d, GL40_J, r, false);
            println!("| {d} | {:.1} | {dmg:.1} | {:.1} | {:.1} |", overpressure_kpa(d, 0.045), blast_damage(d, GL40_J, r, true), knockback_ns(d, GL40_J, r, false));
            assert!(dmg <= last + 1e-3);
            last = dmg;
        }
        assert!(blast_damage(1.0, GL40_J, r, false) >= 100.0, "point blank is lethal");
        assert!(blast_damage(8.0, GL40_J, r, false) == 0.0 && blast_damage(10.0, GL40_J, r, false) == 0.0);
        assert!(blast_damage(2.0, GL40_J, r, true) < 0.3 * blast_damage(2.0, GL40_J, r, false));
        assert!(knockback_ns(1.0, GL40_J, r, false) > knockback_ns(4.0, GL40_J, r, false));
    }

    #[test]
    fn launch_ladder_direction_and_one_formula() {
        let away = Vec3::new(3.0, 1.0, 0.0);
        println!("| d m | J N s | v m/s |");
        for d in [0.5f32, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0] {
            let j = knockback_ns(d, GL40_J, 8.0, false);
            println!("| {d} | {j:.0} | {:.2} |", launch(j, 80.0, away, true, 0.0).map_or(0.0, |l| l.0.length()));
        }
        assert!(launch(1.39 * 80.0, 80.0, away, true, 0.0).is_none());
        let (v, _) = launch(2.0 * 80.0, 80.0, away, true, 0.0).unwrap();
        assert!((v.length() - 2.0).abs() < 1e-3 && v.x > 0.0 && (v.y / v.length()).asin().to_degrees() > 29.9);
        let top = launch(9.0 * 80.0, 80.0, Vec3::Y, true, 0.0).unwrap().0;
        assert!((top.length() - THROW_MAX).abs() < 1e-3 && (top.y / top.length()).asin().to_degrees() < 55.1);
        // Feet swept away along +x: at the feet (below the centre) the spin adds +x speed.
        let (_, w) = launch(300.0, 80.0, away, true, 0.0).unwrap();
        assert!(w.cross(Vec3::NEG_Y).x > 0.0, "{w}");
    }

    #[test]
    fn fragments_are_hemisphere_on_ground_and_stopped_by_cover() {
        let f = fragments(Vec3::new(0.0, 0.05, 0.0), Vec3::Y, 36, EntityId(1), 7);
        assert_eq!(f.len(), 36);
        assert!(f.iter().all(|p| p.vel.y >= 0.0 && matches!(p.kind, ProjectileKind::Fragment(MaterialId::Steel))));
        // Same seed = same fragments.
        assert_eq!(fragments(Vec3::ZERO, Vec3::Y, 8, EntityId(1), 3), fragments(Vec3::ZERO, Vec3::Y, 8, EntityId(1), 3));
        // An actor 4 m away behind a concrete wall takes no fragment; in the open some fragments connect.
        let hits = |wall: bool| {
            let mut w = MockWorld::default().actor(EntityId(9), Vec3::new(0.0, 0.0, -4.0), false, false);
            if wall {
                w = w.solid(Vec3::new(0.0, 1.0, -2.0), Vec3::new(6.0, 4.0, 0.3), MaterialId::Concrete);
            }
            let mut n = 0;
            for mut p in fragments(Vec3::new(0.0, 1.0, 0.0), Vec3::ZERO, 400, EntityId(1), 11) {
                let mut rng = Rng::new(1);
                for _ in 0..30 {
                    n += step(&mut p, 1.0 / 60.0, &w, &mut rng).iter().filter(|e| matches!(e, BallisticEvent::BodyHit { .. })).count();
                }
            }
            n
        };
        let (open, covered) = (hits(false), hits(true));
        println!("400 fragments at 4 m: open {open} body hits, behind 30 cm concrete {covered}");
        assert!(open > 0 && covered == 0);
    }
}
