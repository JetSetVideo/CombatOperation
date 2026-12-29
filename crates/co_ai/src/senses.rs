//! Senses: vision and hearing.
//!
//! Vision target score (per frame, 0..1):
//! `visibility x perceived_light x motion x distance_falloff x acuity(angle) x LOS fraction`
//! where `perceived_light = 0.1 + 0.9 * light` (night-adapted eyes still catch a
//! silhouette at arm's length), the range itself shrinks with light
//! (`max_range * (0.2 + 0.8 * light)`), acuity is 1 in the central cone (110 deg),
//! fades to `peripheral_acuity` at 180 deg (periphery is mostly a motion
//! detector), and the LOS fraction is the mean visual transmission of several rays
//! from the eye to the target's body points (head, chest, hips, knees).
//!
//! Hearing: loudness L (caliber scale, gunshot ~1) -> audible radius
//! `70 m * L^1.3`, scaled by the acoustic transmission of the solids on the path;
//! strength = `1 - d / radius_eff`.
pub mod foliage;
use crate::{acoustic_transmission, visual_transmission, Occluder};
use co_core::Vec3;

/// Locomotion gait as the AI reasons about it (client maps its own enum).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Gait {
    Idle,
    Sneak,
    Walk,
    Run,
    Sprint,
}

impl Gait {
    pub const ALL: [Gait; 5] = [Gait::Idle, Gait::Sneak, Gait::Walk, Gait::Run, Gait::Sprint];
    /// Typical ground speed m/s (matches MOTION's player controller top speeds).
    pub fn speed(self) -> f32 {
        match self {
            Gait::Idle => 0.0,
            Gait::Sneak => 1.5,
            Gait::Walk => 2.6,
            Gait::Run => 4.6,
            Gait::Sprint => 6.8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stance {
    Stand,
    Crouch,
    Prone,
}

impl Stance {
    pub const ALL: [Stance; 3] = [Stance::Stand, Stance::Crouch, Stance::Prone];
    /// Silhouette factor.
    pub fn silhouette(self) -> f32 {
        match self {
            Stance::Stand => 1.0,
            Stance::Crouch => 0.55,
            Stance::Prone => 0.3,
        }
    }
    /// Eye / head height, metres.
    pub fn eye_height(self) -> f32 {
        match self {
            Stance::Stand => 1.62,
            Stance::Crouch => 1.05,
            Stance::Prone => 0.35,
        }
    }
}

/// Fallback `StealthSignature.visibility` when MOTION has not written one
/// (same formula MOTION uses: silhouette x (0.6 + 0.4 * speed / 6.8)).
pub fn default_visibility(stance: Stance, speed: f32) -> f32 {
    stance.silhouette() * (0.6 + 0.4 * (speed / 6.8).min(1.0))
}

/// Footstep loudness per gait (caliber loudness scale). Crouch x0.8, prone x0.6.
pub fn footstep_loudness(gait: Gait, stance: Stance) -> f32 {
    let base = match gait {
        Gait::Idle => 0.0,
        Gait::Sneak => 0.04,
        Gait::Walk => 0.15,
        Gait::Run => 0.30,
        Gait::Sprint => 0.42,
    };
    base * match stance {
        Stance::Stand => 1.0,
        Stance::Crouch => 0.8,
        Stance::Prone => 0.6,
    }
}

/// Unoccluded audible radius in metres for a loudness (gunshot 1.0 -> 70 m,
/// walk 0.15 -> 5.9 m, sneak 0.04 -> 1.1 m).
pub fn audible_radius(loudness: f32) -> f32 {
    if loudness <= 0.0 {
        0.0
    } else {
        70.0 * loudness.powf(1.3)
    }
}

/// Floor of the occluded radius (fraction of the open radius): sound diffracts
/// around and over walls, so a rifle shot behind concrete still carries ~28 m.
pub const DIFFRACTION: f32 = 0.4;

/// Hearing strength 0..1 of a sound of `loudness` at `src` for a listener at `ear`.
pub fn hear<O: Occluder + ?Sized>(ear: Vec3, src: Vec3, loudness: f32, occ: &O) -> f32 {
    let r = audible_radius(loudness);
    let d = ear.distance(src);
    if r <= 0.0 || d >= r {
        return 0.0;
    }
    // Sound bends around walls (diffraction): never below DIFFRACTION of the open radius.
    let r_eff = r * acoustic_transmission(occ, ear, src).max(DIFFRACTION);
    if d >= r_eff {
        0.0
    } else {
        1.0 - d / r_eff
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VisionParams {
    /// Half-angle of the central cone (degrees). 55 = 110 deg cone.
    pub central_half_deg: f32,
    /// Half-angle of the whole field (degrees). 90 = 180 deg.
    pub peripheral_half_deg: f32,
    /// Acuity at the edge of the field (central = 1).
    pub peripheral_acuity: f32,
    /// Full-daylight vision range, metres.
    pub max_range: f32,
    /// Distance at which the falloff term is 0.5, metres (scaled by range/max_range).
    pub falloff_half: f32,
}

impl Default for VisionParams {
    fn default() -> Self {
        Self { central_half_deg: 55.0, peripheral_half_deg: 90.0, peripheral_acuity: 0.25, max_range: 55.0, falloff_half: 11.0 }
    }
}

impl VisionParams {
    pub fn range(&self, light: f32) -> f32 {
        self.max_range * (0.2 + 0.8 * light.clamp(0.0, 1.0))
    }
    /// Acuity for a target `off_deg` away from the gaze direction; `speed`
    /// boosts the periphery (motion is what peripheral vision catches).
    pub fn acuity(&self, off_deg: f32, speed: f32) -> f32 {
        if off_deg <= self.central_half_deg {
            1.0
        } else if off_deg >= self.peripheral_half_deg {
            0.0
        } else {
            let u = (off_deg - self.central_half_deg) / (self.peripheral_half_deg - self.central_half_deg);
            let edge = self.peripheral_acuity * (0.4 + 0.6 * (speed / 3.0).min(1.0));
            0.55 + (edge - 0.55) * u
        }
    }
    pub fn distance_falloff(&self, d: f32, range: f32) -> f32 {
        if d >= range {
            return 0.0;
        }
        let half = self.falloff_half * (range / self.max_range).max(0.5);
        let edge = 1.0 - (d / range).powi(4);
        edge / (1.0 + (d / half).powi(2))
    }
}

/// Motion factor: still 0.55 .. run 1.0 .. sprint 1.2.
pub fn motion_factor(speed: f32) -> f32 {
    (0.55 + 0.45 * speed / 4.6).min(1.2)
}

/// What the eye is looking at.
#[derive(Clone, Copy, Debug)]
pub struct TargetView<'a> {
    /// Body sample points (world). Typically 3..6 points.
    pub points: &'a [Vec3],
    /// Reference point for distance/angle (chest).
    pub center: Vec3,
    /// `StealthSignature.visibility` 0..1.
    pub visibility: f32,
    /// Light level at the target 0..1.
    pub light: f32,
    /// Ground speed m/s.
    pub speed: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sight {
    pub score: f32,
    pub distance: f32,
    pub los_fraction: f32,
    pub acuity: f32,
    pub in_central: bool,
    /// LOS rays actually cast (perf accounting).
    pub rays: u32,
}

/// Forward vector for a body yaw (Bevy: yaw 0 faces -Z).
pub fn yaw_forward(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}

/// Yaw that faces along `dir` (horizontal).
pub fn yaw_toward(dir: Vec3) -> f32 {
    (-dir.x).atan2(-dir.z)
}

/// One vision sample. Rays are only cast when the target is inside the field and range.
pub fn see<O: Occluder + ?Sized>(eye: Vec3, gaze_yaw: f32, p: &VisionParams, t: &TargetView, occ: &O) -> Sight {
    see_with(eye, gaze_yaw, p, t, occ, &|_, _| 1.0)
}

/// [`see`] with smoke clouds: each LOS ray is also attenuated by the clouds it crosses at `now`
/// (`SmokeField::transmission`), so a target behind or inside a dense cloud scores 0.
pub fn see_smoked<O: Occluder + ?Sized>(eye: Vec3, gaze_yaw: f32, p: &VisionParams, t: &TargetView, occ: &O, smoke: &crate::smoke::SmokeField, now: f32) -> Sight {
    if smoke.is_empty() {
        return see(eye, gaze_yaw, p, t, occ);
    }
    see_with(eye, gaze_yaw, p, t, occ, &|a, b| smoke.transmission(a, b, now))
}

/// [`see`] with an extra per-ray transmission term (smoke, foliage...).
pub fn see_with<O: Occluder + ?Sized>(eye: Vec3, gaze_yaw: f32, p: &VisionParams, t: &TargetView, occ: &O, extra: &dyn Fn(Vec3, Vec3) -> f32) -> Sight {
    let to = t.center - eye;
    let d = to.length();
    let range = p.range(t.light);
    let mut s = Sight { distance: d, ..Default::default() };
    if d >= range || d < 1e-3 {
        return s;
    }
    let flat = Vec3::new(to.x, 0.0, to.z).normalize_or_zero();
    let cos = flat.dot(yaw_forward(gaze_yaw)).clamp(-1.0, 1.0);
    let off = cos.acos().to_degrees();
    s.acuity = p.acuity(off, t.speed);
    s.in_central = off <= p.central_half_deg;
    if s.acuity <= 0.0 {
        return s;
    }
    let mut sum = 0.0;
    for &pt in t.points {
        let e = extra(eye, pt);
        if e > 0.0 {
            sum += visual_transmission(occ, eye, pt) * e;
        }
        s.rays += 1;
    }
    s.los_fraction = if t.points.is_empty() { 0.0 } else { sum / t.points.len() as f32 };
    let perceived_light = 0.1 + 0.9 * t.light.clamp(0.0, 1.0);
    s.score = (t.visibility * perceived_light * motion_factor(t.speed) * p.distance_falloff(d, range) * s.acuity * s.los_fraction).clamp(0.0, 1.0);
    s
}

/// Body sample points for an actor standing at `feet` (used when no hit boxes).
pub fn body_points(feet: Vec3, stance: Stance) -> [Vec3; 4] {
    let h = stance.eye_height() / 1.62;
    [feet + Vec3::Y * 1.65 * h, feet + Vec3::Y * 1.25 * h, feet + Vec3::Y * 0.9 * h, feet + Vec3::Y * 0.45 * h]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SolidList;
    use co_core::{Aabb, MaterialId};

    fn view(points: &[Vec3], light: f32, speed: f32) -> TargetView<'_> {
        TargetView { points, center: points[1], visibility: default_visibility(Stance::Stand, speed), light, speed }
    }

    #[test]
    fn sneak_quieter_than_walk_quieter_than_run() {
        let r = |g| audible_radius(footstep_loudness(g, Stance::Stand));
        assert!(r(Gait::Sneak) < r(Gait::Walk) && r(Gait::Walk) < r(Gait::Run) && r(Gait::Run) < r(Gait::Sprint));
        assert!(r(Gait::Sneak) < 1.5 && r(Gait::Walk) > 4.0 && r(Gait::Run) > 12.0);
        assert!(audible_radius(footstep_loudness(Gait::Sneak, Stance::Crouch)) < r(Gait::Sneak));
        assert_eq!(audible_radius(0.0), 0.0);
    }

    #[test]
    fn occlusion_reduces_hearing() {
        let ear = Vec3::new(0.0, 1.6, -3.0);
        let src = Vec3::new(0.0, 0.1, 3.0);
        let open = hear(ear, src, 0.30, &SolidList::default());
        let wall = SolidList(vec![(Aabb::from_center_half(Vec3::new(0.0, 1.5, 0.0), Vec3::new(5.0, 1.5, 0.15)), MaterialId::Concrete)]);
        let walled = hear(ear, src, 0.30, &wall);
        assert!(open > 0.0, "run audible at 12 m in the open: {open}");
        assert!(walled < open && walled == 0.0, "walled {walled}");
        let gun_open = hear(ear, src, 1.0, &SolidList::default());
        let gun_wall = hear(ear, src, 1.0, &wall);
        assert!(gun_wall > 0.0 && gun_wall < gun_open, "gunshot through concrete {gun_wall} < {gun_open}");
        // Diffraction: a gunshot behind a concrete wall still carries ~17 m.
        let far = hear(Vec3::new(0.0, 1.6, -14.0), src, 1.0, &wall);
        assert!(far > 0.0 && far < hear(Vec3::new(0.0, 1.6, -14.0), src, 1.0, &SolidList::default()));
    }

    #[test]
    fn central_cone_periphery_and_behind() {
        let p = VisionParams::default();
        assert_eq!(p.acuity(0.0, 0.0), 1.0);
        assert_eq!(p.acuity(54.0, 0.0), 1.0);
        let still = p.acuity(80.0, 0.0);
        let moving = p.acuity(80.0, 4.0);
        assert!(still < 0.55 && moving > still, "periphery motion boost {still} {moving}");
        assert_eq!(p.acuity(120.0, 5.0), 0.0);
    }

    #[test]
    fn darker_target_scores_lower_and_range_shrinks() {
        let pts = body_points(Vec3::new(0.0, 0.0, -10.0), Stance::Stand);
        let eye = Vec3::new(0.0, 1.62, 0.0);
        let p = VisionParams::default();
        let s = SolidList::default();
        let day = see(eye, 0.0, &p, &view(&pts, 1.0, 2.6), &s);
        let night = see(eye, 0.0, &p, &view(&pts, 0.08, 2.6), &s);
        assert!(day.score > night.score * 3.0, "day {} night {}", day.score, night.score);
        assert!(p.range(0.08) < p.range(1.0) * 0.3);
        let far = body_points(Vec3::new(0.0, 0.0, -20.0), Stance::Stand);
        assert_eq!(see(eye, 0.0, &p, &view(&far, 0.05, 2.6), &s).score, 0.0, "beyond night range");
    }

    #[test]
    fn partial_cover_reduces_los_fraction() {
        let pts = body_points(Vec3::new(0.0, 0.0, -10.0), Stance::Stand);
        let eye = Vec3::new(0.0, 1.62, 0.0);
        // Waist-high sandbags in front of the target hide the low points.
        let bags = SolidList(vec![(Aabb::from_center_half(Vec3::new(0.0, 0.5, -9.0), Vec3::new(2.0, 0.5, 0.3)), MaterialId::Sand)]);
        let open = see(eye, 0.0, &VisionParams::default(), &view(&pts, 1.0, 0.0), &SolidList::default());
        let half = see(eye, 0.0, &VisionParams::default(), &view(&pts, 1.0, 0.0), &bags);
        assert_eq!(open.los_fraction, 1.0);
        assert!(half.los_fraction > 0.2 && half.los_fraction < 0.8, "{}", half.los_fraction);
        assert!(half.score < open.score);
        let wall = SolidList(vec![(Aabb::from_center_half(Vec3::new(0.0, 1.5, -5.0), Vec3::new(4.0, 1.5, 0.15)), MaterialId::Concrete)]);
        assert_eq!(see(eye, 0.0, &VisionParams::default(), &view(&pts, 1.0, 0.0), &wall).score, 0.0);
    }

    #[test]
    fn smoke_cloud_hides_the_target_for_its_lifetime() {
        // F12 closure: a guard staring at a running, lit player 12 m away; a 3 m cloud between them
        // (SmokeDeployed radius 3, 8 s) -> 0 detections while it lasts, normal sight afterwards.
        use crate::smoke::SmokeField;
        use crate::{Mind, MindParams, Stimuli};
        let pts = body_points(Vec3::new(0.0, 0.0, -12.0), Stance::Stand);
        let eye = Vec3::new(0.0, 1.62, 0.0);
        let p = VisionParams::default();
        let s = SolidList::default();
        let mut smoke = SmokeField::default();
        smoke.add(Vec3::new(0.0, 0.0, -6.0), 3.0, 8.0, 0.0);
        let clear = see(eye, 0.0, &p, &view(&pts, 1.0, 4.6), &s);
        assert!(clear.score > 0.2, "clear {}", clear.score);
        let mut mind = Mind::default();
        let mp = MindParams::default();
        let mut detections = 0;
        let mut t = SMOKE_DT;
        // Bloom first 0.8 s: thin cloud lets some light through, count from full density on.
        while t < 8.0 - crate::smoke::SMOKE_FADE_S {
            let sg = see_smoked(eye, 0.0, &p, &view(&pts, 1.0, 4.6), &s, &smoke, t);
            if t >= crate::smoke::SMOKE_BLOOM_S {
                assert_eq!(sg.score, 0.0, "seen through smoke at t={t}");
                mind.step(SMOKE_DT, &Stimuli { sight: sg.score, sight_pos: Some(pts[1]), ..Default::default() }, &mp);
                if sg.score > mp.sight_floor {
                    detections += 1;
                }
            }
            t += SMOKE_DT;
        }
        assert_eq!(detections, 0);
        assert_eq!(mind.level, 0.0, "awareness never rises behind smoke");
        // After the cloud is gone the same view is back to the clear score.
        let after = see_smoked(eye, 0.0, &p, &view(&pts, 1.0, 4.6), &s, &smoke, 9.0);
        assert!((after.score - clear.score).abs() < 1e-6);
        // A target beside the cloud is still seen.
        let side = body_points(Vec3::new(9.0, 0.0, -12.0), Stance::Stand);
        assert!(see_smoked(eye, -0.64, &p, &view(&side, 1.0, 4.6), &s, &smoke, 4.0).score > 0.05);
    }

    const SMOKE_DT: f32 = 1.0 / 60.0;

    #[test]
    fn behind_is_never_seen_and_no_rays_cast() {
        let pts = body_points(Vec3::new(0.0, 0.0, 8.0), Stance::Stand);
        let s = see(Vec3::new(0.0, 1.62, 0.0), 0.0, &VisionParams::default(), &view(&pts, 1.0, 6.8), &SolidList::default());
        assert_eq!(s.score, 0.0);
        assert_eq!(s.rays, 0);
    }
}
