//! D1: the shadow the agent throws, and whether a guard notices it (council STEALTH-1, constants STEALTH-replies C).
//!
//! One geometry for the guard and for the page: [`cast`] gives the four points a guard tests; LIGHT draws the hit capsules
//! from the same lamp, so the four points lie inside its shape. The guard gets a CLUE ([`clue`]), never the agent's position.
use crate::light::{LightSrc, SHADE_KEEP};
use crate::rank::ShadowGuess;
use crate::senses::{yaw_forward, VisionParams};
use crate::{light_level_at, visual_transmission, Occluder};
use co_core::{Ray, Vec3};

pub const SHADOW_CASTERS: usize = 2;
pub const SHADOW_THROW_M: f32 = 12.0;
pub const SHADOW_RANGE_M: f32 = 12.0;
pub const SHADOW_LEAD_M: f32 = 2.5;
pub const SHADOW_CONE_HALF_DEG: f32 = 55.0;
pub const SHADOW_GAIN: f32 = 0.8;
pub const SHADOW_MIN_CONTRAST: f32 = 0.20;
pub const SHADOW_TIP_V: f32 = 1.5;
/// Slower than this the body stands still, and a still shadow is never noticed (breathing sways the hit boxes).
pub const SHADOW_STILL_V: f32 = 0.15;
pub const SHADOW_GEOM_HZ: f32 = 10.0;
pub const SHADOW_SENSE_HZ: f32 = 5.0;
pub const SHADOW_BOTS_PER_FRAME: u32 = 3;
pub const SHADOW_LIT_MIN: f32 = 0.5;
pub const SHADOW_SURFACE_GAP_M: f32 = 0.05;
pub const SHADOW_COVER_DIM: f32 = 0.65;
pub const GUARD_SHADOW_M: f32 = 10.0;
pub const GUARD_SHADOW_N: usize = 2;

/// How hard the sun draws an edge: weather hardness, capped by the clouds of the moment.
pub fn sun_hardness(weather_hard: f32, cloud_cover: f32) -> f32 {
    weather_hard.min(1.0 - SHADOW_COVER_DIM * cloud_cover.clamp(0.0, 1.0))
}

/// First surface along a ray (solids AND the ground), metres. The client adds the ground, which `Occluder` does not know.
pub type Land<'a> = dyn Fn(&Ray, f32) -> Option<f32> + 'a;

/// All the light of the moment.
#[derive(Clone, Copy)]
pub struct Lit<'a> {
    pub lamps: &'a [LightSrc],
    /// Does the page draw a body shadow under this lamp? Same length as `lamps`. No drawn shadow, no stimulus.
    pub drawn: &'a [bool],
    pub sky: f32,
    pub to_sun: Vec3,
    pub sun_hard: f32,
}

/// Sun (None) or lamp index.
pub type Source = Option<usize>;

impl Lit<'_> {
    /// Unit direction from `p` toward the source and the distance to it.
    fn toward(&self, s: Source, p: Vec3) -> (Vec3, f32) {
        match s {
            None => (self.to_sun, 60.0),
            Some(i) => {
                let d = self.lamps[i].pos - p;
                (d.normalize_or_zero(), d.length())
            }
        }
    }

    /// Light of the source at `p` in `light_level_at` units, before occlusion.
    fn energy(&self, s: Source, p: Vec3) -> f32 {
        match s {
            None => self.sky * 0.45,
            Some(i) => {
                let l = &self.lamps[i];
                let d = p.distance(l.pos);
                if !l.on || d >= l.range {
                    return 0.0;
                }
                l.intensity * (1.0 - d / l.range).powi(2) * l.cone.map_or(1.0, |c| c.factor(l.pos, p))
            }
        }
    }

    /// Light at `p` without the source: what fills the shadow in.
    fn rest<O: Occluder + ?Sized>(&self, s: Source, p: Vec3, occ: &O) -> f32 {
        match s {
            None => {
                let zenith = visual_transmission(occ, p, p + Vec3::Y * 40.0);
                self.sky * (SHADE_KEEP + 0.20 * zenith) + light_level_at(p, self.lamps, 0.0, self.to_sun, occ)
            }
            Some(i) => light_level_at(p, &self.lamps[..i], self.sky, self.to_sun, occ) + light_level_at(p, &self.lamps[i + 1..], 0.0, self.to_sun, occ),
        }
    }

    pub fn is_lit<O: Occluder + ?Sized>(&self, s: Source, p: Vec3, occ: &O) -> bool {
        let (dir, d) = self.toward(s, p);
        visual_transmission(occ, p, p + dir * (d - 0.05)) > SHADOW_LIT_MIN
    }

    /// Where the shadow of `p` falls.
    fn land(&self, s: Source, p: Vec3, land: &Land) -> Option<Vec3> {
        let dir = -self.toward(s, p).0;
        land(&Ray { origin: p, dir }, SHADOW_THROW_M).map(|t| p + dir * t)
    }

    /// The strongest sources that light `chest` and whose shadow is drawn.
    pub fn casters<O: Occluder + ?Sized>(&self, chest: Vec3, occ: &O) -> [Option<Source>; SHADOW_CASTERS] {
        let mut out: [Option<(Source, f32)>; SHADOW_CASTERS] = [None; SHADOW_CASTERS];
        let lamps = (0..self.lamps.len()).filter(|&i| self.drawn.get(i).copied().unwrap_or(false)).map(Some);
        for s in std::iter::once(None).chain(lamps) {
            let hard = if s.is_none() { self.sun_hard } else { 1.0 };
            let e = self.energy(s, chest) * hard;
            if e < 0.01 || !self.is_lit(s, chest, occ) {
                continue;
            }
            let at = out.iter().position(|o| o.is_none_or(|(_, x)| e > x));
            if let Some(k) = at {
                out[k..].rotate_right(1);
                out[k] = Some((s, e));
            }
        }
        out.map(|o| o.map(|(s, _)| s))
    }
}

