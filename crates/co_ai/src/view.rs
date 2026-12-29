//! The player's screen as seen by the AI (wave 4, H8 "visible before they shoot").
//!
//! Fair-fire rule: a bot may fire to HIT only while the player can see it on screen — projected inside the
//! frame, outside the HUD cards, with a clear line from the camera — and has been for [`FAIR_VIEW_S`]. A bot
//! that sees the player but is off screen / hidden from the camera only SUPPRESSES the known position:
//! deliberate misses ([`suppress_point`], same off-body rule as the first-contact warning burst), so the
//! player hears cracks and feels suppression but never takes damage from a shooter that is not in shot.
use crate::skill::AimPick;
use crate::{visual_transmission, Occluder};
use co_core::{Rng, Vec3};

/// Seconds a bot must have been on screen before its rounds may hit (a reaction window for the player).
pub const FAIR_VIEW_S: f32 = 0.5;
/// A bot that drops out of view for less than this keeps its on-screen time (occlusion flicker).
pub const VIEW_GRACE_S: f32 = 0.4;

/// HUD cards (screen fractions, x0 y0 x1 y1, origin top-left) measured at 3200x1800: objective, radar, status,
/// weapon. A bot drawn only under a card does not count as visible.
pub const HUD_BOXES: [[f32; 4]; 4] = [
    [0.0, 0.0, 1300.0 / 3200.0, 350.0 / 1800.0],
    [2500.0 / 3200.0, 0.0, 1.0, 650.0 / 1800.0],
    [0.0, 1300.0 / 1800.0, 1000.0 / 3200.0, 1.0],
    [2300.0 / 3200.0, 1300.0 / 1800.0, 1.0, 1.0],
];

/// A pinhole camera (Bevy convention: vertical fov, looks along `fwd`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenView {
    pub pos: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    /// tan(vertical fov / 2).
    pub tan_v: f32,
    /// width / height.
    pub aspect: f32,
}

impl ScreenView {
    /// From the camera position, its forward and up vectors (any length), the vertical fov (rad) and the aspect.
    pub fn new(pos: Vec3, fwd: Vec3, up: Vec3, fov_v: f32, aspect: f32) -> Self {
        let fwd = fwd.normalize_or_zero();
        let right = fwd.cross(up).normalize_or_zero();
        let up = right.cross(fwd).normalize_or_zero();
        ScreenView { pos, fwd, right, up, tan_v: (fov_v * 0.5).tan().max(1e-3), aspect: aspect.max(0.1) }
    }

    /// Screen fractions (u right, v down; 0..1 = inside the frame) of a world point; None behind the lens.
    pub fn project(&self, p: Vec3) -> Option<(f32, f32)> {
        let d = p - self.pos;
        let z = d.dot(self.fwd);
        if z < 0.1 {
            return None;
        }
        let x = d.dot(self.right) / (z * self.tan_v * self.aspect);
        let y = d.dot(self.up) / (z * self.tan_v);
        Some((0.5 + 0.5 * x, 0.5 - 0.5 * y))
    }
}

/// Inside the frame (2 % margin) and not under a HUD card.
pub fn in_frame(u: f32, v: f32) -> bool {
    if !(0.02..=0.98).contains(&u) || !(0.02..=0.98).contains(&v) {
        return false;
    }
    !HUD_BOXES.iter().any(|b| u >= b[0] && u <= b[2] && v >= b[1] && v <= b[3])
}

/// How many of `points` the player sees: in frame and >= 50 % visual transmission from the camera.
pub fn points_on_screen<O: Occluder + ?Sized>(view: &ScreenView, points: &[Vec3], occ: &O) -> usize {
    points
        .iter()
        .filter(|p| view.project(**p).is_some_and(|(u, v)| in_frame(u, v)) && visual_transmission(occ, view.pos, **p) >= 0.5)
        .count()
}

/// Readable size (RENDER4-R1 note 2): 0.4 m (a standing head-to-chest span) must project to at least this share of the
/// frame height, ~13 px at 1080p — at the 52 deg hip fov that is ~34 m, farther through a narrower ADS lens.
pub const MIN_SPAN_FRAC: f32 = 0.012;

impl ScreenView {
    /// Share of the frame height that `metres` of upright size covers at the depth of `p` (0 behind the lens).
    pub fn span_frac(&self, p: Vec3, metres: f32) -> f32 {
        let z = (p - self.pos).dot(self.fwd);
        if z < 0.1 {
            return 0.0;
        }
        metres / (2.0 * z * self.tan_v)
    }
}

