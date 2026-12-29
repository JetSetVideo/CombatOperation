//! Wave 8, lane GAIT. A1: a hand on a switch, a door, a wheel, a thing to take: anticipation, reach, contact, follow-through,
//! return. Pure. `locomotion::step` reads [`MotionExtra::work`](crate::locomotion::MotionExtra) and poses it.
//!
//! The caller owns the clock: `t01` runs 0..1 and contact is at exactly 0.5. `at` stays where the hand must touch; the stroke
//! after the contact is made here. A point out of reach is met by the body (chest, hips, a step), and beyond that by the feet of
//! the controller ([`want_root`]); the arm never gets longer.
use crate::skeleton::Skeleton;
use glam::{Quat, Vec3};

pub mod carry;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// Fingertip on a lever, down.
    Flip,
    /// Flat palm, weight on the leading foot.
    Push,
    /// Hand round a handle, back toward him.
    Pull,
    /// Rim of a wheel; `at` is the rim on the side of the working hand (9 o'clock for the left).
    Crank,
    /// Closes on a thing and brings it to the belt.
    Take,
}

impl Act {
    pub const ALL: [Act; 5] = [Act::Flip, Act::Push, Act::Pull, Act::Crank, Act::Take];
}

/// Input of one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkIn {
    pub act: Act,
    /// World point the fingertip (Flip) or the palm (all others) touches at `t01` = 0.5.
    pub at: Vec3,
    pub t01: f32,
    /// The gun hand is free as well: a wheel gets both hands.
    pub both: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InteractLaw {
    /// Share of the time for the wind-up, before the hand leaves. 0.04..0.25
    pub windup: f32,
    /// `t01` where the stroke ends and the return begins. 0.58..0.85 (a wheel takes 0.12 more, 0.84 at most)
    pub release: f32,
    /// The hand draws back before it reaches, m. 0..0.12
    pub back_m: f32,
    /// Stroke of a switch, of a push, of a pull, m. 0..0.08, 0..0.35, 0..0.35
    pub flip_m: f32,
    pub push_m: f32,
    pub pull_m: f32,
    /// Wheel: radius, m, and turn, deg. 0.08..0.28, 20..150
    pub wheel_r: f32,
    pub wheel_deg: f32,
    /// Longest lean, rad, hip shift, m, step of the leading foot, m. 0.1..0.7, 0.05..0.25, 0.1..0.5
    pub lean: f32,
    pub shift_m: f32,
    pub step_m: f32,
    /// Shoulder blade toward the point, m. 0..0.08
    pub blade_m: f32,
    /// Middle of the hand before the surface, m. 0..0.018
    pub skin_m: f32,
    /// Hips over the leading foot, and that foot's step, in a push, m. 0..0.28, 0..0.36
    pub press_m: f32,
    pub press_step_m: f32,
    /// Weight put on the leading foot in a push. 0..1
    pub k_press: f32,
}

impl Default for InteractLaw {
    fn default() -> Self {
        Self { windup: 0.12, release: 0.68, back_m: 0.06, flip_m: 0.045, push_m: 0.20, pull_m: 0.22, wheel_r: 0.17, wheel_deg: 100.0, lean: 0.55, shift_m: 0.20, step_m: 0.38, blade_m: 0.05, skin_m: 0.012, press_m: 0.235, press_step_m: 0.30, k_press: 1.0 }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// One moment of the act.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    /// 0 = the hand where it was, 1 = at the point (plus `off`).
    pub reach: f32,
    /// Away from the point: right of him, up, toward the thing, m.
    pub off: Vec3,
    /// Wind-up of the hand, back toward him, m.
    pub back: f32,
    /// 0..1: chest, hips and feet serve the hand. Ahead of the hand on the way in.
    pub body: f32,
    /// 0..1: head on the point. First to go, first to leave.
    pub look: f32,
    /// 0..1: weight behind the palm.
    pub press: f32,
    /// Turn of the wheel, rad.
    pub turn: f32,
}

impl InteractLaw {
    pub fn beat(&self, act: Act, t01: f32) -> Beat {
        let t = t01.clamp(0.0, 1.0);
        let release = if act == Act::Crank { (self.release + 0.12).min(0.84) } else { self.release.min(0.85) };
        let into = smooth((t - self.windup) / (0.5 - self.windup).max(1e-3));
        let home = smooth((t - release) / (1.0 - release).max(1e-3));
        let stroke = smooth((t - 0.5) / (release - 0.5).max(1e-3));
        let mut b = Beat {
            reach: into * (1.0 - home),
            back: self.back_m * smooth(t / self.windup.max(1e-3)) * (1.0 - smooth((t - self.windup) / 0.12)),
            body: smooth(t / 0.42) * (1.0 - smooth((t - release) / (0.99 - release))),
            look: smooth(t / 0.15) * (1.0 - smooth((t - 0.5) / 0.25)),
            press: if act == Act::Push { self.k_press * smooth(t / 0.45) * (1.0 - home) } else { 0.0 },
            ..Default::default()
        };
        match act {
            Act::Flip => b.off = Vec3::new(0.0, -self.flip_m * stroke, 0.0),
            Act::Push => b.off = Vec3::new(0.0, 0.0, self.push_m * stroke),
            Act::Pull => b.off = Vec3::new(0.0, -0.02 * stroke, -self.pull_m * stroke),
            Act::Take => b.off = Vec3::new(0.0, 0.05 * stroke, -0.10 * stroke),
            Act::Crank => b.turn = self.wheel_deg.to_radians() * stroke,
        }
        b
    }