/// One thrown shadow: head, chest, hips, foot. None = that part is not lit, or its shadow falls nowhere near.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub source: Source,
    pub points: [Option<Vec3>; 4],
    /// Speed of each point, m/s (0 while the body stands still).
    pub speed: [f32; 4],
    /// 0..1: how clearly the shadow stands out.
    pub contrast: f32,
    /// Light on the surface around it.
    pub light: f32,
    /// Horizontal unit direction from the shadow toward its source, and how far that is.
    pub to_light: Vec3,
    pub light_m: f32,
    /// Floor the body stands on.
    pub floor_y: f32,
}

/// Throw the four body points (head, chest, hips, foot). `prev` = the same source 1/10 s ago, `body_v` = ground speed.
pub fn cast<O: Occluder + ?Sized>(lit: &Lit, source: Source, body: &[Vec3; 4], body_v: f32, prev: Option<(&Cast, f32)>, occ: &O, land: &Land) -> Option<Cast> {
    let points = body.map(|p| if lit.is_lit(source, p, occ) { lit.land(source, p, land) } else { None });
    // The chest's shadow stands for the light around it; else whatever part there is.
    let at = points[1].or(points[2]).or(points[0]).or(points[3])?;
    let (dir, d) = lit.toward(source, at);
    let near = at + dir * 0.08;
    let (e, rest) = (lit.energy(source, near), lit.rest(source, near, occ));
    let hard = if source.is_none() { lit.sun_hard } else { 1.0 };
    let contrast = if e > 0.0 { e / (e + rest) * hard } else { 0.0 };
    let mut speed = [0.0; 4];
    if let (Some((q, dt)), true) = (prev.filter(|(q, dt)| q.source == source && *dt > 1e-3), body_v > SHADOW_STILL_V) {
        for ((v, now), was) in speed.iter_mut().zip(points).zip(q.points) {
            // A part that comes into the light moves at least as fast as the man.
            *v = if let (Some(a), Some(b)) = (now, was) { a.distance(b) / dt } else { body_v };
        }
    }
    let flat = dir.with_y(0.0);
    Some(Cast { source, points, speed, contrast, light: (e + rest).min(1.0), to_light: flat.normalize_or_zero(), light_m: if source.is_none() { f32::INFINITY } else { flat.length() * d }, floor_y: body[3].y })
}

/// What a guard makes of a shadow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Notice {
    pub score: f32,
    /// Which of the four points he sees.
    pub seen: [bool; 4],
    pub rays: u32,
}