/// Is a bot (head, upper chest, chest points) visible on the player's screen: >= 2 of the 3 points in frame with a clear
/// line from the lens, and big enough to read ([`MIN_SPAN_FRAC`]).
pub fn bot_on_screen<O: Occluder + ?Sized>(view: &ScreenView, head: Vec3, chest: Vec3, occ: &O) -> bool {
    if view.span_frac(chest, 0.4) < MIN_SPAN_FRAC {
        return false;
    }
    let upper = head.lerp(chest, 0.5);
    points_on_screen(view, &[head, upper, chest], occ) >= 2
}

/// Per-bot on-screen clock: `t` = continuous seconds in view, `grace` = seconds left before a drop-out resets it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewClock {
    pub t: f32,
    pub grace: f32,
}

impl ViewClock {
    pub fn step(&mut self, visible: bool, dt: f32) {
        if visible {
            self.t += dt;
            self.grace = VIEW_GRACE_S;
        } else {
            self.grace -= dt;
            if self.grace <= 0.0 {
                self.t = 0.0;
                self.grace = 0.0;
            }
        }
    }
    /// The player has had this bot in shot long enough: its rounds may hit.
    pub fn fair(&self) -> bool {
        self.t >= FAIR_VIEW_S
    }
}

/// Suppressive fire on a known position: a deliberate miss 1.3..2.2 m beside and 0.4..1.0 m above the chest
/// (wider than the first-contact warning burst, so a target's arms / gun never catch it).
pub fn suppress_point(chest: Vec3, right: Vec3, rng: &mut Rng) -> AimPick {
    let side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
    let lateral = rng.range(1.3, 2.2);
    let up = rng.range(0.4, 1.0);
    AimPick { point: chest + right * (side * lateral) + Vec3::Y * up, warning: true, spread_mult: 0.35 }
}

// ---------------------------------------------------------------- C2 (wave 8): one sight answer

/// What stopped a look, or let it through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Why {
    Clear,
    /// Through panes or water, still seen.
    Glass,
    /// Walls, ground, shut doors, or too many panes.
    Solid,
    Smoke,
    Leaves,
}

/// Answer to "does A see B": share of sight that arrives (0..1) and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub pass: f32,
    pub why: Why,
}

/// From this share on he is seen. Same number for lens, guard and radar.
pub const SEEN_MIN: f32 = 0.5;

impl Seen {
    pub fn yes(&self) -> bool {
        self.pass >= SEEN_MIN
    }
}

/// What hangs in the air of the level now.
#[derive(Clone, Copy)]
pub struct Air<'a> {
    pub smoke: &'a crate::SmokeField,
    pub leaves: &'a crate::senses::foliage::Foliage,
    /// s, the clock of the smoke.
    pub now: f32,
}

/// Who looks. Only a guard in combat has a rule of his own: he keeps his eyes on the bush the agent went into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye {
    Lens,
    Guard { combat: bool },
    /// The agent's own eye: who may stand on his radar.
    Radar,
}

/// Share of sight along `a -> b`: the product of the transparency of every solid that is entered on the way. `visual_transmission`
/// is this function. `first_hit` cannot say which solids begin together, so a wall that starts less than [`STEP`] behind the face
/// of a pane is stepped over. From the other side it is met on its own face: where a look came through a pane, both ways must agree.
pub fn through<O: Occluder + ?Sized>(occ: &O, a: Vec3, b: Vec3) -> f32 {
    let forth = steps(occ, a, b, false);
    if forth <= 0.0 || forth >= 1.0 { forth } else { forth.min(steps(occ, b, a, true)) }
}

/// m
const STEP: f32 = 1e-3;

/// From face to face. `back`: solids that hold the end do not count, because on the way forth they hold the eye.
fn steps<O: Occluder + ?Sized>(occ: &O, a: Vec3, b: Vec3, back: bool) -> f32 {
    let len = a.distance(b);
    let dir = (b - a).normalize_or_zero();
    let (mut at, mut t) = (0.0, 1.0);
    for _ in 0..4 * crate::MAX_CROSSINGS {
        let left = len - at;
        let Some((m, h)) = occ.first_hit(&co_core::Ray { origin: a + dir * at, dir }, left) else { return t };
        if !(back && h.t_exit >= left) {
            t *= m.props().transparency;
        }
        at += h.t_enter + STEP;
        if t < 0.02 {
            return 0.0;
        }
        if at >= len {
            return t;
        }
    }
    0.0
}

