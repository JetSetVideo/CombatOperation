//! Solid interaction: ricochet roll, penetration energy cost, exit deviation,
//! deformation. Pure functions (the penetration table calls them directly).
use crate::projectile::{Construction, Projectile};
use co_core::{geom, MaterialId, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Went through and came out the other side.
    Pass,
    /// Embedded / stopped inside.
    Stop,
    /// Glanced off the entry surface.
    Ricochet,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SolidInteraction {
    pub outcome: Outcome,
    /// Entry incidence, degrees from the surface normal (0 = square hit).
    pub incidence_deg: f32,
    /// Exit angle, degrees between the internal path and the exit normal.
    pub exit_deg: f32,
    /// Effective thickness: path length through the solid (m).
    pub path_m: f32,
    /// Probability of ricochet at this incidence (what the roll was tested against).
    pub ricochet_p: f32,
    /// Energy the solid takes to pass through (J).
    pub cost_j: f32,
    pub energy_in: f32,
    /// Residual energy (0 when stopped).
    pub energy_out: f32,
    /// Direction after the interaction (exit dir for Pass, bounce dir for Ricochet).
    pub dir_out: Vec3,
    /// Deformation after the interaction (0..1).
    pub deform_after: f32,
}

/// Material class for deformation rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hardness {
    Soft,
    Medium,
    Hard,
}

pub fn hardness(m: MaterialId) -> Hardness {
    let r = m.props().penetration_resistance;
    if matches!(m, MaterialId::Water | MaterialId::Flesh | MaterialId::Fabric) || r < 20.0 {
        Hardness::Soft
    } else if r < 200.0 {
        Hardness::Medium
    } else {
        Hardness::Hard
    }
}

/// Ricochet probability for an incidence angle (deg from normal).
/// 0 at or below the material's ricochet angle, rising to its cap at grazing (90 deg).
/// `p = ((theta - theta_r) / (90 - theta_r))^0.6 * (0.35 + 0.65 * R / (R + 300))`
pub fn ricochet_chance(incidence_deg: f32, m: MaterialId) -> f32 {
    let mp = m.props();
    let tr = mp.ricochet_angle_deg.min(89.0);
    let x = ((incidence_deg - tr) / (90.0 - tr)).clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    let r = mp.penetration_resistance;
    x.powf(0.6) * (0.35 + 0.65 * r / (r + 300.0))
}

/// Deformation gained crossing `path_m` of material `m` (linear in path, so a solid
/// split in several boxes deforms the round exactly like the whole solid).
pub fn deform_gain(c: Construction, m: MaterialId, path_m: f32) -> f32 {
    use Construction::*;
    let g = match (hardness(m), c) {
        (_, Bolt) => 0.0,
        (Hardness::Soft, Expanding) => path_m / 0.05,
        (Hardness::Soft, Shot) => path_m / 0.3,
        (Hardness::Soft, Fmj) => path_m / 0.6,
        (Hardness::Medium, Expanding) => path_m / 0.08,
        (Hardness::Medium, Shot) => path_m / 0.2,
        (Hardness::Medium, Fmj) => path_m / 2.0,
        (Hardness::Hard, Expanding) => path_m / 0.015,
        (Hardness::Hard, Shot) => path_m / 0.025,
        (Hardness::Hard, Fmj) => path_m / 0.04,
    };
    g.max(0.0)
}

/// Rotates unit `d` toward unit `target` by `angle` radians (never past it).
pub fn bend_toward(d: Vec3, target: Vec3, angle: f32) -> Vec3 {
    let cos = d.dot(target).clamp(-1.0, 1.0);
    let max = cos.acos();
    let a = angle.min(max);
    let perp = target - d * cos;
    if perp.length_squared() < 1e-10 || a <= 0.0 {
        return d;
    }
    (d * a.cos() + perp.normalize() * a.sin()).normalize()
}

