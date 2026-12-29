//! Wave 8, lane LIGHT. L1 L2: how lit the agent is, over four body points; how he stands out against what is behind him;
//! the light step; and the distance from which a guard starts to suspect him.
//!
//! There is ONE detection law, the shipped one: [`suspects_within`] runs `senses::see` and `Mind::step` and [`seen_from`] only
//! searches the distance. Nothing here says how sight works. The shipped sight knows no weather, so neither does this file.
use crate::mind::{Alert, Mind, MindParams, Stimuli};
use crate::rank::{ranked, rules, Rank};
use crate::senses::{body_points, default_visibility, see, Gait, Stance, TargetView, VisionParams};
use crate::skill::{skill, Role};
use crate::{light_level_at, visual_transmission, LightSrc, Occluder, SolidList};
use co_core::{Ray, Vec3};

/// Names of the five light steps.
pub const STEPS: [&str; 5] = ["Black", "Dim", "Half", "Lit", "Glaring"];
/// Longest distance the search looks at, m.
pub const SEEN_MAX_M: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExposureLaw {
    /// Weights of feet, hips, chest, head (0..1 each, sum > 0).
    pub weights: [f32; 4],
    /// Share of each part a guard can still see of a crouched man (0..1): the thighs hide behind the shins.
    pub crouch: [f32; 4],
    /// Exposure at which Dim, Half, Lit and Glaring begin (rising, 0..1).
    pub steps: [f32; 4],
    /// The step falls only this far under its threshold (0..0.05).
    pub hysteresis: f32,
    /// Highest exposure a silhouette alone can give (0..1).
    pub sil_top: f32,
    /// Coefficient of the silhouette (0..2, ships at 1).
    pub k_sil: f32,
    /// Farther than this behind him there is no wall, only sky, m (2..60).
    pub behind_m: f32,
    /// Time a guard gets to start suspecting, s (0.5..5).
    pub within_s: f32,
}

impl Default for ExposureLaw {
    fn default() -> Self {
        Self { weights: [0.10, 0.25, 0.40, 0.25], crouch: [1.0, 0.6, 1.0, 1.0], steps: [0.08, 0.25, 0.50, 0.80], hysteresis: 0.02, sil_top: 0.6, k_sil: 1.0, behind_m: 25.0, within_s: 2.0 }
    }
}

/// Feet, hips, chest, head of a man standing at `feet`.
pub fn points(feet: Vec3, stance: Stance) -> [Vec3; 4] {
    let h = stance.eye_height() / Stance::Stand.eye_height();
    [0.12, 0.95 * h, 1.25 * h, 1.65 * h].map(|y| feet + Vec3::Y * y)
}

impl ExposureLaw {
    pub fn weights_for(&self, stance: Stance) -> [f32; 4] {
        std::array::from_fn(|i| self.weights[i] * if stance == Stance::Crouch { self.crouch[i] } else { 1.0 })
    }

    /// Weighted mean of the light on the four points.
    pub fn mix(&self, light: [f32; 4], stance: Stance) -> f32 {
        let w = self.weights_for(stance);
        let sum: f32 = w.iter().sum();
        if sum <= 1e-6 {
            return 0.0;
        }
        (light.iter().zip(w).map(|(l, w)| if l.is_nan() { 0.0 } else { l.clamp(0.0, 1.0) * w }).sum::<f32>() / sum).clamp(0.0, 1.0)
    }

    /// Light on the man himself, 0..1: `light_level_at` (what guards use) at four points.
    #[allow(clippy::too_many_arguments)]
    pub fn lit<O: Occluder + ?Sized>(&self, feet: Vec3, stance: Stance, lights: &[LightSrc], sky: f32, to_sun: Vec3, occ: &O) -> f32 {
        self.mix(points(feet, stance).map(|p| light_level_at(p, lights, sky, to_sun, occ)), stance)
    }

    /// How much he stands out, 0..`sil_top`, from the light `behind` him and the open share of the line to him.
    pub fn contrast(&self, behind: f32, lit: f32, open: f32) -> f32 {
        let c = (behind - lit).abs().clamp(0.0, 1.0);
        (self.k_sil * self.sil_top * c * c * (3.0 - 2.0 * c) * open.clamp(0.0, 1.0)).clamp(0.0, self.sil_top)
    }