/// Does this guard notice the shadow? Call it only when he does NOT see the agent himself. `clear(a, b)` = smoke.
pub fn notice<O: Occluder + ?Sized>(eye: Vec3, gaze_yaw: f32, vp: &VisionParams, c: &Cast, occ: &O, clear: &dyn Fn(Vec3, Vec3) -> f32) -> Notice {
    let mut n = Notice::default();
    if c.contrast < SHADOW_MIN_CONTRAST {
        return n;
    }
    let fwd = yaw_forward(gaze_yaw);
    let cos = SHADOW_CONE_HALF_DEG.to_radians().cos();
    let (mut near, mut v) = (f32::MAX, 0.0f32);
    for (i, p) in c.points.iter().enumerate() {
        let Some(p) = *p else { continue };
        let to = p - eye;
        let d = to.length();
        if d > SHADOW_RANGE_M || to.with_y(0.0).normalize_or_zero().dot(fwd) < cos {
            continue;
        }
        n.rays += 1;
        let q = p - to / d.max(1e-3) * SHADOW_SURFACE_GAP_M;
        if visual_transmission(occ, eye, q) * clear(eye, q) >= 0.5 {
            n.seen[i] = true;
            near = near.min(d);
            v = v.max(c.speed[i]);
        }
    }
    let share = n.seen.iter().filter(|s| **s).count() as f32 / 4.0;
    if share > 0.0 {
        let motion = (v / SHADOW_TIP_V).min(1.0);
        n.score = SHADOW_GAIN * c.contrast * (0.1 + 0.9 * c.light) * motion * vp.distance_falloff(near, vp.range(c.light)) * share;
    }
    n
}