/// The one answer, on the law of the guards (solids, smoke, leaves from 3 m on).
pub fn sight<O: Occluder + ?Sized>(who: Eye, occ: &O, air: Option<&Air>, a: Vec3, b: Vec3) -> Seen {
    let solid = through(occ, a, b);
    if solid < SEEN_MIN {
        return Seen { pass: solid, why: Why::Solid };
    }
    let mut s = Seen { pass: solid, why: if solid < 0.999 { Why::Glass } else { Why::Clear } };
    let Some(air) = air else { return s };
    s.pass *= air.smoke.transmission(a, b, air.now);
    if !s.yes() {
        s.why = Why::Smoke;
        return s;
    }
    if air.leaves.hides(a.distance(b), who == (Eye::Guard { combat: true })) {
        s.pass *= air.leaves.transmission(a, b);
        if !s.yes() {
            s.why = Why::Leaves;
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::behaviour::aim_dir;
    use crate::skill::{keep_off_body, ray_miss};
    use crate::SolidList;
    use co_core::{Aabb, MaterialId};

    fn cam() -> ScreenView {
        // Camera at 1.8 m looking down -Z, 52 deg vertical fov, 16:9.
        ScreenView::new(Vec3::new(0.0, 1.8, 0.0), Vec3::NEG_Z, Vec3::Y, 52f32.to_radians(), 16.0 / 9.0)
    }

    #[test]
    fn projection_matches_a_pinhole() {
        let v = cam();
        let (u, w) = v.project(Vec3::new(0.0, 1.8, -10.0)).unwrap();
        assert!((u - 0.5).abs() < 1e-5 && (w - 0.5).abs() < 1e-5);
        // A point on the right frame edge: x = z * tan(26 deg) * aspect.
        let x = 10.0 * 26f32.to_radians().tan() * 16.0 / 9.0;
        let (u, _) = v.project(Vec3::new(x, 1.8, -10.0)).unwrap();
        assert!((u - 1.0).abs() < 1e-4, "{u}");
        // Above the centre = smaller v.
        assert!(v.project(Vec3::new(0.0, 3.0, -10.0)).unwrap().1 < 0.5);
        assert!(v.project(Vec3::new(0.0, 1.8, 5.0)).is_none(), "behind the camera");
    }

    #[test]
    fn hud_cards_and_edges_hide_points() {
        assert!(in_frame(0.5, 0.5));
        assert!(!in_frame(0.9, 0.1), "under the radar");
        assert!(!in_frame(0.1, 0.9), "under the status card");
        assert!(!in_frame(1.2, 0.5));
    }

    #[test]
    fn bot_visibility_needs_frame_and_line_of_sight() {
        let v = cam();
        let none = SolidList::default();
        let (head, chest) = (Vec3::new(1.0, 1.65, -15.0), Vec3::new(1.0, 1.25, -15.0));
        assert!(bot_on_screen(&v, head, chest, &none));
        // Behind the camera.
        assert!(!bot_on_screen(&v, Vec3::new(0.0, 1.65, 8.0), Vec3::new(0.0, 1.25, 8.0), &none));
        // Off to the side (90 deg).
        assert!(!bot_on_screen(&v, Vec3::new(15.0, 1.65, 0.0), Vec3::new(15.0, 1.25, 0.0), &none));
        // Behind a full wall.
        let wall = Aabb::from_center_half(Vec3::new(1.0, 1.5, -10.0), Vec3::new(3.0, 1.5, 0.2));
        let occ = SolidList(vec![(wall, MaterialId::Concrete)]);
        assert!(!bot_on_screen(&v, head, chest, &occ));
        // Too far to read at the hip fov (~34 m cap): not "visible" even with a clear line.
        assert!(!bot_on_screen(&v, Vec3::new(1.0, 1.65, -45.0), Vec3::new(1.0, 1.25, -45.0), &none));
        assert!(bot_on_screen(&v, Vec3::new(1.0, 1.65, -30.0), Vec3::new(1.0, 1.25, -30.0), &none));
        // Through a 20 deg ADS / scope lens the same 45 m bot reads.
        let ads = ScreenView::new(Vec3::new(0.0, 1.8, 0.0), Vec3::NEG_Z, Vec3::Y, 20f32.to_radians(), 16.0 / 9.0);
        assert!(bot_on_screen(&ads, Vec3::new(1.0, 1.65, -45.0), Vec3::new(1.0, 1.25, -45.0), &none));
        // Peeking over a waist-high wall: head + shoulders still read.
        let low = Aabb::from_center_half(Vec3::new(1.0, 0.5, -14.0), Vec3::new(3.0, 0.5, 0.2));
        let occ = SolidList(vec![(low, MaterialId::Concrete)]);
        assert!(bot_on_screen(&v, head, chest, &occ));
    }

    #[test]
    fn view_clock_needs_half_a_second_and_forgives_flicker() {
        let mut c = ViewClock::default();
        for _ in 0..4 {
            c.step(true, 0.1);
        }
        assert!(!c.fair(), "0.4 s is not enough");
        c.step(true, 0.1);
        assert!(c.fair());
        c.step(false, 0.2); // 0.2 s occlusion flicker
        assert!(c.fair());
        c.step(false, 0.3); // gone for 0.5 s > grace
        assert!(!c.fair());
        assert_eq!(c.t, 0.0);
    }

    #[test]
    fn suppressive_fire_never_hits_the_target() {
        // 2000 suppressive shots from 5..40 m with the off-body rule: none passes within 0.6 m of chest or head.
        let mut rng = Rng::new(7);
        let chest = Vec3::new(0.0, 1.25, 0.0);
        let head = Vec3::new(0.0, 1.65, 0.0);
        for i in 0..2000 {
            let dist = 5.0 + (i % 36) as f32;
            let muzzle = Vec3::new(0.3, 1.4, -dist);
            let fwd = (chest - muzzle).with_y(0.0).normalize();
            let right = Vec3::new(-fwd.z, 0.0, fwd.x);
            let pick = suppress_point(chest, right, &mut rng);
            let d = aim_dir(muzzle, pick.point, 6.0 * pick.spread_mult, &mut rng);
            let d = keep_off_body(muzzle, d, &pick, chest, head, 0.6);
            assert!(ray_miss(muzzle, d, chest) >= 0.6 && ray_miss(muzzle, d, head) >= 0.6, "shot {i} too close");
        }
    }

    #[test]
    fn a_wall_that_begins_inside_a_pane_hides_from_both_sides() {
        let pane = (Aabb::new(Vec3::new(-1.0, 0.0, -0.05), Vec3::new(1.0, 3.0, 0.05)), MaterialId::Glass);
        let wall = (Aabb::new(Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 3.0, 0.4)), MaterialId::Concrete);
        let occ = SolidList(vec![pane, wall]);
        let (a, b) = (Vec3::new(0.0, 1.0, -5.0), Vec3::new(0.0, 1.0, 5.0));
        assert_eq!((through(&occ, a, b), through(&occ, b, a)), (0.0, 0.0));
        let clean = SolidList(vec![pane]);
        assert_eq!(through(&clean, a, b), visual_transmission(&clean, a, b));
    }

    /// The law without its steps: the product over every solid that is entered on the way.
    fn exact(l: &SolidList, a: Vec3, b: Vec3) -> f32 {
        let ray = co_core::Ray { origin: a, dir: (b - a).normalize() };
        l.0.iter().filter(|(x, _)| x.ray(&ray, a.distance(b)).is_some_and(|h| h.t_enter >= 0.0)).map(|(_, m)| m.props().transparency).product()
    }

    /// GAIT's hole: the wall begins 0 to 5 mm behind the face of the pane, seen from both sides, in both orders of the list.
    #[test]
    fn a_wall_flush_with_a_pane_hides_from_both_sides() {
        let slab = |z0: f32, z1: f32, m| (Aabb::new(Vec3::new(-5.0, 0.0, z0), Vec3::new(5.0, 3.0, z1)), m);
        let (a, b) = (Vec3::new(0.3, 1.5, -5.0), Vec3::new(-0.4, 1.2, 5.0));
        for gap in [0.0, 0.0002, 0.0005, 0.0009, 0.001, 0.0011, 0.005] {
            let pane = slab(-0.05, 0.05, MaterialId::Glass);
            for wall in [slab(-0.05 + gap, 0.4, MaterialId::Concrete), slab(-0.4, 0.05 - gap, MaterialId::Concrete)] {
                for list in [vec![pane, wall], vec![wall, pane]] {
                    let occ = SolidList(list);
                    assert_eq!((through(&occ, a, b), through(&occ, b, a)), (0.0, 0.0), "gap {gap}");
                }
            }
        }
        // his eye in a crate behind a pane: he still looks out, as he does without the pane
        let occ = SolidList(vec![slab(-5.5, -4.5, MaterialId::Wood), slab(0.0, 0.05, MaterialId::Glass)]);
        assert!(through(&occ, a, b) > 0.8);
    }

    /// Every pane of every level, looked through from both sides: the steps give the exact law.
    #[test]
    fn every_pane_of_every_level_hides_what_it_should() {
        let (mut n, mut blocked) = (0, 0);
        for id in 0..=12 {
            let Some(def) = co_world::maps::level(id) else { continue };
            let all = SolidList(def.solids.iter().map(|s| (Aabb::from_center_half(s.center, s.size * 0.5), s.material)).collect());
            let clear = |m: MaterialId| m.props().transparency > 0.5;
            for (p, _) in all.0.iter().filter(|x| clear(x.1)) {
                let (c, h) = (p.center(), p.half());
                let across = if h.x < h.z { Vec3::X } else { Vec3::Z };
                let along = Vec3::Y.cross(across);
                for i in 0..75 {
                    let at = c + along * h.dot(along.abs()) * ((i % 5) as f32 * 0.4 - 0.8) + Vec3::Y * h.y * ((i / 5 % 5) as f32 * 0.4 - 0.8);
                    let d = (across + along * ((i / 25) as f32 - 1.0) * 0.4).normalize();
                    let (a, b) = (at - d * 1.5, at + d * 1.5);
                    if all.0.iter().any(|x| x.0.contains(a) || x.0.contains(b)) {
                        continue;
                    }
                    let want = exact(&all, a, b);
                    let (forth, back) = (through(&all, a, b), through(&all, b, a));
                    assert!((forth >= SEEN_MIN) == (want >= SEEN_MIN) && (back >= SEEN_MIN) == (want >= SEEN_MIN), "M{id} {a} {b}: {forth} {back}, exact {want}");
                    n += 1;
                    blocked += (want < SEEN_MIN) as u32;
                }
            }
        }
        println!("{n} looks through panes, {blocked} end at something solid");
        assert!(n > 1000);
    }

    #[test]
    fn one_look_through_wall_pane_smoke_and_leaves() {
        use crate::senses::foliage::{Clump, Foliage};
        let (a, b) = (Vec3::new(0.0, 1.6, 10.0), Vec3::new(0.0, 1.2, -10.0));
        let wall = |m| SolidList(vec![(Aabb::from_center_half(Vec3::Y, Vec3::new(4.0, 2.0, 0.05)), m)]);
        let (none, leaves0) = (crate::SmokeField::default(), Foliage::default());
        let bush = Foliage(vec![Clump { center: Vec3::new(0.0, 1.0, -8.0), half: Vec3::splat(1.5), rot: co_core::Quat::IDENTITY }]);
        let mut cloud = crate::SmokeField::default();
        cloud.add(Vec3::new(0.0, 0.0, 3.0), 2.0, 20.0, 0.0);
        let all = [Eye::Lens, Eye::Radar, Eye::Guard { combat: false }, Eye::Guard { combat: true }];
        for who in all {
            let look = |occ: &SolidList, smoke, leaves, p, q| sight(who, occ, Some(&Air { smoke, leaves, now: 5.0 }), p, q);
            for (p, q) in [(a, b), (b, a)] {
                let empty = SolidList::default();
                assert_eq!(look(&empty, &none, &leaves0, p, q).why, Why::Clear);
                assert_eq!(look(&wall(MaterialId::Concrete), &none, &leaves0, p, q).why, Why::Solid);
                let g = look(&wall(MaterialId::Glass), &none, &leaves0, p, q);
                assert!(g.yes() && g.why == Why::Glass);
                let s = look(&empty, &cloud, &leaves0, p, q);
                assert!(!s.yes() && s.why == Why::Smoke);
                let l = look(&empty, &none, &bush, p, q);
                assert_eq!(l.yes(), who == Eye::Guard { combat: true }, "{who:?}");
            }
        }
    }
}