    /// Silhouette for a viewer at `eye`: light on the first surface behind the chest (a solid, the ground at `feet.y`, or the
    /// sky) against the light on the man.
    #[allow(clippy::too_many_arguments)]
    pub fn silhouette<O: Occluder + ?Sized>(&self, eye: Vec3, feet: Vec3, stance: Stance, lit: f32, lights: &[LightSrc], sky: f32, to_sun: Vec3, occ: &O) -> f32 {
        let chest = points(feet, stance)[2];
        let dir = (chest - eye).normalize_or_zero();
        if dir == Vec3::ZERO {
            return 0.0;
        }
        let open = visual_transmission(occ, eye, chest);
        if open < 0.02 {
            return 0.0;
        }
        let ray = Ray { origin: chest + dir * 0.35, dir };
        let wall = occ.first_hit(&ray, self.behind_m).map(|(_, h)| (h.t_enter, h.normal_enter));
        let floor = (dir.y < -1e-3).then(|| ((feet.y - ray.origin.y) / dir.y, Vec3::Y)).filter(|f| f.0 >= 0.0 && f.0 < self.behind_m);
        let behind = match wall.into_iter().chain(floor).min_by(|a, b| a.0.total_cmp(&b.0)) {
            Some((t, n)) => light_level_at(ray.origin + dir * t + n * 0.06, lights, sky, to_sun, occ),
            None => sky,
        };
        self.contrast(behind, lit, open)
    }

    /// 0 Black .. 4 Glaring. Rises at the threshold, falls `hysteresis` under it.
    pub fn step(&self, exposure: f32, before: u8) -> u8 {
        let up = self.steps.iter().filter(|t| exposure >= **t).count() as u8;
        let down = self.steps.iter().filter(|t| exposure >= **t - self.hysteresis).count() as u8;
        before.clamp(up, down.max(up))
    }
}

/// What the agent shows, in the units the guards read (`StealthSignature`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    /// `StealthSignature.light_level`, 0..1.
    pub light: f32,
    /// `StealthSignature.visibility`, 0..1.
    pub visibility: f32,
    pub speed: f32,
    pub stance: Stance,
}

/// Who looks, on open ground, standing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Watcher {
    pub role: Role,
    pub rank: Rank,
    /// Angle between his gaze and the agent, degrees.
    pub off_deg: f32,
}

impl Default for Watcher {
    fn default() -> Self {
        Self { role: Role::Guard, rank: Rank::Regular, off_deg: 0.0 }
    }
}

/// Seconds until this guard is Suspicious of a man `d` metres away, None = not within `limit_s`. Shipped `see` + `Mind::step`,
/// with the same range and gain that `bots.rs` gives them.
pub fn suspects_within(d: f32, s: &Shown, w: &Watcher, limit_s: f32) -> Option<f32> {
    let k = VisionParams::default();
    let vp = VisionParams { max_range: k.max_range * ranked(skill(w.role), w.rank).sight_mult, ..k };
    let base = MindParams::default();
    let mp = MindParams { sight_gain: base.sight_gain * rules(w.rank).sight_mult, ..base };
    let pts = body_points(Vec3::new(0.0, 0.0, -d), s.stance);
    let tv = TargetView { points: &pts, center: pts[1], visibility: s.visibility, light: s.light, speed: s.speed };
    let sight = see(Vec3::Y * Stance::Stand.eye_height(), w.off_deg.to_radians(), &vp, &tv, &SolidList::default());
    if sight.score <= mp.sight_floor {
        return None; // `Mind` ignores it, however long he looks
    }
    let stim = Stimuli { sight: sight.score, sight_pos: Some(pts[1]), ..Default::default() };
    let mut m = Mind::default();
    let dt = 1.0 / 60.0;
    let n = (limit_s / dt).round() as usize;
    for i in 1..=n {
        m.step(dt, &stim, &mp);
        if m.state >= Alert::Suspicious {
            return Some(i as f32 * dt);
        }
    }
    None
}