    /// Point of a hand on the wheel, from `at`. The working hand touches `at` first; `other` = the hand opposite to it.
    pub fn on_wheel(&self, turn: f32, left_works: bool, other: bool, right: Vec3, up: Vec3) -> Vec3 {
        let k = if left_works { 1.0 } else { -1.0 };
        // Clockwise as he sees it: 9 o'clock goes up.
        let (s, c) = turn.sin_cos();
        let arm = (-right * c + up * s) * (k * self.wheel_r);
        right * (k * self.wheel_r) + if other { -arm } else { arm }
    }

    /// Hand direction (wrist to fingers) and where the palm looks at the contact. `n` = toward the thing, level.
    /// `room` = level distance to it, m (x scale): close to a wall a finger comes from below, not from behind him.
    pub fn hand(&self, act: Act, n: Vec3, right: Vec3, left_hand: bool, room: f32) -> (Vec3, Vec3) {
        let mid = if left_hand { right } else { -right };
        match act {
            Act::Flip => {
                let a = 0.12 + 1.0 * smooth((0.56 - room) / 0.22);
                (n * a.cos() + Vec3::Y * a.sin(), (n * a.sin() - Vec3::Y * a.cos()).normalize())
            }
            // Fingers up; the wrist does not bend the full 90 deg, the forearm comes from below.
            Act::Push => ((Vec3::Y * 0.90 + n * 0.20 + mid * 0.18).normalize(), n),
            Act::Pull => ((n * 0.80 + mid * 0.45).normalize(), mid),
            Act::Crank => ((n * 0.75 + Vec3::Y * 0.45).normalize(), (n * 0.4 + mid).normalize()),
            Act::Take => ((n * 0.75 - Vec3::Y * 0.55).normalize(), Vec3::NEG_Y),
        }
    }
}

/// What the body adds so that a wrist arrives. All character-local.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Help {
    /// Trunk forward and to the right, rad; chest turn, rad, + = left.
    pub lean: f32,
    pub roll: f32,
    pub twist: f32,
    /// Hips along the ground, and down, m.
    pub shift: Vec3,
    pub squat: f32,
    /// Leading foot from its rest, m.
    pub step: Vec3,
    /// 0..1 used of all that; what is still missing, m.
    pub effort: f32,
    pub miss: f32,
}

/// Where the trunk stands before it helps.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    /// Pelvis height over the feet, m.
    pub pelvis: f32,
    pub lean: f32,
}

/// Shoulder of a trunk with this lean, roll and twist (the chain of `locomotion::step`).
fn shoulder(sk: &Skeleton, st: Stand, h: &Help, side: f32) -> Vec3 {
    let mut p = Vec3::new(h.shift.x, st.pelvis - h.squat, h.shift.z);
    let q = |ky: f32, k: f32| Quat::from_rotation_y(h.twist * ky) * Quat::from_rotation_z(-h.roll * k) * Quat::from_rotation_x(-(st.lean + h.lean) * k);
    for (i, k) in [0.2f32, 0.45, 0.7, 1.0].into_iter().enumerate() {
        p += q(crate::turn::TWIST_SHARE[i], k) * Vec3::Y * sk.spine[i];
    }
    p + q(1.0, 1.0) * Vec3::new(side * sk.shoulder_half, -sk.shoulder_drop, 0.0)
}