/// One projectile meets one solid.
/// * `dir`: unit travel direction; `n_in`/`n_out`: outward normals at entry/exit;
/// * `path_m`: distance along `dir` inside the solid (effective thickness);
/// * `roll`: uniform [0,1) ricochet roll; `scatter`: small random vector (~gauss) for exit tumble.
///
/// Rules:
/// * ricochet when `roll < ricochet_chance(incidence)`; bounce keeps
///   `E * (0.3 + 0.5 * elasticity) * sin(incidence)` and leaves flatter than it came;
/// * otherwise cost `= path * R * A0 * avg_deform_factor * exit_factor` (deformation factor
///   averaged along the path, Simpson),
///   `exit_factor = 1 + 0.35 * (1 - cos(exit angle))` (breaking out at a grazing exit costs more);
///   pass if cost < E (residual `E - cost`) else stop;
/// * on the way through the round bends toward the entry normal by
///   `0.25 * sin(incidence) * path / (path + 0.15)` rad, then tumbles on exit by
///   `(cost / E) * (0.02 + 0.1 * sin(exit angle))` rad in the `scatter` direction.
#[allow(clippy::too_many_arguments)]
/// Extra exit deflection through glass (rad per unit of the gauss `scatter`): ~1 deg typical, ~2 deg at 2 sigma.
pub const GLASS_DEFLECT_RAD: f32 = 0.0125;

