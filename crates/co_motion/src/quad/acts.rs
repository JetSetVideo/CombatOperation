//! ANIM-9: what the dog does with its body, as offsets on the gait.
use super::{near, smooth};
use co_body::dog::{at, Leg, W};
use glam::Vec3;
use std::f32::consts::TAU;

/// Seconds. The leap is announced by the gather: first sign to bite = `GATHER_S + AIR_S`, never under 1.0 s.
pub const GATHER_S: f32 = 0.50;
pub const AIR_S: f32 = 0.53;
/// The dog's own shake.
pub const SHAKE_HZ: f32 = 4.5;
pub const SHAKE_S: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// Stand or go, whatever the speed asks for.
    Move,
    Sit,
    /// Freezes, ears and tail up, nose on the noise.
    Alert,
    /// Pulls on a taut leash.
    Strain,
    /// Off the leash: drops 8 cm, then drives.
    Unclip,
    Gather,
    Leap,
    /// Jaws on the arm.
    Latched,
    /// Landed past the target, slides, claws out.
    Miss,
    /// Thrown off, on its feet again after 0.8 s.
    Shaken,
    /// Hit: cries out, tail under.
    Yelp,
    /// Limps home.
    Limp,
    LieDown,
    /// Darted: on its side, ribs moving.
    Sleep,
    ShakeCoat,
    Bark,
}

/// Offsets on the gait's pose. Lengths in metres unless they are places (`fore_x`, `hind_x`, `shift`: withers heights).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub withers_down: f32,
    pub hips_down: f32,
    /// Back, + = gathered.
    pub flex: f32,
    /// Neck over the gait's own angle, head likewise.
    pub neck: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub head_roll: f32,
    pub jaw: f32,
    /// 1 = pricked forward, -1 = flat.
    pub ears: f32,
    pub tail: f32,
    pub wag: f32,
    /// Body to the rear over the paws.
    pub shift: f32,
    /// On its side.
    pub roll: f32,
    pub shake: f32,
    pub shake_t: f32,
    /// 1 = the gait's bob and bend play, 0 = still.
    pub steady: f32,
    /// Stride rate over the normal one.
    pub hurry: f32,
    pub fore_x: f32,
    pub hind_x: f32,
    pub wide: f32,
    /// Wrists folded.
    pub fold: f32,
    /// Paws carried by the body, dog-local metres.
    pub air: [Vec3; 4],
    /// Seconds to reach this plan.
    pub tau: f32,
}

impl Plan {
    pub const STAND: Plan = Plan {
        withers_down: 0.0, hips_down: 0.0, flex: 0.0, neck: 0.0, head_yaw: 0.0, head_pitch: 0.0, head_roll: 0.0, jaw: 0.0, ears: 0.0, tail: 0.0, wag: 0.0,
        shift: 0.0, roll: 0.0, shake: 0.0, shake_t: 0.0, steady: 1.0, hurry: 1.0, fore_x: 0.0, hind_x: 0.0, wide: 0.0, fold: 0.0, air: [Vec3::ZERO; 4], tau: 0.10,
    };

    /// Eased step to another plan. Fast beats (the shakes, the clock of a stride) are taken over at once.
    pub fn toward(&self, w: &Plan, dt: f32) -> Plan {
        let k = near(w.tau, dt);
        let l = |a: f32, b: f32| a + (b - a) * k;
        Plan {
            withers_down: l(self.withers_down, w.withers_down),
            hips_down: l(self.hips_down, w.hips_down),
            flex: l(self.flex, w.flex),
            neck: l(self.neck, w.neck),
            head_yaw: w.head_yaw,
            head_pitch: l(self.head_pitch, w.head_pitch),
            head_roll: l(self.head_roll, w.head_roll),
            jaw: self.jaw + (w.jaw - self.jaw) * near(0.03, dt),
            ears: l(self.ears, w.ears),
            tail: l(self.tail, w.tail),
            wag: l(self.wag, w.wag),
            shift: l(self.shift, w.shift),
            roll: l(self.roll, w.roll),
            shake: w.shake,
            shake_t: w.shake_t,
            steady: l(self.steady, w.steady),
            hurry: w.hurry,
            fore_x: l(self.fore_x, w.fore_x),
            hind_x: l(self.hind_x, w.hind_x),
            wide: l(self.wide, w.wide),
            fold: l(self.fold, w.fold),
            air: w.air,
            tau: w.tau,
        }
    }
}