/// Share of the arm he likes to use: past it the chest helps.
const EASY: f32 = 0.90;
/// Straightest arm, share of its length, and most folded elbow, deg.
pub const STRAIGHT: f32 = 0.985;
const FOLD_DEG: f32 = 130.0;

impl InteractLaw {
    /// The least help that brings the wrist of `side` (-1 left, +1 right) to `wrist` (character-local, feet at 0).
    /// `other` = the second hand's wrist (a wheel).
    pub fn help(&self, sk: &Skeleton, st: Stand, wrist: Vec3, other: Option<Vec3>, side: f32, press: f32) -> Help {
        let s = sk.s;
        let arm = sk.upper_arm + sk.forearm;
        let n = wrist.with_y(0.0).normalize_or(Vec3::NEG_Z);
        // Yaw of the point, + = left, and the working shoulder a little ahead.
        let yaw = (-n.x).atan2(-n.z);
        let twist = (0.55 * yaw + if other.is_some() { 0.0 } else { 0.16 * side }).clamp(-0.68, 0.68);
        // Against a wall there is no room to lean into it.
        let press = press * ((wrist.with_y(0.0).length() / s - 0.30) / 0.18).clamp(0.0, 1.0);
        let low = ((st.pelvis + 0.10 * s - wrist.y) / (0.75 * s)).clamp(0.0, 1.0);
        let at = |e: f32| {
            let b = e.max(0.0);
            let rel = yaw - twist; // the trunk leans in its own frame
            Help {
                lean: self.lean * (b * rel.cos().max(0.0) * (1.0 + 0.75 * low) + 0.4 * e.min(0.0)),
                roll: -self.lean * 0.6 * b * rel.sin(),
                twist,
                shift: n * (self.shift_m * s * if e < 0.0 { 1.4 * e } else { e } + self.press_m * s * press * (1.0 - 0.6 * b)).min((self.shift_m * 1.2).max(self.press_m) * s),
                squat: 0.62 * sk.leg * low * b,
                step: n * (self.step_m * b).max(self.press_step_m * press) * s,
                effort: e.abs(),
                miss: 0.0,
            }
        };
        let one = |h: &Help| shoulder(sk, st, h, side).distance(wrist);
        let far = |h: &Help| one(h).max(other.map_or(0.0, |o| shoulder(sk, st, h, -side).distance(o)));
        let (u, f) = (sk.upper_arm, sk.forearm);
        let near = (u * u + f * f + 2.0 * u * f * FOLD_DEG.to_radians().cos()).sqrt();
        let rest = far(&at(0.0));
        // Too close: the hips give way backward.
        let (lim, dir) = if rest < near { (near, -1.0f32) } else { (arm * EASY, 1.0) };
        let ok = |d: f32| (d - lim) * dir <= 0.0;
        let mut e = 0.0;
        if !ok(rest) {
            const N: usize = 24;
            let mut was = rest;
            e = dir;
            for i in 1..=N {
                let x = dir * i as f32 / N as f32;
                let d = far(&at(x));
                if ok(d) {
                    let k = ((was - lim) / (was - d)).clamp(0.0, 1.0);
                    e = x - dir * (1.0 - k) / N as f32;
                    break;
                }
                was = d;
            }
        }
        let mut h = at(e);
        h.miss = (far(&h) - arm * STRAIGHT - self.blade_m * s).max(0.0);
        h
    }
}

/// Distance from his root to a point he can work without trouble, m (x scale).
pub const COMFORT_M: f32 = 0.62;
/// From here on a hand gives the point up: he walked away.
pub const LOST_M: f32 = 1.75;

/// Where the controller should carry the root so that the point is in reach (level; `None` = he stands well).
pub fn want_root(root: Vec3, at: Vec3, s: f32) -> Option<Vec3> {
    let d = (at - root).with_y(0.0);
    let l = d.length();
    (l > (COMFORT_M + 0.18) * s && l < LOST_M).then(|| root + d * ((l - COMFORT_M * s) / l))
}

/// What the pose remembers of an act: the hand, the way to the thing, and how much of it is left when the caller drops it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkState {
    pub inp: WorkIn,
    pub left: bool,
    /// World, level, toward the thing.
    pub n: Vec3,
    /// 0..1: fades when the act is broken off.
    pub w: f32,
    /// Side of each elbow last frame (left, right): a hand over the shoulder must not flip it.
    pub elbow: [Option<Vec3>; 2],
    /// What the arm lacked last frame, summed, m: the body plan is a sketch, the pose has the last word.
    pub short: f32,
    /// How far the legs hold the hips down, m: a foot that leaves the floor must not let them spring up.
    pub dip: f32,
    /// Where the gun lay on his body before: there is more than one place it can come to rest.
    pub gun: Vec3,
    /// Another act waits: this one only brings its hand home.
    pub leaving: bool,
}

