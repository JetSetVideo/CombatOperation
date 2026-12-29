//! co_ai — bot senses, perception, stealth, behaviour. Owner: lane AI.
//!
//! Pure, deterministic Rust (no Bevy). The client (`co_game/src/plugins/bots.rs`)
//! wraps `WorldSolids` in an [`Occluder`] and feeds these functions every frame.
//!
//! * [`light`]     — `light_level_at` (sky + lamps, each with line of sight).
//! * [`senses`]    — vision (central cone + periphery, light, motion, distance,
//!                   multi-ray LOS) and hearing (loudness radius, occlusion).
//! * [`mind`]      — suspicion accumulator, memory decay, `Alert` state machine
//!                   with hysteresis.
//! * [`behaviour`] — activity selection, cover sampling, peek points, search
//!                   pattern, fair bot aim (reaction time, inaccuracy).
//! * [`table`]     — detection-time table (distance x light x gait x stance).
use co_core::{Aabb, MaterialId, Ray, RayHit, Vec3};

pub mod behaviour;
pub mod body;
pub mod boss;
pub mod challenge;
pub mod disarm;
/// Wave 6, lane DOG.
pub mod dog;
pub mod entrance;
pub mod kick;
pub mod light;
pub mod mind;
pub mod nav;
pub mod rank;
pub mod senses;
pub mod shadow;
pub mod skill;
pub mod smoke;
pub mod table;
pub mod tactics;
pub mod threat;
pub mod view;
// wave 8
pub mod beam;
pub mod exposure;
pub mod hunt;

pub use behaviour::{Activity, BrainIn};
pub use light::{light_level_at, Cone, LightSrc};
pub use mind::{Alert, Cause, Mind, MindParams, Stimuli};
pub use senses::{audible_radius, footstep_loudness, hear, see, see_smoked, Gait, Sight, Stance, TargetView, VisionParams};
pub use smoke::{SmokeCloud, SmokeField};

/// Anything that can answer "what is the first solid along this ray".
/// The client implements it on top of `WorldSolids::raycast`; tests use [`SolidList`].
pub trait Occluder {
    /// First live solid whose entry is at `t_enter >= 0` within `max_t`.
    fn first_hit(&self, ray: &Ray, max_t: f32) -> Option<(MaterialId, RayHit)>;
}

/// Plain list of solids (tests, tools, server).
#[derive(Clone, Debug, Default)]
pub struct SolidList(pub Vec<(Aabb, MaterialId)>);

impl Occluder for SolidList {
    fn first_hit(&self, ray: &Ray, max_t: f32) -> Option<(MaterialId, RayHit)> {
        let mut best: Option<(MaterialId, RayHit)> = None;
        for (b, m) in &self.0 {
            if let Some(h) = b.ray(ray, max_t) {
                if h.t_enter >= 0.0 && best.is_none_or(|(_, x)| h.t_enter < x.t_enter) {
                    best = Some((*m, h));
                }
            }
        }
        best
    }
}

/// Max solids a single sight/sound ray will step through before giving up.
pub const MAX_CROSSINGS: usize = 6;

/// Visual transmission 0..1 along the segment a -> b: product of the `transparency` of every solid crossed (glass 0.9, water
/// 0.7, opaque 0). One law with the lens and the radar: [`view::through`].
pub fn visual_transmission<O: Occluder + ?Sized>(occ: &O, a: Vec3, b: Vec3) -> f32 {
    if a.distance_squared(b) < 1e-8 {
        return 1.0;
    }
    view::through(occ, a, b)
}

