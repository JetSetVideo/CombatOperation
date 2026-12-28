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
    /// None = shines all round; Some = a spot that lights only its cone (gate 6.0: the drawn cone).
    pub cone: Option<Cone>,
}

/// The lit cone of a spot lamp, with the soft edge Bevy draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    /// Unit direction the lamp points.
    pub dir: Vec3,
    /// Half-angles in radians: full light inside `inner`, none outside `outer`.
    pub inner: f32,
    pub outer: f32,
}

impl Cone {
    /// 0..1 share of the lamp's light that reaches `p` (same falloff as bevy_pbr's spot light).
    pub fn factor(&self, lamp: Vec3, p: Vec3) -> f32 {
        let to = (p - lamp).normalize_or_zero();
        if to == Vec3::ZERO {
            return 1.0;
        }
        let (ci, co) = (self.inner.cos(), self.outer.cos());
        let a = ((to.dot(self.dir) - co) / (ci - co).max(1e-4)).clamp(0.0, 1.0);
        a * a
    }
}

/// Fraction of the sky term kept in full shade (open-sky ambient under a wall).
pub const SHADE_KEEP: f32 = 0.35;

/// Light level 0..1 at `pos` (pass a chest-height point).
///
/// `sky * (SHADE_KEEP + 0.45 * sun_visible + 0.20 * zenith_visible)
///   + sum_lamps intensity * (1 - d/range)^2 * cone * transmission(pos, lamp)`, clamped.
/// Under a concrete roof the sky term drops to 35 %; a lamp behind a wall adds 0.
/// `to_sun` = unit direction toward the sun/moon the level DRAWS (`-LevelDef.sun_dir`).
pub fn light_level_at<O: Occluder + ?Sized>(pos: Vec3, lights: &[LightSrc], sky: f32, to_sun: Vec3, occ: &O) -> f32 {
    let mut level = 0.0;
    if sky > 0.0 {
        let sun = visual_transmission(occ, pos, pos + to_sun * 60.0);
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
        let fall = (1.0 - d / l.range).powi(2) * l.cone.map_or(1.0, |c| c.factor(l.pos, pos));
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

    const SUN: Vec3 = Vec3::Y;

    #[test]
    fn open_day_is_bright_night_is_dark() {
        let s = SolidList::default();
        let p = Vec3::new(0.0, 1.0, 0.0);
        assert!((light_level_at(p, &[], 1.0, SUN, &s) - 1.0).abs() < 1e-5);
        assert!(light_level_at(p, &[], 0.08, SUN, &s) < 0.1);
    }

    #[test]
    fn roof_shades_and_lamp_needs_line_of_sight() {
        let roof = SolidList(vec![(Aabb::from_center_half(Vec3::new(0.0, 3.0, 0.0), Vec3::new(30.0, 0.2, 30.0)), MaterialId::Concrete)]);
        let p = Vec3::new(0.0, 1.0, 0.0);
        let shaded = light_level_at(p, &[], 1.0, SUN, &roof);
        assert!((shaded - SHADE_KEEP).abs() < 1e-5, "{shaded}");
        let lamp = LightSrc { pos: Vec3::new(3.0, 2.0, 0.0), intensity: 1.0, range: 12.0, on: true, cone: None };
        let lit = light_level_at(p, &[lamp], 0.08, SUN, &SolidList::default());
        assert!(lit > 0.6, "lamp at 3 m {lit}");
        let wall = SolidList(vec![(Aabb::from_center_half(Vec3::new(1.5, 1.5, 0.0), Vec3::new(0.15, 1.5, 3.0)), MaterialId::Brick)]);
        let blocked = light_level_at(p, &[lamp], 0.08, SUN, &wall);
        assert!(blocked < 0.1, "lamp behind brick {blocked}");
        let off = LightSrc { on: false, ..lamp };
        assert!(light_level_at(p, &[off], 0.08, SUN, &SolidList::default()) < 0.1);
    }

    #[test]
    fn shade_follows_the_sun_that_is_passed_in() {
        // A wall 2 m to the east shades the point from an eastern sun, not from a western one.
        let wall = SolidList(vec![(Aabb::from_center_half(Vec3::new(2.0, 3.0, 0.0), Vec3::new(0.2, 3.0, 6.0)), MaterialId::Concrete)]);
        let p = Vec3::new(0.0, 1.1, 0.0);
        let east = light_level_at(p, &[], 1.0, Vec3::new(1.0, 0.5, 0.0).normalize(), &wall);
        let west = light_level_at(p, &[], 1.0, Vec3::new(-1.0, 0.5, 0.0).normalize(), &wall);
        assert!((west - 1.0).abs() < 1e-5 && (east - 0.55).abs() < 1e-5, "east {east} west {west}");
    }

    #[test]
    fn spot_lights_only_its_cone() {
        let cone = Cone { dir: Vec3::NEG_Y, inner: 0.3, outer: 0.5 };
        let lamp = LightSrc { pos: Vec3::new(0.0, 5.0, 0.0), intensity: 1.0, range: 14.0, on: true, cone: Some(cone) };
        let at = |x: f32| light_level_at(Vec3::new(x, 1.1, 0.0), &[lamp], 0.0, SUN, &SolidList::default());
        // Cone edge at 3.9 m below the lamp: tan(0.5) * 3.9 = 2.13 m.
        assert!(at(0.0) > 0.5, "under the lamp {}", at(0.0));
        assert!(at(1.7) > 0.0 && at(1.7) < at(0.5), "soft edge {}", at(1.7));
        assert_eq!(at(2.2), 0.0, "outside the drawn cone");
    }
}
