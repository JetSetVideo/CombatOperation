//! Hats that can leave a head (row H2, SCULPT-9 with WORLD's amendment): which ones, at what wind, and how they fly.
use super::knife::Piece;
use crate::Headgear;
use co_mesh::{loft, Caps, Ring, CREASE};
use glam::{Quat, Vec3};

/// Wind at the hat that lifts it, m/s (11 = Beaufort 6). None = never.
pub fn lift_ms(h: Headgear) -> Option<f32> {
    use Headgear::*;
    match h {
        Fedora | Boonie => Some(11.0),
        PeakedCap | Cap | FlatCap | BallCap | Beret => Some(17.0),
        None | Helmet | Beanie | HardHat | Hood | Bandana => Option::None,
    }
}

/// Behind a solid within `SHELTER_M` upwind only this share of the wind reaches the hat.
pub const SHELTER_K: f32 = 0.4;
pub const SHELTER_M: f32 = 4.0;

/// Where the head enters the hat (head-local height for the 1.8 m body) and the inner radius there.
pub fn opening(h: Headgear) -> (f32, f32) {
    use Headgear::*;
    match h {
        Fedora => (0.166, 0.086),
        Boonie => (0.158, 0.088),
        PeakedCap => (0.172, 0.084),
        Cap => (0.144, 0.088),
        FlatCap => (0.176, 0.084),
        BallCap => (0.162, 0.090),
        _ => (0.182, 0.080),
    }
}

/// Radius of the brim or the widest edge: what it rolls on.
pub fn brim(h: Headgear) -> f32 {
    use Headgear::*;
    match h {
        Fedora => 0.160,
        Boonie => 0.155,
        BallCap => 0.115,
        _ => 0.110,
    }
}

/// The inside, seen when it lands on its crown: a pale sweatband round a dark lining. Head-local like the hat meshes.
pub fn lining(h: Headgear) -> Vec<Piece> {
    let (y, r) = opening(h);
    let disc = |y0: f32, y1: f32, r: f32, rgb| {
        let mut m = loft(&[Ring::round(Vec3::new(0.0, y0, 0.006), r), Ring::round(Vec3::new(0.0, y1, 0.006), r)], 12, Caps::FLAT);
        m.soften(CREASE);
        Piece { mesh: m, rgb, printed: false }
    };
    vec![disc(y - 0.004, y + 0.004, r, [0.72, 0.60, 0.42]), disc(y - 0.007, y - 0.002, r * 0.84, [0.10, 0.08, 0.08])]
}

/// A hat in the air, then on its brim, then at rest. World space; `pos` = the middle of the brim, `rot` = the hat's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HatBody {
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub from: Vec3,
    pub brim: f32,
    pub age: f32,
    /// Seconds rolled on the brim; None while in the air.
    pub rolled: Option<f32>,
    pub resting: bool,
    /// Comes to rest on its crown, lining up.
    pub upside_down: bool,
}

/// He must be able to fetch it (WORLD H2).
pub const MAX_TRIP: f32 = 12.0;
const ROLL_S: f32 = 1.4;

impl HatBody {
    pub fn new(pos: Vec3, rot: Quat, brim: f32, wind: Vec3, seed: u32) -> Self {
        let up = 2.0 + 0.15 * (seed % 5) as f32;
        HatBody { pos, vel: wind * 0.15 + Vec3::Y * up, rot, from: pos, brim, age: 0.0, rolled: None, resting: false, upside_down: seed % 2 == 0 }
    }