/// Acoustic transmission 0..1 along a -> b. Each solid crossed keeps
/// `0.7 * (1 - acoustic_absorption)^(1 + thickness / 0.15 m)` of the sound
/// (0.3 m concrete ~ 0.12, 4 cm plywood ~ 0.53, 2 cm glass ~ 0.62).
pub fn acoustic_transmission<O: Occluder + ?Sized>(occ: &O, a: Vec3, b: Vec3) -> f32 {
    let d = b - a;
    let len = d.length();
    if len < 1e-4 {
        return 1.0;
    }
    let dir = d / len;
    let mut origin = a;
    let mut left = len;
    let mut t = 1.0;
    for _ in 0..4 * MAX_CROSSINGS {
        let Some((m, h)) = occ.first_hit(&Ray { origin, dir }, left) else { return t };
        let thick = h.thickness().min(left);
        let keep = (1.0 - m.props().acoustic_absorption).clamp(0.0, 1.0);
        t *= 0.7 * keep.powf(1.0 + thick / 0.15);
        if t < 1e-3 {
            return 0.0;
        }
        // From face to face: a wall that begins inside a pane counts too.
        let step = h.t_enter + 1e-3;
        origin += dir * step;
        left -= step;
        if left <= 0.0 {
            return t;
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(m: MaterialId, thick: f32) -> SolidList {
        SolidList(vec![(Aabb::from_center_half(Vec3::new(0.0, 1.5, 0.0), Vec3::new(5.0, 1.5, thick * 0.5)), m)])
    }

    /// A brick wall that begins inside the thickness of a pane was stepped over from the pane's side.
    #[test]
    fn a_wall_behind_a_pane_muffles_from_both_sides() {
        let at = |z0: f32, z1: f32| Aabb::new(Vec3::new(-5.0, 0.0, z0), Vec3::new(5.0, 3.0, z1));
        let occ = SolidList(vec![(at(-0.05, 0.05), MaterialId::Glass), (at(0.0, 0.4), MaterialId::Brick)]);
        let (a, b) = (Vec3::new(0.0, 1.5, -5.0), Vec3::new(0.0, 1.5, 5.0));
        let (forth, back) = (acoustic_transmission(&occ, a, b), acoustic_transmission(&occ, b, a));
        let pane = acoustic_transmission(&SolidList(occ.0[..1].to_vec()), a, b);
        println!("SOUND forth {forth:.3} back {back:.3}, pane alone {pane:.3}");
        assert!(forth < 0.5 * pane && (forth - back).abs() < 1e-4);
    }

    #[test]
    fn concrete_blocks_sight_glass_does_not() {
        let a = Vec3::new(0.0, 1.5, 5.0);
        let b = Vec3::new(0.0, 1.5, -5.0);
        assert_eq!(visual_transmission(&wall(MaterialId::Concrete, 0.3), a, b), 0.0);
        let g = visual_transmission(&wall(MaterialId::Glass, 0.02), a, b);
        assert!((g - 0.9).abs() < 1e-4, "glass {g}");
        assert_eq!(visual_transmission(&SolidList::default(), a, b), 1.0);
    }

    /// CAM's finding: the guard looked on BEHIND the pane and missed a wall that begins inside it.
    #[test]
    fn a_wall_that_begins_inside_a_pane_hides_from_guards_on_both_sides() {
        let slab = |z0: f32, z1: f32, m| (Aabb::new(Vec3::new(-5.0, 0.0, z0), Vec3::new(5.0, 3.0, z1)), m);
        for list in [vec![slab(-0.05, 0.05, MaterialId::Glass), slab(0.0, 0.4, MaterialId::Concrete)], vec![slab(0.0, 0.4, MaterialId::Concrete), slab(-0.05, 0.05, MaterialId::Glass)]] {
            let occ = SolidList(list);
            let (a, b) = (Vec3::new(0.0, 1.5, -5.0), Vec3::new(0.0, 1.5, 5.0));
            assert_eq!((visual_transmission(&occ, a, b), visual_transmission(&occ, b, a)), (0.0, 0.0));
        }
        assert_eq!(visual_transmission(&SolidList::default(), Vec3::ONE, Vec3::ONE), 1.0);
    }

    #[test]
    fn thicker_and_denser_walls_absorb_more_sound() {
        let a = Vec3::new(0.0, 1.5, 5.0);
        let b = Vec3::new(0.0, 1.5, -5.0);
        let ply = acoustic_transmission(&wall(MaterialId::Plywood, 0.04), a, b);
        let conc = acoustic_transmission(&wall(MaterialId::Concrete, 0.3), a, b);
        let thick = acoustic_transmission(&wall(MaterialId::Concrete, 1.0), a, b);
        assert!(ply > conc && conc > thick, "ply {ply} conc {conc} thick {thick}");
        assert!(conc < 0.2 && ply > 0.4);
    }

    #[test]
    fn steps_through_several_solids() {
        let mut s = wall(MaterialId::Glass, 0.02);
        s.0.push((Aabb::from_center_half(Vec3::new(0.0, 1.5, -2.0), Vec3::new(5.0, 1.5, 0.01)), MaterialId::Glass));
        let g = visual_transmission(&s, Vec3::new(0.0, 1.5, 5.0), Vec3::new(0.0, 1.5, -5.0));
        assert!((g - 0.81).abs() < 1e-3, "two panes {g}");
    }
}