/// Where he goes. The shadow's foot in sight = straight there; else the lowest part he sees and, by rank, from it toward the light.
pub fn clue(c: &Cast, n: &Notice, guess: ShadowGuess) -> Option<Vec3> {
    let low = [3, 2, 1, 0].into_iter().find(|&i| n.seen[i])?;
    let p = c.points[low]?.with_y(c.floor_y);
    if low == 3 || guess == ShadowGuess::TheShadow {
        return Some(p);
    }
    Some(p + c.to_light * SHADOW_LEAD_M.min(c.light_m))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::{Alert, Mind, MindParams, Stimuli, SHADOW_CAP};
    use crate::senses::{body_points, default_visibility, see, Stance, TargetView};
    use crate::{Cone, SolidList};
    use co_core::{Aabb, MaterialId};

    fn lander(s: &SolidList) -> impl Fn(&Ray, f32) -> Option<f32> + '_ {
        move |r, max| {
            let ground = if r.dir.y < -1e-6 { Some(-r.origin.y / r.dir.y) } else { None }.filter(|t| *t <= max);
            let solid = s.first_hit(r, max).map(|(_, h)| h.t_enter);
            match (ground, solid) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            }
        }
    }

    fn probes(feet: Vec3) -> [Vec3; 4] {
        [feet + Vec3::Y * 1.75, feet + Vec3::Y * 1.25, feet + Vec3::Y * 0.9, feet + Vec3::Y * 0.02]
    }

    fn sun(dir: Vec3) -> Lit<'static> {
        Lit { lamps: &[], drawn: &[], sky: 1.0, to_sun: -dir.normalize(), sun_hard: 1.0 }
    }

    fn lamp(pos: Vec3) -> LightSrc {
        LightSrc { pos, intensity: 0.8, range: 18.0, on: true, cone: None }
    }

    #[test]
    fn shadow_geometry() {
        let s = SolidList::default();
        // Sun directions of palette.rs: day, moon, dawn, dusk. Head of a 1.75 m man on flat ground.
        for (d, want) in [(Vec3::new(-0.4, -1.0, -0.3), 0.88), (Vec3::new(0.3, -0.8, 0.4), 1.09), (Vec3::new(0.85, -0.30, -0.25), 5.17), (Vec3::new(-0.85, -0.28, 0.35), 5.75)] {
            let c = cast(&sun(d), None, &probes(Vec3::ZERO), 0.0, None, &s, &lander(&s)).unwrap();
            assert!((c.points[0].unwrap().length() - want).abs() < 0.05, "{d}: {:?} want {want}", c.points[0]);
        }
        for (x, want) in [(2.0, 1.56), (4.0, 3.11)] {
            let l = [lamp(Vec3::new(0.0, 4.0, 0.0))];
            let lit = Lit { lamps: &l, drawn: &[true], sky: 0.05, to_sun: Vec3::Y, sun_hard: 1.0 };
            let c = cast(&lit, Some(0), &probes(Vec3::new(x, 0.0, 0.0)), 0.0, None, &s, &lander(&s)).unwrap();
            assert!((c.points[0].unwrap().x - x - want).abs() < 0.05, "{:?}", c.points[0]);
        }
        // A wall 1 m behind the man: feet on the floor, head on the wall.
        let wall = SolidList(vec![(Aabb::new(Vec3::new(-3.2, 0.0, -5.0), Vec3::new(-3.0, 3.0, 5.0)), MaterialId::Concrete)]);
        let l = [lamp(Vec3::new(2.0, 3.0, 0.0))];
        let lit = Lit { lamps: &l, drawn: &[true], sky: 0.05, to_sun: Vec3::Y, sun_hard: 1.0 };
        let c = cast(&lit, Some(0), &probes(Vec3::new(-2.0, 0.0, 0.0)), 0.0, None, &wall, &lander(&wall)).unwrap();
        let (head, foot) = (c.points[0].unwrap(), c.points[3].unwrap());
        assert!((head.x + 3.0).abs() < 0.01 && head.y > 1.0 && foot.y < 0.01 && foot.x > -2.1, "{head} {foot}");
    }

    /// The scene of the row: the agent stands past the end of a wall, his shadow lies in the gap in front of a guard.
    /// Returns (guard's eye, wall, sun).
    fn corner() -> (Vec3, SolidList, Lit<'static>) {
        let wall = SolidList(vec![(Aabb::new(Vec3::new(3.0, 0.0, 1.85), Vec3::new(13.0, 2.2, 2.15)), MaterialId::Concrete)]);
        (Vec3::new(2.4, 1.62, -4.0), wall, sun(Vec3::new(-0.4, -1.0, -0.3)))
    }

    /// Sixty seconds at 5 Hz with the agent pacing behind the wall end. Returns the mind and the best scores (sight, shadow).
    fn pace(lit: &Lit, speed: f32, seconds: f32) -> (Mind, f32, f32, f32, Vec3) {
        let (eye, wall, _) = corner();
        let (vp, mp) = (VisionParams::default(), MindParams::default());
        let (mut m, mut prev): (Mind, Option<Cast>) = Default::default();
        let (mut sight_max, mut shadow_max, mut t_search) = (0.0f32, 0.0f32, f32::INFINITY);
        let (mut feet, mut t, dt) = (Vec3::ZERO, 0.0, 0.1);
        while t < seconds {
            feet = Vec3::new(3.45, 0.0, 3.3 + 0.7 * (t * speed / 0.7).sin());
            let pts = body_points(feet, Stance::Stand);
            let gaze = crate::senses::yaw_toward(Vec3::new(2.6, 0.0, 2.5) - eye.with_y(0.0));
            let light = light_level_at(pts[1], lit.lamps, lit.sky, lit.to_sun, &wall);
            let sg = see(eye, gaze, &vp, &TargetView { points: &pts, center: pts[1], visibility: default_visibility(Stance::Stand, speed), light, speed }, &wall);
            let c = lit.casters(pts[1], &wall)[0].and_then(|s| cast(lit, s, &probes(feet), speed, prev.as_ref().map(|p| (p, dt)), &wall, &lander(&wall)));
            let mut s = Stimuli { sight: sg.score, ..Default::default() };
            if let (Some(c), true) = (&c, sg.score <= mp.sight_floor) {
                let n = notice(eye, gaze, &vp, c, &wall, &|_, _| 1.0);
                (s.shadow, s.shadow_pos) = (n.score, clue(c, &n, ShadowGuess::TheShadow));
            }
            (sight_max, shadow_max) = (sight_max.max(sg.score), shadow_max.max(s.shadow));
            m.step(dt, &s, &mp);
            t += dt;
            if m.state == Alert::Searching {
                t_search = t_search.min(t);
            }
            prev = c;
        }
        (m, sight_max, shadow_max, t_search, feet)
    }

    #[test]
    fn he_sees_only_the_shadow_and_comes_to_look() {
        let (_, _, lit) = corner();
        let (m, sight, shadow, t, feet) = pace(&lit, 1.6, 60.0);
        println!("SHADOW  sight max {sight:.3}, shadow max {shadow:.3}, Searching after {t:.1} s, level {:.2}, cause {:?}, clue {:?}", m.level, m.cause, m.last_known);
        // Head and chest shadow only, a sun shadow 0.9 m long, a man who turns every second.
        assert!(sight <= MindParams::default().sight_floor && t < 6.0, "sight {sight} t {t}");
        assert!(m.state == Alert::Searching && m.level <= SHADOW_CAP && m.cause.as_str() == "shadow");
        assert!(m.last_known.unwrap().distance(feet) > 0.5, "a clue, not his position");
    }

    /// The council's case: a lamp shadow about 6 m away with all four points in sight, the man himself hidden.
    #[test]
    fn a_whole_lamp_shadow_brings_him_within_two_and_a_half_seconds() {
        let s = SolidList::default();
        let l = [lamp(Vec3::new(0.0, 4.0, 0.0))];
        let lit = Lit { lamps: &l, drawn: &[true], sky: 0.05, to_sun: Vec3::Y, sun_hard: 1.0 };
        let eye = Vec3::new(3.0, 1.62, 6.0);
        for (gait, v, limit) in [("walk", 2.6, 2.5), ("sneak", 1.0, 3.2)] {
            let (mut m, mut prev, mut t, mut best): (Mind, Option<Cast>, f32, f32) = Default::default();
            while m.state < Alert::Searching && t < 20.0 {
                // Round the lamp post at 2.5 m, back and forth in front of the guard: the light stays the same.
                let a = 0.4 * (t * v / 1.0).sin();
                let c = cast(&lit, Some(0), &probes(Vec3::new(2.5 * a.cos(), 0.0, 2.5 * a.sin())), v, prev.as_ref().map(|p| (p, 0.1)), &s, &lander(&s)).unwrap();
                let n = notice(eye, 0.0, &VisionParams::default(), &c, &s, &|_, _| 1.0);
                best = best.max(n.score);
                m.step(0.1, &Stimuli { shadow: n.score, shadow_pos: clue(&c, &n, ShadowGuess::TheShadow), ..Default::default() }, &MindParams::default());
                prev = Some(c);
                t += 0.1;
            }
            println!("LAMP {gait}: best score {best:.3}, Searching after {t:.1} s");
            assert!(t < limit, "{gait}: {t}");
        }
    }

    #[test]
    fn hidden_shadow_or_still_agent_is_nothing() {
        let (_, _, lit) = corner();
        // Overcast: the same man, the same walk, no shadow on the page.
        let grey = Lit { sun_hard: sun_hardness(0.35, 0.9), ..lit };
        for (name, l, v) in [("overcast", grey, 1.6), ("no sun shadow", Lit { sun_hard: 0.0, ..lit }, 1.6), ("still", lit, 0.0)] {
            let (m, sight, shadow, _, _) = pace(&l, v, 60.0);
            println!("CONTROL {name}: sight max {sight:.3}, shadow max {shadow:.3}, state {:?}", m.state);
            assert_eq!((m.state, m.level, shadow), (Alert::Unaware, 0.0, 0.0), "{name}");
        }
    }

    #[test]
    fn no_drawn_shadow_no_stimulus() {
        let s = SolidList::default();
        let at = Vec3::new(2.0, 1.25, 0.0);
        let l = lamp(Vec3::new(0.0, 4.0, 0.0));
        let away = Cone { dir: Vec3::NEG_X, inner: 0.2, outer: 0.4 };
        let n = |l: LightSrc, drawn: bool| Lit { lamps: &[l], drawn: &[drawn], sky: 0.05, to_sun: Vec3::Y, sun_hard: 0.0 }.casters(at, &s)[0];
        assert_eq!(n(l, true), Some(Some(0)));
        assert_eq!(n(l, false), None, "the page draws none");
        assert_eq!(n(LightSrc { on: false, ..l }, true), None, "off or shot");
        assert_eq!(n(LightSrc { cone: Some(away), ..l }, true), None, "outside its cone");
    }

    #[test]
    fn the_guess_follows_the_rank_and_the_foot_gives_it_away() {
        let p = |x: f32| Some(Vec3::new(x, 0.0, 0.0));
        let c = Cast { source: None, points: [p(-4.0), p(-3.0), p(-2.0), p(0.0)], speed: [1.0; 4], contrast: 0.5, light: 1.0, to_light: Vec3::X, light_m: f32::INFINITY, floor_y: 0.0 };
        let head = Notice { seen: [true, false, false, false], ..Default::default() };
        assert_eq!(clue(&c, &head, ShadowGuess::TheShadow), p(-4.0));
        assert_eq!(clue(&c, &head, ShadowGuess::TowardLight), p(-1.5));
        let all = Notice { seen: [true; 4], ..Default::default() };
        assert_eq!(clue(&c, &all, ShadowGuess::TheShadow), p(0.0));
        assert_eq!(clue(&c, &Notice::default(), ShadowGuess::TheShadow), None);
    }
}