pub fn penetrate(p: &Projectile, dir: Vec3, n_in: Vec3, n_out: Vec3, path_m: f32, m: MaterialId, roll: f32, scatter: Vec3) -> SolidInteraction {
    let mp = m.props();
    let e = p.energy();
    let inc = geom::incidence_angle(dir, n_in).to_degrees();
    let path = path_m.max(0.0);
    // Would it get through if it bit in? (needed for the glance rule below)
    let bend = 0.25 * inc.to_radians().sin() * path / (path + 0.15);
    let d1 = bend_toward(dir, -n_in, bend);
    let cos_exit = d1.dot(n_out).clamp(0.0, 1.0);
    let exit_factor = 1.0 + 0.35 * (1.0 - cos_exit);
    // Deformation grows linearly along the path; the area factor is quadratic in it, so
    // Simpson's rule gives the exact path-average (split solids cost the same as whole ones).
    let gain = deform_gain(p.construction, m, path);
    let maxe = p.construction.max_expansion();
    let f = |d: f32| (1.0 + d.clamp(0.0, 1.0) * (maxe - 1.0)).powi(2);
    let (def0, def1) = (p.deform, p.deform + gain);
    let avg_factor = (f(def0) + 4.0 * f(0.5 * (def0 + def1)) + f(def1)) / 6.0;
    let cost = path * mp.penetration_resistance * p.base_area_mm2() * avg_factor * exit_factor;
    // Base chance; a round that cannot get through at a grazing angle glances more often:
    // p_eff = p + (1 - p) * 0.6 * x, x = (theta - theta_r) / (90 - theta_r).
    let mut rp = ricochet_chance(inc, m);
    if cost >= e && rp > 0.0 {
        let tr = mp.ricochet_angle_deg.min(89.0);
        let x = ((inc - tr) / (90.0 - tr)).clamp(0.0, 1.0);
        rp += (1.0 - rp) * 0.6 * x;
    }
    if roll < rp {
        let mut r = geom::reflect(dir, n_in);
        // Leave flatter than the incoming angle, with some scatter on rough surfaces.
        r = r - n_in * r.dot(n_in) * 0.5 + scatter * 0.04 * (1.0 - mp.elasticity);
        if r.dot(n_in) < 0.02 {
            r += n_in * (0.02 - r.dot(n_in));
        }
        let keep = ((0.3 + 0.5 * mp.elasticity) * inc.to_radians().sin()).clamp(0.0, 0.95);
        let hard_gain = if hardness(m) == Hardness::Hard { 0.4 } else { 0.1 };
        let deform = if p.construction == Construction::Bolt { p.deform } else { (p.deform + hard_gain).min(1.0) };
        return SolidInteraction {
            outcome: Outcome::Ricochet,
            incidence_deg: inc,
            exit_deg: 0.0,
            path_m: path,
            ricochet_p: rp,
            cost_j: 0.0,
            energy_in: e,
            energy_out: e * keep,
            dir_out: r.normalize(),
            deform_after: deform,
        };
    }
    // Internal path bends toward the entry normal (into the material): d1 above.
    let exit_deg = cos_exit.acos().to_degrees();
    let deform_after = def1.min(1.0);
    if cost >= e {
        return SolidInteraction {
            outcome: Outcome::Stop,
            incidence_deg: inc,
            exit_deg,
            path_m: path,
            ricochet_p: rp,
            cost_j: cost,
            energy_in: e,
            energy_out: 0.0,
            dir_out: d1,
            deform_after,
        };
    }
    // D4 / ARMS wave 5b: glass is brittle and uneven — a round leaves a pane deflected ~0.5-2 deg whatever its energy.
    let glass = if m == MaterialId::Glass { GLASS_DEFLECT_RAD } else { 0.0 };
    let tumble = (cost / e.max(1e-6)) * (0.02 + 0.1 * exit_deg.to_radians().sin()) + glass;
    let sc = scatter - d1 * scatter.dot(d1);
    let d2 = (d1 + sc * tumble).normalize_or_zero();
    SolidInteraction {
        outcome: Outcome::Pass,
        incidence_deg: inc,
        exit_deg,
        path_m: path,
        ricochet_p: rp,
        cost_j: cost,
        energy_in: e,
        energy_out: (e - cost).max(0.0),
        dir_out: if d2 == Vec3::ZERO { d1 } else { d2 },
        deform_after,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_core::{Caliber, EntityId};

    fn round(c: Caliber) -> Projectile {
        Projectile::new(1, EntityId(1), c, Vec3::ZERO, -Vec3::Z, 9)
    }
    fn slab(c: Caliber, m: MaterialId, t: f32, angle_deg: f32) -> SolidInteraction {
        let p = round(c);
        let a = angle_deg.to_radians();
        let dir = Vec3::new(a.sin(), 0.0, -a.cos());
        penetrate(&p, dir, Vec3::Z, -Vec3::Z, t / a.cos(), m, 1.0, Vec3::ZERO)
    }

    #[test]
    fn more_thickness_less_residual() {
        for c in [Caliber::Para9, Caliber::Nato762, Caliber::Bmg50] {
            let mut last = f32::INFINITY;
            for t in [0.01, 0.02, 0.05, 0.1, 0.2, 0.4] {
                let r = slab(c, MaterialId::Wood, t, 0.0);
                assert!(r.energy_out <= last, "{c:?} t={t} {} > {last}", r.energy_out);
                last = r.energy_out;
            }
        }
    }

    #[test]
    fn steeper_angle_more_ricochet() {
        for m in [MaterialId::Concrete, MaterialId::Steel, MaterialId::Wood, MaterialId::SheetMetal, MaterialId::Water] {
            let mut last = -1.0;
            for a in (0..=90).step_by(5) {
                let p = ricochet_chance(a as f32, m);
                assert!(p >= last, "{m:?} {a}");
                last = p;
            }
            assert_eq!(ricochet_chance(10.0, m), 0.0);
            assert!(ricochet_chance(89.0, m) > 0.2, "{m:?}");
        }
    }

    #[test]
    fn bigger_caliber_penetrates_more() {
        // Max concrete thickness each caliber passes at normal incidence.
        let depth = |c: Caliber| {
            let mut t = 0.0f32;
            while slab(c, MaterialId::Concrete, t + 0.001, 0.0).outcome == Outcome::Pass {
                t += 0.001;
            }
            t
        };
        let (a, b, c, d) = (depth(Caliber::Para9), depth(Caliber::Nato556), depth(Caliber::Nato762), depth(Caliber::Bmg50));
        // 5.56 and 7.62 have almost the same energy per mm^2: allow a tie between them.
        assert!(a < b && b <= c && c < d && a < c, "{a} {b} {c} {d}");
    }

    #[test]
    fn concrete_stops_pistol_plywood_does_not() {
        assert_eq!(slab(Caliber::Para9, MaterialId::Concrete, 0.3, 0.0).outcome, Outcome::Stop);
        assert_eq!(slab(Caliber::Para9, MaterialId::Plywood, 0.04, 0.0).outcome, Outcome::Pass);
        assert_eq!(slab(Caliber::Bmg50, MaterialId::Brick, 0.3, 0.0).outcome, Outcome::Pass);
    }

    #[test]
    fn glass_deflects_a_round_by_about_a_degree() {
        let p = round(Caliber::Nato556);
        let mut devs = Vec::new();
        let mut rng = co_core::Rng::new(5);
        for _ in 0..200 {
            let sc = Vec3::new(rng.gauss(), rng.gauss(), rng.gauss());
            let r = penetrate(&p, -Vec3::Z, Vec3::Z, -Vec3::Z, 0.02, MaterialId::Glass, 0.99, sc);
            assert_eq!(r.outcome, Outcome::Pass);
            devs.push(r.dir_out.angle_between(-Vec3::Z).to_degrees());
        }
        devs.sort_by(f32::total_cmp);
        let med = devs[100];
        println!("5.56 through 2 cm glass: deflection median {med:.2} deg, p95 {:.2} deg", devs[190]);
        assert!(med > 0.4 && med < 1.6 && devs[190] < 3.0);
        // Plywood (no glass term) barely deflects a rifle round square-on.
        let w = penetrate(&p, -Vec3::Z, Vec3::Z, -Vec3::Z, 0.02, MaterialId::Plywood, 0.99, Vec3::X);
        assert!(w.dir_out.angle_between(-Vec3::Z).to_degrees() < 0.2);
    }

    #[test]
    fn oblique_costs_more_and_deviates() {
        let s = slab(Caliber::Nato762, MaterialId::Wood, 0.1, 0.0);
        let o = slab(Caliber::Nato762, MaterialId::Wood, 0.1, 60.0);
        assert!(o.energy_out < s.energy_out);
        let a = 60f32.to_radians();
        let dir = Vec3::new(a.sin(), 0.0, -a.cos());
        let dev = o.dir_out.angle_between(dir);
        assert!(dev > 0.01, "dev {dev}");
        assert!(s.dir_out.angle_between(-Vec3::Z) < 1e-4);
    }

    #[test]
    fn ricochet_never_adds_energy_and_leaves_surface() {
        let p = round(Caliber::Nato556);
        let a = 85f32.to_radians();
        let dir = Vec3::new(a.sin(), 0.0, -a.cos());
        let r = penetrate(&p, dir, Vec3::Z, -Vec3::Z, 1.0, MaterialId::Steel, 0.0, Vec3::new(0.3, -0.2, 0.1));
        assert_eq!(r.outcome, Outcome::Ricochet);
        assert!(r.energy_out < r.energy_in);
        assert!(r.dir_out.dot(Vec3::Z) > 0.0);
    }

    #[test]
    fn stuck_rounds_glance_more_at_grazing() {
        // 9mm cannot pass 2 cm sheet metal; at 80 deg its effective ricochet chance exceeds the base one.
        let a = 80f32.to_radians();
        let dir = Vec3::new(a.sin(), 0.0, -a.cos());
        let r = penetrate(&round(Caliber::Para9), dir, Vec3::Z, -Vec3::Z, 0.02 / a.cos(), MaterialId::SheetMetal, 1.0, Vec3::ZERO);
        assert!(r.ricochet_p > ricochet_chance(80.0, MaterialId::SheetMetal));
        // A .50 that gets through keeps the base chance.
        let b = penetrate(&round(Caliber::Bmg50), dir, Vec3::Z, -Vec3::Z, 0.002 / a.cos(), MaterialId::SheetMetal, 1.0, Vec3::ZERO);
        assert_eq!(b.outcome, Outcome::Pass);
        assert!((b.ricochet_p - ricochet_chance(80.0, MaterialId::SheetMetal)).abs() < 1e-6);
    }

    #[test]
    fn expanding_deforms_in_soft_fmj_less() {
        assert!(deform_gain(Construction::Expanding, MaterialId::Flesh, 0.05) >= 1.0);
        assert!(deform_gain(Construction::Fmj, MaterialId::Flesh, 0.05) < 0.2);
        assert_eq!(deform_gain(Construction::Bolt, MaterialId::Steel, 1.0), 0.0);
    }
}