    /// `ground` = floor under the hat; `wall(from, dir, dist)` = normal of a solid in the way.
    pub fn step(&mut self, dt: f32, wind: Vec3, ground: f32, wall: impl Fn(Vec3, Vec3, f32) -> Option<Vec3>) {
        if self.resting {
            return;
        }
        let mut left = dt.clamp(0.0, 0.1);
        while left > 1e-6 {
            let h = left.min(1.0 / 60.0);
            left -= h;
            self.age += h;
            let flat = Vec3::new(self.vel.x, 0.0, self.vel.z);
            let trip = Vec3::new(self.pos.x - self.from.x, 0.0, self.pos.z - self.from.z).length();
            // The wind lets go of it as it nears the end of its trip.
            let tired = 1.0 - (trip / (MAX_TRIP - 1.0)).clamp(0.0, 1.0);
            let w = Vec3::new(wind.x, 0.0, wind.z) * 0.42 * tired;
            let acc = if self.rolled.is_some() { (w * 0.5 - flat) * 1.6 } else { (w - flat) * 1.5 };
            self.vel += acc * h;
            let sp = flat.length();
            if sp > 0.05 {
                if let Some(n) = wall(self.pos, flat / sp, sp * h + self.brim) {
                    let n = Vec3::new(n.x, 0.0, n.z).normalize_or(-flat / sp);
                    self.vel -= n * self.vel.dot(n).min(0.0) * 1.3;
                }
            }
            match self.rolled {
                None => {
                    // A brim is a sail: it sinks slowly.
                    self.vel.y = (self.vel.y - 6.0 * h).max(-2.2);
                    self.pos += self.vel * h;
                    // Spin about the vertical, a slow wobble.
                    self.rot = (Quat::from_rotation_y(9.0 * h) * Quat::from_axis_angle(Vec3::X, 1.3 * (self.age * 5.0).cos() * h) * self.rot).normalize();
                    if self.vel.y < 0.0 && self.pos.y <= ground + self.brim * 0.6 {
                        self.rolled = Some(0.0);
                    }
                }
                Some(t) => {
                    let t = t + h;
                    self.rolled = Some(t);
                    self.vel.y = 0.0;
                    self.pos += self.vel * h;
                    // On edge: the axle lies across the way, falling over in the last third.
                    let dir = flat.normalize_or(Vec3::X);
                    let fall = ((t / ROLL_S - 0.65) / 0.35).clamp(0.0, 1.0);
                    let lie = if self.upside_down { Vec3::NEG_Y } else { Vec3::Y };
                    let axle = dir.cross(Vec3::Y).normalize_or(Vec3::Z).lerp(lie, fall).normalize_or(lie);
                    let turn = Quat::from_rotation_arc((self.rot * Vec3::Y).normalize(), axle);
                    self.rot = (Quat::IDENTITY.slerp(turn, (10.0 * h).min(1.0)) * Quat::from_axis_angle(axle, -sp / self.brim * h * (1.0 - fall)) * self.rot).normalize();
                    let edge = (1.0 - (self.rot * Vec3::Y).y.powi(2)).max(0.0).sqrt();
                    self.pos.y = ground + (self.brim * edge).max(if self.upside_down { 0.10 } else { 0.012 });
                    if t >= ROLL_S + 0.4 {
                        let turn = Quat::from_rotation_arc((self.rot * Vec3::Y).normalize(), lie);
                        self.rot = (turn * self.rot).normalize();
                        self.pos.y = ground + if self.upside_down { 0.10 } else { 0.012 };
                        self.vel = Vec3::ZERO;
                        self.resting = true;
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fly(speed: f32, seed: u32, fps: f32, wall_x: f32) -> HatBody {
        let wind = Vec3::X * speed;
        let mut b = HatBody::new(Vec3::Y * 1.75, Quat::IDENTITY, 0.16, wind, seed);
        while !b.resting && b.age < 20.0 {
            b.step(1.0 / fps, wind, 0.0, |p, d, r| (p.x + d.x * r > wall_x).then_some(Vec3::NEG_X));
            assert!(b.pos.is_finite() && b.pos.y >= 0.0);
        }
        b
    }

    #[test]
    fn a_12_ms_gust_takes_brims_and_leaves_helmets() {
        let off = |h| lift_ms(h).is_some_and(|l| 12.0 >= l);
        assert!(off(Headgear::Fedora) && off(Headgear::Boonie));
        for h in [Headgear::Helmet, Headgear::Beanie, Headgear::Hood, Headgear::HardHat, Headgear::PeakedCap, Headgear::FlatCap] {
            assert!(!off(h), "{h:?}");
        }
    }

    #[test]
    fn it_lands_where_he_can_fetch_it() {
        for sp in [11.0, 14.0, 19.0, 22.0] {
            for seed in 0..6 {
                for fps in [120.0, 30.0, 12.0] {
                    let b = fly(sp, seed, fps, 1e9);
                    let d = b.pos.x;
                    assert!(b.resting && (3.0..=MAX_TRIP).contains(&d), "{sp} m/s seed {seed} {fps} fps: {d:.1} m in {:.1} s", b.age);
                    let up = (b.rot * Vec3::Y).y;
                    assert!(if b.upside_down { up < -0.99 } else { up > 0.99 }, "lies flat: {up}");
                }
            }
        }
        let b = fly(19.0, 1, 60.0, 1e9);
        println!("mistral 19 m/s: {:.1} m, {:.1} s", b.pos.x, b.age);
    }

    #[test]
    fn it_never_goes_through_a_wall() {
        for seed in 0..6 {
            let b = fly(19.0, seed, 20.0, 3.0);
            assert!(b.resting && b.pos.x < 3.0, "{}", b.pos.x);
        }
    }

    #[test]
    fn every_loose_hat_has_an_inside() {
        for h in [Headgear::Fedora, Headgear::Boonie, Headgear::PeakedCap, Headgear::Cap, Headgear::FlatCap, Headgear::BallCap, Headgear::Beret] {
            assert!(lift_ms(h).is_some());
            for p in lining(h) {
                let r = p.mesh.check();
                assert!(r.solid() && r.lawful());
            }
        }
    }
}