/// Turn `a` toward `b` by the share `t`, always at an even rate: two hands that point opposite ways do not snap round halfway.
pub fn turn_to(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    let (a, b) = (a.normalize_or(b), b.normalize_or(Vec3::NEG_Z));
    (Quat::IDENTITY.slerp(Quat::from_rotation_arc(a, b), t.clamp(0.0, 1.0)) * a).normalize_or(b)
}

/// Way the elbow points for a hand at `v` from its shoulder. `out` = away from the body; `home` = where it points when the act
/// does not have the arm (`r` = 0).
pub fn elbow_side(v: Vec3, out: Vec3, home: Vec3, r: f32, last: Option<Vec3>, dt: f32) -> Vec3 {
    let d = v.normalize_or(Vec3::NEG_Y);
    let high = d.y.max(0.0);
    let want = out * (0.55 + 0.7 * high) - Vec3::Y * (0.9 - 0.7 * high);
    let flat = |p: Vec3| (p - d * p.dot(d)).normalize_or(out);
    let want = flat(flat(home).lerp(flat(want), smooth(r * 1.5)));
    last.map_or(want, |l| flat(flat(l).lerp(want, 1.0 - (-12.0 * dt).exp())))
}

impl WorkState {
    /// Way to the thing: to the middle of a wheel, whose rim is `at`.
    fn way(i: &WorkIn, root: Vec3, left: bool, or: Vec3) -> Vec3 {
        let flat = |p: Vec3| (p - root).with_y(0.0).normalize_or(or);
        let mut n = flat(i.at);
        if i.act == Act::Crank {
            let r = InteractLaw::default().wheel_r * if left { 1.0 } else { -1.0 };
            for _ in 0..4 {
                n = flat(i.at + n.cross(Vec3::Y) * r);
            }
        }
        n
    }

