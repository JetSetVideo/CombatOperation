//! The syringe dart (row E6): steel barrel, needle, and a red tuft that shows at 15 m who has been hit.
//! Space: origin = where the needle enters the cloth, needle toward -Z, tuft toward +Z.
use super::knife::Piece;
use co_mesh::{loft, Caps, Ring, CREASE};
use glam::{Affine3A, Quat, Vec3};

/// Length outside the body, metres.
pub const DART_L: f32 = 0.105;
/// Drawn over life size: the tuft must be a mark, not a detail.
pub const TUFT_R: f32 = 0.034;

pub fn dart() -> Vec<Piece> {
    let p = |rings: &[(f32, f32)], seg: u16, rgb| {
        let r: Vec<Ring> = rings.iter().map(|(a, r)| Ring::round(Vec3::new(0.0, *a, 0.0), *r)).collect();
        let mut m = loft(&r, seg, Caps::FLAT);
        // Lofts run along +Y; the tail is +Z.
        m.transform(Affine3A::from_quat(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
        m.soften(CREASE);
        Piece { mesh: m, rgb, printed: false }
    };
    vec![
        p(&[(-0.020, 0.0012), (0.012, 0.0020)], 4, [0.85, 0.86, 0.88]),
        p(&[(0.012, 0.0075), (0.062, 0.0075)], 8, [0.80, 0.82, 0.84]),
        p(&[(0.060, 0.0060), (0.078, TUFT_R * 0.8), (0.096, TUFT_R), (DART_L, TUFT_R * 0.7)], 8, [0.93, 0.10, 0.10]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_lawful_dart_with_a_big_red_tuft() {
        let d = dart();
        let mut tris = 0;
        for p in &d {
            let r = p.mesh.check();
            assert!(r.solid() && r.lawful(), "{r:?}");
            tris += r.tris;
        }
        println!("dart {tris} triangles");
        assert!(tris <= 140, "{tris}");
        let far = d.iter().flat_map(|p| p.mesh.pos.iter()).map(|v| v.z).fold(f32::MIN, f32::max);
        assert!((far - DART_L).abs() < 1e-4);
        // 3 px across at 15 m on 1080 lines.
        assert!(2.0 * TUFT_R * 1080.0 / (30.0 * 26f32.to_radians().tan()) >= 3.0);
    }
}
