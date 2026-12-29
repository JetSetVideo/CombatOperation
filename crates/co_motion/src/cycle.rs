//! Gate 8.2: the support hand works the pump or the turn-bolt after a shot.
//!
//! GEAR draws the part from `co_body::guns8::Work`; both sides run `guns8::clock` and `guns8::hand_stroke`, so the hand is on the
//! part without a word between them. The firing hand keeps the grip: the gun hangs on it.
//! * Pump: the palm goes back and home with the fore-end.
//! * Turn-bolt: off the fore-end, round the left side, over the scope onto the knob; up, back, home, down; back to the fore-end.
use co_body::gear::GunSpec;
use co_body::guns8::{hand_part, hand_stroke, Moving, Travel, HAND_FROM, HAND_LEN};
use glam::Vec3;

/// The shot of this gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CycleIn {
    /// Seconds since it (`guns8::clock`).
    pub since: f32,
    /// Seconds from shot to shot.
    pub cycle_s: f32,
}

/// The part a hand works, from the firing palm: x right, y up, z along the bore, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worked {
    pub pump: bool,
    grip: Vec3,
    at: Vec3,
    way: Travel,
}

/// Hand on its way: where the palm goes instead of the fore-end, and how far the hand is turned to the knob.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work {
    /// From the hold on the fore-end, bore frame.
    pub off: Vec3,
    /// 0 on the fore-end, 1 on the knob.
    pub reach: f32,
}

/// Shares of the cycle: the hand leaves the fore-end, and is on it again.
const LEAVE: f32 = 0.02;
const BACK: f32 = 1.12;
/// Interrupted: seconds the hand takes to its new way.
const GLIDE_S: f32 = 0.24;
/// The palm over the knob: fingers come down on it from above, clear of the scope.
const OVER_KNOB: Vec3 = Vec3::new(0.004, 0.062, 0.0);
/// Share of the aim given up while the hand is on the knob: head and gun part, the hand has room.
pub const CHEEK_UP: f32 = 0.2;
/// Fingers across the gun, down and a little back: the wrist stays ahead of his face (bore frame).
pub const KNOB_DIR: Vec3 = Vec3::new(0.66, -0.66, -0.20);

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Worked {
    pub fn of(spec: &GunSpec) -> Option<Self> {
        let (m, at, way) = hand_part(spec)?;
        Some(Worked { pump: m == Moving::Pump, grip: spec.grip_point(), at, way })
    }

    /// Where the hand's place on the part is now (bore frame, from the firing palm).
    pub fn part(&self, c: &CycleIn) -> Vec3 {
        let (o, q) = self.way.at(hand_stroke(c.since, c.cycle_s));
        let p = o + q * self.at - self.grip;
        Vec3::new(p.x, p.y, -p.z)
    }

    /// `hold` = the palm on the fore-end (bore frame, from the firing palm), `s` = height / 1.8 m.
    pub fn hand(&self, c: &CycleIn, hold: Vec3, s: f32) -> Work {
        if !(c.since.is_finite() && c.cycle_s.is_finite() && c.cycle_s > 0.0) {
            return Work::default();
        }
        let u = c.since / c.cycle_s;
        if self.pump {
            let rest = CycleIn { since: -1.0, ..*c };
            return Work { off: self.part(c) - self.part(&rest), reach: 0.0 };
        }
        let done = HAND_FROM + HAND_LEN;
        let reach = smooth((u - LEAVE) / (HAND_FROM - LEAVE)) * (1.0 - smooth((u - done) / (BACK - done)));
        if reach <= 0.0 {
            return Work::default();
        }
        let to = self.part(c) + OVER_KNOB * s;
        // Round the left side of the gun, not through it.
        let by = Vec3::new(-0.13 * s, 0.05 * s, 0.5 * (hold.z + to.z));
        let (a, b) = (hold.lerp(by, reach), by.lerp(to, reach));
        Work { off: a.lerp(b, reach) - hold, reach }
    }
}

/// What the hand did last frame: a new shot, a reload or a switch in the middle of it must not make it jump.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CycleState {
    last: Work,
    /// To be made good, and seconds left for it.
    err: Work,
    left: f32,
    since: Option<f32>,
}

impl CycleState {
    pub fn step(&mut self, c: Option<CycleIn>, to: Work, dt: f32) -> Work {
        let now = c.map(|c| c.since);
        if now.is_some() != self.since.is_some() || matches!((now, self.since), (Some(a), Some(b)) if a < b) {
            self.err = Work { off: self.last.off - to.off, reach: self.last.reach - to.reach };
            self.left = if self.busy() { GLIDE_S } else { 0.0 };
        }
        self.since = now;
        self.left = (self.left - dt).max(0.0);
        let k = smooth(self.left / GLIDE_S);
        self.last = Work { off: to.off + self.err.off * k, reach: (to.reach + self.err.reach * k).clamp(0.0, 1.0) };
        self.last
    }
    pub fn reach(&self) -> f32 {
        self.last.reach
    }
    /// The hand is away from its place on the fore-end.
    pub fn busy(&self) -> bool {
        self.last.off.length_squared() > 1e-8
    }
}
