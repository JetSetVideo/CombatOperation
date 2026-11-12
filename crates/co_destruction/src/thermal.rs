//! Lumped-mass heat transfer.
//!
//! Every cell is a lumped thermal mass C = density * volume * specific_heat *
//! `heat_capacity_scale` (J/K). Neighbouring masses exchange heat through a
//! conductance G = k * A / d * `conduction_scale` (W/K).
//!
//! Each pair is solved EXACTLY over dt (the two-body ODE has a closed form), so
//! the update is unconditionally stable for any dt, never overshoots the pair's
//! mean temperature (discrete maximum principle) and moves exactly the heat it
//! takes from one side into the other (energy conserved to float rounding).
//! Pairs are swept in sequence (Gauss-Seidel), which keeps both properties.

/// Heat (J) flowing from A to B during `dt` for the exact two-mass solution.
/// Positive when A is hotter.
#[inline]
pub fn pair_exchange(ta: f32, ca: f32, tb: f32, cb: f32, g: f32, dt: f32) -> f32 {
    if g <= 0.0 || ca <= 0.0 || cb <= 0.0 || dt <= 0.0 {
        return 0.0;
    }
    let inv = 1.0 / ca + 1.0 / cb;
    let k = 1.0 - (-(g * inv * dt).min(80.0)).exp();
    (ta - tb) * k / inv
}

/// Exact Newton cooling of a mass toward the ambient temperature.
/// `h_a` = surface conductance to air (W/K). Returns the new temperature.
#[inline]
pub fn ambient_exchange(t: f32, c: f32, h_a: f32, t_amb: f32, dt: f32) -> f32 {
    if c <= 0.0 || h_a <= 0.0 {
        return t;
    }
    t_amb + (t - t_amb) * (-(h_a / c * dt).min(80.0)).exp()
}

/// Conductance between two touching boxes of materials with conductivities
/// `ka`,`kb`, contact area `area`, centre-to-face distances `da`,`db`
/// (series resistances: R = da/(ka*A) + db/(kb*A)).
#[inline]
pub fn series_conductance(ka: f32, da: f32, kb: f32, db: f32, area: f32) -> f32 {
    if area <= 0.0 || ka <= 0.0 || kb <= 0.0 {
        return 0.0;
    }
    let r = da.max(1e-4) / (ka * area) + db.max(1e-4) / (kb * area);
    1.0 / r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_exact_equilibrium_for_huge_dt() {
        let q = pair_exchange(1000.0, 10.0, 300.0, 30.0, 5.0, 1.0e6);
        // Equilibrium = (1000*10 + 300*30)/40 = 475 -> A loses 10*(1000-475) = 5250 J.
        assert!((q - 5250.0).abs() < 0.5, "{q}");
    }

    #[test]
    fn ambient_never_overshoots() {
        let t = ambient_exchange(900.0, 100.0, 50.0, 293.0, 1.0e5);
        assert!((t - 293.0).abs() < 1e-3);
        let t2 = ambient_exchange(900.0, 100.0, 1.0, 293.0, 1.0);
        assert!(t2 < 900.0 && t2 > 293.0);
    }
}
