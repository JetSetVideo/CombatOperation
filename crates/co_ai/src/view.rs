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
}