/// Metres from which this guard starts to suspect within `within_s`: the edge of [`suspects_within`], by bisection to 2 cm.
pub fn seen_from(s: &Shown, w: &Watcher, within_s: f32) -> f32 {
    let sees = |d: f32| suspects_within(d, s, w, within_s).is_some();
    let (mut lo, mut hi) = (0.25, SEEN_MAX_M);
    if !sees(lo) {
        return 0.0;
    }
    if sees(hi) {
        return hi;
    }
    while hi - lo > 0.02 {
        let mid = 0.5 * (lo + hi);
        if sees(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The one table: light x stance x gait x angle x rank -> metres.
pub fn table() -> String {
    const LIGHTS: [f32; 5] = [0.05, 0.25, 0.50, 0.80, 1.00];
    let ranks = [(Rank::Recruit, "Rec"), (Rank::Regular, "Reg"), (Rank::Elite, "Vet")];
    let mut s = String::from("# Seen-from distance, m (generated by `tools/co t co_ai the_table`)\n\nWithin 2 s a guard on open ground becomes Suspicious. Shipped `senses::see` + `Mind::step`, no second formula.\nAngle = how far he looks past the agent; from 90 degrees on he sees nothing. Weather: the shipped sight has none.\n\n| stance | gait | angle |");
    for l in LIGHTS {
        for (_, r) in ranks {
            s += &format!(" {l:.2} {r} |");
        }
    }
    s += "\n|---|---|---|";
    s += &"---|".repeat(LIGHTS.len() * ranks.len());
    s.push('\n');
    for (g, st) in crate::table::rows() {
        for off in [0.0, 70.0] {
            s += &format!("| {st:?} | {g:?} | {off:.0} |");
            for light in LIGHTS {
                for (rank, _) in ranks {
                    let shown = Shown { light, visibility: default_visibility(st, g.speed()), speed: g.speed(), stance: st };
                    s += &format!(" {:.1} |", seen_from(&shown, &Watcher { rank, off_deg: off, ..Default::default() }, ExposureLaw::default().within_s));
                }
            }
            s.push('\n');
        }
    }
    s
}

/// A man at a gait, for tests and tools.
pub fn shown(light: f32, gait: Gait, stance: Stance) -> Shown {
    Shown { light, visibility: default_visibility(stance, gait.speed()), speed: gait.speed(), stance }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cone;
    use co_core::{Aabb, MaterialId};

    const SUN: Vec3 = Vec3::Y;
    const W: Watcher = Watcher { role: Role::Guard, rank: Rank::Regular, off_deg: 0.0 };

    fn wall(c: Vec3, h: Vec3) -> SolidList {
        SolidList(vec![(Aabb::from_center_half(c, h), MaterialId::Concrete)])
    }

    #[test]
    fn every_law_value_stays_in_range() {
        let d = ExposureLaw::default();
        let low = ExposureLaw { weights: [0.0, 0.0, 0.0, 1e-3], crouch: [0.0; 4], hysteresis: 0.0, sil_top: 0.0, k_sil: 0.0, behind_m: 2.0, within_s: 0.5, ..d };
        let high = ExposureLaw { weights: [1.0; 4], crouch: [1.0; 4], hysteresis: 0.05, sil_top: 1.0, k_sil: 2.0, behind_m: 60.0, within_s: 5.0, ..d };
        for law in [low, d, high] {
            for i in 0..=20 {
                let a = i as f32 / 20.0;
                for st in Stance::ALL {
                    let e = law.mix([a, f32::NAN, a * a, 2.0], st);
                    assert!(e.is_finite() && (0.0..=1.0).contains(&e));
                }
                for b in [0.0, 0.5, 1.0] {
                    let c = law.contrast(a, b, 1.0);
                    assert!(c.is_finite() && (0.0..=law.sil_top).contains(&c));
                }
                for before in 0..=4 {
                    assert!(law.step(a, before) <= 4);
                }
                let m = seen_from(&shown(a, Gait::Walk, Stance::Stand), &W, law.within_s);
                assert!((0.0..=SEEN_MAX_M).contains(&m));
            }
        }
    }

    /// The property a player notices: with only his boots in the lamp he is less lit than with his chest in it.
    #[test]
    fn boots_in_the_light_count_less_than_the_chest() {
        let law = ExposureLaw::default();
        let boots = law.mix([1.0, 0.0, 0.0, 0.0], Stance::Stand);
        let chest = law.mix([0.0, 0.0, 1.0, 0.0], Stance::Stand);
        assert!((boots - 0.1).abs() < 1e-5 && (chest - 0.4).abs() < 1e-5, "{boots} {chest}");
        // a wall to the hip: the lamp behind it lights chest and head only
        let lamp = LightSrc { pos: Vec3::new(6.0, 1.7, 0.0), intensity: 1.0, range: 40.0, on: true, cone: None };
        let low = wall(Vec3::new(2.0, 0.55, 0.0), Vec3::new(0.1, 0.55, 4.0));
        let e = |st, occ: &SolidList| law.lit(Vec3::ZERO, st, &[lamp], 0.0, SUN, occ);
        assert!(e(Stance::Stand, &low) < e(Stance::Stand, &SolidList::default()));
        assert!(e(Stance::Prone, &low) < 0.01, "lying behind the wall he is dark");
    }

    #[test]
    fn a_dark_man_before_a_lit_wall_stands_out_and_a_blind_guard_sees_no_outline() {
        let law = ExposureLaw::default();
        let mut occ = wall(Vec3::new(0.0, 2.0, -4.0), Vec3::new(5.0, 2.0, 0.1));
        // the lamp shines on the wall, not on him
        let lamp = LightSrc { pos: Vec3::new(0.0, 6.0, -2.5), intensity: 1.0, range: 30.0, on: true, cone: Some(Cone { dir: Vec3::new(0.0, -1.0, -0.3).normalize(), inner: 0.3, outer: 0.4 }) };
        let eye = Vec3::new(0.0, 1.62, 10.0);
        let e = law.lit(Vec3::ZERO, Stance::Stand, &[lamp], 0.0, SUN, &occ);
        let s = |on, occ: &SolidList| law.silhouette(eye, Vec3::ZERO, Stance::Stand, e, &[LightSrc { on, ..lamp }], 0.0, SUN, occ);
        assert!(e < 0.05 && s(true, &occ) > 0.15, "lit {e} outline {}", s(true, &occ));
        assert!(s(false, &occ) < 0.01, "lamp off, no outline");
        occ.0.push((Aabb::from_center_half(Vec3::new(0.0, 2.0, 5.0), Vec3::new(5.0, 2.0, 0.1)), MaterialId::Concrete));
        assert_eq!(s(true, &occ), 0.0, "a wall between them");
    }

    #[test]
    fn the_step_does_not_flicker() {
        let law = ExposureLaw::default();
        for (k, t) in law.steps.into_iter().enumerate() {
            let k = k as u8;
            assert_eq!((law.step(t, k), law.step(t - 0.015, k + 1), law.step(t - 0.015, k), law.step(t - 0.021, k + 1)), (k + 1, k + 1, k, k));
        }
        assert_eq!((law.step(1.0, 0), law.step(0.0, 4)), (4, 0), "a lamp switched on or off is not eased");
    }

    /// `seen_from` is the edge of the shipped law on both sides, for everything in the table.
    #[test]
    fn seen_from_is_the_edge_of_the_shipped_senses() {
        for (g, st) in crate::table::rows() {
            for light in [0.0, 0.05, 0.25, 0.5, 0.8, 1.0] {
                for rank in [Rank::Recruit, Rank::Regular, Rank::Elite] {
                    for off_deg in [0.0, 60.0, 80.0] {
                        let (s, w) = (shown(light, g, st), Watcher { rank, off_deg, ..W });
                        let m = seen_from(&s, &w, 2.0);
                        // farther never becomes easier
                        for i in 1..45 {
                            let d = i as f32 * 2.0;
                            assert_eq!(suspects_within(d, &s, &w, 2.0).is_some(), d <= m, "{g:?} {st:?} light {light} {rank:?} {off_deg}: {d} m against {m}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn darker_lower_slower_and_aside_are_never_seen_from_farther() {
        let m = |l, g, st, off_deg, rank| seen_from(&shown(l, g, st), &Watcher { rank, off_deg, ..W }, 2.0);
        for (g, st) in crate::table::rows() {
            let mut last = 0.0;
            for i in 0..=20 {
                let l = i as f32 / 20.0;
                let now = m(l, g, st, 0.0, Rank::Regular);
                assert!(now >= last && m(l, g, st, 75.0, Rank::Regular) <= now, "{g:?} {st:?} {l}");
                assert!(m(l, g, st, 0.0, Rank::Recruit) <= now && now <= m(l, g, st, 0.0, Rank::Elite));
                last = now;
            }
            assert_eq!(m(1.0, g, st, 95.0, Rank::Regular), 0.0, "behind his ear");
        }
        // in the black nobody suspects a walker within 2 s, at any distance: that is the shipped law
        assert_eq!(m(0.05, Gait::Walk, Stance::Stand, 0.0, Rank::Regular), 0.0);
        let [a, b, c] = [Rank::Recruit, Rank::Regular, Rank::Elite].map(|r| m(1.0, Gait::Walk, Stance::Stand, 0.0, r));
        assert!(a + 1.0 < b && b + 1.0 < c, "{a} {b} {c}");
        for l in [0.25, 0.5, 1.0] {
            let f = |g, st| m(l, g, st, 0.0, Rank::Regular);
            assert!(f(Gait::Sprint, Stance::Stand) > f(Gait::Walk, Stance::Stand) && f(Gait::Walk, Stance::Stand) > f(Gait::Sneak, Stance::Crouch));
            let (c, p) = (f(Gait::Sneak, Stance::Crouch), f(Gait::Sneak, Stance::Prone));
            assert!(c > p || c == 0.0 && p == 0.0, "{l}: {c} {p}");
        }
    }

    #[test]
    fn the_table() {
        let md = table();
        println!("{md}");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/wave8/light");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("seen_from.md"), &md).unwrap();
        assert_eq!(md.lines().filter(|l| l.starts_with("| ")).count(), 1 + 2 * crate::table::rows().len());
    }
}
