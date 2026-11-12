//! Layered body model. A round crossing an actor meets, in order:
//! front armour (if worn) -> entry bone shell (skull / ribs / pelvis) -> skin+flesh
//! (+ long bone when the path passes near the limb axis) -> exit bone shell ->
//! back armour panel (torso vests). Each layer costs `L * R * A0 * deform_factor`
//! (flesh resistance scales with speed: hydrodynamic drag); expanding rounds
//! mushroom after the first few cm of flesh. Damage (before COMBAT's own rules):
//! `damage = wound_damage(tissue_J, armour_J) * part.damage_multiplier()`.
use crate::projectile::{Construction, Projectile};
use crate::solid::deform_gain;
use crate::world::BodyCandidate;
use co_core::{BodyPart, Capsule, MaterialId, Ray, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Armour {
    pub material: MaterialId,
    pub thickness_m: f32,
}

impl Armour {
    /// Soft Kevlar vest panel (stops pistol rounds, not rifle rounds).
    pub const VEST: Armour = Armour { material: MaterialId::Kevlar, thickness_m: 0.010 };
    /// Kevlar helmet shell.
    pub const HELMET: Armour = Armour { material: MaterialId::Kevlar, thickness_m: 0.012 };

    /// Which parts a vest covers.
    pub fn vest_covers(part: BodyPart) -> bool {
        use BodyPart::*;
        matches!(part, Chest | Heart | Abdomen | UpperBack | MiddleBack | LowerBack)
    }
    pub fn helmet_covers(part: BodyPart) -> bool {
        part == BodyPart::Head
    }
}

/// Bone shell crossed on entry (and again on exit), metres of `Bone`.
pub fn bone_shell(part: BodyPart) -> f32 {
    use BodyPart::*;
    match part {
        Head => 0.007,
        Chest | Heart | UpperBack | MiddleBack => 0.010,
        Hips | Buttocks => 0.012,
        HandL | HandR | FingersL | FingersR | FootL | FootR | ToesL | ToesR | AnkleL | AnkleR => 0.006,
        _ => 0.0,
    }
}

/// Limb parts with a long bone along the capsule axis (humerus, radius, femur, tibia...).
pub fn has_long_bone(part: BodyPart) -> bool {
    use BodyPart::*;
    matches!(
        part,
        UpperArmL | UpperArmR | LowerArmL | LowerArmR | ElbowL | ElbowR | ShoulderL | ShoulderR | UpperLegFrontL
            | UpperLegFrontR | UpperLegBackL | UpperLegBackR | KneeL | KneeR | LowerLegFrontL | LowerLegFrontR
            | LowerLegBackL | LowerLegBackR
    )
}

/// Chord (m) of the ray through a long bone of radius `0.3 * capsule.radius` on the capsule axis.
pub fn long_bone_chord(cap: &Capsule, ray: &Ray) -> f32 {
    let rb = cap.radius * 0.3;
    let core = Capsule::new(cap.a, cap.b, rb);
    core.ray(ray, f32::INFINITY).map(|h| (h.t_exit - h.t_enter).max(0.0)).unwrap_or(0.0)
}

/// Pre-multiplier damage from tissue energy plus blunt trauma through armour.
pub fn wound_damage(tissue_j: f32, armour_j: f32) -> f32 {
    let e = tissue_j.max(0.0) + 0.25 * armour_j.max(0.0);
    1.5 * e.sqrt() + 6.0 * (e / 50.0).min(1.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyResult {
    pub part: BodyPart,
    pub entry: Vec3,
    /// Exit point when the round over-penetrated.
    pub exit: Option<Vec3>,
    pub energy_in: f32,
    /// Energy dumped into tissue (J).
    pub tissue_j: f32,
    /// Energy soaked by armour (J).
    pub armour_j: f32,
    pub energy_out: f32,
    pub armour_stopped: bool,
    /// `wound_damage * part.damage_multiplier()`.
    pub damage: f32,
    pub deform_after: f32,
    /// Path length through the actor (m).
    pub path_m: f32,
    /// Bone crossed (m), for FX/tests.
    pub bone_m: f32,
}

fn is_torso_shell(p: BodyPart) -> bool {
    matches!(p, BodyPart::Chest | BodyPart::UpperBack | BodyPart::MiddleBack)
}

/// Crosses one actor. `group` = every candidate part of THAT actor on the ray (non-empty).
pub fn traverse_body(p: &Projectile, ray: &Ray, group: &[BodyCandidate]) -> BodyResult {
    debug_assert!(!group.is_empty());
    let first = group
        .iter()
        .min_by(|a, b| a.hit.t_enter.total_cmp(&b.hit.t_enter))
        .copied()
        .expect("non-empty body group");
    let t_in = group.iter().map(|c| c.hit.t_enter).fold(f32::INFINITY, f32::min).max(0.0);
    let t_out = group.iter().map(|c| c.hit.t_exit).fold(f32::NEG_INFINITY, f32::max).max(t_in);
    // Vital priority: a path through the chest that also crosses the heart is a heart shot.
    let mut primary = first;
    if is_torso_shell(first.part) {
        if let Some(h) = group.iter().find(|c| c.part == BodyPart::Heart) {
            primary = *h;
        }
    }
    let part = primary.part;
    let armour = primary.armour.or(first.armour);
    let path = t_out - t_in;

    let shell = bone_shell(part).min(path * 0.25);
    let long_bone = if has_long_bone(part) { long_bone_chord(&primary.capsule, ray).min(path * 0.8) } else { 0.0 };
    let flesh = (path - 2.0 * shell - long_bone).max(0.0);
    let soft_speed = (p.speed() / 350.0).clamp(0.6, 2.5);
    let back_panel = armour.filter(|_| Armour::vest_covers(part));

    let e_in = p.energy();
    let mut e = e_in;
    let mut deform = p.deform;
    let mut tissue = 0.0;
    let mut armour_j = 0.0;
    let mut stopped_in_armour = false;
    let a0 = p.base_area_mm2();
    let maxe = p.construction.max_expansion();
    let factor = |d: f32| (1.0 + d.clamp(0.0, 1.0) * (maxe - 1.0)).powi(2);

    // (material, thickness, resistance multiplier, is_armour)
    let mut layers: [(MaterialId, f32, f32, bool); 8] = [(MaterialId::Air, 0.0, 1.0, false); 8];
    let mut n = 0;
    let mut push = |m, t: f32, k, a| {
        if t > 0.0 && n < 8 {
            layers[n] = (m, t, k, a);
            n += 1;
        }
    };
    if let Some(a) = armour {
        push(a.material, a.thickness_m, 1.0, true);
    }
    push(MaterialId::Bone, shell, 1.0, false);
    // Expanding rounds mushroom after the first 3 cm: split the flesh.
    let lead_in = flesh.min(0.03);
    push(MaterialId::Flesh, lead_in, soft_speed, false);
    push(MaterialId::Bone, long_bone, 1.0, false);
    push(MaterialId::Flesh, flesh - lead_in, soft_speed, false);
    push(MaterialId::Bone, shell, 1.0, false);
    if let Some(a) = back_panel {
        push(a.material, a.thickness_m, 1.0, true);
    }

    let mut alive = true;
    for (i, &(m, t, k, is_armour)) in layers[..n].iter().enumerate() {
        let cost = t * m.props().penetration_resistance * k * a0 * factor(deform);
        let take = cost.min(e);
        e -= take;
        if is_armour {
            armour_j += take;
        } else {
            tissue += take;
        }
        deform = (deform + if is_armour && p.construction != Construction::Bolt { 0.5 } else { deform_gain(p.construction, m, t) }).min(1.0);
        if e <= 0.0 {
            alive = false;
            stopped_in_armour = is_armour && i == 0;
            break;
        }
    }
    let damage = wound_damage(tissue, armour_j) * part.damage_multiplier();
    BodyResult {
        part,
        entry: ray.at(t_in),
        exit: if alive { Some(ray.at(t_out)) } else { None },
        energy_in: e_in,
        tissue_j: tissue,
        armour_j,
        energy_out: if alive { e } else { 0.0 },
        armour_stopped: stopped_in_armour,
        damage,
        deform_after: deform,
        path_m: path,
        bone_m: 2.0 * shell + long_bone,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_core::{Caliber, EntityId, RayHit};

    fn cand(part: BodyPart, cap: Capsule, ray: &Ray, armour: Option<Armour>) -> BodyCandidate {
        let hit: RayHit = cap.ray(ray, 100.0).expect("ray hits capsule");
        BodyCandidate { actor: EntityId(5), part, capsule: cap, hit, armour }
    }
    fn torso_ray() -> Ray {
        Ray::new(Vec3::new(0.0, 1.3, 5.0), -Vec3::Z)
    }
    fn chest() -> Capsule {
        Capsule::new(Vec3::new(-0.1, 1.3, 0.0), Vec3::new(0.1, 1.3, 0.0), 0.15)
    }
    fn shot(c: Caliber) -> Projectile {
        Projectile::new(1, EntityId(1), c, Vec3::new(0.0, 1.3, 5.0), -Vec3::Z, 3)
    }

    #[test]
    fn vest_stops_pistol_not_rifle() {
        let r = torso_ray();
        let g = [cand(BodyPart::Chest, chest(), &r, Some(Armour::VEST))];
        let pistol = traverse_body(&shot(Caliber::Para9), &r, &g);
        assert!(pistol.armour_stopped && pistol.tissue_j == 0.0, "{pistol:?}");
        assert!(pistol.damage > 0.0, "blunt trauma still hurts");
        let rifle = traverse_body(&shot(Caliber::Nato762), &r, &g);
        assert!(!rifle.armour_stopped && rifle.tissue_j > 0.0, "{rifle:?}");
    }

    #[test]
    fn heart_priority_and_multiplier() {
        let r = torso_ray();
        let heart = Capsule::new(Vec3::new(-0.02, 1.3, 0.0), Vec3::new(0.02, 1.3, 0.0), 0.05);
        let g = [cand(BodyPart::Chest, chest(), &r, None), cand(BodyPart::Heart, heart, &r, None)];
        let h = traverse_body(&shot(Caliber::Para9), &r, &g);
        assert_eq!(h.part, BodyPart::Heart);
        let c = traverse_body(&shot(Caliber::Para9), &r, &g[..1]);
        assert!(h.damage > c.damage);
    }

    #[test]
    fn rifle_over_penetrates_torso_energy_conserved() {
        let r = torso_ray();
        let g = [cand(BodyPart::Chest, chest(), &r, None)];
        let p = shot(Caliber::Nato762);
        let res = traverse_body(&p, &r, &g);
        assert!(res.exit.is_some(), "{res:?}");
        assert!((res.energy_out + res.tissue_j + res.armour_j - p.energy()).abs() < 1e-2 * p.energy());
    }

    #[test]
    fn expanding_delivers_more_than_fmj_in_flesh() {
        // Same energy, different construction: expanding dumps more in a thigh.
        let r = Ray::new(Vec3::new(0.0, 0.7, 5.0), -Vec3::Z);
        let thigh = Capsule::new(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, 0.9, 0.0), 0.08);
        let g = [cand(BodyPart::UpperLegFrontL, thigh, &r, None)];
        let mut fmj = shot(Caliber::Para9);
        let mut exp = shot(Caliber::Para9);
        exp.construction = Construction::Expanding;
        fmj.construction = Construction::Fmj;
        let a = traverse_body(&fmj, &r, &g);
        let b = traverse_body(&exp, &r, &g);
        assert!(b.tissue_j > a.tissue_j, "{} vs {}", b.tissue_j, a.tissue_j);
        assert!(a.bone_m > 0.0, "axis shot crosses the femur");
    }

    #[test]
    fn long_bone_only_near_axis() {
        let thigh = Capsule::new(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.0, 0.9, 0.0), 0.08);
        let centre = Ray::new(Vec3::new(0.0, 0.7, 5.0), -Vec3::Z);
        let edge = Ray::new(Vec3::new(0.06, 0.7, 5.0), -Vec3::Z);
        assert!(long_bone_chord(&thigh, &centre) > 0.03);
        assert_eq!(long_bone_chord(&thigh, &edge), 0.0);
    }
}