    /// Follows the caller. `gun` = the right hand holds a weapon.
    pub fn follow(cur: &mut Option<WorkState>, inp: Option<WorkIn>, root: Vec3, right: Vec3, fwd: Vec3, gun: bool, dt: f32) {
        let inp = inp.filter(|i| i.t01.is_finite() && i.at.is_finite() && (i.at - root).with_y(0.0).length() < LOST_M).map(|i| WorkIn { t01: i.t01.clamp(0.0, 1.0), ..i });
        // Another act, or the same one again, while the hand is still out: the hand comes home first, then the new act has it.
        if let (Some(i), Some(c)) = (inp, cur.as_mut()) {
            c.leaving |= c.inp.act != i.act || i.t01 + 0.25 < c.inp.t01 || i.at.distance(c.inp.at) > 0.35;
            if c.leaving {
                c.w -= dt / 0.25;
                // At its end an act has nothing left to bring home.
                if c.w > 0.0 && c.inp.t01 < 0.99 {
                    return;
                }
                *cur = None;
            }
        }
        match (inp, cur.as_mut()) {
            (Some(i), Some(c)) => {
                c.inp = i;
                c.w = (c.w + dt / 0.10).min(1.0);
                // Until the hand arrives the way in follows him; then it stands.
                if i.t01 < 0.45 {
                    c.n = Self::way(&i, root, c.left, c.n);
                }
            }
            (Some(i), _) => {
                let d = i.at - root;
                let left = gun || d.dot(right) < -0.05;
                *cur = Some(WorkState { inp: i, left, n: Self::way(&i, root, left, fwd), w: if i.t01 > 0.2 { 0.0 } else { 1.0 }, elbow: [None; 2], short: 0.0, dip: 0.0, gun: Vec3::ZERO, leaving: false });
            }
            (None, Some(c)) => {
                // Dropped: at its end this is already nothing, in the middle the hand comes home in a quarter of a second.
                c.w -= dt / 0.25;
                if c.w <= 0.0 {
                    *cur = None;
                }
            }
            (None, None) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laws() -> [InteractLaw; 3] {
        [
            InteractLaw { windup: 0.04, release: 0.58, back_m: 0.0, flip_m: 0.0, push_m: 0.0, pull_m: 0.0, wheel_r: 0.08, wheel_deg: 20.0, lean: 0.1, shift_m: 0.05, step_m: 0.1, blade_m: 0.0, skin_m: 0.0, press_m: 0.0, press_step_m: 0.0, k_press: 0.0 },
            InteractLaw::default(),
            InteractLaw { windup: 0.25, release: 0.85, back_m: 0.12, flip_m: 0.08, push_m: 0.35, pull_m: 0.35, wheel_r: 0.28, wheel_deg: 150.0, lean: 0.7, shift_m: 0.25, step_m: 0.5, blade_m: 0.08, skin_m: 0.018, press_m: 0.28, press_step_m: 0.36, k_press: 1.0 },
        ]
    }

    #[test]
    fn the_hand_is_on_the_point_at_one_half_and_home_at_both_ends() {
        for law in laws() {
            for act in Act::ALL {
                let (a, m, z) = (law.beat(act, 0.0), law.beat(act, 0.5), law.beat(act, 1.0));
                assert!(a.reach == 0.0 && a.body == 0.0 && a.look == 0.0 && a.press == 0.0, "{act:?} {a:?}");
                assert!((m.reach - 1.0).abs() < 1e-5 && m.off.length() < 1e-5 && m.turn == 0.0 && m.back < 1e-5 && m.body > 0.999, "{act:?} {m:?}");
                assert!(z.reach.abs() < 1e-5 && z.body.abs() < 1e-5 && z.look == 0.0, "{act:?} {z:?}");
                for k in [false, true] {
                    assert!(law.on_wheel(0.0, k, false, Vec3::X, Vec3::Y).length() < 1e-6, "the working hand starts on the point");
                }
                // No jump anywhere.
                let mut was = a;
                for i in 1..=400 {
                    let b = law.beat(act, i as f32 / 400.0);
                    assert!((b.reach - was.reach).abs() < 0.03 && b.off.distance(was.off) < 0.02 && (b.back - was.back).abs() < 0.02 && (b.turn - was.turn).abs() < 0.13, "{act:?} at {i}: {was:?} {b:?}");
                    was = b;
                }
            }
        }
    }

    #[test]
    fn the_body_helps_only_when_the_arm_is_short_and_says_when_it_cannot() {
        let sk = Skeleton::new(&co_body::Proportions::default());
        let st = Stand { pelvis: sk.stand_pelvis, lean: 0.03 };
        for law in laws() {
            for yi in 0..=8 {
                for zi in 1..=12 {
                    for xi in -5..=5 {
                        let w = Vec3::new(xi as f32 * 0.1, 0.2 + yi as f32 * 0.2, -(zi as f32) * 0.1);
                        let h = law.help(&sk, st, w, None, -1.0, 0.0);
                        assert!((0.0..=1.0).contains(&h.effort) && h.lean.is_finite() && h.shift.is_finite() && h.miss >= 0.0, "{w}: {h:?}");
                        assert!(h.step.length() <= law.step_m.max(law.press_step_m) * sk.s + 1e-4 && h.twist.abs() <= 0.681, "{w}: {h:?}");
                    }
                }
            }
        }
        let law = InteractLaw::default();
        let near = law.help(&sk, st, Vec3::new(-0.15, 1.25, -0.40), None, -1.0, 0.0);
        let far = law.help(&sk, st, Vec3::new(-0.15, 1.25, -0.80), None, -1.0, 0.0);
        println!("near {near:?}\nfar {far:?}");
        assert!(near.effort < 0.05 && far.effort > 0.2 && far.miss < 0.001 && far.lean > 0.05);
        assert!(law.help(&sk, st, Vec3::new(-0.15, 1.25, -1.6), None, -1.0, 0.0).miss > 0.1, "too far is said, not hidden");
    }

    #[test]
    fn a_broken_off_act_lets_go() {
        let mut c = None;
        let i = WorkIn { act: Act::Push, at: Vec3::new(0.0, 1.2, -0.6), t01: 0.1, both: false };
        WorkState::follow(&mut c, Some(i), Vec3::ZERO, Vec3::X, Vec3::NEG_Z, true, 0.016);
        assert!(c.is_some_and(|c| c.left));
        for _ in 0..17 {
            WorkState::follow(&mut c, None, Vec3::ZERO, Vec3::X, Vec3::NEG_Z, true, 0.016);
        }
        assert!(c.is_none());
        assert!(want_root(Vec3::ZERO, i.at, 1.0).is_none() && want_root(Vec3::ZERO, Vec3::NEG_Z * 1.2, 1.0).is_some_and(|p| (p.z + 0.58).abs() < 0.01));
    }
}