/// Paws in flight: fores tucked then reaching, hinds trailing from the push, then drawn under for the landing.
fn flight(t: f32) -> [Vec3; 4] {
    let u = smooth(t / AIR_S);
    let hind = at(-1.34, 0.04, 0.09, 1.0).lerp(at(-0.60, 0.24, 0.10, 1.0), smooth((t - 0.14) / 0.36));
    let fore = at(0.26, 0.30, 0.09, 1.0).lerp(at(0.50, 0.40, 0.11, 1.0), u);
    Leg::ALL.map(|l| {
        let p = if l.fore() { fore } else { hind };
        Vec3::new(p.x * l.side(), p.y, p.z + 0.02 * l.side())
    })
}

/// Darted: seconds until it goes over on its side.
pub const LIE_AT: f32 = 1.9;

/// Lying on the left side, legs out to the right.
fn on_side() -> [Vec3; 4] {
    Leg::ALL.map(|l| {
        let (up, out) = if l.side() > 0.0 { (0.18, 0.74) } else { (0.10, 0.66) };
        if l.fore() { at(0.20 - 0.10 * l.side(), up, out, 1.0) } else { at(-0.62 - 0.12 * l.side(), up, out, 1.0) }
    })
}

/// The act at `t` seconds; `clock` runs on for breath and wagging.
pub fn plan_for(act: Act, t: f32, clock: f32) -> Plan {
    let s = Plan::STAND;
    let pant = 0.13 + 0.07 * (TAU * 3.0 * clock).sin();
    match act {
        Act::Move => Plan { jaw: pant, ..s },
        Act::Sit => Plan { hips_down: 0.50 * W * smooth((t - 0.10) / 0.45), withers_down: 0.03 * W, hind_x: 0.74 * smooth(t / 0.15), fore_x: -0.02, shift: 0.04, neck: 0.22, jaw: pant, wag: 0.05, tail: 1.35 * smooth(t / 0.3), steady: 0.3, wide: 0.02, tau: 0.08, ..s },
        Act::Alert => Plan { ears: 1.0, tail: 1.55, neck: 0.10, shift: -0.095, withers_down: 0.005, steady: 0.0, tau: 0.10, ..s },
        Act::Strain => Plan { withers_down: 0.05, neck: -0.30, ears: 1.0, tail: 1.3, jaw: 0.35 + 0.2 * (TAU * 2.2 * clock).sin(), shift: -0.10, fore_x: -0.10 + 0.05 * (TAU * 3.0 * clock).sin(), hind_x: -0.06, steady: 0.0, ..s },
        Act::Unclip => Plan { withers_down: 0.08, hips_down: 0.08, ears: 1.0, tail: 0.9, neck: -0.35, shift: 0.05, ..s },
        // Chest at 0.45 W, head low, ears flat, two short strides.
        Act::Gather => Plan { withers_down: 0.08 * W, hips_down: 0.05 * W, neck: -0.48, head_pitch: 0.16, ears: -1.0, tail: 0.1, jaw: 0.10, flex: 0.10, hurry: 1.6, tau: 0.06, ..s },
        Act::Leap => {
            let u = t / AIR_S;
            Plan {
                withers_down: -0.16 * W * (1.0 - u) + 0.02 * W,
                hips_down: 0.10 * W * (1.0 - u),
                flex: -0.40 + 0.75 * smooth((t - 0.15) / 0.3),
                neck: 0.10,
                head_pitch: 0.18,
                ears: -1.0,
                tail: 0.35,
                jaw: 0.785 * smooth((t - 0.20) / 0.10),
                steady: 0.0,
                fold: 0.55 * (1.0 - u.clamp(0.0, 1.0)),
                air: flight(t),
                tau: 0.05,
                ..s
            }
        }
        Act::Latched => {
            // Shakes the head +-35 deg at 3 Hz for 0.4 s, rests 0.5 s.
            let k = t.rem_euclid(0.9);
            let on = smooth(k / 0.06) * smooth((0.4 - k) / 0.06);
            Plan { head_yaw: 0.61 * on * (TAU * 3.0 * k).sin(), ears: -1.0, tail: -0.2, jaw: 0.24, flex: 0.12, steady: 0.0, fold: 0.5, air: flight(AIR_S), tau: 0.05, ..s }
        }
        Act::Miss => Plan { withers_down: 0.13 * W, hips_down: 0.24 * W, fore_x: 0.24, hind_x: 0.22, wide: 0.06, neck: 0.15, ears: -0.6, tail: 0.5, jaw: 0.2, steady: 0.0, tau: 0.05, ..s },
        Act::Shaken => {
            let up = smooth((t - 0.35) / 0.45);
            Plan { withers_down: 0.22 * W * (1.0 - up), hips_down: 0.34 * W * (1.0 - up), wide: 0.07 * (1.0 - up), neck: -0.2, ears: -1.0, tail: -0.35, head_roll: 0.25 * (1.0 - up), steady: 0.0, tau: 0.05, ..s }
        }
        Act::Yelp => Plan { withers_down: 0.05 * W, hips_down: 0.22 * W, flex: 0.35, neck: 0.25, head_pitch: 0.35, head_roll: 0.3, jaw: 0.55 * (1.0 - smooth((t - 0.25) / 0.2)), ears: -1.0, tail: -0.45, steady: 0.0, tau: 0.05, ..s },
        Act::Limp => Plan { neck: -0.25, ears: -1.0, tail: -0.45, flex: 0.12, withers_down: 0.02, jaw: 0.05, ..s },
        Act::LieDown => Plan { withers_down: 0.53 * W * smooth((t - 0.45) / 0.6), hips_down: 0.52 * W * smooth((t - 0.10) / 0.5), fore_x: 0.36 * smooth((t - 0.3) / 0.2), hind_x: 0.52 * smooth(t / 0.15), wide: 0.05, neck: 0.05, head_pitch: -0.05, ears: -0.5, tail: 0.75, jaw: pant * 0.5, steady: 0.0, tau: 0.08, ..s },
        Act::Sleep => {
            // Sways, sits, lies down on its side; ribs at 0.3 Hz.
            let sit = smooth((t - 1.1) / 0.7);
            let lie = smooth((t - LIE_AT) / 0.9);
            let rib = 0.006 * lie * (TAU * 0.3 * clock).sin();
            Plan {
                withers_down: 0.60 * W * lie + rib,
                hips_down: 0.50 * W * sit + 0.08 * W * lie + rib,
                hind_x: 0.70 * smooth((t - 1.0) / 0.15),
                air: on_side(),
                roll: 1.25 * lie + 0.10 * (1.0 - sit) * (TAU * 0.9 * t).sin(),
                neck: -0.35 * sit - 0.45 * lie,
                ears: -0.4,
                tail: 0.6 * lie,
                steady: 0.0,
                tau: 0.10,
                ..s
            }
        }
        Act::ShakeCoat => {
            let on = smooth(t / 0.08) * smooth((SHAKE_S - t) / 0.12);
            Plan { shake: on, shake_t: t, withers_down: 0.03, hips_down: 0.03, neck: -0.35, wide: 0.04, steady: 0.0, ..s }
        }
        Act::Bark => {
            let k = (t * 2.4).rem_euclid(1.0);
            let on = smooth(k / 0.10) * smooth((0.38 - k) / 0.15);
            Plan { ears: 1.0, tail: 1.3, neck: 0.10 + 0.16 * on, head_pitch: 0.25 * on, jaw: 0.60 * on, withers_down: -0.015 * on, steady: 0.0, tau: 0.06, ..s }
        }
    }
}
