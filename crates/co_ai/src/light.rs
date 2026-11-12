//! Light falling on a point: sky (sun/moon, shaded by roofs and walls) plus
//! every lamp that is on, in range and has line of sight to the point.
use crate::{visual_transmission, Occluder};
use co_core::Vec3;

/// One lamp as the sim sees it (mirrors `WorldLights.lights`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightSrc {
    pub pos: Vec3,
    /// Normalised 0..1 intensity at the lamp.
    pub intensity: f32,
    /// Metres; contribution is 0 beyond.
    pub range: f32,
    pub on: bool,
}

/// Direction toward the sun/moon (matches the WORLD directional light at (30,50,20) -> origin).
pub fn sun_dir() -> Vec3 {
    Vec3::new(30.0, 50.0, 20.0).normalize()
}

/// Fraction of the sky term kept in full shade (open-sky ambient under a wall).
pub const SHADE_KEEP: f32 = 0.35;

/// Light level 0..1 at `pos` (pass a chest-height point).
///
/// `sky * (SHADE_KEEP + 0.45 * sun_visible + 0.20 * zenith_visible)
///   + sum_lamps intensity * (1 - d/range)^2 * transmission(pos, lamp)`, clamped.
/// Under a concrete roof the sky term drops to 35 %; a lamp behind a wall adds 0.
pub fn light_level_at<O: Occluder + ?Sized>(pos: Vec3, lights: &[LightSrc], sky: f32, occ: &O) -> f32 {
    let mut level = 0.0;
    if sky > 0.0 {
        let sun = visual_transmission(occ, pos, pos + sun_dir() * 60.0);
        let zenith = visual_transmission(occ, pos, pos + Vec3::Y * 40.0);
        level += sky * (SHADE_KEEP + 0.45 * sun + 0.20 * zenith);
    }
    for l in lights {
        if !l.on || l.intensity <= 0.0 || l.range <= 0.0 {
            continue;
        }
        let d = pos.distance(l.pos);
        if d >= l.range {
            continue;
        }
        let fall = (1.0 - d / l.range).powi(2);
        if l.intensity * fall < 0.01 {
            continue;
        }
        level += l.intensity * fall * visual_transmission(occ, pos, l.pos);
    }
    level.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SolidList;
    use co_core::{Aabb, MaterialId};

    #[test]
    fn open_day_is_bright_night_is_dark() {
        let s = SolidList::default();
        let p = Vec3::new(0.0, 1.0, 0.0);
        assert!((light_level_at(p, &[], 1.0, &s) - 1.0).abs() < 1e-5);
        assert!(light_level_at(p, &[], 0.08, &s) < 0.1);
    }

    #[test]
    fn roof_shades_and_lamp_needs_line_of_sight() {
        let roof = SolidList(vec![(Aabb::from_center_half(Vec3::new(0.0, 3.0, 0.0), Vec3::new(30.0, 0.2, 30.0)), MaterialId::Concrete)]);
        let p = Vec3::new(0.0, 1.0, 0.0);
        let shaded = light_level_at(p, &[], 1.0, &roof);
        assert!((shaded - SHADE_KEEP).abs() < 1e-5, "{shaded}");
        let lamp = LightSrc { pos: Vec3::new(3.0, 2.0, 0.0), intensity: 1.0, range: 12.0, on: true };
        let lit = light_level_at(p, &[lamp], 0.08, &SolidList::default());
        assert!(lit > 0.6, "lamp at 3 m {lit}");
        let wall = SolidList(vec![(Aabb::from_center_half(Vec3::new(1.5, 1.5, 0.0), Vec3::new(0.15, 1.5, 3.0)), MaterialId::Brick)]);
        let blocked = light_level_at(p, &[lamp], 0.08, &wall);
        assert!(blocked < 0.1, "lamp behind brick {blocked}");
        let off = LightSrc { on: false, ..lamp };
        assert!(light_level_at(p, &[off], 0.08, &SolidList::default()) < 0.1);
    }
}
